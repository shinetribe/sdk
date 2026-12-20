use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, OnceLock},
};

use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, post},
    Json, Router,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use confirm_service_sdk::{
    signed_request_body_sha256, verify_requester_signature, Jwk, SignedRequestEnvelope,
};
use rand::{rngs::StdRng, SeedableRng};
use rsa::{
    pkcs1v15::SigningKey,
    pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding},
    sha2::Sha256,
    signature::{SignatureEncoding, Signer},
    traits::PublicKeyParts,
    Oaep, RsaPrivateKey,
};

use super::*;

const ISSUER: &str = "https://confirm.example";
const REQUESTER: &str = "example";
const ORIGIN: &str = "https://app.example";
const CALLBACK: &str = "https://app.example/callback";
const NOW: u64 = 1_800_000_000;

fn config() -> Config {
    Config {
        service_origin: ISSUER.into(),
        issuer: ISSUER.into(),
        requester_id: REQUESTER.into(),
        human_subject_namespace: REQUESTER.into(),
        requester_origin: ORIGIN.into(),
        key_id: "fixture-key".into(),
        private_key_pem: fixture_key()
            .to_pkcs8_pem(LineEnding::LF)
            .unwrap()
            .to_string(),
        providers: vec![
            EvidenceProvider::OAuth("google".into()),
            EvidenceProvider::OAuth("bearer_token".into()),
        ],
        trusted_projection: None,
        min_receipt_retention: Duration::from_secs(900),
        max_issued_at_skew: Duration::ZERO,
        timeout: Duration::from_secs(5),
    }
}

fn clock() -> u64 {
    NOW
}

fn fixture_key() -> &'static RsaPrivateKey {
    static KEY: OnceLock<RsaPrivateKey> = OnceLock::new();
    KEY.get_or_init(|| RsaPrivateKey::new(&mut StdRng::seed_from_u64(42), 2048).unwrap())
}

fn jwks() -> Jwks {
    let key = fixture_key().to_public_key();
    Jwks {
        keys: vec![Jwk {
            kty: "RSA".into(),
            kid: Some("fixture-key".into()),
            alg: Some("RS256".into()),
            key_use: Some("sig".into()),
            n: URL_SAFE_NO_PAD.encode(key.n().to_bytes_be()),
            e: URL_SAFE_NO_PAD.encode(key.e().to_bytes_be()),
        }],
    }
}

fn request(callback: &str) -> LoginRequest {
    LoginRequest {
        account_id: "example:signin".into(),
        app_name: "Example".into(),
        prompt: None,
        responder: Responder::Browser,
        metadata: Some(json!({"first_party": true, "use_case": "session_start"})),
        callback: Url::parse(callback).unwrap(),
        expires_at: NOW + 600,
    }
}

#[test]
fn invitation_recipient_is_signed_as_responder() {
    let client = ConfirmClient::with_clock(config(), clock).unwrap();
    let body = client
        .login_body(
            LoginRequest {
                responder: Responder::Email("invitee@example.org".into()),
                ..request(CALLBACK)
            },
            NOW,
        )
        .unwrap();
    assert_eq!(body["responder"], json!({"email": "invitee@example.org"}));
    assert_eq!(body["metadata"]["email"], Value::Null);
}

fn pending<'a>(flow_key: &'a str, request_id: &'a str) -> PendingLogin<'a> {
    PendingLogin {
        flow_key,
        request_id,
        expires_at: NOW + 60,
    }
}

fn claims() -> Value {
    json!({
        "iss": ISSUER,
        "aud": REQUESTER,
        "sub": "example:user:principal",
        "request_id": "cr_request",
        "receipt_id": "rcpt_receipt",
        "workflow_template_id": TIGHT_CONFIRM_WORKFLOW,
        "decision": "confirmed",
        "confirmed_at": NOW - 5,
        "iat": NOW - 5,
        "exp": NOW + 1000,
        "jti": "response-1",
        "artifact_set_hash": "sha256:artifact-digest",
        "requester_origin": ORIGIN
    })
}

