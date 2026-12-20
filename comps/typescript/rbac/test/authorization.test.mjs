import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { AuthorizationClient, decodeBody, ProtocolError, ServiceError } from "../dist/index.js";

const fixture = JSON.parse(readFileSync(
  new URL("../../../../test/conformance/rbac-authorization.json", import.meta.url),
  "utf8",
));

function authorize(envelopePatch = {}, bodyPatch = {}, status = 200) {
  const client = new AuthorizationClient({
    origin: "https://rbac.example",
    senderId: fixture.senderId,
    bearerToken: "fixture",
    fetch: async (endpoint, init) => {
      assert.equal(endpoint, "https://rbac.example/api/v1/msg");
      assert.equal(init.method, "POST");
      assert.equal(init.redirect, "manual");
      assert.equal(init.headers.Authorization, "Bearer fixture");
      assert.equal(init.headers["Cache-Control"], "no-store");
      const message = JSON.parse(init.body);
      assert.equal(message.id, fixture.requestId);
      assert.equal(message.from_id, fixture.senderId);
      assert.equal(message.type_, "rbac.authorize");
      assert.deepEqual(decodeBody(message), fixture.request);
      return {
        ok: status === 200,
        status,
        text: async () => JSON.stringify({
          ...fixture.envelope,
          ...envelopePatch,
          body: Buffer.from(JSON.stringify({ ...fixture.response, ...bodyPatch })).toString("base64"),
        }),
      };
    },
  });
  return client.authorize(fixture.requestId, fixture.request);
}

test("accepts bound v1 allow and deny decisions", async () => {
  assert.deepEqual(await authorize(), { decision: "allow", policyVersion: "policy-2" });
  assert.equal((await authorize({}, { decision: "deny" })).decision, "deny");
});

test("rejects mismatched or unknown v1 replies", async () => {
  for (const patch of fixture.invalidEnvelopes) await assert.rejects(authorize(patch), ProtocolError);
  for (const patch of fixture.invalidResponses) await assert.rejects(authorize({}, patch), ProtocolError);
  await assert.rejects(authorize({}, {}, 307), ServiceError);
  await assert.rejects(authorize({}, {}, 503), ServiceError);
});
