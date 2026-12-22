//! Client for the customer-facing Sites control plane.

use std::time::Duration;

use reqwest::{Client, Method, RequestBuilder, Response, StatusCode, Url, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use uuid::Uuid;

pub const DEFAULT_ORIGIN: &str = "https://sites.shinetribe.com";
const API: &str = "/platform/v1";
const CLIENT_ID: &str = "sites-cli";
const CLI_SCOPE: &str = "sites.git-publish";
const BODY_LIMIT: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    InvalidInput(&'static str),
    #[error("{0}")]
    InvalidResponse(&'static str),
    #[error("Sites request failed: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("Sites returned HTTP {status} ({code})")]
    Remote { status: StatusCode, code: String },
    #[error("Sites returned invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone)]
pub struct SitesClient {
    origin: Url,
    http: Client,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSite {
    pub site_id: Uuid,
    pub source_ref: Option<String>,
    pub repository: Option<String>,
    pub platform_hostname: String,
    pub registered_hostnames: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationAccepted {
    pub job_id: Uuid,
    pub site_id: Uuid,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    pub schema: String,
    pub job_id: Uuid,
    pub site_id: Uuid,
    pub publication_operation_id: Option<Uuid>,
    pub binding_revision: Option<i64>,
    pub target_commit: String,
    pub live_commit: Option<String>,
    pub phase: String,
    pub error_code: Option<String>,
    pub release_id: Option<Uuid>,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<PublicationFailure>,
}

impl Publication {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self.phase.as_str(),
            "ready" | "failed" | "cancelled" | "superseded"
        )
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationFailure {
    pub code: String,
    pub owner: String,
    pub next_action: String,
    pub retryable: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptPage {
    pub job_id: Uuid,
    pub publication_operation_id: Option<Uuid>,
    pub events: Vec<TranscriptEvent>,
    pub next_cursor: i64,
    pub more: bool,
    pub truncated: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptEvent {
    pub cursor: i64,
    pub attempt: Option<i64>,
    pub recorded_at: i64,
    pub kind: String,
    pub message: String,
    pub failure: Option<PublicationFailure>,
}

#[derive(Deserialize)]
pub struct DeviceAuthorization {
    device_code: String,
    pub user_code: String,
    pub verification_uri: Url,
    pub expires_in: u64,
    pub interval: u64,
}

pub enum DevicePoll {
    Pending,
    SlowDown,
    Authorized(String),
}

impl SitesClient {
    pub fn new(origin: &str) -> Result<Self, Error> {
        let origin = Url::parse(origin)
            .ok()
            .filter(|url| is_https(url) && url.path() == "/")
            .ok_or(Error::InvalidInput("use an HTTPS Sites origin"))?;
        let http = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(15))
            .build()?;
        Ok(Self { origin, http })
    }

    pub fn origin(&self) -> &Url {
        &self.origin
    }

    /// Accepts a full UUID, hostname, canonical HTTPS URL, or Studio edit URL.
    pub async fn resolve(&self, token: &str, target: &str) -> Result<ResolvedSite, Error> {
        let (key, value) = site_query(target, &self.origin)?;
        let site: ResolvedSite = json(
            self.request(Method::GET, "/sites/resolve")
                .bearer_auth(token)
                .query(&[(key, &value)]),
            StatusCode::OK,
        )
        .await?;
        let matches_target = if key == "site_id" {
            site.site_id.to_string() == value
        } else {
            site.platform_hostname == value
                || site
                    .registered_hostnames
                    .as_ref()
                    .is_some_and(|hosts| hosts.contains(&value))
        };
        if !matches_target {
            return Err(Error::InvalidResponse("Sites returned a different Site"));
        }
        Ok(site)
    }

    /// Submit an already pushed commit. Reuse the key when retrying an uncertain submission.
    pub async fn publish(
        &self,
        token: &str,
        site_id: Uuid,
        commit: &str,
        idempotency_key: &str,
    ) -> Result<PublicationAccepted, Error> {
        if !valid_commit(commit) {
            return Err(Error::InvalidInput(
                "use a full 40- or 64-character Git commit ID",
            ));
        }
        if idempotency_key.is_empty()
            || idempotency_key.len() > 128
            || !idempotency_key.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(Error::InvalidInput(
                "use 1–128 visible ASCII characters for the idempotency key",
            ));
        }
        let accepted: PublicationAccepted = json(
            self.request(Method::POST, &jobs_path(site_id))
                .bearer_auth(token)
                .header("Idempotency-Key", idempotency_key)
                .json(&serde_json::json!({ "expectedCommit": commit.to_ascii_lowercase() })),
            StatusCode::ACCEPTED,
        )
        .await?;
        if accepted.site_id != site_id {
            return Err(Error::InvalidResponse(
                "Sites admitted a job for a different Site",
            ));
        }
        Ok(accepted)
    }

    pub async fn publication(
        &self,
        token: &str,
        site_id: Uuid,
        job_id: Uuid,
    ) -> Result<Publication, Error> {
        let job: Publication = json(
            self.request(Method::GET, &format!("{}/{job_id}", jobs_path(site_id)))
                .bearer_auth(token),
            StatusCode::OK,
        )
        .await?;
        if job.schema != "sites.publish-job.v1"
            || job.site_id != site_id
            || job.job_id != job_id
            || !valid_commit(&job.target_commit)
            || job
                .live_commit
                .as_deref()
                .is_some_and(|commit| !valid_commit(commit))
        {
            return Err(Error::InvalidResponse(
                "Sites returned invalid or mismatched publication status",
            ));
        }
        Ok(job)
    }

    pub async fn transcript(
        &self,
        token: &str,
        site_id: Uuid,
        job_id: Uuid,
        after: i64,
    ) -> Result<TranscriptPage, Error> {
        if after < 0 {
            return Err(Error::InvalidInput(
                "the transcript cursor must be nonnegative",
            ));
        }
        let page: TranscriptPage = json(
            self.request(
                Method::GET,
                &format!("{}/{job_id}/transcript", jobs_path(site_id)),
            )
            .bearer_auth(token)
            .query(&[("after", after)]),
            StatusCode::OK,
        )
        .await?;
        if page.job_id != job_id
            || page.next_cursor < after
            || (page.more && page.next_cursor == after)
            || page
                .events
                .iter()
                .any(|event| event.cursor <= after || event.cursor > page.next_cursor)
            || page
                .events
                .windows(2)
                .any(|pair| pair[0].cursor >= pair[1].cursor)
        {
            return Err(Error::InvalidResponse(
                "Sites returned an invalid publication transcript page",
            ));
        }
        Ok(page)
    }

    pub async fn start_device_authorization(&self) -> Result<DeviceAuthorization, Error> {
        let grant: DeviceAuthorization = json(
            self.request(Method::POST, "/cli/device-authorization")
                .form(&[("client_id", CLIENT_ID)]),
            StatusCode::OK,
        )
        .await?;
        let url = &grant.verification_uri;
        let valid_code = grant.user_code.len() == 19
            && grant.user_code.bytes().enumerate().all(|(i, byte)| {
                if (i + 1) % 5 == 0 {
                    byte == b'-'
                } else {
                    b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ".contains(&byte)
                }
            });
        if !is_https(url)
            || url.origin() != self.origin.origin()
            || url.path() != "/confirm/device"
            || !valid_code
            || !valid_secret(&grant.device_code)
            || !(1..=900).contains(&grant.expires_in)
            || !(1..=60).contains(&grant.interval)
        {
            return Err(Error::InvalidResponse(
                "Sites returned an invalid device authorization",
            ));
        }
        Ok(grant)
    }

    pub async fn poll_device_authorization(
        &self,
        grant: &DeviceAuthorization,
    ) -> Result<DevicePoll, Error> {
        #[derive(Deserialize)]
        struct DeviceToken {
            #[serde(default)]
            access_token: String,
            #[serde(default)]
            token_type: String,
            #[serde(default)]
            scope: String,
            #[serde(default)]
            error: String,
        }
        let response = self
            .request(Method::POST, "/cli/device-token")
            .form(&[
                ("client_id", CLIENT_ID),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("device_code", grant.device_code.as_str()),
            ])
            .send()
            .await?;
        let status = response.status();
        if !matches!(status, StatusCode::OK | StatusCode::BAD_REQUEST) {
            return Err(remote_error(response).await);
        }
        let token: DeviceToken = decode(response).await?;
        match (status, token.error.as_str()) {
            (StatusCode::OK, "")
                if valid_cli_token(&token.access_token)
                    && token.token_type.eq_ignore_ascii_case("bearer")
                    && token.scope == CLI_SCOPE =>
            {
                Ok(DevicePoll::Authorized(token.access_token))
            }
            (StatusCode::BAD_REQUEST, "authorization_pending") => Ok(DevicePoll::Pending),
            (StatusCode::BAD_REQUEST, "slow_down") => Ok(DevicePoll::SlowDown),
            (StatusCode::BAD_REQUEST, "access_denied") => {
                Err(Error::InvalidResponse("Sites sign-in was denied"))
            }
            (StatusCode::BAD_REQUEST, "expired_token") => {
                Err(Error::InvalidResponse("Sites sign-in code expired"))
            }
            _ => Err(Error::InvalidResponse(
                "Sites returned an invalid CLI credential",
            )),
        }
    }

    pub async fn revoke_cli_session(&self, token: &str) -> Result<(), Error> {
        let response = self
            .request(Method::DELETE, "/cli/session")
            .bearer_auth(token)
            .send()
            .await?;
        match response.status() {
            StatusCode::NO_CONTENT | StatusCode::UNAUTHORIZED => Ok(()),
            _ => Err(remote_error(response).await),
        }
    }

    fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.http
            .request(
                method,
                format!("{}{API}{path}", self.origin.as_str().trim_end_matches('/')),
            )
            .header(reqwest::header::ACCEPT, "application/json")
    }
}

fn is_https(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
}

fn site_query(target: &str, origin: &Url) -> Result<(&'static str, String), Error> {
    let target = target.trim();
    if let Ok(id) = Uuid::try_parse(target) {
        if target.len() == 36 {
            return Ok(("site_id", id.to_string()));
        }
    }
    let hostname = if target.contains("://") {
        let url = Url::parse(target).map_err(|_| Error::InvalidInput("invalid Site URL"))?;
        if !is_https(&url) {
            return Err(Error::InvalidInput(
                "use a full HTTPS Studio edit URL or canonical origin",
            ));
        }
        if let Some(id) = url
            .path()
            .trim_end_matches('/')
            .strip_prefix("/studio/edit/")
        {
            if id.len() == 36 && url.origin() == origin.origin() {
                if let Ok(id) = Uuid::try_parse(id) {
                    return Ok(("site_id", id.to_string()));
                }
            }
            return Err(Error::InvalidInput(
                "Studio edit URL must match the Sites origin and contain a full UUID",
            ));
        }
        if url.path() != "/" || url.port().is_some() {
            return Err(Error::InvalidInput(
                "use a canonical HTTPS origin without a path or port",
            ));
        }
        url.host_str().unwrap_or_default().to_owned()
    } else {
        target.to_ascii_lowercase()
    };
    let hostname = hostname.strip_suffix('.').unwrap_or(&hostname);
    if !hostname.contains('.')
        || hostname.len() > 253
        || hostname.parse::<std::net::IpAddr>().is_ok()
        || !hostname.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return Err(Error::InvalidInput(
            "use a full Site UUID, Studio edit URL, or hostname",
        ));
    }
    Ok(("hostname", hostname.to_owned()))
}

fn jobs_path(site_id: Uuid) -> String {
    format!("/sites/{site_id}/publication-jobs")
}

fn valid_commit(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_secret(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn valid_cli_token(token: &str) -> bool {
    token.strip_prefix("sites_cli_").is_some_and(valid_secret)
}

async fn json<T: DeserializeOwned>(
    request: RequestBuilder,
    expected: StatusCode,
) -> Result<T, Error> {
    let response = request.send().await?;
    if response.status() != expected {
        return Err(remote_error(response).await);
    }
    decode(response).await
}

async fn remote_error(response: Response) -> Error {
    #[derive(Deserialize)]
    struct Problem {
        code: String,
    }
    let status = response.status();
    let code = decode::<Problem>(response)
        .await
        .ok()
        .map(|problem| problem.code)
        .filter(|code| {
            !code.is_empty()
                && code.len() <= 128
                && code
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
        .unwrap_or_else(|| "unknown".into());
    Error::Remote { status, code }
}

async fn decode<T: DeserializeOwned>(mut response: Response) -> Result<T, Error> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if chunk.len() > BODY_LIMIT - body.len() {
            return Err(Error::InvalidResponse("Sites response exceeded 64 KiB"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&body)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json, Router,
        http::{HeaderMap, StatusCode},
        routing::post,
    };

    const SITE: &str = "00000000-0000-0000-0000-000000000001";
    const JOB: &str = "00000000-0000-0000-0000-000000000002";

    #[tokio::test]
    async fn publish_sends_the_approved_commit_and_replay_key() {
        let path = format!("{API}/sites/{SITE}/publication-jobs");
        let app = Router::new().route(
            &path,
            post(
                |headers: HeaderMap, Json(body): Json<serde_json::Value>| async move {
                    assert_eq!(headers["authorization"], "Bearer fixture-token");
                    assert_eq!(headers["idempotency-key"], "fixture-replay-key");
                    assert_eq!(
                        body,
                        serde_json::json!({ "expectedCommit": "a".repeat(40) })
                    );
                    (
                        StatusCode::ACCEPTED,
                        Json(serde_json::json!({ "siteId": SITE, "jobId": JOB })),
                    )
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        // Use loopback HTTP here. Public clients require an HTTPS origin.
        let client = SitesClient {
            origin: Url::parse(&format!("http://{address}")).unwrap(),
            http: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap(),
        };
        let result = client
            .publish(
                "fixture-token",
                Uuid::parse_str(SITE).unwrap(),
                &"A".repeat(40),
                "fixture-replay-key",
            )
            .await;
        server.abort();
        assert_eq!(result.unwrap().job_id.to_string(), JOB);
    }

    #[test]
    fn resolves_studio_edit_links_only_on_the_configured_origin() {
        let origin = Url::parse(DEFAULT_ORIGIN).unwrap();
        assert_eq!(
            site_query(&format!("{DEFAULT_ORIGIN}/studio/edit/{SITE}"), &origin).unwrap(),
            ("site_id", SITE.to_owned())
        );
        assert!(
            site_query(
                &format!("https://elsewhere.test/studio/edit/{SITE}"),
                &origin
            )
            .is_err()
        );
        assert_eq!(
            site_query("https://www.Example.test/", &origin).unwrap(),
            ("hostname", "www.example.test".to_owned())
        );
    }

    #[test]
    fn studio_wire_contract_accepts_unbound_sites_and_unlinked_jobs() {
        let site: ResolvedSite = serde_json::from_value(serde_json::json!({
            "siteId": SITE,
            "repository": null,
            "sourceRef": null,
            "platformHostname": "example.app.shinetribe.com",
            "registeredHostnames": null
        }))
        .unwrap();
        assert_eq!(site.site_id.to_string(), SITE);
        assert!(site.repository.is_none());
        assert!(site.registered_hostnames.is_none());

        let job: Publication = serde_json::from_value(serde_json::json!({
            "schema": "sites.publish-job.v1",
            "jobId": JOB,
            "siteId": SITE,
            "publicationOperationId": null,
            "bindingRevision": null,
            "targetCommit": "a".repeat(40),
            "liveCommit": null,
            "phase": "ref-observing",
            "errorCode": null,
            "releaseId": null,
            "retryable": false
        }))
        .unwrap();
        assert_eq!(job.job_id.to_string(), JOB);
        assert!(job.publication_operation_id.is_none());
        assert!(!job.is_terminal());

        let transcript: TranscriptPage = serde_json::from_value(serde_json::json!({
            "jobId": JOB,
            "publicationOperationId": null,
            "events": [],
            "nextCursor": 9,
            "more": false,
            "truncated": false
        }))
        .unwrap();
        assert_eq!(transcript.next_cursor, 9);
        assert!(transcript.events.is_empty());
    }
}
