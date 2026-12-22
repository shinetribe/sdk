//! ShineTribe SDK client for the RBAC message API.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::{Client as HttpClient, StatusCode, header};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::fmt;
use std::time::Duration;

const DEFAULT_ENDPOINT: &str = "/api/v1/msg";
const AUTHORIZATION_TYPE: &str = "rbac.authorize";
const SERVICE_ID: &str = "rbac-api";

/// RBAC service message envelope. `body` contains base64-encoded JSON.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: String,
    pub from_id: String,
    pub to_ids: Vec<String>,
    pub type_: String,
    pub version: u32,
    pub body: String,
}

impl Message {
    /// Decode the message body as JSON.
    pub fn decode_body<T: DeserializeOwned>(&self) -> Result<T, Error> {
        let bytes = STANDARD.decode(&self.body)?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

/// Errors returned while calling RBAC.
#[derive(Debug)]
pub enum Error {
    Http(reqwest::Error),
    Json(serde_json::Error),
    Base64(base64::DecodeError),
    Service { status: StatusCode, body: String },
    InvalidResponse(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(error) => write!(f, "RBAC HTTP request failed: {error}"),
            Self::Json(error) => write!(f, "RBAC message JSON failed: {error}"),
            Self::Base64(error) => write!(f, "RBAC message body is invalid base64: {error}"),
            Self::Service { status, body } => {
                write!(f, "RBAC returned HTTP {status}: {body}")
            }
            Self::InvalidResponse(reason) => write!(f, "invalid RBAC response: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error)
    }
}
impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}
impl From<base64::DecodeError> for Error {
    fn from(error: base64::DecodeError) -> Self {
        Self::Base64(error)
    }
}

/// Authenticated client for RBAC's message transport.
#[derive(Clone)]
pub struct Client {
    endpoint: String,
    token: String,
    http: HttpClient,
}

impl Client {
    /// Create a client using the service's standard `/api/v1/msg` endpoint.
    pub fn new(base_url: impl AsRef<str>, bearer_token: impl Into<String>) -> Self {
        Self::with_endpoint(
            format!(
                "{}{}",
                base_url.as_ref().trim_end_matches('/'),
                DEFAULT_ENDPOINT
            ),
            bearer_token,
        )
    }

    /// Create a client with an explicit message endpoint.
    pub fn with_endpoint(endpoint: impl Into<String>, bearer_token: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            token: bearer_token.into(),
            http: HttpClient::new(),
        }
    }

    /// Send one already-formed RBAC message and decode its response body.
    pub async fn send<T: DeserializeOwned>(&self, message: &Message) -> Result<T, Error> {
        self.exchange(message, false).await?.decode_body::<T>()
    }

    async fn exchange(&self, message: &Message, authorization: bool) -> Result<Message, Error> {
        let mut request = self
            .http
            .post(&self.endpoint)
            .bearer_auth(&self.token)
            .header(header::CONTENT_TYPE, "application/json")
            .json(message);
        if authorization {
            request = request.header(header::CACHE_CONTROL, "no-store");
        }
        let response = request.send().await?;
        let status = response.status();
        let text = response.text().await?;
        if !status.is_success() {
            return Err(Error::Service { status, body: text });
        }
        let envelope: Message = serde_json::from_str(&text)
            .map_err(|error| Error::InvalidResponse(error.to_string()))?;
        if envelope.type_ != format!("{}.ok", message.type_) {
            return Err(Error::InvalidResponse(format!(
                "expected type {:?}, received {:?}",
                format!("{}.ok", message.type_),
                envelope.type_
            )));
        }
        Ok(envelope)
    }

    /// Build a message envelope from a JSON request value.
    pub fn message(
        id: impl Into<String>,
        from_id: impl Into<String>,
        message_type: impl Into<String>,
        body: &Value,
    ) -> Result<Message, Error> {
        Ok(Message {
            id: id.into(),
            from_id: from_id.into(),
            to_ids: vec![SERVICE_ID.into()],
            type_: message_type.into(),
            version: 1,
            body: STANDARD.encode(serde_json::to_vec(body)?),
        })
    }
}

/// Server-derived authorization input for one operation.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorizationRequest<'a> {
    pub domain_id: &'a str,
    pub subject_id: &'a str,
    pub action: &'a str,
    pub resource_id: &'a str,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Allow,
    Deny,
}

/// A policy decision validated for the submitted authorization request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthorizationDecision {
    pub decision: Decision,
    pub policy_version: String,
}

/// Errors from the typed authorization client.
#[derive(Debug)]
pub enum AuthorizationError {
    InvalidConfiguration,
    InvalidRequest,
    Exchange(Error),
}

impl fmt::Display for AuthorizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration => write!(f, "invalid RBAC authorization configuration"),
            Self::InvalidRequest => write!(f, "invalid RBAC authorization request"),
            Self::Exchange(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for AuthorizationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Exchange(error) => Some(error),
            _ => None,
        }
    }
}

