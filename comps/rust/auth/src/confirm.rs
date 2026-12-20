use std::time::Duration;

use async_trait::async_trait;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use confirm_service_sdk::{
    completion_delivery_sync, confirmation_completion_exchange_body,
    create_login_confirmation_request, decrypt_confirmation_response_token,
    sign_confirmation_request_body, verify_confirmation_response_token, ConfirmHttpClient,
    ConfirmationCompletionExchangeResponse, ConfirmationReceiptResponse, DeliveryChannel,
    IdentityConfirmationRequestInput, Jwks, SignConfirmationRequestBodyInput,
    SignedConfirmationRequest, VerifyConfirmationResponseInput, TIGHT_CONFIRM_WORKFLOW,
};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::{json, Value};
use thiserror::Error;
use uuid::Uuid;

use crate::{system_time, transport, Clock};

const ENVELOPE_TTL: u64 = 300;
const MAX_JWKS_BYTES: usize = 256 * 1024;
const MAX_RECEIPT_BYTES: usize = 256 * 1024;

/// Server-owned requester configuration. The signing key is private.
pub struct Config {
    pub service_origin: String,
    pub issuer: String,
    pub requester_id: String,
    pub human_subject_namespace: String,
    pub requester_origin: String,
    pub key_id: String,
    pub private_key_pem: String,
    pub providers: Vec<EvidenceProvider>,
    pub trusted_projection: Option<TrustedProjection>,
    pub min_receipt_retention: Duration,
    pub max_issued_at_skew: Duration,
    pub timeout: Duration,
}

pub enum EvidenceProvider {
    OAuth(String),
    ConfirmTrustedSession,
}

/// Required signed projection claims for a requester that uses trusted entry.
pub struct TrustedProjection {
    pub version: String,
    pub source_audience: String,
    pub purpose: String,
    pub destination: Url,
}

pub struct LoginRequest {
    pub account_id: String,
    pub app_name: String,
    pub prompt: Option<String>,
    pub responder: Responder,
    pub metadata: Option<Value>,
    pub callback: Url,
    pub expires_at: u64,
}

/// The app supplies a canonical recipient for invitation-bound login.
pub enum Responder {
    Browser,
    Email(String),
    Phone(String),
}

pub struct StartedLogin {
    pub request_id: String,
    pub workflow_url: Url,
}

/// A pending flow retrieved from app state using the browser's opaque flow key.
pub struct PendingLogin<'a> {
    pub flow_key: &'a str,
    pub request_id: &'a str,
    pub expires_at: u64,
}

/// Use every field together as the unique key in the app's receipt table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptKey<'a> {
    pub issuer: &'a str,
    pub requester_id: &'a str,
    pub receipt_id: &'a str,
}

/// Data for the store's single, atomic pending-flow and receipt claim.
pub struct LoginClaim<'a> {
    pub pending: PendingLogin<'a>,
    pub receipt: ReceiptKey<'a>,
    /// Signed token ID for consumers that also check uniqueness of `jti`.
    pub response_token_id: &'a str,
    pub now: u64,
    pub response_expires_at: u64,
    pub retain_until: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ClaimResult {
    Claimed,
    PendingUnavailable,
    ReceiptConsumed,
}

/// Shared, durable storage for all replicas serving a requester.
///
/// Match the pending flow key, request ID and expiry, and insert the receipt
/// with a unique-key check in the same transaction. Check the pending and
/// response expiries at commit using the store clock. Abort both writes if
/// either check or write fails.
#[async_trait]
pub trait LoginStore: Sync {
    type Error;

    async fn claim(&self, claim: LoginClaim<'_>) -> Result<ClaimResult, Self::Error>;
}

/// A verified human principal returned only after a successful store claim.
#[derive(Debug, PartialEq, Eq)]
pub struct CompletedLogin {
    subject: String,
}

#[derive(Debug, PartialEq)]
pub struct CompletedReceipt {
    pub login: CompletedLogin,
    /// Service receipt metadata. Use the signed subject in `login` for identity.
    pub evidence_records: Vec<Value>,
}

#[derive(Deserialize)]
struct ProjectionClaims {
    projection_version: String,
    source_audience: String,
    purpose: String,
    destination: String,
}

impl CompletedLogin {
    pub fn subject(&self) -> &str {
        &self.subject
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("invalid Confirm configuration")]
    Configuration,
    #[error("invalid Confirm login request")]
    Request,
    #[error("Confirm request signing failed")]
    Signing,
    #[error("Confirm request failed")]
    Service,
    #[error("Confirm returned an invalid response")]
    Response,
    #[error("invalid Confirm completion code")]
    Code,
    #[error("invalid Confirm receipt identifier")]
    Receipt,
    #[error("Confirm response token verification failed")]
    Verification,
    #[error("Confirm completion context does not match the pending login")]
    Binding,
    #[error("Confirm response does not identify an application human")]
    Subject,
    #[error("pending Confirm login is unavailable")]
    Pending,
    #[error("Confirm receipt has been consumed")]
    Replay,
    #[error("Confirm login claim failed")]
    Store,
}

pub struct ConfirmClient {
    config: Config,
    service_origin: Url,
    requester_origin: Url,
    sdk: ConfirmHttpClient,
    http: Client,
    clock: Clock,
}

impl ConfirmClient {
    pub fn new(config: Config) -> Result<Self, Error> {
        Self::with_clock(config, system_time)
    }

