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

const coldItem = coldOffer.item,
  intake = { type: "intake", receipt: { ...chilled, temperature_ok: true } };
await act(intake, wh.token, 422);
const spec = {
  type: "spec",
  spec: {
    item: coldItem,
    low: 20,
    high: 80,
    interval: 30,
    reference: "QA-FAKE",
    margin: 5,
  },
};
await act(spec, wh.token, 403);
await act(spec);
const facility = (point, overrides = {}) => ({
  type: "facility",
  facility: {
    point,
    kind: point === from ? "warehouse" : "clinic",
    directions: "QA",
    open: 0,
    close: 0,
    kg: 600,
    cold_kg: 50,
    unload: 20,
    setpoint: 50,
    backup: 240,
    road: true,
    air: false,
    dock: false,
    enabled: true,
    ...overrides,
  },
});
await act(facility(from, { bays: 0 }), account, 422);
await act(facility(from));
intake.receipt.inspection = { value: 90, logger: "I-1" };
await act(intake, wh.token, 422);
intake.receipt.inspection.value = 50;
await act(intake, wh.token);
assert.equal(board.board.lots.at(-1).qty, 20);
await act(facility(from, { cold_kg: 19 }), account, 422);
await act({ type: "need", site: to, item: coldItem, qty: 20 });
const load = { ...dispatch, item: coldItem, qty: 10 };
await act(load, dispatcher.token, 422);
const plan = {
  waybill: "QA-1",
  seal: "S-1",
  logger: "LG-1",
  start: Math.floor(Date.now() / 1000),
  packages: 2,
  minutes: 90,
  buffer: 30,
  mode: "passive",
  autonomy: 140,
};
const ship = (overrides = {}, status = 422) =>
  act({ ...load, plan: { ...plan, ...overrides } }, dispatcher.token, status);
await ship();
for (const cfg of [
  { cold_kg: 9 },
  { open: 100, close: 102 },
  { road: false, dock: true },
  { setpoint: -10 },
]) {
  await act(facility(to, cfg));
  await ship();
}
await act(facility(to));
await ship({ mode: "active" });
await ship({ autonomy: 139 });
await ship({ loading: 1 });
await ship({}, 200);
const alternate = randomUUID();
await act(
  {
    type: "vehicle",
    vehicle: {
      id: alternate,
      name: "Camion QA 2",
      kind: "truck",
      capacity: 100,
      cold: false,
    },
  },
  dispatcher.token,
);
await act(
  {
    ...load,
    vehicle: alternate,
    operator: other.id,
    plan: { ...plan, waybill: "QA-BAY-2" },
  },
  dispatcher.token,
  422,
);
await act(facility(to), account, 422);
const record = () => board.board.deliveries.at(-1);
const sample = { low: 30, high: 65, intact: true };
const depart = () => ({ ...movement, id: record().id, sample });
await act({ ...depart(), sample: undefined }, driver.token, 422);
await act({ ...depart(), sample: { ...sample, high: 81 } }, driver.token, 422);
const apiSensor = (path, data, token = account, status = 200) =>
  call("/sensors/" + path, token, { op, ...data }, status);
const assignment = {
  kind: "vehicle",
  target: vehicle,
  serial: "FR-01",
  hours: 12,
  settings: { low: 20, high: 80, rh_low: 15, rh_high: 75, interval: 5 },
};
await apiSensor("bind", assignment, driver.token, 403);
await apiSensor("bind", { ...assignment, target: randomUUID() }, account, 422);
const unit = await apiSensor("bind", assignment);
await apiSensor("bind", assignment, account, 409);
const measure = (key, serial, celsius, humidity, status = 200, extra = {}) =>
  call(
    "/sensors/reading",
    key,
    {
      serial,
      celsius,
      humidity,
      at: Math.floor(Date.now() / 1000),
      mv: 2900,
      ...extra,
    },
    status,
  );
