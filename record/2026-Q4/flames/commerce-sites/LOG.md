# Commerce sites integration — work history

## 2026-12-25 — Defined the SDK and Satori integration direction

- Advanced the Merchie SDK submodule from the scaffold revision to the existing
  SDK `main` revision `47d1620`, which contains the Rust and TypeScript Commerce
  clients.
- Specified the site-backend-to-Merchant boundary and kept Plasma transaction
  details behind Commerce Core.
- Recorded package/import and host Tailwind proof as the first milestone before
  adding reusable Satori components.

## 2026-12-25 — Added the first themed Satori components

- Added `@shinetribe/commerce-satori` with an offer card, cart summary, and
  checkout status/recovery and receipt summary components. The UI accepts host
  view data and callbacks and does not call Commerce or handle credentials.
- Injected the host Satori runtime so the SDK package does not import Sites'
  private frontend-kit. Documented static Tailwind scanning and CSS theme
  variables.
- `npm ci` and `npm run build` passed in the new package after adding the
  receipt summary. Host import, Tailwind output, Rust backend example, and
  browser journey remain unverified.