fn signed_exchange(claims: &Value) -> ConfirmationCompletionExchangeResponse {
    let header = json!({"typ": "confirm-response+jwt", "alg": "RS256", "kid": "fixture-key"});
    let message = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&header).unwrap()),
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap())
    );
    let signature = SigningKey::<Sha256>::new(fixture_key().clone()).sign(message.as_bytes());
    ConfirmationCompletionExchangeResponse {
        request_id: "cr_request".into(),
        receipt_id: "rcpt_receipt".into(),
        response_token: format!("{message}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes())),
    }
}

#[derive(Default)]
struct FixtureState {
    flows: HashSet<String>,
    receipts: HashMap<(String, String, String), u64>,
    fail: bool,
}

#[derive(Default)]
struct Store(Mutex<FixtureState>);

impl Store {
    fn new(flows: &[&str]) -> Self {
        Store(Mutex::new(FixtureState {
            flows: flows.iter().map(ToString::to_string).collect(),
            ..FixtureState::default()
        }))
    }
}

#[async_trait]
impl LoginStore for Store {
    type Error = ();

    async fn claim(&self, claim: LoginClaim<'_>) -> Result<ClaimResult, Self::Error> {
        let mut state = self.0.lock().unwrap();
        if state.fail {
            return Err(());
        }
        if !state.flows.contains(claim.pending.flow_key)
            || claim.pending.expires_at <= NOW
            || claim.response_expires_at <= NOW
        {
            return Ok(ClaimResult::PendingUnavailable);
        }
        let key = (
            claim.receipt.issuer.to_owned(),
            claim.receipt.requester_id.to_owned(),
            claim.receipt.receipt_id.to_owned(),
        );
        if state.receipts.contains_key(&key) {
            return Ok(ClaimResult::ReceiptConsumed);
        }
        state.receipts.insert(key, claim.retain_until);
        state.flows.remove(claim.pending.flow_key);
        Ok(ClaimResult::Claimed)
    }
}

#[tokio::test]
async fn accepts_configured_clock_skew_and_retains_through_signed_expiry() {
    let mut config = config();
    config.max_issued_at_skew = Duration::from_secs(30);
    config.min_receipt_retention = Duration::from_secs(1);
    let client = ConfirmClient::with_clock(config, clock).unwrap();
    let store = Store::new(&["browser"]);
    let mut claims = claims();
    claims["iat"] = json!(NOW + 30);
    claims["exp"] = json!(NOW + 32);
    client
        .verify_and_claim(
            signed_exchange(&claims),
            &jwks(),
            pending("browser", "cr_request"),
            &store,
        )
        .await
        .unwrap();
    assert_eq!(
        store.0.lock().unwrap().receipts.values().next(),
        Some(&(NOW + 32))
    );
}

fn verify_envelope(headers: &HeaderMap, body: &[u8]) {
    let header = |name: &str| headers[name].to_str().unwrap().to_owned();
    let envelope = SignedRequestEnvelope {
        requester_id: header("x-confirm-requester-id"),
        key_id: header("x-confirm-key-id"),
        algorithm: header("x-confirm-algorithm"),
        created_at: header("x-confirm-created-at").parse().unwrap(),
        expires_at: header("x-confirm-expires-at").parse().unwrap(),
        nonce: header("x-confirm-nonce"),
        origin: header("x-confirm-origin"),
        body_sha256: header("x-confirm-body-sha256"),
        signature: header("x-confirm-signature"),
    };
    assert_eq!(envelope.requester_id, REQUESTER);
    assert_eq!(envelope.key_id, "fixture-key");
    assert_eq!(envelope.origin, ORIGIN);
    assert_eq!(envelope.created_at, NOW);
    assert_eq!(envelope.expires_at, NOW + ENVELOPE_TTL);
    assert_eq!(envelope.body_sha256, signed_request_body_sha256(body));
    let public_key = fixture_key()
        .to_public_key()
        .to_public_key_pem(LineEnding::LF)
        .unwrap();
    verify_requester_signature(&public_key, &envelope).unwrap();
}

