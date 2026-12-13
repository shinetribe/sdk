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
