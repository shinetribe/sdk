---
name: use-confirm-sdk
description: Integrate a backend application with ShineTribe Confirm using the Rust, Go, or TypeScript SDK. Use when creating signed confirmation requests or verifying Confirm responses and receipts.
---

# Use the Confirm SDK

Use this skill when a backend service needs to create a Confirm request, launch a responder workflow, or verify its result. Confirm is a confirmation-as-a-service platform: requesters ask responders to confirm or deny immutable artifacts under explicit audience, disclosure, evidence, notification, and completion-delivery policies. Confirm orchestrates the responder workflow and issues an attested receipt for terminal decisions.

Confirm is not an identity or access-management system and does not establish whether an artifact is true. Keep integration work focused on the confirmation lifecycle and the Confirm API.

## Choose a package

The language packages are service-scoped beneath their language directory:

- Rust, the canonical backend implementation: `comps/rust/confirm/`
- Go: `comps/golang/confirm/`
- TypeScript on Node.js: `comps/typescript/confirm/`

Read that package's `README.md` and language manifest before changing the integration. Follow the package's current public API rather than copying implementation details from another language. The Confirm service contract and requester walkthrough are documented in Confirm's [scope and API](https://github.com/jkassis/confirm/blob/main/docs/specs/architecture/01-CONFIRM-SCOPE-AND-API.md) and [developer login guide](https://github.com/jkassis/confirm/blob/main/docs/developers/CONFIRM-LOGIN.md).

## Create and submit a request

1. Build the request body with the SDK helper that matches the workflow: login/session refresh or multi-artifact review. Set the responder, artifact content or immutable references, expiration, audience, disclosure, evidence, notification, and completion-delivery policies intentionally.
2. Sign the canonical request body with the requester's registered private key using the SDK's `confirm-request-v1` RS256 signing helper. Bind the registered requester origin and provide the key id, creation and expiry times, and a unique nonce.
3. Keep the private key and signing operation on the requester backend. Never move signing keys or final response verification into browser code.
4. Submit the signed body and headers to `POST /v1/confirmation-requests`. Treat the returned workflow URL as opaque and hand it to the responder through the product's intended channel.

Do not submit with a bearer token in place of the requester's signed envelope. Do not mutate request-bound artifacts or policies after submission; create a new request when those inputs change.

## Verify the result

1. Obtain Confirm's JWKS from its configured `/.well-known/jwks.json` endpoint and use the SDK verifier for the `confirm-response+jwt` token or Confirmation Receipt.
2. Set expected issuer and requester audience. Where applicable, also require the expected workflow template and requester origin, expiration, and confirmed decision.
3. Use a durable replay guard at the consuming application boundary for response `jti` and `receipt_id`. A process-local cache is only suitable when the application lifecycle and replay risk make it sufficient.
4. Grant the application the result only after signature and claim verification succeeds. A denied decision is a valid terminal outcome, not a successful confirmation.

Use the SDK HTTP helpers where they fit the service's transport and error-handling needs; otherwise call the documented Confirm route directly with the SDK-built signed request. Keep audience and disclosure policies aligned with the data the requester is allowed to receive.

## When changing an SDK package

Keep package behavior aligned with the service-owned contract. For wire behavior changes, update the owning Confirm contract and affected language implementations together, and add or update shared conformance fixtures when the behavior is cross-language. Avoid introducing Confirm-specific logic into the generic ShineTribe SDK packages outside their `confirm/` namespaces.
