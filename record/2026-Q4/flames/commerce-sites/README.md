# SDK packages — Commerce sites integration Build and Test Plan

| Field | Value |
| --- | --- |
| Area | SDK packages |
| Lead | SDK |
| Scope | Provide reusable Rust backend integration and themed Satori storefront components for Sites that sell through Commerce Core. |
| Effort | L |
| Depends on | Commerce Core Merchant contract; Sites frontend-kit Satori and Tailwind host |

<!-- Keep this README current. Put dated progress and results in adjacent LOG.md. Create the log with its first entry. Keep received inputs in sources/. -->

## Requirements

- **R1** — A trusted site backend uses the canonical Rust Commerce SDK to call Commerce Core through its Merchant HTTPS contract, with Plasma transactions remaining behind Commerce Core.
- **R2** — Sites can reuse typed Satori components for Market listings, cart review, checkout state, and receipts without copying commerce rules into browser code.
- **R3** — Sites can theme the components through documented CSS custom properties and host-scanned Tailwind classes.
- **R4** — Examples preserve scoped authority, stable checkout references, exact accepted terms, and recovery behavior.
- **R5** — The SDK's commerce integration skill points agents to current contracts, packages, host conventions, and security boundaries.

### Scope and non-goals

- **In** — Rust backend adapter/example, TypeScript Satori component source, typed host callbacks, theme tokens, contract-aligned docs, and a first Sites integration journey.
- **Out** — Direct browser-to-Commerce or browser-to-Plasma calls; exposing store credentials in browser assets; defining attachment credential issuance or shopper identity evidence before their owning contracts are available; changing Commerce Core transaction semantics.

## Target architecture

The site backend calls Commerce Core's Merchant HTTPS API with a scoped session
through the Rust Commerce SDK. Commerce Core resolves the current authority
and performs its transaction through Plasma Engine. The browser calls the
site's backend and renders only the responses and actions that backend
provides.

The Satori package owns presentation for listing cards, cart review,
checkout-in-progress and terminal states, and receipt summaries. A host adapter supplies
typed data and callbacks. The components do not own credentials, actor
identity, price decisions, or retry policy. Theme customization uses CSS
variables and static Tailwind class names consumed by the host's build.

The current Merchant API can support an initial Market journey. The Satori
package receives the host `Donut` constructor and `html` helper by injection,
so it does not depend on the private `@sites/frontend` package at runtime. The
consumer must include its built JavaScript in Tailwind's scan paths. Site
attachment credential issuance, browser attachment APIs, and shopper identity
evidence remain separate dependencies and must use their own approved
contracts.

## API and references

- [Commerce Merchant contract](../../../docs/contracts/commerce.md)
- [Rust Commerce SDK](../../../comps/rust/commerce/README.md)
- [TypeScript Commerce SDK](../../../comps/typescript/commerce/README.md)
- [shared Commerce conformance fixtures](../../../test/conformance/commerce-merchant.json)
- Sites owns the Satori runtime and Tailwind build in `comps/frontend-kit`.

The implemented Merchant routes are documented. A published distribution
contract for reusable Satori components and the future attachment/identity
contracts are not yet defined; the first work package must resolve how a Sites
consumer compiles and imports the components without relying on private package
resolution.

## Build and test strategy

- **Baseline and reuse** — The SDK already contains Rust and TypeScript Commerce clients for Merchant HTTPS. Commerce Core owns the wire contract and uses Plasma for transactional behavior. Sites frontend-kit owns the Satori runtime and Tailwind scanner.
- **Invariants and oracles** — A backend request reaches Merchant with its scoped session; Satori receives no credentials; accepted checkout terms and reference are preserved; a theme change affects presentation only; a lost response is recoverable under the original reference.
- **Sequence and risk** — The component package injects the host Satori runtime, avoiding a dependency on the private frontend-kit package. Prove the host import and Tailwind scan boundary, then connect a trusted Rust backend example and integrate one Site journey. Attachment credentials and shopper identity remain gated on their owners' contracts.
- **Replacement boundary** — This adds reusable integration surfaces; it does not replace Merchie's existing storefront or Commerce Core behavior.
- **Verification cadence and evidence reuse** — Validate package typing and static Tailwind discovery at the host boundary, then exercise the first HTTPS Site journey. Any Commerce contract revision or Satori host build change invalidates the corresponding evidence.
- **Budgets and environments** — Use the existing SDK package checks for Rust and TypeScript and the Sites frontend-kit build for Satori/Tailwind. Use the real local HTTPS site for browser acceptance after dependencies are healthy.
- **Failure policy** — Attribute a failure to the owning seam: Merchant contract, Rust transport, host adapter, Satori rendering, or Tailwind output. Do not work around a missing authority contract in browser code.

### Delivery control

| Control | Flame contract |
| --- | --- |
| Deliverable and primary journeys | R1–R5; one site renders published Market offers, starts checkout through its trusted backend, and presents receipt or recoverable uncertainty. |
| Acceptance baseline | Rust client contract checks pass; host can compile the Satori components and emits their Tailwind classes; a local HTTPS browser journey uses a test Commerce store and preserves checkout recovery. |
| Excluded work | Seller administration, attachment issuance, shopper identity contract design, new payment rails, and Commerce Core transaction changes. |
| Execution checkpoint | Reassess after the import/build boundary is proven and after the first browser journey. |
| Testing-cost reassessment | If the private frontend-kit boundary prevents package validation after one focused probe, decide whether the source belongs in Sites frontend-kit or needs a published shared runtime before building more components. |
| Expansion rule | Add only components needed by the chosen listing-to-checkout journey and regressions caused by this integration. |
| Reassessment action | Keep the Rust backend and presentation package independent until a consumer proves the seam; record unresolved contracts as dependencies. |
| Verification cadence | Focused Rust and TypeScript checks, host Tailwind/build verification, then one HTTPS browser journey. |

