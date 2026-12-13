# ShineTribe SDK

The ShineTribe SDK is a multi-language toolkit for backend servers that integrate with the ShineTribe platform. Rust is the canonical backend implementation. Go and TypeScript on Node.js are compatibility targets. The RBAC clients live under the `rbac` prefix within each language component.

## Confirm

[Confirm](https://github.com/jkassis/confirm) is ShineTribe's confirmation-as-a-service platform. A requester asks a responder to confirm or deny immutable artifacts under explicit audience, disclosure, evidence, notification, and completion-delivery policies. Confirm manages the responder workflow and produces an immutable, service-attested receipt for a terminal decision.

Confirm is a confirmation service, not an identity or access-management system and not a validator of whether submitted artifacts are true. Requester integrations create signed confirmation requests and verify the resulting confirmation response or receipt; they keep requester private keys on backend servers.

## Components

| Component | Package | Toolchain |
| --- | --- | --- |
| [Rust](comps/rust/README.md) | `shinetribe-sdk` | Rust 1.85 or newer |
| [Go](comps/golang/README.md) | `github.com/shinetribe/sdk/comps/golang` | Go 1.25.8 or newer |
| [TypeScript](comps/typescript/README.md) | `@shinetribe/sdk` | Node.js 22 or newer |

Run `make check` to validate all three components, or `make check-rust`, `make check-go`, or `make check-typescript` to check one.

Service-specific SDKs live under each language component. Confirm packages are in:

- Rust: `comps/rust/confirm`
- Go: `comps/golang/confirm`
- TypeScript: `comps/typescript/confirm`

For agent-assisted integration work, see the [use-confirm-sdk skill](.codex/skills/use-confirm-sdk/SKILL.md).

The RBAC clients live under the `rbac` prefix within each language component.
They submit authenticated messages to `POST /api/v1/msg`, encoding request and
response bodies as base64 JSON. See the
[RBAC message transport contract](docs/contracts/rbac.md),
[integration guide](docs/integrations/rbac/README.md), and
[agent skill](.codex/skills/rbac-integration/SKILL.md).

## Integration and distribution

- Define each [platform contract](docs/contracts/README.md) with the owning service alongside its first Rust implementation. Keep service-private routes out of the SDK surface.
- Use [shared conformance fixtures](test/conformance/README.md) to verify wire behavior across the language-native APIs.
- Add runnable backend integrations under `examples/<language>/` as capabilities land. Validate packages from fresh consumer projects before distribution through each language's native channel.
- Track delivery and the first integration in the [work record](record/README.md).
