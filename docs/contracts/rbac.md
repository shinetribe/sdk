# RBAC message transport

## Owner and consumer

The RBAC service owns this wire contract. Backend applications use the SDK to
send authenticated RBAC domain, policy, authorization, and audit messages.
The canonical service specification is
[`docs/specs/architecture/README.md`](https://github.com/jkassis/rbac/blob/main/docs/specs/architecture/README.md)
in the RBAC repository.

## Request

Send `POST /api/v1/msg` with `Authorization: Bearer <RBAC app JWT>` and
`Content-Type: application/json`. The envelope is:

```json
{
  "id": "client-generated-id",
  "from_id": "user:alice",
  "to_ids": ["rbac-api"],
  "type_": "rbac.domain.claim",
  "version": 1,
  "body": "eyJuYW1lIjoiZGVtbyJ9"
}
```

`body` is the standard base64 encoding of the UTF-8 JSON request body. The
caller supplies a unique request ID and authenticated sender identifier.
RBAC validates the bearer token and authorization for each operation.

## Response and failures

A successful response is the same envelope shape, with `type_` suffixed by
`.ok` and a base64 JSON body. The server assigns a response message ID, so
clients validate the response type rather than expecting the request ID to be
repeated. SDKs reject malformed envelopes/bodies. Non-2xx responses are
returned as service errors with their HTTP status and response text. Network
and cancellation errors remain transport errors.

The transport does not retry requests automatically. Callers may safely retry
only when the message operation's own contract defines idempotent behavior.
The SDK does not infer or alter authorization identities.

## Authorize one operation

Use `AuthorizationClient` with an RBAC HTTPS origin, the provisioned sender
ID, and an RBAC app JWT. The caller supplies a unique message ID and derives
`domainId`, `subjectId`, `action`, and `resourceId` on the server. The receiver
derives the actor from verified authentication, checks the actor's
`access.check` in the requested domain over the requested resource, and then
evaluates the subject and action in the same domain.

The v1 reply uses a fresh response ID and carries no original request ID or
domain echo. If a response includes a domain, it must match the request.
The direct authenticated HTTPS POST binds the reply to the call
whose body contained the domain. Keep this exchange on the trusted RBAC path
without intermediary response reuse. The typed clients disable redirects and
send `Cache-Control: no-store`. They require a v1 `rbac.authorize.ok` reply from
`rbac-api` addressed to the calling sender, exact subject/action/resource
echoes, a nonempty policy version, and a recognized `allow` or `deny`.
An application may enforce access only on `allow`. Denial stays distinct from
credential, service, protocol, and transport failures. The typed client
accepts an issued JWT. Credential redemption and renewal remain with the caller.

The shared [authorization fixture](../../test/conformance/rbac-authorization.json)
covers a v1 response and mismatches the clients must reject.