    pub fn with_clock(config: Config, clock: Clock) -> Result<Self, Error> {
        let service_origin =
            transport::origin(&config.service_origin).ok_or(Error::Configuration)?;
        let requester_origin =
            transport::origin(&config.requester_origin).ok_or(Error::Configuration)?;
        Self::with_origins(config, service_origin, requester_origin, clock)
    }

    fn with_origins(
        config: Config,
        service_origin: Url,
        requester_origin: Url,
        clock: Clock,
    ) -> Result<Self, Error> {
        if !transport::identifier(&config.issuer)
            || !transport::identifier(&config.requester_id)
            || !transport::identifier(&config.human_subject_namespace)
            || config.human_subject_namespace.contains(':')
            || !transport::identifier(&config.key_id)
            || config.private_key_pem.trim().is_empty()
            || config.providers.is_empty()
            || config.providers.iter().any(|provider| match provider {
                EvidenceProvider::OAuth(provider) => !transport::identifier(provider),
                EvidenceProvider::ConfirmTrustedSession => config.trusted_projection.is_none(),
            })
            || config
                .trusted_projection
                .as_ref()
                .is_some_and(|projection| {
                    !transport::identifier(&projection.version)
                        || !transport::identifier(&projection.source_audience)
                        || !transport::identifier(&projection.purpose)
                        || !same_origin(&projection.destination, &requester_origin)
                        || projection.destination.fragment().is_some()
                })
            || config.min_receipt_retention.as_secs() == 0
            || config.timeout.is_zero()
        {
            return Err(Error::Configuration);
        }
        let http = transport::client(config.timeout).map_err(|_| Error::Configuration)?;
        let sdk = ConfirmHttpClient::with_client(service_origin.as_str(), http.clone())
            .map_err(|_| Error::Configuration)?;
        Ok(Self {
            config,
            service_origin,
            requester_origin,
            sdk,
            http,
            clock,
        })
    }

    pub async fn start_login(&self, request: LoginRequest) -> Result<StartedLogin, Error> {
        let now = (self.clock)();
        let body = self.login_body(request, now)?;
        let created = self
            .sdk
            .submit_confirmation_request(&self.sign(body, now)?)
            .await
            .map_err(|_| Error::Service)?;
        let workflow_url = self
            .service_origin
            .join(&created.workflow_url)
            .map_err(|_| Error::Response)?;
        if !same_origin(&workflow_url, &self.service_origin)
            || !transport::identifier(&created.request_id)
        {
            return Err(Error::Response);
        }
        Ok(StartedLogin {
            request_id: created.request_id,
            workflow_url,
        })
    }

    /// Exchanges the completion once and claims the verified flow and receipt.
    pub async fn complete_login<S: LoginStore>(
        &self,
        code: &str,
        pending: PendingLogin<'_>,
        store: &S,
    ) -> Result<CompletedLogin, Error> {
        let now = (self.clock)();
        check_pending(&pending, now)?;
        if !code.starts_with("cc_") || code.len() <= 3 || !transport::identifier(code) {
            return Err(Error::Code);
        }
        let signed = self.sign(confirmation_completion_exchange_body(code), now)?;
        let exchange = self
            .sdk
            .exchange_confirmation_completion(&signed)
            .await
            .map_err(|_| Error::Service)?;
        if exchange.request_id != pending.request_id {
            return Err(Error::Binding);
        }
        let jwks = self.jwks().await?;
        self.verify_and_claim(exchange, &jwks, pending, store).await
    }

