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

const { data: templates } = await call("templates");
assert.equal(templates.length, 3);
const config = templates[0];
config.name = "Prueba de reparto";
config.communities.push({
  name: "Mirador",
  population: 180,
  priority: 5,
  wait_hours: 30,
  accessible: true,
});
for (const r of config.supplies) {
  r.need.push(200);
  r.received.push(0);
}
config.supplies.push({
  name: "Cobijas",
  unit: "piezas",
  grams: 2000,
  stock: 600,
  need: [30, 20, 0, 200],
  received: [2, 0, 0, 0],
});
config.policy = "priority";
config.communities[2].accessible = false;
config.vehicles = [{ name: "Ruta 1", kg: 101, trips: 2, active: true }];
config.reserve = 20;
const preview = (await call("preview", config)).data;
assert.equal(preview.token, undefined);
assert.equal(preview.capacity.limit, 202);
assert.equal(preview.plans[3][2], 0);
assert.equal(
  preview.plans[3].reduce((a, b) => a + b),
  100,
);
assert.equal((await call("preview", { ...config, reserve: 105 })).status, 422);
assert.equal(
  (
    await call("preview", {
      ...config,
      communities: config.communities.slice(1),
    })
  ).status,
  422,
);
assert.equal(
  (
    await call("preview", {
      ...config,
      communities: config.communities.map((c) => ({ ...c, name: "X" })),
    })
  ).status,
  422,
);
const run = (await call("simulations", config)).data;
assert.deepEqual(run.plans, preview.plans);
const dispatch = {
  action: { type: "dispatch" },
  id: randomUUID(),
  revision: 0,
  resource: 3,
};
assert.equal((await call("events", dispatch, run.token)).status, 200);
const persisted = (await call("operation", null, run.token)).data;
assert.deepEqual(persisted.config, config);
assert.deepEqual(persisted.resources[3].transit, preview.plans[3]);
assert.equal(
  (
    await call(
      "events",
      { ...dispatch, revision: 1, id: randomUUID(), resource: 0 },
      run.token,
    )
  ).status,
  422,
);
console.log(
  "OK · custom catalogs, logistics, preview parity, saved configuration, validation and shared fleet",
);
