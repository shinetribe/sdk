# ShineTribe SDK for Rust

This crate is the canonical backend SDK. It builds with Rust 1.85 or newer.
Service-specific APIs live under their service module; see
[`rbac`](src/rbac/mod.rs) for the authenticated RBAC message client.

From the repository root, run `cargo test -p shinetribe-sdk --locked` to check the crate. A local consumer can add it with `cargo add --path /path/to/sdk/comps/rust` and import it as `shinetribe_sdk`.
