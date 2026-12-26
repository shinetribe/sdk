---
name: commerce-site-integration
description: Integrate a Sites backend and Satori storefront with Commerce Core using ShineTribe SDKs. Use when a site needs reusable catalog, checkout, receipt, or order UI.
---

# Commerce Site Integration

Use this skill when adding selling flows to a Sites application. Start with the
[Commerce Merchant contract](../../../docs/contracts/commerce.md), the
[Rust Commerce SDK](../../../comps/rust/commerce/README.md), the
[TypeScript Commerce SDK](../../../comps/typescript/commerce/README.md), and the
host site's Satori and Tailwind conventions.

## Service boundary

- Call Commerce Core through the service-owned Merchant HTTPS contract. Commerce
  Core runs the authoritative transaction in Plasma Engine; site code does not
  call Plasma Engine directly.
- Keep store credentials, seller authority, and private keys on trusted
  backends. Browser components receive only the data and actions their host
  supplies.
- Treat browser-provided store, payer, item, price, and identity values as
  requested inputs. Resolve and validate authority and payable terms at the
  backend. Let Commerce enforce its own scope and decisions.
- Use stable checkout references and preserve the exact accepted terms for
  recovery. On an uncertain checkout, read or replay the original operation
  with the same reference and terms. Do not add automatic retries to a
  money-moving operation.
- Keep seller administration separate from shopper storefront permissions.

## Rust backend

Use `shinetribe-commerce-sdk` from a trusted Rust backend. Configure the HTTPS
Merchant origin and pass the scoped Merchant session per request. Use the
typed Market methods for listing, checkout, receipts, and order history where
they match the site workflow.

The backend owns session handling and the site-specific adapter. Do not pass
Merchant credentials to the Satori component or embed them in generated browser
assets. For checkout, persist the caller's stable reference and exact terms
before submission so a lost response can be recovered safely.

## Satori storefront

Use the [`@shinetribe/commerce-satori` components](../../../comps/typescript/commerce-satori/README.md)
for Market offer cards, cart summary, checkout status, and receipt summary.
They accept typed presentation data and communicate through host-provided
callbacks. They do not decide price, authorize a shopper, hold credentials, or
call Commerce directly.

Pass the host's Satori `Donut` constructor and `html` helper to the component
factory. Use the host's Tailwind build and add the package output to its static
content scan. Expose visual choices through documented CSS custom properties
so each site can theme colors, borders, spacing, and typography without
changing commerce behavior. The components use `textContent` for untrusted
plain text; validate URLs in any host-provided image or link adapter, and
preserve keyboard and focus behavior.

## Contract and package changes

Use the current SDK package API and the service-owned contract as the source of
truth. When a wire operation changes, update the owning contract, Rust
implementation, affected compatibility clients, and shared conformance
fixtures together.

The site attachment credential flow, shopper identity evidence, and browser
attachment API are separate contracts. Do not invent their fields or assume
that the current Market session is a substitute. Keep examples on implemented
routes and mark any required but unavailable contract as a dependency.