    /// Completes a browser-bound login through the encrypted receipt endpoint.
    pub async fn complete_receipt<S: LoginStore>(
        &self,
        receipt_id: &str,
        pending: PendingLogin<'_>,
        store: &S,
    ) -> Result<CompletedReceipt, Error> {
        check_pending(&pending, (self.clock)())?;
        if !transport::identifier(receipt_id)
            || !receipt_id.strip_prefix("rcpt_").is_some_and(|id| {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            })
        {
            return Err(Error::Receipt);
        }
        let url = self
            .service_origin
            .join(&format!("/v1/confirmation-receipts/{receipt_id}"))
            .map_err(|_| Error::Configuration)?;
        let result: ConfirmationReceiptResponse =
            self.read_service_json(url, MAX_RECEIPT_BYTES).await?;
        let receipt = result.receipt;
        if receipt.receipt_id != receipt_id || receipt.request_id != pending.request_id {
            return Err(Error::Binding);
        }
        let response = receipt
            .encrypted_responses
            .iter()
            .find(|response| response.key_id == self.config.key_id)
            .ok_or(Error::Verification)?;
        // The SDK expects a 96-bit nonce. Validate the wire field before passing it in.
        if URL_SAFE_NO_PAD
            .decode(&response.nonce)
            .map_or(true, |nonce| nonce.len() != 12)
        {
            return Err(Error::Response);
        }
        let response_token = decrypt_confirmation_response_token(
            &receipt,
            &self.config.key_id,
            &self.config.private_key_pem,
        )
        .map_err(|_| Error::Verification)?;
        let jwks = self.jwks().await?;
        let login = self
            .verify_and_claim(
                ConfirmationCompletionExchangeResponse {
                    request_id: receipt.request_id,
                    receipt_id: receipt.receipt_id,
                    response_token,
                },
                &jwks,
                pending,
                store,
            )
            .await?;
        Ok(CompletedReceipt {
            login,
            evidence_records: receipt.evidence_records,
        })
    }

    fn login_body(&self, request: LoginRequest, now: u64) -> Result<Value, Error> {
        if !same_origin(&request.callback, &self.requester_origin)
            || request.callback.fragment().is_some()
            || request.expires_at <= now
            || self
                .config
                .trusted_projection
                .as_ref()
                .is_some_and(|projection| request.callback != projection.destination)
        {
            return Err(Error::Request);
        }
        let responder = match request.responder {
            Responder::Browser => json!({"type": "browser_user"}),
            Responder::Email(email) if transport::identifier(&email) => json!({"email": email}),
            Responder::Phone(phone) if transport::identifier(&phone) => json!({"phone": phone}),
            _ => return Err(Error::Request),
        };
        let mut body = create_login_confirmation_request(IdentityConfirmationRequestInput {
            account_id: request.account_id,
            requester_id: self.config.requester_id.clone(),
            app_name: request.app_name,
            responder,
            expires_at: request.expires_at.to_string(),
            prompt: request.prompt,
            identity_label: None,
            metadata: request.metadata,
        })
        .map_err(|_| Error::Request)?;
        let branches: Vec<_> = self
            .config
            .providers
            .iter()
            .map(|provider| match provider {
                EvidenceProvider::OAuth(provider) => {
                    json!({"all_of": [{"method": "oauth", "provider": provider}]})
                }
                EvidenceProvider::ConfirmTrustedSession => {
                    json!({"all_of": [{"method": "trusted_session", "provider": "confirm"}]})
                }
            })
            .collect();
        if let Some(projection) = &self.config.trusted_projection {
            if body["metadata"].is_null() {
                body["metadata"] = json!({});
            }
            let metadata = body["metadata"].as_object_mut().ok_or(Error::Request)?;
            metadata.insert(
                "trusted_session_projection".into(),
                json!(projection.version),
            );
            metadata.insert("source_audience".into(), json!(projection.source_audience));
        }
        body["evidence_policy"] = json!({"any_of": branches});
        body["completion_delivery"] =
            completion_delivery_sync(vec![DeliveryChannel::redirect(request.callback.as_str())]);
        Ok(body)
    }

    fn sign(&self, body: Value, now: u64) -> Result<SignedConfirmationRequest, Error> {
        // The SDK signs the exact bytes sent by its HTTP client.
        let body = confirm_service_sdk::canonical_json(&body).map_err(|_| Error::Signing)?;
        sign_confirmation_request_body(SignConfirmationRequestBodyInput {
            body: &body,
            requester_id: &self.config.requester_id,
            key_id: &self.config.key_id,
            private_key_pem: &self.config.private_key_pem,
            origin: self.requester_origin.as_str().trim_end_matches('/'),
            created_at: now,
            expires_at: now.saturating_add(ENVELOPE_TTL),
            nonce: &Uuid::new_v4().to_string(),
        })
        .map_err(|_| Error::Signing)
    }

    async fn jwks(&self) -> Result<Jwks, Error> {
        let url = self
            .service_origin
            .join("/.well-known/jwks.json")
            .map_err(|_| Error::Configuration)?;
        self.read_service_json(url, MAX_JWKS_BYTES).await
    }

