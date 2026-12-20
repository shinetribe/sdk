# Confirm and RBAC integration

`shinetribe-auth-sdk` provides server-side adapters for Confirm sign-in and RBAC decisions. Pin a full commit of `shinetribe/sdk` in your application manifest. Cargo resolves the service SDKs from that same commit. Both features are enabled by default. Select `confirm` or `rbac` independently with `default-features = false`.

For a Confirm-only consumer, use the full SDK revision that contains this package:

```toml
shinetribe-auth-sdk = { git = "https://github.com/shinetribe/sdk.git", rev = "<sdk-commit>", default-features = false, features = ["confirm"] }
```

From the SDK root, run `cargo test --locked -p shinetribe-auth-sdk --all-features` and `cargo test --locked -p shinetribe-auth-sdk --no-default-features --features confirm` or `rbac`.

## Confirm

`confirm::Config` supplies the Confirm HTTPS service origin and signed issuer, requester ID, expected human subject namespace, app HTTPS origin, private PKCS#8 requester key and key ID, enabled evidence providers, request timeout, minimum receipt retention and maximum clock skew for issued-at time. Load keys from server-owned credentials. Normalize secret encodings at the app’s configuration boundary. `TrustedProjection` requires the signed projection version, source audience, purpose, and destination used by requesters such as Coach. Configure the established app requester and subject namespace during migration to preserve projected identities.

`ConfirmClient::start_login` builds and signs the browser workflow, preserving caller metadata and the selected providers. The app supplies a normalized same-origin callback, a deadline and optional app-specific prompt. Use `Responder::Browser` for unconstrained sign-in or an app-resolved invitation recipient when the workflow binds an email or phone. Persist the returned request ID against a browser-bound opaque flow key before redirecting to `StartedLogin::workflow_url`.

```rust
# #[cfg(feature = "confirm")]
# mod example {
use shinetribe_auth_sdk::confirm::{ConfirmClient, Error, LoginRequest, Responder, StartedLogin};
use reqwest::Url;

async fn start(client: &ConfirmClient, expires_at: u64) -> Result<StartedLogin, Error> {
    let callback = Url::parse("https://app.example/auth/callback").map_err(|_| Error::Request)?;
    client.start_login(LoginRequest {
        account_id: "example:signin".into(),
        app_name: "Example".into(),
        prompt: None,
        responder: Responder::Browser,
        metadata: Some(serde_json::json!({"first_party": true, "use_case": "session_start"})),
        callback,
        expires_at,
    }).await
}
# }
```

`ConfirmClient::complete_login` exchanges the code once, retrieves the Confirm JWKS, verifies the signed response and binds the signed request and receipt IDs to the app’s pending request and exchange response. It requires the expected issuer, audience, workflow, origin and human subject, a confirmed decision, valid issued and expiry times, and receipt, token and artifact identifiers. Start a new login if exchange or verification fails after the service may have consumed a code. Session creation is the app’s responsibility after a successful claim. Launcher redemption, refresh, cookie handling, CSRF, and logout belong to the app.

```rust
# #[cfg(feature = "confirm")]
# mod example {
use shinetribe_auth_sdk::confirm::{CompletedLogin, ConfirmClient, Error, LoginStore, PendingLogin};

async fn complete<S: LoginStore>(
    client: &ConfirmClient, store: &S, code: &str, flow_key: &str, request_id: &str, expires_at: u64,
) -> Result<CompletedLogin, Error> {
    client.complete_login(code, PendingLogin { flow_key, request_id, expires_at }, store).await
}
# }
```

`ConfirmClient::complete_receipt` accepts a receipt ID for a browser flow configured for encrypted receipt delivery. It fetches the receipt from the configured Confirm origin, decrypts the response with the SDK and the requester key, and uses the same signed verification and store claim as code completion. `CompletedReceipt::login` carries the verified subject. `evidence_records` carries receipt metadata for application checks such as the RBAC console’s existing OAuth provider check. Choose one completion entry point for each callback. Keep exchange codes, receipt contents, and decrypted responses out of telemetry.

```rust
# #[cfg(feature = "confirm")]
# mod example {
use shinetribe_auth_sdk::confirm::{CompletedReceipt, ConfirmClient, Error, LoginStore, PendingLogin};

async fn complete<S: LoginStore>(
    client: &ConfirmClient, store: &S, receipt_id: &str, pending: PendingLogin<'_>,
) -> Result<CompletedReceipt, Error> {
    client.complete_receipt(receipt_id, pending, store).await
}
# }
```

The app implements `LoginStore` against its shared durable storage. Match the browser flow key, request ID, unused state, and expiry against the store’s current state. In the same transaction, check the signed response expiry, insert the receipt key `(issuer, requester_id, receipt_id)` under a unique constraint and consume the pending flow. Return `Claimed` only after the transaction commits. An expired response returns `PendingUnavailable`. A conflicting flow or receipt aborts the transaction and returns `PendingUnavailable` or `ReceiptConsumed`. Any storage error prevents a session. Use one namespace for all deployed replicas of a requester. The receipt key stays independent of the browser, key ID, workflow, subject and JWT `jti`. Apps such as the RBAC console that also enforce token uniqueness use `LoginClaim::response_token_id` as a separate unique key in the same transaction.

The Confirm security model requires storing the consumed receipt ID for at least the response token lifetime. `LoginClaim::retain_until` is Unix time at verification plus the greater of the signed lifetime (`exp - iat`) and the configured minimum, extended through the signed expiry if that is later. Keep the row through that deadline and account for any replica clock skew in the configured minimum and cleanup job. M1 records the owner decision on the exact deployed namespace and minimum before adoption.

The `confirm::Error` variants distinguish invalid input, signing failure, service failure, malformed responses, verification or context failure, pending/replay rejection, and store failure. Surface app-safe failures without logging keys, codes, raw responses, or session identifiers. `with_clock` accepts a Unix-second clock for deterministic tests.

## RBAC

`rbac::Config` supplies an HTTPS origin, a provisioned runtime service subject and opaque credential, one app-owned domain, an overall deadline, and a `RenewOn` mode. The client posts the credential to `/api/v1/rbac/bearer-token/redeem`, caches the returned token until 30 seconds before expiry and coalesces concurrent redemptions. `RenewOn::Unauthorized` retries once after a 401, as Home and Sites Studio do. `RenewOn::Forbidden` retries once after a 403, as Pay does. A final 401 evicts the rejected token and returns `Error::Credential`. Remaining non-success HTTP responses return `Error::Status`. Explicit policy denial is returned as `Decision::Deny`. Only `Decision::Allow` permits the protected action.

```rust
# #[cfg(feature = "rbac")]
# mod example {
use shinetribe_auth_sdk::rbac::{Authorization, Decision, Error, RbacClient};

async fn may_read_account(
    client: &RbacClient, session_subject: &str, own_account_resource: &str,
) -> Result<bool, Error> {
    let result = client.authorize(Authorization {
        domain_id: "example",
        subject_id: session_subject,
        action: "account.read",
        resource_id: own_account_resource,
    }).await?;
    Ok(result.decision == Decision::Allow)
}
# }
```

The app derives the subject from its authenticated session and owns the resource and action mapping. The [RBAC v1 contract](../../../docs/contracts/rbac.md) defines the direct HTTPS exchange and binding checks. The adapter uses the Rust RBAC SDK to build the message and validate the reply. It also bounds response sizes and applies the call deadline to redemption, retry and response reads. Use the decision for the protected action that requested it.
