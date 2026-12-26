# ShineTribe SDK for TypeScript

Each service has its own npm package for backend servers.

- [Confirm](confirm/README.md)
- [RBAC](rbac/README.md)
- [Commerce](commerce/README.md)

Run `make check-typescript` from the repository root to check the packages.

The [Commerce Satori components](commerce-satori/README.md) are a separate
browser presentation package for Sites. They accept host-provided data and
callbacks; Commerce requests still belong on trusted backends.
