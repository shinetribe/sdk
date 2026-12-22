# Tasks — 2026-Q4

## Platform integration

- [x] Define the first backend integration contract with RBAC: authenticated message transport, consumer flow, credentials, and failures.

## SDK packages

- [x] Add the [Rust Sites SDK and CLI](../../comps/rust/sites/README.md) for device sign-in and Git publication. The locked Rust workspace passed 43 tests, including publication request and Studio response contract coverage.
- [x] Recover Market operator writes after HTTP timeouts or throttling using [the existing bounded readback or exact replay](../../docs/contracts/commerce.md#private-market-operators).
- [~] Qualify the [shared Rust server adapters](../../comps/rust/auth/README.md) at one SDK pin. Preserve independent Confirm and RBAC builds and confirm application provisioning, live baselines, and release qualification with the shared-auth Team.
- [x] Scaffold the canonical Rust crate and the Go and TypeScript compatibility packages. `make check` passed, and separate consumers imported the packaged Rust crate, local Go module, and npm tarball.
- [x] Document Confirm and add the `use-confirm-sdk` agent skill for backend integrations. See [SDK overview](../../README.md) and [skill](../../.codex/skills/use-confirm-sdk/SKILL.md).
- [x] Implement RBAC message clients; add the integration guide under `docs/` and the agent skill under `.codex/skills/`.
- [x] Extract the RBAC clients into service packages beside Confirm. `make check` passed for all three languages, Cargo verified the RBAC crate, and independent consumers imported the Go module and both npm tarballs.
- [~] Align Confirm receipt models with `encryptedResponses` and provide the shared receipt decryption and JWT verification flow across SDK languages.
- [ ] Update the [RBAC integration skill](../../.codex/skills/rbac-integration/SKILL.md) to point to the new service directories. The file editor denied writes to `.codex/skills/`. The [integration guide](../../docs/integrations/rbac/README.md) has the current package paths.

## Conformance and distribution

- _No one-off tasks yet._
