use std::time::Duration;

use reqwest::{Client, Response, Url};
use serde::de::DeserializeOwned;

pub(crate) fn origin(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    (url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none())
    .then_some(url)
}

pub(crate) fn client(timeout: Duration) -> Result<Client, reqwest::Error> {
    Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(timeout.min(Duration::from_secs(2)))
        .timeout(timeout)
        .build()
}

pub(crate) enum ReadError {
    Transport,
    Deadline,
    Invalid,
}

pub(crate) async fn read_json<T: DeserializeOwned>(
    mut response: Response,
    max_bytes: usize,
) -> Result<T, ReadError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        if error.is_timeout() {
            ReadError::Deadline
        } else {
            ReadError::Transport
        }
    })? {
        if chunk.len() > max_bytes - bytes.len() {
            return Err(ReadError::Invalid);
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| ReadError::Invalid)
}

pub(crate) fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && !value.chars().any(|c| c.is_control() || c.is_whitespace())
}
