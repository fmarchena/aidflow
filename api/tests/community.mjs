// Run only through the disposable Field test harness. No requests to the pilot.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";

export async function communitySuite({
  call,
  key,
  manager,
  driver,
  watch,
  wh,
}) {
  assert(
    ["localhost", "127.0.0.1", "[::1]"].includes(
      new URL(process.env.API).hostname,
    ),
  );
  const op = randomUUID(),
    hub = randomUUID(),
    site = randomUUID(),
    van = randomUUID(),
    id = randomUUID();
  const tomorrow = new Date(Date.now() + 86400000).toISOString().slice(0, 10);
  const origin = 1159150667,
    place = 1159136879;
  let data = await call("/field/create", manager.token, {
    op,
    title: "Private outreach",
  });
  const change = async (
    action,
    token = manager.token,
    status = 200,
    nonce = randomUUID(),
  ) => {
    const d = await call(
      "/field/change",
      token,
      { op, revision: data.revision, action, nonce },
      status,
    );
    if (d) data = d;
  };
  const decide = (decision, status = 200, token = manager.token, nonce) =>
    change({ type: "community", decision }, token, status, nonce);
  for (const user of [driver, watch, wh])
    await change({ type: "member", id: user.id, add: true });
  for (const n of [
    { id: hub, name: "Private Hub", place: origin, hub: true },
    { id: site, name: "Private Location", place, hub: false },
  ])
    await change({ type: "point", node: n });
  await change({
    type: "vehicle",
    vehicle: {
      id: van,
      name: "Local vehicle",
      kind: "car",
      capacity: 200,
      cold: false,
    },
  });
  await change({
    type: "product",
    name: "Water",
    unit: "L",
    grams: 1000,
    cold: false,
  });
  const item = data.board.items[0].id;
  await change({ type: "need", site, item, qty: 70, urgent: true });
  const listing = async () =>
    (await call("/community/map", "")).find((c) => c.id === id);
  const inbox = (token = manager.token, status = 200) =>
    call("/community/inbox", token, { op }, status);
  assert(!(await listing()));
  const pub = {
    type: "publish",
    hub,
    site,
    item,
    skill: "logistics",
    seats: 1,
    until: tomorrow,
  };
  await change(pub, wh.token, 403);
  await change(pub, manager.token, 200, id);
  const visible = await listing();
  assert.equal(visible.goods.qty, 70);
  assert.equal(visible.urgent, true);
  for (const value of [
    hub,
    site,
    item,
    op,
    "Private",
    "members",
    "lots",
    "driver",
  ])
    assert(!JSON.stringify(visible).includes(value));
  const alias = "Gift QA",
    email = randomUUID() + "@example.org";
  const gift = {
    call: id,
    alias,
    email,
    consent: true,
    help: {
      type: "gift",
      source: "company",
      qty: 50,
      food: false,
      expires: null,
      origin: "PAN",
    },
  };
  const apply = (doc, status = 200) =>
    call("/community/apply", "", doc, status);
  const track = (ticket, status = 200) =>
    call("/community/track", "", ticket, status);
  await apply({ ...gift, consent: false }, 422);
  await apply({ ...gift, help: { ...gift.help, food: true } }, 422);
  await apply({ ...gift, help: { ...gift.help, qty: 71 } }, 422);
  await apply({ ...gift, call: null }, 422);
  const ticket = await apply(gift);
  assert.match(ticket.code, /^[a-f0-9]{48}$/);
  await track({ code: randomUUID().replaceAll("-", "") + "0".repeat(16) }, 404);
  await inbox(watch.token, 403);
  const [entry] = await inbox();
  assert.equal(entry.email, email);
  assert.equal(entry.alias, alias);
  assert.equal((await track(ticket)).stage, "pending");
  assert.deepEqual(data.board.lots, []);
  const adoption = { type: "adopt", id: entry.id, code: "W-01" };
  await decide(adoption, 403, wh.token);
  const nonce = randomUUID();
  await decide(adoption, 200, manager.token, nonce);
  await decide(adoption, 200, manager.token, nonce);
  await decide(adoption, 409);
  await call("/community/withdraw", "", ticket, 409);
  assert.equal(data.board.donations.length, 1);
  const donation = data.board.donations[0].id;
  assert.equal((await track(ticket)).trace.status, "offered");
  await change({
    type: "approve",
    review: { id: donation, qty: 45, clearance: "" },
  });
  assert.equal((await listing()).goods.qty, 25);
  await change(
    {
      type: "intake",
      receipt: {
        id: donation,
        qty: 40,
        reason: "damage",
        inspected: true,
        temperature_ok: false,
      },
    },
    wh.token,
  );
  assert.equal((await track(ticket)).trace.stored, 40);
  assert.equal((await listing()).goods.qty, 30);
  const person = {
    call: null,
    alias: "Helper",
    email,
    consent: true,
    help: {
      type: "volunteer",
      skill: "logistics",
      place: origin,
      mode: "ride",
      kg: 0,
      seats: 0,
      date: tomorrow,
      hours: 10,
    },
  };
  const dropped = await apply({ ...person, call: id });
  assert.equal(
    (await call("/community/withdraw", "", dropped)).stage,
    "withdrawn",
  );
  assert.equal((await inbox()).find((x) => x.stage === "withdrawn").email, "");
  await apply({ ...person, help: { ...person.help, seats: 4 } }, 422);
  const vol = await apply(person);
  assert(!(await inbox()).some((x) => x.alias === "Helper"));
  const v = (await inbox(key)).find(
    (x) => x.email === email && x.alias === "Helper",
  );
  assert(v);
  const approve = { type: "approve", id: v.id, call: id, verified: true };
  await decide(approve, 404);
  await decide({ ...approve, verified: false }, 422, key);
  await decide(approve, 200, key);
  assert.equal((await listing()).seats, 0);
  assert.equal((await track(vol)).place, place);
  const ride = {
    vehicle: van,
    driver: driver.id,
    at: tomorrow + "T08:00",
    seats: 3,
    minutes: 45,
    verified: true,
  };
  const plan = { type: "plan", id: v.id, ride };
  for (const bad of [
    { minutes: 300 },
    { seats: 0 },
    { driver: watch.id },
    { verified: false },
  ])
    await decide({ ...plan, ride: { ...ride, ...bad } }, 422);
  await decide(plan);
  const dispatch = {
    type: "dispatch",
    from: hub,
    to: site,
    item,
    qty: 30,
    vehicle: van,
    operator: driver.id,
  };
  await change(dispatch, manager.token, 422);
  const secondId = randomUUID(),
    secondVan = randomUUID();
  let secondary = await call("/field/create", manager.token, {
    op: secondId,
    title: "Other operation",
  });
  const otherChange = async (action, status = 200) => {
    const updated = await call(
      "/field/change",
      manager.token,
      {
        op: secondId,
        revision: secondary.revision,
        nonce: randomUUID(),
        action,
      },
      status,
    );
    if (updated) secondary = updated;
  };
  await otherChange({ type: "member", id: driver.id, add: true });
  for (const node of data.board.nodes)
    await otherChange({ type: "point", node });
  await otherChange({
    type: "vehicle",
    vehicle: { ...data.board.vehicles[0], id: secondVan },
  });
  await otherChange({
    type: "product",
    name: "Water",
    unit: "L",
    grams: 1000,
    cold: false,
  });
  const secondItem = secondary.board.items[0].id;
  await otherChange({
    type: "stock",
    item: secondItem,
    hub,
    code: "B",
    qty: 30,
    expires: null,
  });
  await otherChange({ type: "need", item: secondItem, site, qty: 30 });
  const otherTrip = { ...dispatch, item: secondItem, vehicle: secondVan };
  await otherChange(otherTrip, 422);
  await change(
    { type: "member", id: driver.id, add: false },
    manager.token,
    422,
  );
  await change({ type: "archive" }, manager.token, 422);
  await decide({ type: "step", id: v.id, stage: "completed" }, 422);
  for (const stage of ["outbound", "serving", "returning", "completed"]) {
    await decide({ type: "step", id: v.id, stage });
    const view = await track(vol);
    assert.equal(view.stage, stage);
    assert(!JSON.stringify(view).includes(driver.id));
  }
  assert.equal(data.board.rides.length, 0);
  await otherChange(otherTrip);
  await change(dispatch, manager.token, 422);
  await otherChange({
    type: "move",
    id: secondary.board.deliveries[0].id,
    status: "cancelled",
  });
  await otherChange({ type: "archive" });
  console.log(
    "PASS driver is exclusive across operations until confirmed return or release",
  );
  await change(dispatch);
  const trip = data.board.deliveries[0].id;
  assert.equal((await track(ticket)).trace.reserved, 30);
  for (const status of ["en_route", "arrived"]) {
    await change({ type: "move", id: trip, status }, driver.token);
    assert.equal((await track(ticket)).trace[status], 30);
  }
  await change(
    { type: "receive", id: trip, received: 28, note: "2 damaged" },
    wh.token,
  );
  const progress = await track(ticket);
  assert.equal(progress.trace.delivered, 28);
  assert.equal(progress.trace.lost, 2);
  assert.equal(progress.trace.stored, 10);
  assert.deepEqual(progress.trace.destinations, [{ place, qty: 28 }]);
  for (const value of [email, ticket.code, alias, "provenance"])
    assert(!JSON.stringify(data).includes(value));
  for (const value of [
    email,
    ticket.code,
    driver.id,
    hub,
    op,
    alias,
    "Private",
    "W-01",
  ])
    assert(!JSON.stringify(progress).includes(value));
  await change({ type: "unpublish", id });
  assert(!(await listing()));
  await apply(gift, 409);
  const group = randomUUID();
  await change({ ...pub, item: null, seats: 3 }, manager.token, 200, group);
  const shared = [];
  for (const alias of ["Guide", "Guest", "Backup"]) {
    const lead = alias === "Guide";
    const t = await apply({
      ...person,
      alias,
      call: group,
      help: {
        ...person.help,
        mode: lead ? "own" : "ride",
        seats: lead ? 1 : 0,
      },
    });
    const row = (await inbox()).find(
      (e) => e.alias === alias && e.call === group,
    );
    await decide({ ...approve, id: row.id, call: group });
    shared.push({ id: row.id, ticket: t });
  }
  const [leader, guest, extra] = shared;
  const own = { ...ride, vehicle: null, driver: null, seats: 0 };
  await decide({ type: "plan", id: leader.id, ride: own });
  const join = {
    type: "plan",
    id: guest.id,
    ride: { ...own, join: leader.id },
  };
  await decide({ ...join, ride: { ...join.ride, minutes: 15 } }, 422);
  await decide(join);
  await decide({ ...join, id: extra.id }, 422);
  const step = (who, stage, expected = 200) =>
    decide({ type: "step", id: who.id, stage }, expected);
  await step(leader, "cancelled", 422);
  await step(guest, "outbound", 422);
  await step(extra, "cancelled");
  for (const status of ["outbound", "serving", "returning", "completed"]) {
    await step(leader, status);
    const progress = await track(guest.ticket);
    assert.equal(progress.stage, status);
    assert(!JSON.stringify(progress).includes(leader.id));
  }
  assert.equal(data.board.rides.length, 0);
  await change({ type: "unpublish", id: group });
  console.log(
    "PASS shared travel, capacity, timing, passenger anonymity, group return",
  );
  await change({ type: "archive" });
  assert.equal((await track(ticket)).trace.delivered, 28);
  console.log(
    "PASS public calls, private gifts, replays, partial intake, custody, consent, withdrawal, volunteer seats, operator/vehicle exclusivity, safe return, confirmation and archive",
  );
}
