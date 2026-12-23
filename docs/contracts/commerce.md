# Commerce Merchant v1

Commerce Core owns this contract. The local implementation and its TLS proof are documented in the Merchie [migration record](https://github.com/jkassis/merchie/blob/7fd934e94/record/2026-Q4/epics/unified-economic-control-plane/LOG.md#2026-12-20--prepared-the-commerce-balance-read-for-home). The Rust SDK implements these three JSON operations over HTTPS with `Authorization: Bearer <Merchant session>`. Confirm credentials and Home session cookies have separate contracts.

| POST path | Request JSON fields | Success | Required Commerce action |
| --- | --- | --- | --- |
| `/v1/billing/balance` | `store`, `payer` | `availableMinor` | `commerce.view-billing` |
| `/v1/checkout` | `store`, `payer`, `reference`, `item`, `revision`, `quantity` | `amountMinor` | `commerce.checkout` |
| `/v1/receipt` | `store`, `payer`, `reference` | `amountMinor` | `commerce.view-order` |

Store, payer, and revision are positive unsigned 32-bit integers. Item and quantity are positive unsigned 8-bit integers. Reference is the caller's stable checkout identifier. Amounts are unsigned 64-bit integers in the book's minor units. A checkout reference is bound to its store, payer, and accepted terms. Replaying the original request recovers its receipt without another debit. The balance may change before checkout and does not guarantee the next purchase is eligible.

`review_application_purchase` reports a successfully provisioned purchase
as `state: "paid"` with `fulfilled: true`. When the server omits `fulfilled`,
the Rust client defaults it to false.

`401` asks for a Merchant session. `403` denies the caller's current payer or store scope. A receipt lookup returning `404` with `error: "receipt_missing"` has no matching receipt. Other `404` responses are service errors. `409` with `error: "rejected"` and an integer `code` is a business rejection. A transport failure or `503` can leave checkout uncertain. Use the original reference to recover. The SDK performs no automatic retries and caps response reads at 4 KiB.

The [conformance fixtures](../../test/conformance/commerce-merchant.json) capture the request and response examples for these operations.

## Database usage preview

`preview_database_usage` requires the authoritative `observation` in the
response to match the request, including its store, payer, Site, observation
ID, occurrence, rate revision, quantity, and time window. An older reply with
no observation returns `UsagePreviewUnbound`. A conflicting observation
returns `InvalidResponse`. Existing preview amounts and the
per-observation, non-debit contract are unchanged.

## Sites database overage consent

For a Site configured for shared Ledger overage, a payer with subscription
management authority can review its current paid occurrence through
`/v1/application-subscriptions/database-usage/overage-review/current`.
Send `store`, `payer`, and `resourceRef`. To recover a specific paid
occurrence, use `overage-review` with the same fields plus `occurrence`.
The Rust client verifies the returned scope and period before presenting
the included usage, rate, and currently accepted maximum.

Submit the selected maximum through `overage-mandate` within the same route
family. Include the reviewed occurrence and rate revision, the next mandate
revision, and the current payer binding revision. The Merchant response is
successful only after Commerce accepts the terms. An exact repeat recovers
that acceptance. A changed submission at the same revision conflicts.
On an uncertain response, reread the reviewed occurrence before submitting
again.

## Inference settlement

Use `Client::finish_inference_with_receipt` to submit or replay terminal usage.
It requires a successful `/v1/inference/finish-with-receipt` response that
matches the original store, payer, attempt reference, and provider event.
Compare the returned invoice with the saved usage and admission before
clearing the outcome. The separate `finish_inference` method serves callers
using the original invoice-only route.

## Farm Goods Market

Market contract revision 2 accepts `attachmentRevision` on listings and
order history. When supplied, Merchant checks it in the same transaction as
the current authorization and read. Existing callers may omit the field.
Market contract revision 3 returns `payerBindingRevision` in the Billing
session and accepts it on checkout. Merchant rejects a stale revision in
the checkout transaction. Receipt recovery uses the current authorization.

The Rust and TypeScript clients use the same Merchant HTTPS transport and payer
scoping for Market. Market session lookup returns the authorized actor, installation, and
attachment revision. Pair it with `billing_session` and check that both
resolve to the trusted Market context before using the returned payer.

| POST path | Request JSON fields | Success |
| --- | --- | --- |
| `/v1/market/session` | `store` | `actor`, `installation`, `attachmentRevision` |
| `/v1/market/listings` | `store`, `payer`, `afterItem` | `listings`, `nextAfterItem` |
| `/v1/market/checkout` | `store`, `payer`, `reference`, `lines`, `amountMinor` | Accepted `lines`, `amountMinor` |
| `/v1/market/receipt` | `store`, `payer`, `reference` | Accepted `lines`, `amountMinor` |
| `/v1/market/orders` | `store`, `payer`, `before` | `orders`, `nextBefore` |

Listings and checkout require `commerce.shop-market`. Order history and
receipt lookup require `commerce.view-order`. Both cursors start at zero.
Pass the returned cursor for the next page. A null cursor ends pagination.
Order history reports `paidAt` in Unix seconds.

Each checkout line specifies `item`, `revision`, and `quantity`. Preserve
the reference, exact line selection, and accepted total for recovery. A
successful checkout or exact replay returns the accepted lines with their
seller, settled amount, and return window. An authorized receipt lookup
returns the same paid terms. `market_receipt` returns `None` only for
Commerce's explicit `receipt_missing` response. Denials and failures remain
service errors. The [Market fixtures](../../test/conformance/commerce-merchant.json)
cover accepted terms, cursor paging, and receipt lookup.

`/v1/catalog/offer-proposals/with-receipt` returns the accepted scope and terms
with `accepted: true`. `/v1/catalog/offer-proposals/status-with-identity`
returns the requested scope, item, and revision with the state. Both use
`payer` as the seller account. The TypeScript transport supports both routes.
`createMarketStorefrontContractReader` requires the
`identifiedOfferProposals` contract capability in addition to the features
checked by `createMarketContractReader`.

### Application purchase acceptance

`Client::check_home_consent_contract` reads `/v1/billing/consent-contract`
without a Merchant credential. It requires revision 1 and
`payerBindingFence: true` before Home renders or accepts a consent form.

Home uses `review_application_purchase_with_identity` to send `store`,
`payer`, and `reference` to `/v1/application-purchases/review-with-identity`.
The response returns those fields with `terms`, `state`, and any fulfillment
confirmation. The SDK requires the returned scope and reference to match.
It returns `None` only for `404` with `error: "purchase_missing"`.

Home uses `accept_application_purchase_with_receipt` to submit the original
scope, reference, and exact terms to `/v1/application-purchases/accept-with-receipt`.
The route requires `payerBindingRevision` from the reviewed Billing session.
The SDK checks all those fields against the successful receipt. When a receipt
is missing or mismatched, review the original purchase or retry the same
acceptance. The receipt route and `accept_application_purchase_for_binding`
use the same durable operation and replay rules. Deploy the identified
Merchant routes before advancing Home.

The subscription `*_for_binding` methods carry the same revision for general
and Site enrollment, re-enrollment, and plan changes. The binding applies
when Commerce records the new consent.

### Application subscription review and receipts

The Rust SDK's `*_with_identity` review and quote methods and
`*_with_receipt` consent and cancellation methods use the corresponding
routes under `/v1/application-subscriptions`. A success reply carries the
original validated `request` and the operation's `result`. The SDK compares
the entire request before using the result. For consent it also checks the
returned period or renewal version. An omitted or mismatched request
returns `InvalidResponse`. Review the same subscription or replay the exact
request after an uncertain result.

`application_subscription_access_with_identity` checks the scope before
returning the paid-access status. An explicit `result: null` reports absence
for that scope. An omitted result, mismatched request, or unavailable route
leaves access unconfirmed.

### Application fulfillment status

Use `Client::finish_application_purchase_with_receipt` to submit or replay
the provisioning outcome with the original Merchant application session.
It posts `store`, `payer`, `reference`, and `fulfilled` to
`/v1/application-purchases/finish-with-receipt`. The reply carries the same
fields plus `refundedMinor`. The SDK validates the scope, reference, and
outcome before returning the amount for comparison with the local record.
An incomplete or mismatched success reply returns `InvalidResponse`.
Deploy the new Merchant route before enabling this method in a worker.
The separate `finish_application_purchase` method serves callers using
the original amount-only route.

`AuthorityOperator::application_fulfillment_status` posts `store`, `payer`,
and `reference` to `/v1/authority/application-purchases/fulfillment/status`
on the pinned Authority mTLS listener. The reply contains `installation`,
`attachmentRevision`, the committed fulfillment state, and the original
purchase terms when the Authority bundle supplies them. An exact
`purchase_missing` response returns `None`. Use the read after an uncertain
outcome or attachment replacement to distinguish a pending payment from
confirmed fulfillment or a recorded decline. It grants no new ability to
submit a fulfillment outcome.

Build the read-only operator command with `cargo build -p
shinetribe-commerce-sdk --features authority-operator --bin
commerce-application-fulfillment-status`. Pass the HTTPS Authority origin,
private CA, pinned PEM identity, store, payer, and original reference. It
returns the status as JSON or `null` for confirmed absence. It exits nonzero
when the lookup fails.

### Private Market operators

Commerce Core owns the private operator wire contracts. The Rust
`AuthorityOperator`, `CatalogOperator`, and `InventoryOperator` each connect
to their configured HTTPS listener using a private server CA and a client
certificate and key.
Each listener pins its own permitted certificate. Operators use no Merchant
bearer session.

| POST path | Request JSON fields | Success |
| --- | --- | --- |
| `/v1/authority/market/seller-account` | `store`, `seller`, `approval` | `accepted: true` |
| `/v1/authority/market/seller-account/status` | `store`, `seller` | `approval` |
| `/v1/authority/market/seller-account/by-review` | `store`, `approval` | `seller` |
| `/v1/authority/market/seller-scope` | `store`, `domain`, `approval`, `subject`, `principal`, `seller`, `resource`, `organization`, `minimumPolicyVersion` | `accepted: true` |
| `/v1/authority/billing/payer` | `subject`, `installation`, `store`, `attachmentRevision`, `payer`, `revision` | `accepted: true` |
| `/v1/authority/billing/payer/status` | `subject`, `installation` | `revision`, `attachmentRevision`, `payer`, `currentAttachmentRevision`, `currentStore` |
| `/v1/catalog/market-items/assign` | `store`, `item`, `seller` | `accepted: true` |
| `/v1/catalog/offer-proposals/review` | `store`, `item`, `revision` | `terms`, `author`, `confirmationLimitSeconds` |
| `/v1/catalog/offer-proposals/pending` | `store`, `seller`, `afterItem` | `proposals`, `nextAfterItem` |
| `/v1/inventory/opening-stock` | `item`, `quantity` | `accepted: true` |
| `/v1/catalog/market-sellers` | `store`, `installation`, `seller`, `attachmentRevision`, `version`, `enabled` | `accepted: true` |
| `/v1/catalog/market-sellers/status` | `store`, `installation`, `seller` | `version`, `attachmentRevision`, `enabled`, `currentAttachmentRevision` |
| `/v1/catalog/market-offer-approvals` | `store`, `installation`, `item`, `attachmentRevision`, `sellerVersion`, `seller`, `revision`, `unitPriceMinor`, `returnWindowSeconds`, `version` | `accepted: true` |
| `/v1/catalog/market-offer-approvals/status` | `store`, `installation`, `item` | `version`, `attachmentRevision`, `sellerVersion`, `offerRevision`, `seller`, `unitPriceMinor`, `returnWindowSeconds`, `visible`, `currentAttachmentRevision` |

The operator CLI's Authority `bind-payer` operation requires an explicit
`payer` field. Use `null` with a higher revision to clear a binding. On an
uncertain write the CLI compares the stored payer and revisions and the
current store and attachment to the original request. `payer-binding` reads
the current record and returns `null` when Authority reports it missing.

For a new seller, submit the completed review's opaque approval reference to
Authority to enroll the receiving account. Catalog can then assign an
unpublished item to the seller. Both operations support replay of the exact
request after an uncertain result. Conflicting enrollments and assignments
are rejected. The onboarding review and payout eligibility have separate
owners.

Use `AuthorityOperator::map_market_seller` or `authority map-seller` after
enrollment to add a seller to a configured store. Supply the review reference,
the bound Confirm projection, current organization, the reviewed RBAC
resource, and an RBAC version newer than the installed snapshot. Existing
mappings must agree with the original bindings. The new seller account
requires a snapshot at or above the requested version and an explicit grant
for the operation. The CLI recovers an uncertain reply with one exact replay.

After Catalog assigns an unpublished item, provision its reviewed opening
quantity through Inventory before approving the first Market Offer. The
listener is configured for one Commerce book. Both `item` and `quantity`
are integers from 1 through 255. Inventory accepts an exact replay without
receiving another unit and rejects different opening terms with `409`.
The `inventory open-stock` command repeats the same write once after an
uncertain result and requires Inventory to confirm acceptance. The Rust
client submits once so application callers control their own recovery.

Read enrollment after an uncertain reply. `market_seller_enrollment` returns
`None` for `seller_enrollment_not_found`. A committed `approval` remains
readable across Catalog registration changes. When the account number needs
to be recovered, `market_seller_by_review` reads it from the original review
reference. Use the `by-review` operation in `commerce-market-operator` with
`store` and `approval` to perform the same lookup.
The operator's `enroll` command also performs one lookup on an uncertain
response. It confirms enrollment only when the original store and review
resolve to the submitted seller. It sends no second write.
After an uncertain Catalog `assign`, `register`, or `approve` response, the
command reads the original scope once. It requires the assigned seller or
the exact registration or approval fields. The attachment must still be
current for registration or approval, and an approved Offer must be visible.

Use `CatalogOperator::offer_proposal` to review the immutable seller terms
and recorded author before approving the exact revision. The author shows
the subject, installation, attachment revision, and policy version recorded
at submission. The method returns `None` only for `proposal_not_found`.

Submit the reviewed attachment revision and next registration or approval
version. Offer approval also binds the exact seller registration and proposed
Offer revisions. The operator registers existing Exchange seller accounts.
Entity verification and financial account provisioning are separate.

The CLI applies its bounded readback or exact replay after a transport failure,
invalid acknowledgment, `408`, `429`, or server error. An unchanged current
revision can allow replay of the original
command. A newer revision requires reviewing the current state before
submitting another write. A null `currentAttachmentRevision` indicates
detachment from the requested store. A `409` is a rejected write. The
readback methods return `None` only for their own explicit absence errors,
`registration_not_found` and `approval_not_found`. The SDK caps response reads
at 4 KiB and leaves write retries to the caller.

The [operator fixtures](../../test/conformance/commerce-catalog-operator.json)
cover enrollment, item assignment, registration, Offer approval, and
readback after detachment or reattachment.
The [Inventory fixtures](../../test/conformance/commerce-inventory-operator.json)
cover opening stock, exact replay, and conflicting quantities.
