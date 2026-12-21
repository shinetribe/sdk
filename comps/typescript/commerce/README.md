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

Build with `npm ci` and `npm run build`. Run `npm test` to check the shared
Market wire fixtures and transport.
