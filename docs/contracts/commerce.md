# Commerce Merchant v1

Commerce Core owns this contract. The local implementation and its TLS proof are documented in the Merchie [migration record](https://github.com/jkassis/merchie/blob/7fd934e94/record/2026-Q4/epics/unified-economic-control-plane/LOG.md#2026-12-20--prepared-the-commerce-balance-read-for-home). The Rust SDK implements these three JSON operations over HTTPS with `Authorization: Bearer <Merchant session>`. Confirm credentials and Home session cookies have separate contracts.

| POST path | Request JSON fields | Success | Required Commerce action |
| --- | --- | --- | --- |
| `/v1/billing/balance` | `store`, `payer` | `availableMinor` | `commerce.view-billing` |
| `/v1/checkout` | `store`, `payer`, `reference`, `item`, `revision`, `quantity` | `amountMinor` | `commerce.checkout` |
| `/v1/receipt` | `store`, `payer`, `reference` | `amountMinor` | `commerce.view-order` |

Store, payer, and revision are positive unsigned 32-bit integers. Item and quantity are positive unsigned 8-bit integers. Reference is the caller's stable checkout identifier. Amounts are unsigned 64-bit integers in the book's minor units. A checkout reference is bound to its store, payer, and accepted terms. Replaying the original request recovers its receipt without another debit. The balance may change before checkout and does not guarantee the next purchase is eligible.

`401` asks for a Merchant session. `403` denies the caller's current payer or store scope. A receipt lookup returning `404` with `error: "receipt_missing"` has no matching receipt. Other `404` responses are service errors. `409` with `error: "rejected"` and an integer `code` is a business rejection. A transport failure or `503` can leave checkout uncertain. Use the original reference to recover. The SDK performs no automatic retries and caps response reads at 4 KiB.

The [conformance fixtures](../../test/conformance/commerce-merchant.json) capture the request and response examples for these operations.
