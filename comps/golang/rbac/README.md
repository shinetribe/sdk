# ShineTribe RBAC SDK for Go

Import `github.com/shinetribe/sdk/comps/golang/rbac` with Go 1.25.8 or newer. The module can be used from a local checkout by adding a `replace` directive for that path pointing to `comps/golang/rbac`. A tagged release uses `comps/golang/rbac/vX.Y.Z`.

If upgrading from a revision where the parent module provided RBAC, keep the same Go import and change the dependency in `go.mod` from `github.com/shinetribe/sdk/comps/golang` to the RBAC module at the same time. Keeping both an old parent version that contains RBAC and the new module in the dependency graph produces an ambiguous import. Update any transitive dependencies that still select such a parent version.

See the [RBAC integration guide](../../../docs/integrations/rbac/README.md) for client usage.