    async fn read_service_json<T: serde::de::DeserializeOwned>(
        &self,
        url: Url,
        max_bytes: usize,
    ) -> Result<T, Error> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|_| Error::Service)?;
        if !response.status().is_success() {
            return Err(Error::Service);
        }
        transport::read_json(response, max_bytes)
            .await
            .map_err(|error| match error {
                transport::ReadError::Transport | transport::ReadError::Deadline => Error::Service,
                transport::ReadError::Invalid => Error::Response,
            })
    }

    async fn verify_and_claim<S: LoginStore>(
        &self,
        exchange: ConfirmationCompletionExchangeResponse,
        jwks: &Jwks,
        pending: PendingLogin<'_>,
        store: &S,
    ) -> Result<CompletedLogin, Error> {
        let now = (self.clock)();
        let claims = verify_confirmation_response_token(
            &exchange.response_token,
            jwks,
            VerifyConfirmationResponseInput {
                issuer: Some(&self.config.issuer),
                audience: Some(&self.config.requester_id),
                workflow_template_id: Some(TIGHT_CONFIRM_WORKFLOW),
                requester_origin: Some(self.requester_origin.as_str().trim_end_matches('/')),
                now: Some(now),
                require_confirmed: true,
            },
            None,
        )
        .map_err(|_| Error::Verification)?
        .claims;

        let (Some(issued), Some(expires), Some(confirmed)) =
            (claims.iat, claims.exp, claims.confirmed_at)
        else {
            return Err(Error::Verification);
        };
        let token_id = claims
            .jti
            .as_deref()
            .filter(|id| transport::identifier(id))
            .ok_or(Error::Verification)?;
        if confirmed > issued
            || issued > now.saturating_add(self.config.max_issued_at_skew.as_secs())
            || expires <= issued
            || expires <= now
            || !claims
                .artifact_set_hash
                .as_deref()
                .is_some_and(transport::identifier)
        {
            return Err(Error::Verification);
        }
        if exchange.request_id != pending.request_id
            || claims.request_id.as_deref() != Some(pending.request_id)
            || claims.receipt_id != exchange.receipt_id
            || !transport::identifier(&claims.receipt_id)
        {
            return Err(Error::Binding);
        }
        if let Some(expected) = &self.config.trusted_projection {
            // The SDK verified these exact signed bytes before the app reads its extra claims.
            let payload = exchange
                .response_token
                .split('.')
                .nth(1)
                .ok_or(Error::Binding)?;
            let payload = URL_SAFE_NO_PAD
                .decode(payload)
                .map_err(|_| Error::Binding)?;
            let projection: ProjectionClaims =
                serde_json::from_slice(&payload).map_err(|_| Error::Binding)?;
            if projection.projection_version != expected.version
                || projection.source_audience != expected.source_audience
                || projection.purpose != expected.purpose
                || projection.destination != expected.destination.as_str()
            {
                return Err(Error::Binding);
            }
        }
        let prefix = format!("{}:user:", self.config.human_subject_namespace);
        let subject = claims
            .sub
            .filter(|subject| {
                transport::identifier(subject)
                    && subject
                        .strip_prefix(&prefix)
                        .is_some_and(|id| !id.is_empty())
            })
            .ok_or(Error::Subject)?;
        if pending.expires_at <= now {
            return Err(Error::Pending);
        }
        let retention = self
            .config
            .min_receipt_retention
            .as_secs()
            .max(expires - issued);
        let result = store
            .claim(LoginClaim {
                pending,
                receipt: ReceiptKey {
                    issuer: &self.config.issuer,
                    requester_id: &self.config.requester_id,
                    receipt_id: &claims.receipt_id,
                },
                response_token_id: token_id,
                now,
                response_expires_at: expires,
                retain_until: now.saturating_add(retention).max(expires),
            })
            .await
            .map_err(|_| Error::Store)?;
        match result {
            ClaimResult::Claimed => Ok(CompletedLogin { subject }),
            ClaimResult::PendingUnavailable => Err(Error::Pending),
            ClaimResult::ReceiptConsumed => Err(Error::Replay),
        }
    }
}

fn check_pending(pending: &PendingLogin<'_>, now: u64) -> Result<(), Error> {
    if pending.expires_at <= now || pending.flow_key.is_empty() || pending.request_id.is_empty() {
        return Err(Error::Pending);
    }
    Ok(())
}

fn same_origin(url: &Url, origin: &Url) -> bool {
    url.scheme() == origin.scheme()
        && url.origin() == origin.origin()
        && url.username().is_empty()
        && url.password().is_none()
}

#[cfg(test)]
mod tests;
