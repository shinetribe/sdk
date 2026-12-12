# ShineTribe SDK

The ShineTribe SDK is a multi-language toolkit for backend servers that integrate with the ShineTribe platform. This repository owns the language packages, shared integration fixtures, and cross-language conformance tests. It is in setup and has no installable packages yet.

## Repository layout

Create these directories as their first deliverables land.

| Path | Purpose |
| --- | --- |
| `comps/<language>/` | Language-native SDK source, package metadata, build instructions, and unit tests. |
| `docs/` | Integration guides, supported platform capabilities, and SDK compatibility policy. |
| `test/conformance/` | Shared fixtures and expected outcomes for testing the same platform behavior in every supported language. |
| `examples/<language>/` | Runnable backend examples using the packaged SDK. |
| [`record/`](record/README.md) | Roadmap, work state, and delivery history. |

## Integration and distribution

- Start each SDK capability from a versioned contract owned by the platform service. Confirm the supported operations and credential flow with that service before adding a client. Keep service-private routes out of the SDK surface.
- Give each language an idiomatic API and native package layout. Use shared fixtures to verify agreement on protocol behavior, including failures the chosen contract defines.
- For each supported language, prove that a fresh backend project can install the built package and complete a documented integration. Publish through that language's native distribution channel once package ownership and compatibility policy are established.

Rust, Go, and TypeScript on Node.js are initial language candidates based on the TRX repository layout. The first supported language and integration will follow the contract and consumer inventory in the [work record](record/2026-Q4/TASKS.md).
