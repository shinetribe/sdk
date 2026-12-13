# ShineTribe RBAC SDK for TypeScript

`@shinetribe/rbac-sdk` provides the authenticated RBAC message client for Node.js 22 or newer. Use ESM with `import { Client, createMessage } from "@shinetribe/rbac-sdk"`. To keep an existing `rbac.Client` call site, switch the import to `import * as rbac from "@shinetribe/rbac-sdk"`.

To use a local checkout from a separate project, run `npm ci` and `npm pack` in this directory, then install the resulting tarball in the consumer. See the [RBAC integration guide](../../../docs/integrations/rbac/README.md) for client usage.
