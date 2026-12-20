# ShineTribe RBAC SDK for Rust

`shinetribe-rbac-sdk` provides the authenticated RBAC message client. It requires Rust 1.85 or newer. For a local checkout, run `cargo add --path /path/to/sdk/comps/rust/rbac` from the consumer and import the client with `use shinetribe_rbac_sdk::Client;`. Consumers of `shinetribe_sdk::rbac` should switch to the service crate.

Use `AuthorizationClient` for access decisions and `Client` for general RBAC
messages. The [integration guide](../../../docs/integrations/rbac/README.md)
shows the typed authorization call and how the SDK validates the reply.
