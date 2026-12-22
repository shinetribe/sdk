use std::{sync::Arc, time::Duration};

use reqwest::{Client, Response, StatusCode, Url};
use serde::Deserialize;
use shinetribe_rbac_sdk::{validate_authorization_response, Error as SdkError, Message};
use thiserror::Error;
use tokio::{
    sync::{Mutex, Semaphore},
    time::timeout,
};
use uuid::Uuid;

use crate::{system_time, transport, Clock};

const MAX_TOKEN_BYTES: usize = 32 * 1024;
const MAX_DECISION_BYTES: usize = 256 * 1024;
const RENEWAL_WINDOW_SECONDS: u64 = 30;
pub use shinetribe_rbac_sdk::{
    AuthorizationDecision as AuthorizationResult, AuthorizationRequest as Authorization, Decision,
};

pub struct Config {
    pub service_origin: String,
    pub service_subject: String,
    pub service_token: String,
    pub domain_id: String,
    pub timeout: Duration,
    pub renew_on: RenewOn,
}

/// HTTP status that triggers one fresh redemption for a failed decision call.
#[derive(Clone, Copy)]
pub enum RenewOn {
    Unauthorized,
    Forbidden,
}

impl RenewOn {
    fn status(self) -> StatusCode {
        match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden => StatusCode::FORBIDDEN,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("invalid RBAC configuration")]
    Configuration,
    #[error("invalid RBAC authorization request")]
    Request,
    #[error("RBAC service credential was rejected")]
    Credential,
    #[error("RBAC call failed")]
    Transport,
    #[error("RBAC call exceeded its deadline")]
    Deadline,
    #[error("RBAC returned HTTP {0}")]
    Status(StatusCode),
    #[error("invalid RBAC response")]
    Response,
    #[error("RBAC response context did not match the authorization request")]
    Binding,
}

#[derive(Clone)]
pub struct RbacClient {
    config: Arc<Config>,
    message_url: Url,
    redeem_url: Url,
    http: Client,
    token: Arc<Mutex<Option<Arc<AccessToken>>>>,
    redemption: Arc<Semaphore>,
    clock: Clock,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AccessToken {
    token: String,
    expires_at: u64,
}

impl RbacClient {
    pub fn new(config: Config) -> Result<Self, Error> {
        Self::with_clock(config, system_time)
    }

    pub fn with_clock(config: Config, clock: Clock) -> Result<Self, Error> {
        let origin = transport::origin(&config.service_origin).ok_or(Error::Configuration)?;
        Self::with_origin(config, origin, clock)
    }

    fn with_origin(config: Config, origin: Url, clock: Clock) -> Result<Self, Error> {
        if !transport::identifier(&config.service_subject)
            || !transport::identifier(&config.domain_id)
            || config.service_token.trim().is_empty()
            || config.timeout.is_zero()
        {
            return Err(Error::Configuration);
        }
        Ok(Self {
            message_url: origin
                .join("/api/v1/msg")
                .map_err(|_| Error::Configuration)?,
            redeem_url: origin
                .join("/api/v1/rbac/bearer-token/redeem")
                .map_err(|_| Error::Configuration)?,
            http: transport::client(config.timeout).map_err(|_| Error::Configuration)?,
            config: Arc::new(config),
            token: Arc::new(Mutex::new(None)),
            redemption: Arc::new(Semaphore::new(1)),
            clock,
        })
    }

    /// Authorizes one decision. Only an explicit `Allow` permits an effect.
    pub async fn authorize(
        &self,
        request: Authorization<'_>,
    ) -> Result<AuthorizationResult, Error> {
        if request.domain_id != self.config.domain_id
            || ![request.subject_id, request.action, request.resource_id]
                .into_iter()
                .all(transport::identifier)
        {
            return Err(Error::Request);
        }
        timeout(self.config.timeout, self.authorize_inner(request))
            .await
            .map_err(|_| Error::Deadline)?
    }

