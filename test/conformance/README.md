# Cross-language conformance

Add fixtures here as each [platform contract](../../docs/contracts/README.md) lands. Use language-neutral inputs and expected wire outcomes that Rust, Go, and TypeScript can read without sharing implementation code.

Derive expected outcomes from the documented contract. Include a successful exchange and relevant failure cases for each operation. A compatibility package may use its own types and error handling while preserving the observable behavior the contract defines.

`rbac-message.json` fixes the shared envelope and base64 JSON body example for
the initial RBAC message transport contract.