impl From<Error> for AuthorizationError {
    fn from(error: Error) -> Self {
        Self::Exchange(error)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthorizationReply {
    decision: Decision,
    policy_version: String,
    subject_id: String,
    action: String,
    resource_id: String,
    domain_id: Option<String>,
}

/// Direct HTTPS client for `rbac.authorize`. Service errors remain errors.
#[derive(Clone)]
pub struct AuthorizationClient {
    transport: Client,
    sender_id: String,
}

impl AuthorizationClient {
    /// Use an RBAC HTTPS origin, the verified service sender ID and an RBAC app JWT.
    pub fn new(
        origin: &str,
        sender_id: &str,
        bearer_token: &str,
    ) -> Result<Self, AuthorizationError> {
        let url =
            reqwest::Url::parse(origin).map_err(|_| AuthorizationError::InvalidConfiguration)?;
        if url.scheme() != "https"
            || url.host_str().is_none()
            || url.path() != "/"
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || sender_id.trim().is_empty()
            || bearer_token.trim().is_empty()
        {
            return Err(AuthorizationError::InvalidConfiguration);
        }
        let http = HttpClient::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(Error::from)?;
        Ok(Self {
            transport: Client {
                endpoint: format!("{}{DEFAULT_ENDPOINT}", url.as_str().trim_end_matches('/')),
                token: bearer_token.into(),
                http,
            },
            sender_id: sender_id.into(),
        })
    }

    /// Evaluate one request. Only `Ok` with `Decision::Allow` permits access.
    pub async fn authorize(
        &self,
        request_id: &str,
        request: AuthorizationRequest<'_>,
    ) -> Result<AuthorizationDecision, AuthorizationError> {
        if [
            request_id,
            request.domain_id,
            request.subject_id,
            request.action,
            request.resource_id,
        ]
        .iter()
        .any(|value| value.trim().is_empty())
        {
            return Err(AuthorizationError::InvalidRequest);
        }
        let message = Client::message(
            request_id,
            &self.sender_id,
            AUTHORIZATION_TYPE,
            &serde_json::to_value(request).map_err(Error::from)?,
        )?;
        let response = self.transport.exchange(&message, true).await?;
        Ok(validate_authorization_response(
            response,
            &self.sender_id,
            request,
        )?)
    }
}

/// Validate a reply from the direct authenticated exchange for this request.
/// The caller must bind the reply to that HTTP exchange before calling this.
pub fn validate_authorization_response(
    response: Message,
    sender_id: &str,
    request: AuthorizationRequest<'_>,
) -> Result<AuthorizationDecision, Error> {
    if response.type_ != "rbac.authorize.ok"
        || response.version != 1
        || response.id.trim().is_empty()
        || response.from_id != SERVICE_ID
        || response.to_ids != [sender_id]
    {
        return Err(Error::InvalidResponse(
            "authorization reply envelope does not match the request".into(),
        ));
    }
    let reply: AuthorizationReply = response.decode_body()?;
    if reply.subject_id != request.subject_id
        || reply.action != request.action
        || reply.resource_id != request.resource_id
        || reply.policy_version.trim().is_empty()
        || reply
            .domain_id
            .as_deref()
            .is_some_and(|domain| domain != request.domain_id)
    {
        return Err(Error::InvalidResponse(
            "authorization reply body does not match the request".into(),
        ));
    }
    Ok(AuthorizationDecision {
        decision: reply.decision,
        policy_version: reply.policy_version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorization_replies_match_shared_v1_contract() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../test/conformance/rbac-authorization.json"
        ))
        .unwrap();
        let field = |name: &str| fixture["request"][name].as_str().unwrap();
        let request = AuthorizationRequest {
            domain_id: field("domainId"),
            subject_id: field("subjectId"),
            action: field("action"),
            resource_id: field("resourceId"),
        };
        assert_eq!(serde_json::to_value(request).unwrap(), fixture["request"]);
        let sender = fixture["senderId"].as_str().unwrap();
        let verify = |mut envelope: Value, body: Value| {
            envelope["body"] = STANDARD.encode(serde_json::to_vec(&body).unwrap()).into();
            validate_authorization_response(
                serde_json::from_value(envelope).unwrap(),
                sender,
                request,
            )
        };
        let envelope = &fixture["envelope"];
        let body = &fixture["response"];
        assert_eq!(
            verify(envelope.clone(), body.clone()).unwrap().decision,
            Decision::Allow
        );
        let mut deny = body.clone();
        deny["decision"] = "deny".into();
        assert_eq!(
            verify(envelope.clone(), deny).unwrap().decision,
            Decision::Deny
        );
        for patch in fixture["invalidEnvelopes"].as_array().unwrap() {
            let mut wrong_envelope = envelope.clone();
            wrong_envelope
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            assert!(verify(wrong_envelope, body.clone()).is_err(), "{patch}");
        }
        for patch in fixture["invalidResponses"].as_array().unwrap() {
            let mut wrong_body = body.clone();
            wrong_body
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            assert!(verify(envelope.clone(), wrong_body).is_err(), "{patch}");
        }
        assert!(AuthorizationClient::new("http://rbac.example", sender, "fixture").is_err());
        assert!(AuthorizationClient::new("https://rbac.example", sender, "fixture").is_ok());
    }
}