await act(depart(), driver.token, 422);
const rotated = await apiSensor("rotate", { id: unit.id });
await measure(unit.key, "FR-01", 5, 50, 401);
await measure(rotated.key, "FR-02", 5, 50, 401);
await measure(rotated.key, "FR-01", 5, 101, 422);
await measure(rotated.key, "FR-01", 5, 51, 422, { at: 1 });
await measure(rotated.key, "FR-01", 5, 51, 422, { lat: 1 });
await measure(rotated.key, "FR-01", 5, 51);
await measure(rotated.key, "FR-01", 6, 52, 409);
await apiSensor("list", {}, watch.token, 403);
assert.equal((await apiSensor("list", {}, other.token)).bindings.length, 0);
const recordFeed = await apiSensor("list", {}, driver.token);
assert.equal(recordFeed.bindings[0].samples[0].temp, 5000);
assert(!JSON.stringify(recordFeed).includes(rotated.key));
await act(depart(), driver.token);
const abnormal = {
  type: "sample",
  id: record().id,
  sample: { ...sample, high: 95 },
};
await act(abnormal, other.token, 403);
await act(abnormal, driver.token);
const box = await apiSensor("bind", {
  ...assignment,
  kind: "container",
  target: record().id,
  serial: "BOX-1",
});
await measure(box.key, "BOX-1", 8.005, 90);
await act({ ...depart(), status: "arrived" }, driver.token);
await measure(box.key, "BOX-1", 4, 50, 401);
assert.equal(record().control.evidence.length, 2);
assert.equal(
  record().control.evidence.find((x) => x.kind === "container").max_temp,
  8005,
);
assert.deepEqual(record().control.alerts.sort(), [
  "range",
  "sensor_rh",
  "sensor_temp",
]);
await apiSensor("stop", { id: unit.id });
await measure(rotated.key, "FR-01", 5, 51, 401);
const storage = await apiSensor("bind", {
  ...assignment,
  kind: "chamber",
  target: from,
});
await measure(storage.key, "FR-01", 4.55, 62);
const secondTag = await apiSensor("bind", { ...assignment, serial: "V-02" });
await measure(secondTag.key, "V-02", 4, 57);
console.log(
  "PASS isolated sensor data, rotation, replay, humidity, thermal hold, reassignment and automatic container closure",
);
const accept = () => ({
  type: "receive",
  id: record().id,
  received: 10,
  note: "",
});
await act(accept(), wh.token, 422);
const reviewCold = (release) => ({
  type: "disposition",
  id: record().id,
  release,
  reference: "QA-Quality-1",
});
await act(reviewCold(true), driver.token, 403);
await act(reviewCold(true));
await act(reviewCold(false), account, 422);
await act(accept(), wh.token);
await ship();
await ship({ waybill: "QA-2" }, 200);
await act(depart(), driver.token);
await apiSensor("stop", { id: secondTag.id });
await act({ ...depart(), status: "arrived", sample: undefined }, driver.token);
assert.deepEqual(record().control.alerts, ["missing", "sensor_gap"]);
assert.equal(
  record().control.evidence.filter((e) => e.kind === "vehicle").length,
  1,
);
assert.equal(
  record().control.evidence.find((e) => e.kind === "vehicle").serial,
  "V-02",
);
await act(reviewCold(false));
await act(accept(), wh.token, 422);
await act({ ...accept(), received: 0, note: "Retenido QA" }, wh.token);
assert.equal(board.board.needs.find((n) => n.item === coldItem).served, 10);
console.log(
  "PASS cold facilities, capacity, hours, autonomy, logger, FEFO, missing evidence, double review and hold",
);
console.log(
  "PASS configurable donation workflow, net demand, independent review, import, partial receipt, idempotence, cold chain and redaction",
);
assert.equal(board.revision, board.history.length);
await act({ type: "archive" });
await act(stock, wh.token, 409);
await measure(storage.key, "FR-01", 4, 52, 401);
console.log(
  "PASS field roles, scoped reads, FEFO, concurrency, manual proof, discrepancies, archive",
);
const { communitySuite } = await import("./community.mjs");
await communitySuite({ call, key, manager, driver, watch, wh });
