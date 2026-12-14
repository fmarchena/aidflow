import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
const base = process.env.API || "http://localhost:8000/api/aidflow";
async function call(path, data, token) {
  const headers = { Accept: "application/json", Origin: "https://example.org" };
  if (token) headers.Authorization = "Bearer " + token;
  if (data) headers["Content-Type"] = "application/json";
  const r = await fetch(base + "/" + path, {
    method: data ? "POST" : "GET",
    headers,
    body: data ? JSON.stringify(data) : undefined,
    signal: AbortSignal.timeout(12000),
  });
  const result = await r.json().catch(() => null);
  console.log(path, r.status);
  return { status: r.status, data: result };
}
assert.equal((await call("ready")).data, true);
assert.equal((await call("operation")).status, 401);
assert.equal((await call("operation", null, randomUUID())).status, 401);
const { data: s } = await call("operations", { scenario: 0 });
assert.deepEqual(s.plans[0], [250, 10, 140]);
const update = (action, revision, id = randomUUID()) =>
  call("events", { resource: 0, revision, id, action }, s.token);
const ship = () => update({ type: "dispatch" }, 0);
const pair = await Promise.all([ship(), ship()]);
assert.deepEqual(pair.map((i) => i.status).sort(), [200, 409]);
const id = randomUUID();
for (let i = 0; i < 2; i++)
  assert.equal(
    (await update({ type: "donate", amount: 100 }, 1, id)).data.resources[0]
      .stock,
    100,
  );
assert.equal((await update({ type: "donate", amount: 0 }, 2)).status, 422);
for (let i = 0; i < 3; i++)
  assert.equal((await update({ type: "receive", site: i }, 2 + i)).status, 200);
assert.equal((await update({ type: "receive", site: 1 }, 5)).status, 422);
const current = (await call("operation", null, s.token)).data;
assert.deepEqual(current.resources[0].received, [350, 210, 140]);
assert.equal(current.history.length, 5);
assert.equal(
  (await call("operations", { scenario: 0 })).data.history.length,
  0,
);
console.log(
  "OK · isolated sessions, allocation, concurrency, replay, validation and delivery",
);