### Embers

| ID | Finding | Delivery relevance | Evidence | Disposition and owner or triage trigger |
| --- | --- | --- | --- | --- |
| commerce-sites/F-001 | The host Site import path and Tailwind scan of the installed package are not yet qualified. | Could block rendering or remove component styles in a consumer build. | Sites frontend-kit package and Tailwind configuration. | Resolve at M1 with a host build and rendered component proof. |
| commerce-sites/F-002 | Store attachment credential issuance and shopper identity evidence are not complete integration contracts. | Blocks secure attachment-based production admission. | Merchie unified economic control plane design. | Keep out of browser component work; revisit when owning contracts are published. |

### Problem and baseline evidence

The SDK has Rust and TypeScript Commerce clients and a new Commerce site
integration skill. The Satori package now supplies offer-card, cart-summary,
checkout-status, and receipt-summary components with host callbacks and
Tailwind theme tokens.
Its runtime is injected so it does not import the private Sites frontend-kit.
The SDK submodule was advanced from the scaffold commit to the existing SDK
`main` revision before this plan was started.

### Shared gates, fixtures and evidence

- **Evidence locations** — SDK package checks, Commerce conformance fixtures, Sites frontend-kit build output, and the local HTTPS browser journey.
- **Handoff requirements** — Import instructions, theme token reference, contract links, and a runnable integration example.
- **Work history** — [LOG.md](LOG.md).

### Risks and dependencies

| Risk or dependency | Likelihood | Impact | Mitigation |
| --- | --- | --- | --- |
| The Site build does not resolve the package import or scan its compiled classes. | Medium | High | Prove the package import and Tailwind output in a consuming Site before expanding the component set. |
| Site attachment and shopper evidence contracts change during Commerce Core work. | High | High | Keep authority and identity out of the Satori package; gate production attachment integration on contract publication. |
| Existing Merchant HTTP behavior changes. | Medium | High | Follow the service-owned contract and shared fixtures; preserve exact-reference recovery. |

## Status

The embedded SDK was advanced to the existing SDK `main` revision and now has
the Commerce site integration skill and the Satori component package.
`npm ci` and `npm run build` pass for the new package, including the receipt
summary. No consuming Site build, Tailwind output, Rust backend example, or
browser journey has been qualified. Next: prove the package import and CSS
scan in a real Sites host.

## Build and test plan

### Requirement coverage

| Requirement | Milestone | Authoritative proof |
| --- | --- | --- |
| R1, R4 | M2, M3 | Commerce contract and Rust client integration; reference recovery evidence |
| R2, R3 | M1, M3 | Sites host build, rendered component behavior, Tailwind output |
| R5 | M1 | SDK skill and package documentation |

### Milestones

- [ ] **M1 — Establish the reusable Satori package boundary**
  - **Entry and dependencies** — Current SDK Commerce clients and Sites frontend-kit runtime are available.
  - **Parallel work and serialization** — Solo; serialize changes to SDK package layout and Sites import wiring.
  - **Build outcome and invariants** — Provide a self-contained component package that accepts the host Satori runtime, plus type surface, theme tokens, import guidance, and the Commerce site integration skill.
  - **Remove or retire** — None.
  - **Test points** — Prove a minimal Satori component imports through the chosen boundary and the host Tailwind scanner retains its static classes.
  - **Exit evidence** — A compiling host-side component example and a recorded decision for local and distributable consumption.

- [ ] **M2 — Deliver the Rust backend and Satori storefront slice**
  - **Entry and dependencies** — M1 complete; existing Merchant Market contract and client methods.
  - **Parallel work and serialization** — Solo; keep backend and UI contract types aligned to the same Commerce fixture.
  - **Build outcome and invariants** — Add listing, cart/checkout, pending/uncertain, and receipt presentation plus a Rust backend example; browser components never receive Merchant credentials.
  - **Remove or retire** — None.
  - **Test points** — Rust Merchant contract checks, host TypeScript/Tailwind build, exact-reference recovery case.
  - **Exit evidence** — Focused package results and a runnable local integration example.

- [ ] **M3 — Integrate and qualify one Sites selling journey**
  - **Entry and dependencies** — M2 complete; configured local HTTPS Site and Commerce test store.
  - **Parallel work and serialization** — Solo; use one isolated store and serialize checkout state changes.
  - **Build outcome and invariants** — Site renders a published Offer, initiates checkout via backend, and presents receipt or recoverable uncertainty with theme customization.
  - **Remove or retire** — None.
  - **Test points** — Browser acceptance against the real local HTTPS app; verify credential non-disclosure and recovery under the original reference.
  - **Exit evidence** — Browser evidence, final documentation, and package distribution decision.

- [ ] **Final integration and acceptance**
  - Verify every requirement, including applicable cross-language or live-service checks.
  - Update affected documentation and produce required handoff artifacts.
  - Resolve required failures and record disposition of Embers.

### Final completion criteria

- Every requirement and milestone exit has current evidence.
- Required integration checks and handoff artifacts are complete.
- Known limitations are recorded and any open follow-up has a live record entry.