#[tokio::test]
async fn normal_entry_points_sign_exchange_verify_and_claim_only_once() {
    let app = Router::new()
        .route(
            "/v1/confirmation-requests",
            post(|headers: HeaderMap, body: Bytes| async move {
                verify_envelope(&headers, &body);
                let body: Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(body["workflow_template_id"], TIGHT_CONFIRM_WORKFLOW);
                assert_eq!(body["completion_delivery"]["channels"][0]["url"], CALLBACK);
                assert_eq!(
                    body["evidence_policy"]["any_of"][1]["all_of"][0]["provider"],
                    "bearer_token"
                );
                Json(json!({
                    "request_id": "cr_request", "workflow_id": "wf_workflow",
                    "workflow_url": "/request/wf_workflow", "status": "pending",
                    "expires_at": (NOW + 600).to_string()
                }))
            }),
        )
        .route(
            "/v1/confirmation-completions/exchange",
            post(
                |State(exchange): State<Arc<ConfirmationCompletionExchangeResponse>>,
                 headers: HeaderMap,
                 body: Bytes| async move {
                    verify_envelope(&headers, &body);
                    assert_eq!(
                        serde_json::from_slice::<Value>(&body).unwrap(),
                        json!({"completion_code": "cc_code"})
                    );
                    Json((*exchange).clone())
                },
            ),
        )
        .route("/.well-known/jwks.json", get(|| async { Json(jwks()) }))
        .with_state(Arc::new(signed_exchange(&claims())));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixture_origin = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let server = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });
    let client =
        ConfirmClient::with_origins(config(), fixture_origin, Url::parse(ORIGIN).unwrap(), clock)
            .unwrap();
    let started = client.start_login(request(CALLBACK)).await.unwrap();
    assert_eq!(started.request_id, "cr_request");
    assert_eq!(started.workflow_url.path(), "/request/wf_workflow");

    let store = Store::new(&["browser"]);
    let (first, second) = tokio::join!(
        client.complete_login("cc_code", pending("browser", "cr_request"), &store),
        client.complete_login("cc_code", pending("browser", "cr_request"), &store),
    );
    let (success, denied) = if first.is_ok() {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(success.unwrap().subject(), "example:user:principal");
    assert_eq!(denied, Err(Error::Pending));
    let state = store.0.lock().unwrap();
    assert!(state.flows.is_empty());
    assert_eq!(
        state
            .receipts
            .get(&(ISSUER.into(), REQUESTER.into(), "rcpt_receipt".into())),
        Some(&(NOW + 1005))
    );
    server.abort();
}

