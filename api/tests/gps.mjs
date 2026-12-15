// Only for a disposable local database. Fictitious accounts and coordinates.
// API=http://127.0.0.1:18027/api/aidflow FIELD_TOKEN=<test-admin> node tests/gps.mjs
import assert from "node:assert/strict";
import { randomUUID, randomBytes } from "node:crypto";
const api = new URL(process.env.API);
const admin = process.env.FIELD_TOKEN;
assert(
  admin &&
    ["localhost", "127.0.0.1", "[::1]"].includes(api.hostname) &&
    api.pathname === "/api/aidflow",
);
async function post(path, body, token, expected = 200) {
  const res = await fetch(api.href + path, {
    method: "POST",
    redirect: "error",
    headers: {
      "Content-Type": "application/json",
      Accept: "application/json",
      ...(token ? { Authorization: "Bearer " + token } : {}),
    },
    body: JSON.stringify(body),
    signal: AbortSignal.timeout(12000),
  });
  assert.equal(res.status, expected, path + " HTTP " + res.status);
  if (res.ok) return res.json();
}
async function account(role) {
  const username = "gps." + randomBytes(7).toString("hex");
  const { user, temporary_password } = await post(
    "/auth/create",
    { role, username },
    admin,
  );
  await post("/auth/activate", { id: user.id, revision: 0 }, admin);
  const first = await post("/auth/login", {
    username,
    password: temporary_password,
  });
  const { token } = await post(
    "/auth/password",
    {
      current_password: temporary_password,
      password: "Gps!9" + randomBytes(18).toString("hex"),
    },
    first.token,
  );
  assert(token);
  return { id: user.id, token };
}
const driver = await account("driver");
const medic = await account("responder");
const observer = await account("observer");
const op = randomUUID(),
  vehicle = randomUUID();
let current = await post(
  "/field/create",
  { op, title: "Recorrido de prueba" },
  admin,
);
async function change(action) {
  current = await post(
    "/field/change",
    { op, revision: current.revision, nonce: randomUUID(), action },
    admin,
  );
}
for (const { id } of [driver, observer])
  await change({ type: "member", id, add: true });
await change({
  type: "vehicle",
  vehicle: {
    id: vehicle,
    name: "Camión de prueba",
    kind: "truck",
    capacity: 1000,
    cold: false,
  },
});
const assign = (source, extra = {}, token = admin, status = 200) =>
  post(
    "/gps/assign",
    { op, vehicle, actor: driver.id, hours: 2, source, ...extra },
    token,
    status,
  );
const list = (token = admin, status = 200) =>
  post("/gps/list", { op }, token, status);
const target = (verb, id, token, status = 200) =>
  post("/gps/" + verb, { id, op }, token, status);
const point = () => ({ at: Date.now(), lat: 8.97, lon: -79.53, accuracy: 12 });
const external = (token, point, status = 200) =>
  post("/gps/fix", point, token, status);

await list(null, 401);
await list(medic.token, 403);
await list(observer.token, 403);
await assign("phone", { actor: medic.id }, admin, 422);
await assign("phone", { vehicle: randomUUID() }, admin, 422);
await assign("phone", { hours: 13 }, admin, 422);
await assign("phone", {}, driver.token, 403);
await change({ type: "member", id: medic.id, add: true });
const phone = await assign("phone");
await assign("external", { actor: medic.id }, admin, 409);
await target("start", phone.id, medic.token, 409);
await target("start", phone.id, admin, 403);
await target("rotate", phone.id, admin, 409);
const handset = await target("start", phone.id, driver.token);
assert(handset.key);
await target("start", phone.id, driver.token, 409);
await external(handset.key, point(), 401);
const phoneData = { key: handset.key, point: point() };
await post("/gps/phone", phoneData, medic.token, 403);
assert((await post("/gps/phone", phoneData, driver.token)).stored);
assert(!(await post("/gps/phone", phoneData, driver.token)).stored);
const seen = await list();
assert.equal(seen.tracks[0].points.length, 1);
assert(!JSON.stringify(seen).includes(handset.key));
assert.equal((await list(medic.token)).tracks.length, 0);
assert.equal((await list(driver.token)).tracks[0].points[0].accuracy, 12);
await target("stop", phone.id, medic.token, 404);
await target("stop", phone.id, driver.token);
await post("/gps/phone", phoneData, driver.token, 403);
assert.equal((await list()).tracks.length, 0);
console.log(
  "PASS GPS phone consent, membership, observer denial, own-only projections, duplicate handling and stop",
);

const tracker = await assign("external");
await target("rotate", tracker.id, admin, 409);
const consent = await target("start", tracker.id, driver.token);
assert(!consent.key);
await target("rotate", tracker.id, driver.token, 403);
const old = await target("rotate", tracker.id, admin);
const active = await target("rotate", tracker.id, admin);
assert(old.key && active.key && active.key !== old.key);
await external(old.key, point(), 401);
await list(active.key, 401);
for (const data of [
  { lat: 91 },
  { lon: 181 },
  { accuracy: -1 },
  { at: Date.now() - 130000 },
  { at: Date.now() + 20000 },
  { vehicle: randomUUID() },
]) {
  await external(active.key, { ...point(), ...data }, 422);
}
const tandem = await Promise.all([
  external(active.key, point()),
  external(active.key, point()),
]);
assert.equal(tandem.filter((x) => x.stored).length, 1);
await target("stop", tracker.id, admin);
await external(active.key, point(), 401);
console.log(
  "PASS GPS hardware approval, rotation, stale and future times, coordinate bounds, replay race and revocation",
);

await assign("traccar", {}, admin, 422);
const relay = await assign("traccar", { device: 432, actor: medic.id });
await target("start", relay.id, medic.token);
const issued = await target("rotate", relay.id, admin);
const packet = {
  position: {
    deviceId: 432,
    fixTime: new Date().toISOString(),
    latitude: 8.98,
    longitude: -79.54,
    valid: true,
    accuracy: 0,
    attributes: { extra: "discarded" },
  },
  device: { id: 432, uniqueId: "discarded" },
};
await post("/gps/traccar", { ...packet, device: { id: 433 } }, issued.key, 422);
await post(
  "/gps/traccar",
  { ...packet, position: { ...packet.position, valid: false } },
  issued.key,
  422,
);
await post(
  "/gps/traccar",
  { device: { id: 433 }, position: { ...packet.position, deviceId: 433 } },
  issued.key,
  401,
);
assert((await post("/gps/traccar", packet, issued.key)).stored);
const feed = await list(medic.token);
assert(!JSON.stringify(feed).includes("discarded"));
assert.equal(feed.tracks[0].points[0].accuracy, null);
await change({ type: "member", id: medic.id, add: false });
await post("/gps/traccar", packet, issued.key, 401);
assert.equal((await list()).tracks.length, 0);
const final = await assign("external");
await target("start", final.id, driver.token);
const last = await target("rotate", final.id, admin);
await change({ type: "archive" });
await external(last.key, point(), 401);
await list(admin, 403);
console.log(
  "PASS GPS Traccar JSON, source binding, minimization and removal on membership change or archive",
);
