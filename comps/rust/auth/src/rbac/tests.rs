use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{extract::State, http::HeaderMap, response::IntoResponse, routing::post, Json, Router};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde_json::{json, Value};

use super::*;

const NOW: u64 = 1_800_000_000;
const ACTOR: &str = "example:service:api";

fn clock() -> u64 {
    NOW
}

#[derive(Clone, Copy)]
enum Reply {
    Allow,
    Deny,
    WrongBody(&'static str, &'static str),
    WrongEnvelope(&'static str, &'static str),
    WrongRecipient,
    InvalidVersion,
    Oversized,
    Always(StatusCode),
    Renew(StatusCode),
    Slow,
}

struct FixtureState {
    redemptions: AtomicUsize,
    decisions: AtomicUsize,
    reply: Reply,
    expires_at: u64,
}

struct Fixture {
    client: RbacClient,
    state: Arc<FixtureState>,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn redeem(State(state): State<Arc<FixtureState>>, Json(request): Json<Value>) -> Json<Value> {
    assert_eq!(request, json!({"token": "opaque-fixture-secret"}));
    let count = state.redemptions.fetch_add(1, Ordering::Relaxed) + 1;
    Json(json!({"token": format!("access-{count}"), "expiresAt": state.expires_at}))
}

async fn authorize(
    State(state): State<Arc<FixtureState>>,
    headers: HeaderMap,
    Json(envelope): Json<Value>,
) -> axum::response::Response {
    state.decisions.fetch_add(1, Ordering::Relaxed);
    assert!(Uuid::parse_str(envelope["id"].as_str().unwrap()).is_ok());
    assert_eq!(envelope["from_id"], ACTOR);
    assert_eq!(envelope["to_ids"], json!(["rbac-api"]));
    assert_eq!(envelope["type_"], "rbac.authorize");
    assert_eq!(envelope["version"], 1);
    assert_eq!(headers[reqwest::header::CACHE_CONTROL], "no-store");
    assert_eq!(
        serde_json::from_slice::<Value>(
            &STANDARD.decode(envelope["body"].as_str().unwrap()).unwrap()
        )
        .unwrap(),
        json!({
            "domainId": "example",
            "subjectId": "example:user:alice",
            "action": "account.read",
            "resourceId": "account:alice"
        })
    );
    let bearer = headers["authorization"].to_str().unwrap();
    assert!(bearer.starts_with("Bearer access-"));
    let mut body = json!({
        "decision": "allow",
        "policyVersion": "v14",
        "subjectId": "example:user:alice",
        "action": "account.read",
        "resourceId": "account:alice",
        "checkedBindings": []
    });
    let mut envelope = json!({
        "id": "server-generated-response-id",
        "from_id": "rbac-api",
        "to_ids": [ACTOR],
        "type_": "rbac.authorize.ok",
        "version": 1
    });
    match state.reply {
        Reply::Allow => {}
        Reply::Deny => body["decision"] = json!("deny"),
        Reply::WrongBody(field, value) => body[field] = json!(value),
        Reply::WrongEnvelope(field, value) => envelope[field] = json!(value),
        Reply::WrongRecipient => envelope["to_ids"] = json!(["other:service:api"]),
        Reply::InvalidVersion => envelope["version"] = json!(2),
        Reply::Oversized => body["checkedBindings"] = json!("x".repeat(MAX_DECISION_BYTES)),
        Reply::Always(status) => return status.into_response(),
        Reply::Renew(status) if bearer == "Bearer access-1" => return status.into_response(),
        Reply::Renew(_) => {}
        Reply::Slow => tokio::time::sleep(Duration::from_secs(2)).await,
    }
    envelope["body"] = json!(STANDARD.encode(serde_json::to_vec(&body).unwrap()));
    Json(envelope).into_response()
}

async fn fixture(reply: Reply, expires_at: u64, renew_on: RenewOn) -> Fixture {
    let state = Arc::new(FixtureState {
        redemptions: AtomicUsize::new(0),
        decisions: AtomicUsize::new(0),
        reply,
        expires_at,
    });
    let app = Router::new()
        .route("/api/v1/rbac/bearer-token/redeem", post(redeem))
        .route("/api/v1/msg", post(authorize))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let timeout = if matches!(reply, Reply::Slow) {
        Duration::from_millis(100)
    } else {
        Duration::from_secs(5)
    };
    let client = RbacClient::with_origin(
        Config {
            service_origin: url.clone(),
            service_subject: ACTOR.into(),
            service_token: "opaque-fixture-secret".into(),
            domain_id: "example".into(),
            timeout,
            renew_on,
        },
        Url::parse(&url).unwrap(),
        clock,
    )
    .unwrap();
    Fixture {
        client,
        state,
        server,
    }
}

fn request() -> Authorization<'static> {
    Authorization {
        domain_id: "example",
        subject_id: "example:user:alice",
        action: "account.read",
        resource_id: "account:alice",
    }
}