#[tokio::test]
async fn encrypted_receipt_requires_pending_flow_and_signed_receipt_binding() {
    let token = signed_exchange(&claims()).response_token;
    let key = [23; 32];
    let nonce = [42; 12];
    let wrapped_key = fixture_key()
        .to_public_key()
        .encrypt(&mut StdRng::seed_from_u64(51), Oaep::new::<Sha256>(), &key)
        .unwrap();
    let plaintext = serde_json::to_vec(&json!({"responseToken": token})).unwrap();
    let ciphertext = Aes256Gcm::new_from_slice(&key)
        .unwrap()
        .encrypt(Nonce::from_slice(&nonce), plaintext.as_slice())
        .unwrap();
    let evidence = json!({"method": "oauth", "provider": "google"});
    let receipt = json!({
        "requestId": "cr_request",
        "status": "confirmed",
        "evidenceRecords": [evidence],
        "encryptedResponses": [{
            "format": "confirm-encrypted-response/v1",
            "keyId": "fixture-key",
            "alg": "RSA-OAEP-256",
            "enc": "A256GCM",
            "contentType": "application/json",
            "encryptedKey": URL_SAFE_NO_PAD.encode(wrapped_key),
            "nonce": URL_SAFE_NO_PAD.encode(nonce),
            "ciphertext": URL_SAFE_NO_PAD.encode(ciphertext)
        }]
    });
    let app = Router::new()
        .route(
            "/v1/confirmation-receipts/{id}",
            get(
                |Path(id): Path<String>, State(mut receipt): State<Value>| async move {
                    receipt["receiptId"] = json!(id);
                    match id.as_str() {
                        "rcpt_bad_nonce" => receipt["encryptedResponses"][0]["nonce"] = json!("AA"),
                        "rcpt_other_key" => {
                            receipt["encryptedResponses"][0]["keyId"] = json!("other-key");
                        }
                        "rcpt_wrong_request" => receipt["requestId"] = json!("cr_other"),
                        "rcpt_wrong_reply" => receipt["receiptId"] = json!("rcpt_receipt"),
                        _ => {}
                    }
                    Json(json!({"receipt": receipt}))
                },
            ),
        )
        .route("/.well-known/jwks.json", get(|| async { Json(jwks()) }))
        .with_state(receipt);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let fixture_origin = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let server = tokio::spawn(async { axum::serve(listener, app).await.unwrap() });
    let client =
        ConfirmClient::with_origins(config(), fixture_origin, Url::parse(ORIGIN).unwrap(), clock)
            .unwrap();
    let store = Store::new(&["one", "two"]);
    for (id, error) in [
        ("rcpt_has/slash", Error::Receipt),
        ("rcpt_bad_nonce", Error::Response),
        ("rcpt_other_key", Error::Verification),
        ("rcpt_wrong_request", Error::Binding),
        ("rcpt_wrong_reply", Error::Binding),
        ("rcpt_wrong_signed_receipt", Error::Binding),
    ] {
        assert_eq!(
            client
                .complete_receipt(id, pending("one", "cr_request"), &store)
                .await,
            Err(error),
            "{id}"
        );
    }
    assert!(store.0.lock().unwrap().receipts.is_empty());

    let result = client
        .complete_receipt("rcpt_receipt", pending("one", "cr_request"), &store)
        .await
        .unwrap();
    assert_eq!(result.login.subject(), "example:user:principal");
    assert_eq!(result.evidence_records, vec![evidence]);
    assert_eq!(
        client
            .complete_receipt("rcpt_receipt", pending("two", "cr_request"), &store)
            .await,
        Err(Error::Replay)
    );
    let state = store.0.lock().unwrap();
    assert!(state.flows.contains("two"));
    assert_eq!(state.receipts.len(), 1);
    server.abort();
}

#[tokio::test]
async fn rejects_invalid_claims_before_writing_replay_state() {
    let client = ConfirmClient::with_clock(config(), clock).unwrap();
    let store = Store::new(&["browser"]);
    for (field, value, expected) in [
        ("iss", json!("https://other.example"), Error::Verification),
        ("aud", json!("other-app"), Error::Verification),
        ("decision", json!("denied"), Error::Verification),
        (
            "workflow_template_id",
            json!("different-template"),
            Error::Verification,
        ),
        (
            "requester_origin",
            json!("https://other.example"),
            Error::Verification,
        ),
        ("exp", Value::Null, Error::Verification),
        ("exp", json!(NOW), Error::Verification),
        ("iat", json!(NOW + 1), Error::Verification),
        ("jti", Value::Null, Error::Verification),
        ("confirmed_at", Value::Null, Error::Verification),
        ("artifact_set_hash", Value::Null, Error::Verification),
        ("sub", json!("other-app:user:principal"), Error::Subject),
        ("sub", json!("example:user:"), Error::Subject),
        ("sub", json!("example:automation:principal"), Error::Subject),
        ("request_id", json!("cr_different"), Error::Binding),
        ("receipt_id", json!("rcpt_different"), Error::Binding),
    ] {
        let mut invalid_claims = claims();
        invalid_claims[field] = value;
        assert_eq!(
            client
                .verify_and_claim(
                    signed_exchange(&invalid_claims),
                    &jwks(),
                    pending("browser", "cr_request"),
                    &store
                )
                .await,
            Err(expected),
            "{field}"
        );
    }
    let mut tampered = signed_exchange(&claims());
    let signature = tampered
        .response_token
        .rsplit_once('.')
        .unwrap()
        .1
        .to_owned();
    tampered
        .response_token
        .truncate(tampered.response_token.len() - signature.len());
    let mut bytes = URL_SAFE_NO_PAD.decode(signature).unwrap();
    bytes[0] ^= 1;
    tampered
        .response_token
        .push_str(&URL_SAFE_NO_PAD.encode(bytes));
    assert_eq!(
        client
            .verify_and_claim(tampered, &jwks(), pending("browser", "cr_request"), &store)
            .await,
        Err(Error::Verification)
    );
    assert_eq!(
        client
            .verify_and_claim(
                signed_exchange(&claims()),
                &Jwks { keys: vec![] },
                pending("browser", "cr_request"),
                &store
            )
            .await,
        Err(Error::Verification)
    );
    assert!(store.0.lock().unwrap().receipts.is_empty());
}

