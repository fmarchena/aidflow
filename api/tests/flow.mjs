import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
const base = process.env.API || "http://localhost:8000/api/aidflow";
async function call(path, data, token) {
  // Leave room for other users behind the public demo's rate limit.
  if (base.startsWith("https://"))
    await new Promise((resolve) => setTimeout(resolve, 170));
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
assert.equal(templates.length, 5);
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

// The shelter uses two independent pools. Four volunteers can provide twelve hours.
const shelter = templates[3];
const currentDay = shelter.date;
const verified = await call("preview", shelter);
assert.equal(verified.status, 200);
const { availability } = verified.data;
assert.deepEqual(
  [
    availability[0].usable,
    availability[0].expired,
    availability[0].short_dated,
    availability[0].soon,
    availability[0].undated,
  ],
  [65, 10, 15, 35, 10],
);
assert.equal(availability[1].usable, 12);
assert.equal(
  (await call("preview", { ...shelter, date: "2026-02-29" })).status,
  422,
);
const { data: trial } = await call("simulations", shelter);
let now = trial;
async function perform(resource, action, status = 200) {
  const result = await call(
    "events",
    { resource, revision: now.history.length, id: randomUUID(), action },
    trial.token,
  );
  assert.equal(result.status, status);
  if (status === 200) now = result.data;
}
await perform(
  0,
  {
    type: "dated_donation",
    amount: 10,
    expires: shelter.supplies[0].batches[0].expires,
  },
  422,
);
await perform(0, {
  type: "dated_donation",
  amount: 5,
  expires: shelter.supplies[0].batches[2].expires,
});
await perform(0, { type: "discard_expired" });
assert.equal(now.resources[0].stock, 85);
await perform(0, { type: "dispatch" });
assert.deepEqual(
  now.history.at(-1).picks.map((b) => b.amount),
  [40, 20],
);
assert.equal(now.resources[0].stock, 15);
await perform(1, { type: "dispatch" });
assert.equal(now.resources[1].used_hours, 12);
await perform(1, { type: "advance" }, 422);
for (const i of [0, 1])
  for (let j = 0; j < 3; j++)
    if (now.resources[i].transit[j])
      await perform(i, { type: "receive", site: j });
await perform(1, { type: "dispatch" }, 422);
await perform(0, { type: "advance" });
assert.notEqual(now.day, currentDay);
assert.equal(now.availability[1].usable, 12);
assert.equal(now.availability[0].short_dated, 15);
assert.deepEqual((await call("operation", null, trial.token)).data, now);
console.log(
  "OK · expiry rules, date validation, batch ledger, daily support allocation and day rollover",
);

// Purchasing, separate trip slots, dispatch, incidents and traceable returns.
const network = templates[4];
assert.equal(network.network.routes.length, 3);
const red = (await call("operations", { scenario: 4 })).data;
assert.deepEqual(red.plans[0], [250, 10, 140]);
assert.equal(red.manifests[0].length, 3);
assert(red.manifests[0].every((x) => x.minutes > 0 && x.cents > 0));
let live = red;
const step = async (action, status = 200) => {
  const response = await call(
    "events",
    { id: randomUUID(), revision: live.history.length, resource: 0, action },
    red.token,
  );
  assert.equal(response.status, status);
  if (status === 200) live = response.data;
};
await step({ type: "order", vendor: 0, amount: 10 });
await step({ type: "restock", order: 0 }, 422);
await step({ type: "dispatch" });
await step({ type: "receive", site: 0 }, 422);
await step({ type: "depart" });
await step({ type: "delay", site: 0, minutes: 60 });
await step({ type: "settle", site: 0, delivered: 220, lost: 5 });
assert.equal(live.resources[0].stock, 25);
assert.equal(live.chain.runs[0].legs[0].returned, 25);
await step({ type: "receive", site: 1 });
await step({ type: "receive", site: 2 });
await step({ type: "advance" });
await step({ type: "restock", order: 0 });
assert.equal(live.resources[0].stock, 35);
assert.deepEqual((await call("operation", null, red.token)).data, live);
assert.equal(
  (
    await call("preview", {
      ...network,
      network: { ...network.network, origin: 42 },
    })
  ).status,
  422,
);
console.log(
  "OK · Panama network, budget, inbound, dispatch, delayed and partial deliveries, loss, return, persistence",
);

// Strategy runs on a separate ledger. Keep the clock paused and advance by event.
{
  const created = await call("operations", { scenario: 4 });
  assert.equal(created.status, 200);
  const { token, resources } = created.data;
  assert.equal((await call("strategy")).status, 401);
  const getBoard = async () => {
    const result = await call("strategy", null, token);
    assert.equal(result.status, 200);
    return result.data;
  };
  let board = await getBoard();
  assert.equal(board.revision, 0);
  assert.equal(board.elapsed, 8 * 3600);
  assert.equal(board.rate, 0);
  const stock = (hub) =>
    hub.lots.reduce((n, lot) => n + (lot.item === 0 ? lot.qty : 0), 0);
  const checkWater = () => {
    const stored = board.bases.reduce((n, b) => n + stock(b), 0);
    const delivered = board.bases.reduce((n, b) => n + b.served[0], 0);
    const moving = board.trips
      .filter((t) => !t.done && t.order.item === 0)
      .reduce((n, t) => n + t.order.qty, 0);
    assert.equal(stored + moving + delivered, 400);
  };
  checkWater();
  const hubs = () => board.bases.filter((b) => b.kind === "hub").map(stock);
  assert.deepEqual(hubs(), [225, 75, 100]);
  const estimate = async (order, problem = null) => {
    const result = await call("strategy/quote", order, token);
    assert.equal(result.status, 200);
    assert.equal(result.data.problem, problem);
    if (problem) assert.equal(result.data.quote, null);
    return result.data.quote;
  };
  const event = (action) => ({
    action,
    revision: board.revision,
    id: randomUUID(),
  });
  const send = (e) => call("strategy/events", e, token);
  const accept = (result, problem = null) => {
    assert.equal(result.status, 200);
    assert.equal(result.data.problem, problem);
    assert.equal(result.data.live.revision, board.revision + (problem ? 0 : 1));
    board = result.data.live;
    checkWater();
  };
  const next = async () => accept(await send(event({ type: "next" })));
  const transfer = {
    from: 0,
    to: 1,
    vehicle: 0,
    driver: 0,
    medic: null,
    item: 0,
    qty: 50,
  };
  const delivery = {
    ...transfer,
    from: 1,
    to: 4,
    vehicle: 7,
    driver: 7,
    qty: 90,
  };
  const access = (blocked) =>
    event({ type: "access", base: 1, blocked, strip: true, dock: false });
  accept(await send(access(true)));
  await estimate(transfer, "access");
  const move = { type: "dispatch", order: transfer };
  accept(await send(event(move)), "access");
  assert.equal(board.trips.length, 0);
  assert.equal(board.spent, 0);
  accept(await send(access(false)));

  const plan = await estimate(transfer);
  assert(plan.road && plan.return_road);
  assert(plan.km > 0 && plan.return_km > 0);
  const truck = board.fleet[0];
  assert.equal(plan.cost, (plan.km + plan.return_km) * truck.cents);
  assert.equal(plan.start, board.elapsed);
  assert.equal(plan.depart, plan.start + 300);
  assert.equal(
    plan.arrive,
    plan.depart + Math.ceil((plan.km * 3600) / truck.speed),
  );
  assert.equal(
    plan.back,
    plan.arrive + 600 + Math.ceil((plan.return_km * 3600) / truck.speed),
  );

  // Only one dispatcher can reserve this truck and debit the depot at this revision.
  const attempts = [event(move), event(move)];
  const race = await Promise.all(attempts.map(send));
  assert.deepEqual(race.map((r) => r.status).sort(), [200, 409]);
  const winner = race.findIndex((r) => r.status === 200);
  accept(race[winner]);
  const original = attempts[winner];
  const replay = await send(original);
  assert.equal(replay.status, 200);
  assert.equal(replay.data.problem, null);
  assert.equal(replay.data.live.revision, board.revision);
  assert.deepEqual(replay.data.live.trips, [plan]);
  assert.equal(replay.data.live.spent, plan.cost);
  assert.equal(
    (await send({ ...original, action: { type: "next" } })).status,
    409,
  );
  assert.deepEqual(hubs(), [175, 75, 100]);
  await estimate(delivery, "stock");
  await next();
  assert.equal(board.elapsed, plan.arrive);
  assert(board.trips[0].done);
  assert.deepEqual(hubs(), [175, 125, 100]);
  await estimate(transfer, "busy");
  await next();
  assert.equal(board.elapsed, plan.back);
  assert.deepEqual(hubs(), [175, 125, 100]);

  // Santiago can now forward 90 L to Chitré, more than its initial 75 L.
  const leg = await estimate(delivery);
  accept(await send(event({ type: "dispatch", order: delivery })));
  assert.deepEqual(hubs(), [175, 35, 100]);
  assert.equal(board.bases[4].served[0], 0);
  accept(await send(event({ type: "delay", trip: 1, minutes: 20 })));
  await next();
  assert.equal(board.elapsed, leg.arrive + 1200);
  assert.equal(board.bases[4].served[0], 90);
  await next();
  board = await getBoard();
  assert.equal(board.elapsed, leg.back + 1200);
  assert.equal(board.bases[4].served[0], 90);
  assert.equal(board.spent, plan.cost + leg.cost);
  checkWater();
  const classic = await call("operation", null, token);
  assert.equal(classic.status, 200);
  assert.deepEqual(classic.data.resources, resources);
  assert.equal(classic.data.history.length, 0);
  console.log(
    "OK · strategy routing, closures, depot transfer, replay, delay, delivery, return and isolated stock",
  );
}
