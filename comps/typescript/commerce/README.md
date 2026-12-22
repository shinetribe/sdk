# Commerce SDK for TypeScript

Call the [Commerce Merchant API](../../../docs/contracts/commerce.md) from a
trusted backend. Create the client with the HTTPS Merchant origin and pass the
scoped session separately for each operation.

```typescript
import { createCommerceClient } from '@shinetribe/commerce-sdk'

const commerce = createCommerceClient('https://merchant.example')
const result = await commerce('/v1/market/listings', session, {
  store: 1,
  payer: 2,
  afterItem: 0,
})
```

The client returns the HTTP status and typed JSON body so the caller can
distinguish a denial, a missing receipt, and an uncertain outcome. It caps
responses at 4 KiB, rejects redirects, and leaves retry decisions to the
caller. JavaScript consumers must use amounts and cursors representable as
safe integers.
If an error body is missing, unreadable, or oversized, the client returns the
received status with `commerce_error_body_unavailable`. That fallback
provides no typed denial detail or receipt-missing confirmation.

Use `createMarketContractReader(origin)` for a credential-free rollout check.
The returned function resolves to `true` only when Merchant reports the
revision this SDK implements. A transport or malformed JSON failure rejects.

To submit an Offer revision for review, call `/v1/catalog/offer-proposals`
with a seller-authorized session and the seller account in `payer`.
An accepted proposal still requires Catalog approval before it is payable.

Build with `npm ci` and `npm run build`. Run `npm test` to check the shared
Market wire fixtures and transport.