#[tokio::test]
async fn replay_is_independent_of_pending_flow_and_store_failure_blocks_completion() {
    let client = ConfirmClient::with_clock(config(), clock).unwrap();
    let store = Store::new(&["one", "two", "three"]);
    let keys = jwks();
    let mut second_claims = claims();
    second_claims["request_id"] = json!("cr_second");
    second_claims["jti"] = json!("different-jti");
    let mut second = signed_exchange(&second_claims);
    second.request_id = "cr_second".into();
    let mut short = claims();
    short["exp"] = json!(NOW + 10);
    client
        .verify_and_claim(
            signed_exchange(&short),
            &keys,
            pending("one", "cr_request"),
            &store,
        )
        .await
        .unwrap();
    assert_eq!(
        store.0.lock().unwrap().receipts.values().next(),
        Some(&(NOW + 900))
    );
    assert_eq!(
        client
            .verify_and_claim(second, &keys, pending("two", "cr_second"), &store)
            .await,
        Err(Error::Replay)
    );
    assert_eq!(
        client
            .verify_and_claim(
                signed_exchange(&claims()),
                &keys,
                PendingLogin {
                    expires_at: NOW,
                    ..pending("two", "cr_request")
                },
                &store,
            )
            .await,
        Err(Error::Pending)
    );
    store.0.lock().unwrap().fail = true;
    assert_eq!(
        client
            .verify_and_claim(
                signed_exchange(&claims()),
                &keys,
                pending("three", "cr_request"),
                &store
            )
            .await,
        Err(Error::Store)
    );
    assert_eq!(store.0.lock().unwrap().flows.len(), 2);
}

#[tokio::test]
async fn trusted_projection_requires_the_expected_signed_claims() {
    let mut config = config();
    config
        .providers
        .push(EvidenceProvider::ConfirmTrustedSession);
    config.trusted_projection = Some(TrustedProjection {
        version: "confirm/trusted-session-projection/v1".into(),
        source_audience: "home".into(),
        purpose: "application_entry".into(),
        destination: Url::parse(CALLBACK).unwrap(),
    });
    let client = ConfirmClient::with_clock(config, clock).unwrap();
    assert_eq!(
        client.login_body(request("https://other.example"), NOW),
        Err(Error::Request)
    );
    let body = client.login_body(request(CALLBACK), NOW).unwrap();
    assert_eq!(body["metadata"]["source_audience"], "home");
    assert_eq!(
        body["evidence_policy"]["any_of"][2]["all_of"][0]["method"],
        "trusted_session"
    );

    let keys = jwks();
    let store = Store::new(&["browser"]);
    let mut claims = claims();
    for (field, value) in [
        (
            "projection_version",
            "confirm/trusted-session-projection/v1",
        ),
        ("source_audience", "home"),
        ("purpose", "application_entry"),
        ("destination", CALLBACK),
    ] {
        let exchange = signed_exchange(&claims);
        assert_eq!(
            client
                .verify_and_claim(exchange, &keys, pending("browser", "cr_request"), &store)
                .await,
            Err(Error::Binding)
        );
        claims[field] = json!(value);
    }
    let completion = client
        .verify_and_claim(
            signed_exchange(&claims),
            &keys,
            pending("browser", "cr_request"),
            &store,
        )
        .await
        .unwrap();
    assert_eq!(completion.subject(), "example:user:principal");
}
