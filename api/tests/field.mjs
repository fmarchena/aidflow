// Destructive test data is confined to a disposable instance on localhost.
import assert from "node:assert/strict";
import { randomBytes, randomUUID } from "node:crypto";
const api = process.env.API;
const key = process.env.FIELD_TOKEN;
assert(
  key && ["localhost", "127.0.0.1", "[::1]"].includes(new URL(api).hostname),
);
async function call(path, token, body, expected = 200) {
  const res = await fetch(api + path, {
    method: body ? "POST" : "GET",
    headers: {
      Accept: "application/json",
      "Content-Type": "application/json",
      Authorization: "Bearer " + token,
    },
    body: body ? JSON.stringify(body) : undefined,
    redirect: "error",
  });
  assert.equal(res.status, expected, path + " HTTP " + res.status);
  if (expected === 200) return res.json();
  await res.body?.cancel();
}
async function user(role) {
  const username = "demo." + randomBytes(6).toString("hex");
  const { user, temporary_password } = await call("/auth/create", key, {
    username,
    role,
  });
  await call("/auth/activate", key, { id: user.id, revision: 0 });
  const r = await call("/auth/login", "", {
    username,
    password: temporary_password,
  });
  const { token } = await call("/auth/password", r.token, {
    current_password: temporary_password,
    password: randomBytes(20).toString("hex"),
  });
  return { ...user, token };
}
const op = randomUUID(),
  manager = await user("manager"),
  watch = await user("observer"),
  driver = await user("driver"),
  other = await user("driver"),
  dispatcher = await user("dispatcher"),
  wh = await user("warehouse");
const account = manager.token;
await call("/field/create", driver.token, { op, title: "Field" }, 403);
let board = await call("/field/create", account, { op, title: "Campo QA" });
assert.deepEqual(board.board.lots, []);
await call("/field/show", watch.token, { op }, 404);
const act = async (
  action,
  token = account,
  expected = 200,
  nonce = randomUUID(),
) => {
  const result = await call(
    "/field/change",
    token,
    { op, nonce, revision: board.revision, action },
    expected,
  );
  if (result) board = result;
};
for (const { id } of [watch, driver, other, dispatcher, wh])
  await act({ type: "member", add: true, id });
const from = randomUUID(),
  to = randomUUID(),
  vehicle = randomUUID();
for (const [id, name, place, hub] of [
  [from, "A", 1159150667, true],
  [to, "B", 1159136879, false],
]) {
  await act({ type: "point", node: { id, name, place, hub } });
}
const road = {
  op,
  id: randomUUID(),
  place: 1159150667,
  duration: 30,
  minutes: 24,
  closed: false,
};
const review = { op, id: road.id, publish: true };
const external = async () =>
  (await call("/signals", "")).rows.filter((x) => x.source === "community");
await call("/road/report", other.token, { ...road, op: randomUUID() }, 403);
await call("/road/report", watch.token, road, 403);
await call("/road/report", driver.token, { ...road, place: 22 }, 409);
await call("/road/report", driver.token, { ...road, minutes: -1 }, 422);
await call("/road/report", driver.token, { ...road, lat: 8.98 }, 422);
await call("/road/report", driver.token, road);
await call("/road/report", driver.token, { ...road, id: randomUUID() }, 409);
assert.equal((await external()).length, 0);
assert.equal(
  (await call("/road/list", dispatcher.token, { op }))[0].approved,
  false,
);
await call("/road/moderate", driver.token, review, 403);
await call("/road/moderate", account, review);
const pub = await external();
assert.equal(pub.length, 1);
assert.deepEqual(Object.keys(pub[0].data).sort(), [
  "at",
  "closed",
  "minutes",
  "place",
]);
assert.equal(pub[0].data.minutes, 24);
assert.equal(pub[0].key, String(road.place));
await call("/road/moderate", dispatcher.token, review, 409);
await call("/road/moderate", driver.token, { ...review, publish: false });
assert.equal((await external()).length, 0);
const mine = { ...road, id: randomUUID(), closed: true, minutes: 0 };
await call("/road/report", dispatcher.token, mine);
await call(
  "/road/moderate",
  dispatcher.token,
  { op, id: mine.id, publish: true },
  409,
);
await call("/road/moderate", account, { op, id: mine.id, publish: true });
assert((await external())[0].data.closed);
await call("/road/moderate", account, { op, id: mine.id, publish: false });
console.log(
  "PASS moderated roadway observations, public projection, withdrawal and denial of self-approval",
);
await act(
  {
    type: "vehicle",
    vehicle: {
      id: vehicle,
      name: "Camion QA",
      kind: "truck",
      capacity: 100,
      cold: false,
    },
  },
  dispatcher.token,
);
const product = {
  type: "product",
  name: "Agua",
  unit: "L",
  grams: 1000,
  cold: false,
};
await act(product, watch.token, 403);
await act(product, dispatcher.token, 403);
await act(product, wh.token);
const item = board.board.items[0].id;
const stock = {
  type: "stock",
  hub: from,
  item,
  code: "A",
  qty: 100,
  expires: null,
};
const once = randomUUID();
await act(stock, wh.token, 200, once);
await act(stock, wh.token, 200, once);
assert.equal(board.board.lots[0].qty, 100);
await act({ ...stock, qty: 5 }, wh.token, 409, once);
await act({ ...stock, code: "B", qty: 5, expires: "2099-01-01" }, wh.token);
await act({ type: "need", site: to, item, qty: 120 }, wh.token);
await call(
  "/field/change",
  account,
  { op, revision: 0, nonce: randomUUID(), action: stock },
  409,
);
const dispatch = {
  type: "dispatch",
  operator: driver.id,
  from,
  to,
  item,
  qty: 70,
  vehicle,
};
await act({ ...dispatch, qty: 101 }, dispatcher.token, 422);
await act(dispatch, wh.token, 403);
await act(dispatch, dispatcher.token);
const trip = board.board.deliveries[0],
  id = trip.id;
