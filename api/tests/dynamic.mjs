import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
const api = process.env.API || "http://localhost:8000/api/aidflow";
let key, s;
async function call(path, body) {
  if (api.startsWith("https:"))
    await new Promise((resolve) => setTimeout(resolve, 340));
  const res = await fetch(api + "/" + path, {
    method: body ? "POST" : "GET",
    headers: {
      "Content-Type": "application/json",
      ...(key ? { Authorization: "Bearer " + key } : {}),
    },
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(12000),
  });
  assert.equal(res.status, 200, path);
  return res.json();
}
async function start() {
  key = undefined;
  key = (await call("operations", { scenario: 4 })).token;
  s = await call("strategy");
}
async function act(action) {
  const result = await call("strategy/events", {
    id: randomUUID(),
    revision: s.revision,
    action,
  });
  assert.equal(result.problem, null, action.type);
  s = result.live;
}
const first = {
  from: 0,
  to: 1,
  vehicle: 0,
  driver: 0,
  item: 0,
  medic: null,
  qty: 50,
};
const second = { ...first, from: 1, to: 4, vehicle: 7, driver: 7 };
const water = (i) =>
  s.bases[i].lots.filter((l) => !l.item).reduce((a, b) => a + b.qty, 0);
await start();
await act({
  type: "hazard",
  kind: "bridge",
  via: 0,
  base: 1,
  severity: 3,
  hours: 8,
  after: 15,
});
const projection = await call("strategy/advise", first);
const truck = projection.options.find((p) => p.order.vehicle === 0);
assert.equal(truck.km, 261);
assert.ok(truck.eta < truck.adverse_eta);
assert.equal((await call("strategy")).spent, 0);
await act({ type: "relay", first, second });
assert.equal(s.trips[0].km, 250);
await act({ type: "next" });
assert.equal(s.trips[0].km, 261);
assert.equal(s.trips[0].motion.detour, true);
assert.equal(s.bulletins.at(-1).code, "reroute");
await act({ type: "advance", minutes: 1440 });
assert.equal(s.links[0].outcome, "sent");
assert.equal(s.trips[1].done, true);
assert.equal(water(1), 75);
assert.equal(s.bases[4].served[0], 50);
assert.equal(s.hazards[0].stage, 3);
console.log(
  "OK · forecast, incident, reroute, onward transfer and community delivery",
);
await start();
await act({ type: "bay", base: 0, minutes: 10, slots: 1 });
await act({ type: "dispatch", order: first });
const car = { ...first, vehicle: 1, driver: 1, to: 3 };
assert.equal((await call("strategy/quote", car)).quote.queue, 600);
await act({ type: "next" });
await act({ type: "receipt", trip: 0, received: 42 });
assert.equal(s.bases[1].bay.held[0].qty, 8);
assert.equal(water(1), 125);
await act({
  type: "inspect",
  base: 1,
  item: 0,
  expires: s.bases[1].bay.held[0].expires,
  qty: 0,
});
assert.equal(s.bases[1].bay.held.length, 0);
console.log("OK · queue, partial receipt and lot release");
await start();
const care = (action) => act({ type: "care", action });
await care({
  type: "ambulance",
  base: 0,
  site: 3,
  vehicle: 5,
  driver: 0,
  medic: 9,
});
await care({ type: "outage", base: 0, hours: 6 });
await act({ type: "advance", minutes: 360 });
assert.equal(s.care.centers[0].occupied, 1);
assert.equal(s.care.centers[0].loss.at(-1), 24);
await act({ type: "director", count: 4, seed: 1357 });
await act({ type: "advance", minutes: 1440 });
assert.equal(s.hazards.length, 4);
assert.equal(s.director, null);
console.log("OK · ambulance, admission, spoilage and evolving exercise");
