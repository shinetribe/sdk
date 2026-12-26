# ShineTribe SDK

The ShineTribe SDK provides backend service clients and reusable Sites
storefront components. Rust is the canonical backend implementation. Go and
TypeScript on Node.js are compatibility targets for backend clients; TypeScript
Satori packages provide browser presentation components.

## Confirm

[Confirm](https://github.com/jkassis/confirm) is ShineTribe's confirmation-as-a-service platform. A requester asks a responder to confirm or deny immutable artifacts under explicit audience, disclosure, evidence, notification, and completion-delivery policies. Confirm manages the responder workflow and produces an immutable, service-attested receipt for a terminal decision.

Confirm is a confirmation service, not an identity or access-management system and not a validator of whether submitted artifacts are true. Requester integrations create signed confirmation requests and verify the resulting confirmation response or receipt; they keep requester private keys on backend servers.

## Components

Each service has its own package under `comps/<language>/<service>/`.

| Language | Confirm | RBAC | Commerce |
| --- | --- | --- | --- |
| [Rust](comps/rust/README.md) | [`confirm-service-sdk`](comps/rust/confirm/README.md) | [`shinetribe-rbac-sdk`](comps/rust/rbac/README.md) | [`shinetribe-commerce-sdk`](comps/rust/commerce/README.md) |
| [Go](comps/golang/README.md) | [`github.com/shinetribe/sdk/comps/golang/confirm`](comps/golang/confirm/README.md) | [`github.com/shinetribe/sdk/comps/golang/rbac`](comps/golang/rbac/README.md) | — |
| [TypeScript](comps/typescript/README.md) | [`@confirm/service-sdk`](comps/typescript/confirm/README.md) | [`@shinetribe/rbac-sdk`](comps/typescript/rbac/README.md) | [`@shinetribe/commerce-sdk`](comps/typescript/commerce/README.md) |

Run `make check` to validate all three components, or `make check-rust`, `make check-go`, or `make check-typescript` to check one.

The Rust [server adapters](comps/rust/auth/README.md) handle Confirm login
completion and RBAC credential redemption and renewal. Applications supply
their own durable login storage and policy mapping.

The Rust [Sites SDK and CLI](comps/rust/sites/README.md) resolve Sites and manage
Git publication jobs through the Sites control plane.

For agent-assisted integration work, see the [use-confirm-sdk skill](.codex/skills/use-confirm-sdk/SKILL.md).

For site-facing Commerce work, use the
[Commerce site integration skill](.codex/skills/commerce-site-integration/SKILL.md).

The backend Commerce clients are in the Rust and TypeScript Commerce packages.
Reusable Satori storefront components are in the TypeScript
[Commerce Satori package](comps/typescript/commerce-satori/README.md).

For Confirm sign-in, use the shared [receipt-ID contract](docs/contracts/confirm.md):
the redirect carries a receipt ID, and the backend fetches the receipt,
decrypts its response for the registered requester key, then verifies the
Confirm-signed JWT. The response token and evidence never belong in the URL.

The RBAC clients submit authenticated messages to `POST /api/v1/msg`, encoding request and
response bodies as base64 JSON. See the
[RBAC message transport contract](docs/contracts/rbac.md),
[integration guide](docs/integrations/rbac/README.md), and
[agent skill](.codex/skills/rbac-integration/SKILL.md).

## Integration and distribution

- Define each [platform contract](docs/contracts/README.md) with the owning service alongside its first Rust implementation. Keep service-private routes out of the SDK surface.
- Use [shared conformance fixtures](test/conformance/README.md) to verify wire behavior across the language-native APIs.
- Add runnable backend integrations under `examples/<language>/` as capabilities land. Validate packages from fresh consumer projects before distribution through each language's native channel.
- Track delivery and the first integration in the [work record](record/README.md).
