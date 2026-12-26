# Commerce Satori components

`@shinetribe/commerce-satori` provides presentation-only Satori components
for a Commerce-enabled Site:

- `MarketOfferCard` shows host-provided offer text and emits an add-to-cart
  callback.
- `MarketCartSummary` shows host-provided cart lines and total, then emits a
  checkout callback.
- `MarketCheckoutStatus` presents the host's checkout outcome. An uncertain
  outcome exposes an explicit recovery callback with the original reference;
  it never retries or submits a purchase itself.
- `MarketReceiptSummary` presents host-provided receipt lines, totals, and
  return-window labels.

The components do not call Commerce, decide payable terms, or receive
credentials. A trusted Site backend should use
[`@shinetribe/commerce-sdk`](../commerce/README.md) with the Commerce Merchant
HTTPS API. Commerce Core owns the operation and its Plasma transaction.

## Use in a Sites Satori app

The package accepts the host's Satori runtime when creating its component
classes. This keeps the package independent of the private Sites frontend-kit
package while allowing each Site to use its own Satori build.

```typescript
import { createCommerceSatoriComponents } from '@shinetribe/commerce-satori'
import { Donut, html } from '@sites/frontend/satori/Donut.js'

const {
  MarketOfferCard,
  MarketCartSummary,
  MarketCheckoutStatus,
  MarketReceiptSummary,
} =
  createCommerceSatoriComponents({ Donut, html })
```

Configure the returned components with typed view data and callbacks. For
example, a host can bake an offer card through its existing Satori factory and
connect it to its local cart state:

```typescript
const card = donutFactory.donutBake(MarketOfferCard)
card.config({
  offer: {
    id: 'item-42-revision-3',
    title: 'Blueberry box',
    sellerLabel: 'Shannah’s Farm',
    priceLabel: '$8.00',
  },
  onAdd: offerId => cart.add(offerId),
})
```

Map Commerce SDK responses to presentation labels in the Site adapter. The UI
does not format or recalculate authoritative prices.

The components use static Tailwind utility names. Add the installed package's
built JavaScript to the consuming Site's Tailwind `content` paths:

```javascript
content: [
  'src/**/*.ts',
  'src/**/*.html',
  'node_modules/@shinetribe/commerce-satori/dist/**/*.js',
]
```

Set these CSS custom properties in the Site's own stylesheet to theme the
components:

| Token | Use |
| --- | --- |
| `--commerce-surface` | Card and panel background |
| `--commerce-text` | Main text |
| `--commerce-muted` | Secondary text |
| `--commerce-border` | Card and divider border |
| `--commerce-accent` | Primary action |
| `--commerce-radius` | Card and button corner radius |

Build the package with `npm ci` and `npm run build`.