    async fn authorize_inner(
        &self,
        request: Authorization<'_>,
    ) -> Result<AuthorizationResult, Error> {
        let body = serde_json::to_value(request).map_err(|_| Error::Request)?;
        let envelope = shinetribe_rbac_sdk::Client::message(
            Uuid::new_v4().to_string(),
            self.config.service_subject.as_str(),
            "rbac.authorize",
            &body,
        )
        .map_err(|_| Error::Request)?;
        let mut token = self.access_token(None).await?;
        let mut response = self.send(&envelope, &token).await?;
        if response.status() == self.config.renew_on.status() {
            token = self.access_token(Some(&token)).await?;
            response = self.send(&envelope, &token).await?;
        }
        if response.status() == StatusCode::UNAUTHORIZED {
            let mut cached = self.token.lock().await;
            if cached
                .as_ref()
                .is_some_and(|cached| Arc::ptr_eq(cached, &token))
            {
                *cached = None;
            }
            return Err(Error::Credential);
        }
        if !response.status().is_success() {
            return Err(Error::Status(response.status()));
        }
        let response: Message = read(response, MAX_DECISION_BYTES).await?;
        self.verify_response(response, request)
    }

    async fn send(&self, envelope: &Message, token: &AccessToken) -> Result<Response, Error> {
        self.http
            .post(self.message_url.clone())
            .bearer_auth(&token.token)
            .header(reqwest::header::CACHE_CONTROL, "no-store")
            .json(envelope)
            .send()
            .await
            .map_err(transport_error)
    }

    async fn access_token(
        &self,
        rejected: Option<&Arc<AccessToken>>,
    ) -> Result<Arc<AccessToken>, Error> {
        if let Some(token) = self.cached_token(rejected).await {
            return Ok(token);
        }
        let _redemption = self
            .redemption
            .acquire()
            .await
            .map_err(|_| Error::Transport)?;
        if let Some(token) = self.cached_token(rejected).await {
            return Ok(token);
        }
        *self.token.lock().await = None;
        let response = self
            .http
            .post(self.redeem_url.clone())
            .json(&serde_json::json!({"token": self.config.service_token}))
            .send()
            .await
            .map_err(transport_error)?;
        match response.status() {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => return Err(Error::Credential),
            status if !status.is_success() => return Err(Error::Status(status)),
            _ => {}
        }
        let token: AccessToken = read(response, MAX_TOKEN_BYTES).await?;
        if token.token.is_empty()
            || !token.token.bytes().all(|byte| byte.is_ascii_graphic())
            || token.expires_at <= (self.clock)()
        {
            return Err(Error::Credential);
        }
        let token = Arc::new(token);
        *self.token.lock().await = Some(token.clone());
        Ok(token)
    }

    async fn cached_token(&self, rejected: Option<&Arc<AccessToken>>) -> Option<Arc<AccessToken>> {
        let renew_after = (self.clock)().saturating_add(RENEWAL_WINDOW_SECONDS);
        self.token
            .lock()
            .await
            .as_ref()
            .filter(|token| {
                token.expires_at > renew_after
                    && !rejected.is_some_and(|rejected| Arc::ptr_eq(rejected, token))
            })
            .cloned()
    }

    fn verify_response(
        &self,
        response: Message,
        request: Authorization<'_>,
    ) -> Result<AuthorizationResult, Error> {
        // RBAC uses a fresh response ID. The direct HTTP exchange carries
        // request correlation and domain context for the v1 response.
        if !transport::identifier(&response.id) {
            return Err(Error::Binding);
        }
        let result =
            validate_authorization_response(response, &self.config.service_subject, request)
                .map_err(|error| match error {
                    SdkError::InvalidResponse(_) => Error::Binding,
                    _ => Error::Response,
                })?;
        if !transport::identifier(&result.policy_version) {
            return Err(Error::Binding);
        }
        Ok(result)
    }
}

async fn read<T: serde::de::DeserializeOwned>(response: Response, max: usize) -> Result<T, Error> {
    transport::read_json(response, max)
        .await
        .map_err(|error| match error {
            transport::ReadError::Transport => Error::Transport,
            transport::ReadError::Deadline => Error::Deadline,
            transport::ReadError::Invalid => Error::Response,
        })
}

fn transport_error(error: reqwest::Error) -> Error {
    if error.is_timeout() {
        Error::Deadline
    } else {
        Error::Transport
    }
}

#[cfg(test)]
mod tests;
