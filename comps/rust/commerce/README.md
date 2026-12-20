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
