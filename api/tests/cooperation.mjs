import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

// Use an isolated fictional scenario. Credentials never enter the URL or log.
const api = process.env.API || "http://localhost:8000/api/aidflow";
async function call(path, token, body, status = 200) {
  if (api.startsWith("https:"))
    await new Promise((resolve) => setTimeout(resolve, 340));
  const response = await fetch(api + "/" + path, {
    method: body ? "POST" : "GET",
    redirect: "error",
    headers: {
      Accept: "application/json",
      ...(body ? { "Content-Type": "application/json" } : {}),
      ...(token ? { Authorization: "Bearer " + token } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
    signal: AbortSignal.timeout(12000),
  });
  assert.equal(
    response.status,
    status,
    path + " expected " + status + ", got " + response.status,
  );
  return status === 200 ? response.json() : response.body?.cancel();
}
const event = (revision, action) => ({ revision, id: randomUUID(), action });
const session = (token, status) =>
  call("strategy/session", token, null, status);
const send = (token, body, status) =>
  call("strategy/events", token, body, status);
const owner = (await call("operations", null, { scenario: 4 })).token;
const invite = {
  name: "Aula de respuesta",
  region: "Panamá",
  alias: "Equipo Sur",
  role: "coordinator",
};
const invitation = await call("strategy/invite", owner, invite);
const writer = invitation.code;
assert.ok(/^af1-[0-9a-f]{64}-[0-9a-f]{32}$/.test(writer));
const observer = (
  await call("strategy/invite", owner, {
    ...invite,
    alias: "Equipo Norte",
    role: "observer",
  })
).code;
const host = await session(owner);
assert.equal(host.room.members.length, 2);
assert(
  host.room.expires > Date.now() &&
    host.room.expires <= Date.now() + 86400000 + 60000,
);
const guest = await session(writer);
assert.equal(guest.room.role, "coordinator");
assert.equal(guest.room.region, "Panamá");
assert.equal(guest.room.expires, host.room.expires);
assert.equal(guest.room.members.length, 0);
assert.equal((await session(observer)).room.role, "observer");
assert(!JSON.stringify(host).includes(writer));
assert(!JSON.stringify(guest).includes(owner));
assert(!JSON.stringify(host).includes("proof"));
await session(undefined, 401);
await session(writer.slice(0, -1) + (writer.endsWith("0") ? "1" : "0"), 401);
await call("operation", writer, null, 401);
await call("events", writer, event(0, { type: "next" }), 401);
await call("strategy/invite", writer, invite, 403);
await call(
  "strategy/revoke",
  observer,
  { member: host.room.members[0].id },
  403,
);
await call("strategy/invite", owner, { ...invite, role: "owner" }, 422);
await send(observer, event(0, { type: "next" }), 403);
console.log(
  "OK · room expiry, capability isolation, access levels, invalid and missing credentials",
);

const order = {
  from: 0,
  to: 3,
  vehicle: 0,
  driver: 0,
  item: 0,
  qty: 15,
  medic: null,
};
const prediction = await call("strategy/quote", observer, order);
assert.equal(prediction.problem, null);
assert((await call("strategy/advise", writer, order)).evaluated > 0);
assert.equal((await session(owner)).live.revision, 0);
const dispatch = event(0, { type: "dispatch", order });
const dispatched = await send(writer, dispatch);
assert.equal(dispatched.problem, null);
assert.equal(dispatched.live.trips.length, 1);
assert.equal((await send(owner, dispatch)).live.trips.length, 1);
const record = { type: "receipt", trip: 0, received: 15 };
assert.equal((await send(writer, event(1, record))).problem, "receipt");
const arrived = await send(owner, event(1, { type: "advance", minutes: 180 }));
assert.equal(arrived.problem, null);
assert.equal(arrived.live.bases[3].served[0], 15);
assert.equal(
  (await send(writer, event(2, { ...record, received: 16 }))).problem,
  "receipt",
);
const delayed = event(2, record);
const competing = [owner, writer].map((token) =>
  fetch(api + "/strategy/events", {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: "Bearer " + token,
    },
    body: JSON.stringify(event(2, { type: "advance", minutes: 1 })),
    redirect: "error",
    signal: AbortSignal.timeout(12000),
  }),
);
const race = await Promise.all(competing);
assert.deepEqual(race.map((r) => r.status).sort(), [200, 409]);
await Promise.all(race.map((r) => r.body?.cancel()));
await send(writer, delayed, 409);
const rebased = { ...delayed, revision: 3 };
const confirmed = await send(writer, rebased);
assert.equal(confirmed.problem, null);
assert.equal(confirmed.live.trips[0].receipt, 15);
assert.equal(confirmed.room.receipts[0].alias, "Equipo Sur");
assert.equal((await send(writer, rebased)).live.revision, 4);
await send(writer, { ...rebased, action: { type: "next" } }, 409);
assert.equal((await send(owner, event(4, record))).problem, "receipt");
const final = await session(observer);
assert.equal(final.room.receipts.length, 1);
assert.equal(final.live.bases[3].served[0], 15);
assert.equal(final.live.revision, 4);
assert.equal((await call("operation", owner)).resources[0].stock, 400);
console.log(
  "OK · cross-client dispatch, read-only advice, concurrent edits, stale outbox, receipts and replay",
);

const revoke = async (role) => {
  const member = host.room.members.find((m) => m.role === role).id;
  return call("strategy/revoke", owner, { member });
};
assert.equal((await revoke("coordinator")).members.length, 1);
await session(writer, 401);
await send(writer, rebased, 401);
assert.equal((await session(observer)).live.revision, 4);
assert.equal((await revoke("observer")).members.length, 0);
await session(observer, 401);
assert.equal((await session(owner)).live.revision, 4);
console.log("OK · revocation is enforced on both reads and writes");

// A hub can flag a difference before onward dispatch. No stock is invented.
const second = (await call("operations", null, { scenario: 4 })).token;
const transfer = { ...order, to: 1, qty: 50 };
assert.equal(
  (await send(second, event(0, { type: "dispatch", order: transfer }))).problem,
  null,
);
const dropped = await send(second, event(1, { type: "advance", minutes: 300 }));
assert(dropped.live.trips[0].done);
const counted = event(2, { type: "receipt", trip: 0, received: 42 });
for (let i = 0; i < 2; i++) {
  const receipt = await send(second, counted);
  assert.equal(receipt.problem, null);
  assert.equal(receipt.live.trips[0].receipt, 42);
  assert.equal(receipt.live.bases[1].bay.held.find((l) => l.item === 0).qty, 8);
  assert.equal(receipt.room.receipts.length, 1);
}
console.log("OK · hub partial receipt and idempotent lot hold");
