# Confirm requester receipt contract

Confirm owns the endpoint contract. This document records the requester-side
wire behavior used by the ShineTribe SDK. The SDK packages use the same receipt
shape and cryptographic rules in Rust, Go, and TypeScript.

## Browser sign-in flow

1. The application server creates and signs a confirmation request with its
   registered requester key.
2. The browser navigates to the returned `workflow_url`.
3. After the responder completes the workflow, Confirm redirects to the
   registered completion URL with routing fields, including
   `confirm_receipt_id` and normally `confirm_request_id`.
4. The application backend fetches the receipt:

   ```http
   GET /v1/confirmation-receipts/{receipt_id}
   ```

5. It selects the item in `receipt.encryptedResponses` whose `keyId` matches
   its registered key, decrypts it with that key's private key, and extracts
   `responseToken`.
6. It validates the JWT signature against Confirm's JWKS and validates the
   expected issuer, audience, workflow, confirmed decision, expiry, requester
   origin, request ID, and receipt ID.
7. The application matches the signed request ID to the unused browser-bound
   pending flow. It consumes that flow and inserts a unique receipt claim in
   one durable transaction before creating or refreshing its local session.

Scope receipt uniqueness to the verified Confirm issuer, requester ID, and
receipt ID. Share the store across all replicas of the requester. Key rotation
and distinct JWT IDs do not change a receipt's identity. The JWT `jti` can be
recorded as a separate per-token replay check in the same transaction.

The SDK receipt verifier compares the receipt ID to the signed claim
before calling its optional replay cache. Pass no cache to a login flow
that claims the receipt in its own transaction after matching the
browser-bound pending flow.

Retain each consumed receipt for at least the signed response token lifetime
(`exp - iat`). A conservative deadline is the later of signed expiry or
verification time plus the greater of the signed lifetime and the configured
retention minimum. Allow for clock skew when expiring claims. Confirm's
service default is 900 seconds and deployments may override it.

The redirect carries the receipt ID, never the response token or evidence.
The current `GET /v1/confirmation-receipts/{receipt_id}` handler does not
authenticate the requester. Anyone who learns the ID can fetch the full raw
receipt, including its artifact fields, decision, evidence records, attestation,
and encrypted responses. The ID therefore acts as a bearer lookup handle for
that receipt data, even though it does not prove an identity to RBAC.

Requester-key encryption protects only the signed `responseToken` inside
`encryptedResponses`. It does not encrypt the rest of the receipt. TLS protects
each connection in transit. If receipt fields or evidence must be private from
parties that learn the ID, the current raw GET endpoint does not provide that
privacy; Confirm must add requester authentication or return an
audience-limited disclosure instead.

## Why the response has both a signature and encryption

Confirm signs the response as a `confirm-response+jwt`. The signature lets the
requester verify who issued the decision and that the claims were not changed.
Confirm then encrypts a JSON wrapper containing that signed JWT for the
requester's registered public key. The requester decrypts it with its private
key. These layers have separate jobs: signing proves origin and integrity;
recipient encryption limits who can read the response. TLS protects each
network connection in transit and does not replace either property.

The JWT is not signed over ciphertext. The requester decrypts first, then
verifies the original signed JWT bytes using Confirm's public signing key.

## Receipt shape

```json
{
  "receipt": {
    "receiptId": "rcpt_...",
    "requestId": "cr_...",
    "status": "confirmed",
    "evidenceRecords": [{ "method": "oauth", "provider": "example" }],
    "encryptedResponses": [{
      "format": "confirm-encrypted-response/v1",
      "keyId": "rbac-key-2026-01",
      "alg": "RSA-OAEP-256",
      "enc": "A256GCM",
      "contentType": "application/json",
      "encryptedKey": "<base64url>",
      "nonce": "<base64url>",
      "ciphertext": "<base64url>"
    }],
    "attestation": { "signed_payload_hash": "sha256:<base64url>" }
  }
}
```

The decrypted JSON contains the signed response token:

```json
{
  "responseToken": "<three-part confirm-response+jwt>",
  "receiptId": "rcpt_..."
}
```

Treat missing key matches, unsupported encryption parameters, decryption
failures, signature failures, claim mismatches, and replay as authentication
failures. Never fall back to a response token supplied by query parameters or
an unsigned callback field. Do not log receipt contents, decrypted payloads,
tokens, or private keys.

## Endpoint roles

| Endpoint | Use |
| --- | --- |
| `POST /v1/confirmation-requests` | Create the signed workflow request. |
| `GET /v1/confirmation-receipts/{receipt_id}` | Unauthenticated raw receipt lookup by ID; decrypt `encryptedResponses` with the matching requester key. |
| `GET /.well-known/jwks.json` | Obtain Confirm signing keys for JWT verification. |
| `POST /v1/confirmation-completions/exchange` | Alternate completion-code delivery. Not used by the browser receipt-ID flow. |

The completion-code exchange is a separate delivery option for integrations
that cannot receive a receipt ID through their completion redirect. It returns
the signed token directly in its authenticated server-to-server response; do
not mix it with receipt retrieval or put its code/token in a browser URL.

The request body carries only the opaque completion code and is authenticated
with the signed requester envelope:

```http
POST /v1/confirmation-completions/exchange
Content-Type: application/json
X-Confirm-Requester-Id: app_123
X-Confirm-Key-Id: requester-key-1
X-Confirm-Algorithm: RS256
X-Confirm-Created-At: <unix seconds>
X-Confirm-Expires-At: <unix seconds>
X-Confirm-Nonce: <unique nonce>
X-Confirm-Origin: https://app.example.com
X-Confirm-Body-Sha256: sha256:<base64url>
X-Confirm-Signature: <RS256 signature>

{"completion_code":"cc_one_time_..."}
```

The JSON response contains `requestId`, `receiptId`, and the signed
`confirm-response+jwt` in `responseToken`. The receiving backend validates
that JWT against Confirm's JWKS and applies the same issuer, audience, decision,
expiry, origin, request/receipt binding, and replay checks. Because the token
is plaintext at the application layer, keep this exchange server-to-server
over HTTPS. The SDK exposes it as `exchangeConfirmationCompletion` (TypeScript),
`ExchangeConfirmationCompletion` (Go), and
`exchange_confirmation_completion` (Rust).

## Example: receipt-ID callback

```text
GET /auth/callback?confirm_receipt_id=rcpt_123&confirm_request_id=cr_456
```

The callback handler performs the backend receipt fetch and verification. After
successful verification and a persistent one-time receipt claim, it may create
the local session and redirect the browser to a clean application route. The
receipt ID is removed from the browser URL after completion.
