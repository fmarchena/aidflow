// Public, fictional drill only. No Field access or real donors.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
const root = process.env.API ?? "http://localhost:8000/api/aidflow";
let token, live;
async function call(endpoint, payload) {
  if (root.startsWith("https:")) await new Promise((r) => setTimeout(r, 220));
  const response = await fetch(root + endpoint, {
    method: payload ? "POST" : "GET",
    headers: {
      "Content-Type": "application/json",
      Accept: "application/json",
      ...(token ? { Authorization: "Bearer " + token } : {}),
    },
    body: payload ? JSON.stringify(payload) : undefined,
    redirect: "error",
    signal: AbortSignal.timeout(12000),
  });
  assert.equal(response.status, 200, endpoint);
  return response.json();
}
async function act(action, problem = null, id = randomUUID()) {
  const previous = live.revision,
    event = { id, revision: previous, action };
  const result = await call("/strategy/events", event);
  assert.equal(
    result.problem,
    problem,
    action.type + " " + String(result.problem),
  );
  assert.equal(result.live.revision, previous + Number(!problem));
  live = result.live;
  return event;
}
const aid = (action, problem) =>
  act({ type: "international", action }, problem);
const inventory = () =>
  live.bases[0].lots.reduce((n, l) => n + (l.item === 0 ? l.qty : 0), 0);
token = (await call("/operations", { scenario: 4 })).token;
live = await call("/strategy");
const origin = inventory();
const setup = {
  type: "open",
  place: 1159150849,
  item: 0,
  qty: 120,
  kits: 4,
  aid: 2,
  extra: 40,
  after: 6,
  hours: 24,
};
await aid(setup);
const to = live.corridor.site;
assert.equal(live.bases[to].name, "San José");
await aid(setup, "duplicate");
const order = {
  from: 0,
  to,
  vehicle: 6,
  driver: 6,
  medic: 9,
  item: 0,
  qty: 60,
};
const fly = () => call("/strategy/quote", order);
assert.equal((await fly()).problem, "clearance");
await act({ type: "dispatch", order }, "clearance");
const offer = {
  type: "offer",
  base: 0,
  lot: { qty: 30, item: 0, expires: null },
  after: 2,
  unit_cents: 75,
};
await aid(offer);
assert.equal(inventory(), origin);
await aid({ ...offer, lot: { ...offer.lot, qty: 100 } }, "offer_limit");
const receipt = {
  type: "receive",
  id: 0,
  qty: 24,
  inspected: true,
  cold: false,
};
await aid(receipt, "await_inspection");
await act({ type: "next" });
await aid({ ...receipt, inspected: false }, "await_inspection");
const e = await aid(receipt);
assert.equal(inventory(), origin + 24);
assert.equal((await call("/strategy/events", e)).live.revision, live.revision);
await aid(receipt, "receipt");
assert.equal(inventory(), origin + 24);
// Credited units still at the hub count against the fundraising target.
await aid({ ...offer, lot: { ...offer.lot, qty: 97 } }, "offer_limit");
const checks = {
  accepted: true,
  entry: true,
  manifest: true,
  health: false,
  minutes: 0,
  fee: 0,
};
await aid({ type: "clearance", checks });
const normal = (await fly()).quote;
assert(normal);
const kits = {
  ...order,
  item: live.items.findIndex((i) => i.name === "Botiquines"),
  qty: 1,
};
assert.equal((await call("/strategy/quote", kits)).problem, "sanitary");
await aid({
  type: "clearance",
  checks: { ...checks, minutes: 45, fee: 50, health: true },
});
assert((await call("/strategy/quote", kits)).quote);
const q = (await fly()).quote;
assert.equal(q.cost - normal.cost, 5000);
assert.equal(q.arrive - normal.arrive, 2700);
assert.equal(q.depart - normal.depart, 2700);
await act({ type: "dispatch", order });
// The 24 credited units may be on the 60-unit flight. Do not deduct both.
await aid({ ...offer, lot: { ...offer.lot, qty: 60 }, after: 0 });
const edit = { type: "set_need", base: to, item: 0, qty: 59, aid: 2 };
await act(edit, "committed");
await act({ ...edit, qty: 120, aid: 0 }, "committed");
await act({ ...edit, qty: 110 });
await aid({ ...receipt, id: 1, qty: 60 }, "offer_limit");
await aid({ ...receipt, id: 1, qty: 0 });
await act({ type: "advance", minutes: 22 * 60 });
assert.deepEqual(live.corridor.result, [60, 150, 1, 2]);
assert.equal(live.bases[to].served[0], 60);
await act({ ...edit, qty: 180 });
assert.deepEqual((await call("/strategy")).corridor.result, [60, 150, 1, 2]);
console.log(
  "PASS Panama to Costa Rica · " +
    q.km +
    " km outbound · +45 minutes · USD 50 handling · 24/30 credited · 60/150 L and 1/2 first aid calls at the deadline",
);
