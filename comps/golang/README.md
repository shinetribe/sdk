# ShineTribe SDK for Go

This module provides the Go compatibility package for backend services. It
builds with Go 1.25.8 or newer. Its import path is
`github.com/shinetribe/sdk/comps/golang`, and its package name is `shinetribe`.
The RBAC client is in the nested package
`github.com/shinetribe/sdk/comps/golang/rbac`.

From this directory, run `go test -race ./...` and `go vet ./...`. To try the module from a separate local project, add a `replace` directive for the import path pointing to this directory. A future module release uses the `comps/golang/vX.Y.Z` tag prefix.