#[tokio::test]
async fn typed_allow_and_deny_and_one_redemption_for_concurrent_checks() {
    let fixture_allow = fixture(Reply::Allow, NOW + 100, RenewOn::Unauthorized).await;
    let first = fixture_allow.client.authorize(request());
    let second = fixture_allow.client.authorize(request());
    let (first, second) = tokio::join!(first, second);
    assert_eq!(
        first.unwrap(),
        AuthorizationResult {
            decision: Decision::Allow,
            policy_version: "v14".into()
        }
    );
    assert_eq!(second.unwrap().decision, Decision::Allow);
    assert_eq!(fixture_allow.state.redemptions.load(Ordering::Relaxed), 1);
    assert_eq!(fixture_allow.state.decisions.load(Ordering::Relaxed), 2);
    let fixture_deny = fixture(Reply::Deny, NOW + 100, RenewOn::Unauthorized).await;
    assert_eq!(
        fixture_deny
            .client
            .authorize(request())
            .await
            .unwrap()
            .decision,
        Decision::Deny
    );
}

#[tokio::test]
async fn mismatched_or_unrecognized_decisions_never_produce_an_allow() {
    for (reply, expected) in [
        (
            Reply::WrongBody("subjectId", "other:user:bob"),
            Error::Binding,
        ),
        (Reply::WrongBody("action", "account.write"), Error::Binding),
        (
            Reply::WrongBody("resourceId", "account:bob"),
            Error::Binding,
        ),
        (Reply::WrongBody("domainId", "other"), Error::Binding),
        (Reply::WrongBody("policyVersion", ""), Error::Binding),
        (Reply::WrongBody("decision", "maybe"), Error::Response),
        (Reply::WrongEnvelope("id", ""), Error::Binding),
        (Reply::WrongEnvelope("from_id", "other-api"), Error::Binding),
        (
            Reply::WrongEnvelope("type_", "rbac.explain.ok"),
            Error::Binding,
        ),
        (Reply::WrongRecipient, Error::Binding),
        (Reply::InvalidVersion, Error::Binding),
        (Reply::Oversized, Error::Response),
    ] {
        let fixture = fixture(reply, NOW + 100, RenewOn::Unauthorized).await;
        assert_eq!(fixture.client.authorize(request()).await, Err(expected));
    }
    let fixture = fixture(Reply::Allow, NOW + 100, RenewOn::Unauthorized).await;
    assert_eq!(
        fixture
            .client
            .authorize(Authorization {
                domain_id: "other",
                ..request()
            })
            .await,
        Err(Error::Request)
    );
    assert_eq!(fixture.state.redemptions.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn renewal_is_bounded_and_expired_tokens_cannot_authorize() {
    for renew_on in [RenewOn::Unauthorized, RenewOn::Forbidden] {
        let fixture = fixture(Reply::Renew(renew_on.status()), NOW + 100, renew_on).await;
        assert_eq!(
            fixture.client.authorize(request()).await.unwrap().decision,
            Decision::Allow
        );
        assert_eq!(fixture.state.redemptions.load(Ordering::Relaxed), 2);
        assert_eq!(fixture.state.decisions.load(Ordering::Relaxed), 2);
    }
    let rejected = fixture(
        Reply::Always(StatusCode::UNAUTHORIZED),
        NOW + 100,
        RenewOn::Unauthorized,
    )
    .await;
    assert_eq!(
        rejected.client.authorize(request()).await,
        Err(Error::Credential)
    );
    assert_eq!(rejected.state.redemptions.load(Ordering::Relaxed), 2);
    assert_eq!(rejected.state.decisions.load(Ordering::Relaxed), 2);

    let near_expiry = fixture(Reply::Allow, NOW + 15, RenewOn::Unauthorized).await;
    for _ in 0..2 {
        near_expiry.client.authorize(request()).await.unwrap();
    }
    assert_eq!(near_expiry.state.redemptions.load(Ordering::Relaxed), 2);

    let expired = fixture(Reply::Allow, NOW, RenewOn::Unauthorized).await;
    assert_eq!(
        expired.client.authorize(request()).await,
        Err(Error::Credential)
    );
    assert_eq!(expired.state.decisions.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn forbidden_renewal_mode_surfaces_unauthorized_and_evicts_the_rejected_token() {
    let fixture = fixture(
        Reply::Renew(StatusCode::UNAUTHORIZED),
        NOW + 100,
        RenewOn::Forbidden,
    )
    .await;
    assert_eq!(
        fixture.client.authorize(request()).await,
        Err(Error::Credential)
    );
    assert_eq!(fixture.state.redemptions.load(Ordering::Relaxed), 1);
    assert_eq!(fixture.state.decisions.load(Ordering::Relaxed), 1);
    assert_eq!(
        fixture.client.authorize(request()).await.unwrap().decision,
        Decision::Allow
    );
    assert_eq!(fixture.state.redemptions.load(Ordering::Relaxed), 2);
    assert_eq!(fixture.state.decisions.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn service_failure_and_deadline_are_distinct_from_policy_denial() {
    for status in [
        StatusCode::FORBIDDEN,
        StatusCode::SERVICE_UNAVAILABLE,
        StatusCode::TEMPORARY_REDIRECT,
    ] {
        let fixture = fixture(Reply::Always(status), NOW + 100, RenewOn::Unauthorized).await;
        assert_eq!(
            fixture.client.authorize(request()).await,
            Err(Error::Status(status))
        );
        assert_eq!(fixture.state.decisions.load(Ordering::Relaxed), 1);
    }
    let fixture = fixture(Reply::Slow, NOW + 100, RenewOn::Unauthorized).await;
    assert_eq!(
        fixture.client.authorize(request()).await,
        Err(Error::Deadline)
    );
}
