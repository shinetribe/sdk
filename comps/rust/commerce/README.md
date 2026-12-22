# Commerce SDK for Rust

Call Commerce Merchant ingress from a trusted backend using an existing Merchant session. The client accepts only a configured HTTPS origin and takes the session separately for each request. The [Commerce Merchant contract](../../../docs/contracts/commerce.md) describes scope, idempotency, and failures.

```rust
use shinetribe_commerce_sdk::{Checkout, Client, Error, Scope};

async fn buy(origin: &str, session: &str, reference: &str) -> Result<u64, Error> {
    let commerce = Client::new(origin)?;
    let scope = Scope { store: 1, payer: 1 };
    let receipt = commerce.checkout(session, &Checkout {
        scope,
        reference,
        item: 1,
        revision: 1,
        quantity: 1,
    }).await?;
    Ok(receipt.amount_minor)
}
```

Store the checkout reference and terms before submission. If the outcome is uncertain, look up the receipt or replay the original command with the same terms and reference. Use `Client::balance` to display the payer's checkout balance after current holds.

Use `Client::billing_session` to resolve the provisioned payer from the
caller's Merchant credential and store. Check the returned actor and
installation against the application's trusted context before using the payer.
Use `Client::with_tls_root` when the ingress uses a private CA. An explicitly
supplied CA bundle must contain at least one PEM certificate.

Use `Client::market_session`, `market_listings`, `market_checkout`,
`market_receipt`, and `market_orders` for a Market backend. Market checkout
returns the accepted lines and seller allocations. Keep the original
`MarketCheckout` reference and terms for recovery.

Use `AuthorityOperator::enroll_market_seller` after the seller's external
review. Use `CatalogOperator` to assign a new item, register the account
with the installation, and approve the exact seller proposal. Use
`InventoryOperator::provision_opening_stock` to provision that item's
opening quantity before approval. Configure each client with its listener's
private server CA and pinned client identity in PEM format. Keep the operator
credentials outside the Market server. After an uncertain
result, replay the exact enrollment or assignment. Read back the committed
registration or approval before deciding whether to replay either of those writes.

To run an individual Market operator action from a reviewed request file,
build the optional command from the SDK workspace.

```sh
cargo build --locked --manifest-path comps/rust/commerce/Cargo.toml \
  --features market-operator --bin commerce-market-operator
target/debug/commerce-market-operator authority \
  "$AUTHORITY_ORIGIN" "$AUTHORITY_CA_FILE" "$AUTHORITY_IDENTITY_FILE" enrollment.json
```

The request file has one `operation` and one `request`. For example, an
Authority enrollment read uses `{"operation":"enrollment","request":{"store":1,"seller":23}}`.
Use the fields of the corresponding Commerce operator route inside `request`.
The `authority` role handles `enroll`, `enrollment`, `by-review`, `map-seller`,
`bind-payer`, and `payer-binding`. The `catalog` role
handles `assign`, `assignment`, `pending-proposals`, `proposal`,
`proposal-status`, `decline`, `register`, `registration`, `approve`, and
`approval`.
The `inventory` role handles `open-stock` with `item` and `quantity`. The
command retries the exact opening terms once if Inventory's reply is uncertain.

Writes return `{"accepted":true}` on success. Reads return the scoped
record or `null` for a confirmed absence. Timeouts (`408`), throttled
replies (`429`), server errors, and unreadable acknowledgments use the
command's existing readback or exact replay. Readback uses the same listener
identity. A decline
requires a recorded `declined` decision and the exact original proposal
terms. If the read cannot confirm the original request, the command
returns the original error and exits nonzero. Enrollment consumes an opaque
reference to a decision completed by the verification authority.

An application prepares a resource-bound purchase and retains its reference
and exact terms. The buyer reviews and accepts those terms with their own
session. The application reads the receipt before provisioning and reports
the outcome with `finish_application_purchase`. Replay an uncertain request
using the original reference.

`quote_application_plan_change` returns a Site agreement's renewal boundary,
consent version, and quoted plan. Pass the exact quote and a stable consent
reference to `accept_application_plan_change` with the current payer-binding
revision. Reusing the same request can recover an uncertain acceptance. The
client verifies that Commerce returned the expected successor consent version.
Use `accept_application_generation_plan_change` and `cancel_application_generation`
with the reviewed generation. `quote_application_reenrollment` returns the
ended generation and the current terms for a successor. Use both in
`reenroll_application_subscription` with the current payer-binding revision.

If an error response body is unreadable or exceeds the 4 KiB limit, the
client still reports the received HTTP status. A missing or unreadable body
cannot establish a typed rejection or confirm a successful operation.
