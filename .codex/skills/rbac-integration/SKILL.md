---
name: rbac-integration
description: Integrate an application or service with RBAC using the ShineTribe SDK, including domain subjects, policy checks, service identities, and delegation.
---

# RBAC Integration

Use this skill when an application needs to call RBAC, model its domain policy,
or enforce RBAC decisions. It does not apply to unrelated identity-provider
work or general account administration.

## Read the contracts

- Read the SDK's
  [RBAC integration guide](../../../docs/integrations/rbac/README.md) and
  [message transport contract](../../../docs/contracts/rbac.md).
- Follow the canonical
  [RBAC service specification](https://github.com/jkassis/rbac/blob/main/docs/specs/architecture/README.md)
  for message names, subject projections, and authorization semantics.
- For automation delegation, read
  [Delegation and Application Actors](https://github.com/jkassis/rbac/blob/main/docs/specs/architecture/02-DELEGATION-AND-APPLICATION-ACTORS.md).

## Integration rules

- Identify the owning domain, authenticated subject projection, actions,
  resources, roles, and resource-scoped bindings before changing code.
- Derive actor identity from verified credentials. Treat message/body subject
  fields as requested targets, never as proof of the caller's identity.
- Use the typed `AuthorizationClient` for `rbac.authorize`. It checks the
  reply against the operation and returns a typed decision. The client
  requires the direct HTTPS path described in the message contract.
- Use the message clients in `comps/rust/rbac`, `comps/golang/rbac`, or
  `comps/typescript/rbac` for other canonical `rbac.*` operations. Keep
  RBAC storage behind the service.
- Enforce deny-by-default. Local snapshots must be domain-scoped and current;
  missing or invalid policy fails closed. Entitlements are for discovery, not
  standing authorization.
- Separate runtime and provisioning identities when both are needed. A
  credential authenticates a subject; policy bindings grant authority.
- Do not retry unless the operation contract defines idempotent retry behavior.
  For delegation, require explicit delegation authority, preview/apply with
  the current policy version, and revoke through RBAC.
- Review an intended allow and adjacent denies, domain/resource scope, expiry,
  revocation, and RBAC-unavailable behavior.

Keep application action/resource vocabulary in the application contract and
RBAC policy. Do not expand the service into a general IAM or directory system.