assert.equal(trip.manifest[0].code, "B");
assert.equal(
  (await call("/field/show", other.token, { op })).board.deliveries.length,
  0,
);
await act({ type: "archive" }, account, 422);
const movement = { type: "move", id, status: "en_route" };
await act(movement, other.token, 403);
await act(movement, driver.token);
const receive = {
  type: "receive",
  id,
  received: 60,
  note: "Diferencia de 10 L",
};
await act(receive, wh.token, 422);
await act({ ...movement, status: "arrived" }, driver.token);
await act(receive, driver.token, 403);
await act(receive, wh.token);
await act(receive, wh.token, 422);
assert.equal(board.board.needs[0].served, 60);
assert.equal(board.board.lots[0].qty, 35);
assert.equal(board.board.deliveries[0].loss, 10);
// 120 requested - 60 received - 35 in stock = 25 to source.
const policy = {
  type: "policy",
  policy: {
    tracked: true,
    requested: true,
    expiry: true,
    min_days: 90,
    local_only: false,
    independent: true,
  },
};
await act(policy, wh.token, 403);
await act(policy);
await act(stock, wh.token, 422);
await act(
  { type: "need", site: to, item, qty: 120, urgent: true },
  dispatcher.token,
);
assert.equal(board.board.needs[0].urgent, true);
const donor = {
  hub: from,
  item,
  reference: "REF-1",
  origin: "COL",
  source: "organization",
  code: "F1",
  expires: "2099-01-01",
  food: false,
  qty: 30,
};
const offer = { type: "offer", offer: donor };
await act(offer, watch.token, 403);
for (const bad of [
  { origin: "XXX" },
  { expires: null },
  { expires: "2000-03-12" },
  { hub: to },
  { code: "A" },
  { person: "Private" },
]) {
  await act({ ...offer, offer: { ...donor, ...bad } }, wh.token, 422);
}
await act(offer, wh.token);
const pledge = board.board.donations.at(-1);
const approve = {
  type: "approve",
  review: { id: pledge.id, qty: 25, clearance: "EXP-12" },
};
await act(offer, wh.token, 422);
await act(policy, account, 422);
await act(approve, wh.token, 403);
await act({ ...approve, review: { ...approve.review, qty: 26 } }, account, 422);
await act(
  { ...approve, review: { ...approve.review, clearance: "" } },
  account,
  422,
);
await act(approve);
assert.equal(board.board.lots.length, 1);
await act({ type: "archive" }, account, 422);
assert.equal(
  (await call("/field/show", driver.token, { op })).board.donations.length,
  0,
);
await act({ ...offer, offer: { ...donor, reference: "REF-2" } }, wh.token, 422);
const receipt = {
  id: pledge.id,
  qty: 20,
  inspected: true,
  temperature_ok: false,
  reason: "damage",
};
await act({ type: "intake", receipt }, dispatcher.token, 403);
for (const bad of [
  { inspected: false },
  { reason: null },
  { qty: 26 },
  { qty: 0 },
]) {
  await act({ type: "intake", receipt: { ...receipt, ...bad } }, wh.token, 422);
}
await act({ type: "need", site: to, item, qty: 100 }, account);
await act({ type: "intake", receipt }, wh.token, 422);
await act({ type: "need", site: to, item, qty: 120 }, account);
const intakeNonce = randomUUID();
await act({ type: "intake", receipt }, wh.token, 200, intakeNonce);
await act({ type: "intake", receipt }, wh.token, 200, intakeNonce);
await act({ type: "intake", receipt }, wh.token, 422);
assert.equal(board.board.lots.find((l) => l.code === "F1").qty, 20);
assert.equal(board.board.donations[0].status, "received");
await act({
  ...policy,
  policy: {
    ...policy.policy,
    local_only: true,
    requested: false,
    expiry: false,
    min_days: 0,
  },
});
await act({ ...offer, offer: { ...donor, reference: "REF-3" } }, wh.token, 422);
const local = { ...donor, reference: "REF-3", origin: "PAN" };
await act({ ...offer, offer: local });
const second = board.board.donations.at(-1).id;
await act(
  { ...approve, review: { id: second, qty: 5, clearance: "" } },
  account,
  403,
);
await act({ type: "reject", id: second, reason: "withdrawn" });
assert.equal(board.board.donations.at(-1).status, "rejected");
await act({ ...product, name: "Frío", cold: true });
const coldOffer = {
  ...local,
  item: board.board.items.at(-1).id,
  reference: "REF-4",
};
await act({ ...offer, offer: { ...coldOffer, expires: null } }, wh.token, 422);
await act({ ...offer, offer: coldOffer }, wh.token);
const coldId = board.board.donations.at(-1).id;
await act({ ...approve, review: { id: coldId, qty: 20, clearance: "" } });
const chilled = { ...receipt, id: coldId, reason: null };
await act({ type: "intake", receipt: chilled }, wh.token, 422);
await act(
  { type: "intake", receipt: { ...chilled, temperature_ok: true } },
  wh.token,
);
assert.equal(board.board.lots.at(-1).qty, 20);
console.log(
  "PASS configurable donation workflow, net demand, independent review, import, partial receipt, idempotence, cold chain and redaction",
);
assert.equal(board.revision, board.history.length);
await act({ type: "archive" });
await act(stock, wh.token, 409);
console.log(
  "PASS field roles, scoped reads, FEFO, concurrency, manual proof, discrepancies, archive",
);
const { communitySuite } = await import("./community.mjs");
await communitySuite({ call, key, manager, driver, watch, wh });
