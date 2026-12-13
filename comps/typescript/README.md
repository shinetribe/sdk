# ShineTribe SDK for TypeScript

`@shinetribe/sdk` is an ESM package for backend servers running Node.js 22 or newer. Its runtime entry point and TypeScript declarations are built from `src/index.ts`.

The RBAC message client is exported as the `rbac` namespace:
`import { rbac } from "@shinetribe/sdk"`.

From this directory, run `npm ci` and `npm run check`. To try it from another project, run `npm pack --pack-destination /path/to/consumer` here, then install the resulting tarball from the consumer. Platform capabilities will follow the documented contracts and the Rust SDK.
