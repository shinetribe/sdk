//! ShineTribe SDK client for the RBAC message API.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::{Client as HttpClient, StatusCode, header};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::fmt;

const DEFAULT_ENDPOINT: &str = "/api/v1/msg";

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
        let response = self
            .http
            .post(&self.endpoint)
            .bearer_auth(&self.token)
            .header(header::CONTENT_TYPE, "application/json")
            .json(message)
            .send()
            .await?;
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
        envelope.decode_body::<T>()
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
            to_ids: vec!["rbac-api".into()],
            type_: message_type.into(),
            version: 1,
            body: STANDARD.encode(serde_json::to_vec(body)?),
        })
    }
}
