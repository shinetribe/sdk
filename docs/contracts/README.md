# Platform contracts

Define each supported backend integration with its owning platform service. Record the versioned wire behavior and implement it in Rust in the same delivery slice. The service owns the wire contract. The Rust SDK is the canonical backend implementation. Go and TypeScript implement the same behavior through language-native APIs.

For each capability, record the owning service, consumer workflow, operation and wire format, credential requirements, and observable failure behavior. Specify retry and idempotency behavior where the operation needs it. Link the service-owned reference and add [shared conformance fixtures](../../test/conformance/README.md) as the first implementation lands. When an existing capability changes, review wire compatibility and update the affected SDKs and fixtures together.

The [RBAC message transport contract](rbac.md) is the first service contract
implemented in the SDK.

The [Confirm requester receipt contract](confirm.md) documents the receipt-ID
sign-in flow and the shared response decryption and verification rules.

The [Commerce Merchant contract](commerce.md) covers checkout, receipt recovery,
and the payer-scoped Billing balance read.

The [Sites CLI contract](sites.md) covers device sign-in, Site resolution,
Git publication submission, status, and transcripts.
