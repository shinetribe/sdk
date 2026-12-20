# Integrating with RBAC

## What RBAC does

RBAC is the platform's authorization policy control plane. It owns domains,
actors, groups, resources, rules, roles, bindings, policy versions, and audit
events. A domain is the namespace and isolation boundary for an application or
product area. RBAC answers whether a subject may perform an action on a
resource within that domain.

The identity provider authenticates people, services, and agents. RBAC consumes
that verified identity; it does not own passwords, MFA, or canonical identity
creation. The relying application still enforces authorization where it
protects its resources. It can use a current policy snapshot for normal checks
and call RBAC centrally for sensitive or permitted fallback checks.

Authorization denies by default. A decision depends on the current active
binding, role rules, resource scope, and matching deny rules. A valid identity
or session does not itself grant access. RBAC sessions are identity-only, so
role grants and revocations take effect without refreshing role claims.

## Identity and authority

Subjects are opaque principals within a domain. Use the subject projection
defined by the application/service contract. `rbac:user:<id>` identifies an
RBAC control-plane user; an application domain such as Pay uses its own human
and automation subjects. Do not use the RBAC control-plane identity as a
universal product identity.

Derive the acting user or service from verified authentication. Do not trust a
caller-supplied actor field as proof of identity. A bearer credential
authenticates a provisioned service subject; roles and resource-scoped
bindings determine what that subject may do. Never deploy a human owner token
or grant a workload `domain-owner` for convenience.

Before integrating a protected operation, identify its domain, authenticated
subjects, resource hierarchy and stable IDs, precise actions, and roles and
bindings. Separate runtime authorization from policy provisioning when both
are needed. Give each identity only the checks or reconciliation mutations it
requires.

## Message transport

The [Rust](../../../comps/rust/rbac/README.md), [Go](../../../comps/golang/rbac/README.md),
and [TypeScript](../../../comps/typescript/rbac/README.md) clients call `POST /api/v1/msg` with an RBAC app JWT in
`Authorization: Bearer`. Each request envelope contains a client-generated
message ID, sender metadata, destination `rbac-api`, a canonical `rbac.*`
message type, and a base64-encoded JSON body. The server returns a
`<request-type>.ok` envelope with a base64 JSON body and assigns the response
message ID.

The transport clients do not retry automatically. Retry only operations whose
service contract defines safe idempotency. The clients do not infer identities
or make policy decisions. Read the
[RBAC message transport contract](../../contracts/rbac.md) and the canonical
[RBAC service specification](https://github.com/jkassis/rbac/blob/main/docs/specs/architecture/README.md)
for message types and authorization behavior.

### Rust

```rust,ignore
use shinetribe_rbac_sdk::{AuthorizationClient, AuthorizationRequest, Decision};

let client = AuthorizationClient::new("https://rbac.example", sender_id, bearer_token)?;
let result = client.authorize(request_id, AuthorizationRequest {
    domain_id: "pay",
    subject_id: verified_subject,
    action: "workspace.read",
    resource_id: workspace_id,
}).await?;
let allowed = result.decision == Decision::Allow;
```

### Go

```go
client, err := rbac.NewAuthorizationClient("https://rbac.example", senderID, bearerToken)
if err != nil {
    return err
}
result, err := client.Authorize(ctx, requestID, rbac.AuthorizationRequest{
    DomainID: "pay", SubjectID: verifiedSubject,
    Action: "workspace.read", ResourceID: workspaceID,
})
allowed := err == nil && result.Decision == rbac.Allow
```

Import the package as `github.com/shinetribe/sdk/comps/golang/rbac`.

### TypeScript

```ts
import { AuthorizationClient } from "@shinetribe/rbac-sdk";

const client = new AuthorizationClient({ origin: "https://rbac.example", senderId, bearerToken });
const result = await client.authorize(requestId, {
  domainId: "pay", subjectId: verifiedSubject,
  action: "workspace.read", resourceId: workspaceId,
});
const allowed = result.decision === "allow";
```

## Enforce decisions safely

- Use a policy snapshot scoped to one domain for normal local checks. Track its
  policy version and refresh it after policy changes.
- If a snapshot is absent, expired, invalid, or cannot be evaluated, deny or
  use an explicitly permitted central fallback. Never fail open.
- Use central `rbac.authorize` for sensitive checks and where local fallback
  is unavailable and permitted.
- Treat entitlements as discovery snapshots, not continuing grants. Recheck
  the protected operation authoritatively.
- Treat RBAC errors and service unavailability as check failures; do not
  translate them into allow.

## Delegation

Delegation creates a grant and needs stronger checks than ordinary access.
Follow the service's
[Delegation and Application Actors contract](https://github.com/jkassis/rbac/blob/main/docs/specs/architecture/02-DELEGATION-AND-APPLICATION-ACTORS.md):
verify the target-domain assertion, require the explicit delegate action, use
an explicitly delegable role, and prove the delegator holds every capability
in the requested scope and expiry window. Preview before apply, submit the
exact preview policy version, and revoke through RBAC. Never delegate deny
rules or infer delegation authority from a read permission.

## Integration review

Verify an intended allow and nearby denies for each service identity. Check
wrong domain and subject, scope boundaries, deny precedence, expiry, revocation,
and RBAC-unavailable behavior. Confirm runtime identities cannot provision
policy and provisioners cannot act outside their domain and resource scope.
For service credentials, rotation, and provisioning, follow the
[service identities decision](https://github.com/jkassis/rbac/blob/main/docs/decisions/SERVICE-IDENTITIES-AND-ENTITLEMENTS.md).

The reusable agent workflow is in
[`use-rbac-integration` skill](../../../.codex/skills/rbac-integration/SKILL.md).
