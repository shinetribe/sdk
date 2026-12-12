# ShineTribe SDK

The ShineTribe SDK is a multi-language toolkit for backend servers that integrate with the ShineTribe platform. Rust is the canonical backend implementation. Go and TypeScript on Node.js are compatibility targets. The package scaffolds build locally and will gain platform capabilities as their contracts are defined.

## Components

| Component | Package | Toolchain |
| --- | --- | --- |
| [Rust](comps/rust/README.md) | `shinetribe-sdk` | Rust 1.85 or newer |
| [Go](comps/golang/README.md) | `github.com/shinetribe/sdk/comps/golang` | Go 1.25.8 or newer |
| [TypeScript](comps/typescript/README.md) | `@shinetribe/sdk` | Node.js 22 or newer |

Run `make check` to validate all three components, or `make check-rust`, `make check-go`, or `make check-typescript` to check one.

## Integration and distribution

- Define each [platform contract](docs/contracts/README.md) with the owning service alongside its first Rust implementation. Keep service-private routes out of the SDK surface.
- Use [shared conformance fixtures](test/conformance/README.md) to verify wire behavior across the language-native APIs.
- Add runnable backend integrations under `examples/<language>/` as capabilities land. Validate packages from fresh consumer projects before distribution through each language's native channel.
- Track delivery and the first integration in the [work record](record/README.md).
