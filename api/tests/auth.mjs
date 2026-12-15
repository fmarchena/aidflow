// Run only against a disposable loopback database with the private QA seed.
// Keep credentials and responses out of assertions, exceptions and logs.
import { readFileSync, statSync } from "node:fs";
import { createHmac, randomBytes } from "node:crypto";

const base = new URL(process.env.API);
const admin = process.env.AUTH_QA_USER || "qaadmin";
const file = process.env.AUTH_QA_FILE;
if (
  !["localhost", "127.0.0.1", "[::1]"].includes(base.hostname) ||
  !/^https?:$/.test(base.protocol) ||
  base.pathname !== "/api/aidflow" ||
  base.username ||
  base.password ||
  base.search ||
  base.hash ||
  !/^qa[a-z0-9_-]*$/.test(admin) ||
  !file ||
  statSync(file).mode & 0o077
)
  throw new Error(
    "Use a private seed file for a fictional QA user on loopback",
  );
const first = readFileSync(file, "utf8").trim();
const identifier = randomBytes(4).toString("hex");
const generate = () => randomBytes(24).toString("base64url");
function check(value, step) {
  if (!value) throw new Error(step);
}
async function call(path, key, body, status = 200) {
  const headers = { Accept: "application/json" };
  if (key) headers.Authorization = "Bearer " + key;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const res = await fetch(base.toString().replace(/\/$/, "") + path, {
    method: body === undefined ? "GET" : "POST",
    headers,
    body: JSON.stringify(body),
    redirect: "error",
    signal: AbortSignal.timeout(25000),
  });
  if (res.status !== status)
    throw new Error(path + " expected " + status + " received " + res.status);
  if (!res.ok) {
    await res.body?.cancel();
    return;
  }
  return res.json();
}
const login = (username, password, status) =>
  call("/auth/login", null, { username, password }, status);
const change = (token, current_password, password, status) =>
  call("/auth/password", token, { current_password, password }, status);
const me = (token, status) => call("/auth/me", token, undefined, status);
const create = (token, username, role, status) =>
  call("/auth/create", token, { username, role }, status);
await me(undefined, 401);
const temp = await login(admin, first);
check(temp.must_change && temp.user.role === "admin", "restricted bootstrap");
await me(temp.token, 403);
await call("/field/list", temp.token, undefined, 403);
await call("/auth/users", temp.token, undefined, 403);
await change(temp.token, first, "short", 422);
await change(temp.token, first, first, 422);
const secret = generate();
const start = await change(temp.token, first, secret);
check(
  !start.must_change &&
    start.expires > Date.now() &&
    start.token !== temp.token,
  "password rotation",
);
await me(temp.token, 401);
const adminToken = start.token;
check((await me(adminToken)).username === admin, "administrator identity");
const users = () => call("/auth/users", adminToken);
const account = async (id) => (await users()).find((u) => u.id === id);
const target = ({ id, revision }) => ({ id, revision });
const update = (person, active, role = person.role, status) =>
  call("/auth/update", adminToken, { ...target(person), role, active }, status);
await update(await account(start.user.id), false, "observer", 403);
await create(adminToken, "not valid", "driver", 422);
await create(adminToken, "badrole", "invalid", 422);
const fieldName = "qa-" + identifier;
const driver = await create(adminToken, fieldName, "driver");
const id = driver.user.id;
await create(adminToken, fieldName.toUpperCase(), "volunteer", 409);
const field = () => call("/auth/field", adminToken);
check(!(await field()).some((u) => u.id === id), "pending profile excluded");
const approval = await account(id);
check(
  !approval.approved && approval.force_change && approval.active,
  "account awaits manual approval",
);
await login(fieldName, driver.temporary_password, 401);
await call("/auth/activate", adminToken, target(approval));
await call("/auth/activate", adminToken, target(approval), 409);
check(
  (await account(id)).approved && (await account(id)).force_change,
  "manual approval did not bypass first password",
);
check(!(await field()).some((u) => u.id === id), "unready driver excluded");
const pending = await login(fieldName, driver.temporary_password);
await call("/field/list", pending.token, undefined, 403);
await call("/auth/mfa", pending.token, undefined, 403);
const driverPassword = generate();
const one = await change(
  pending.token,
  driver.temporary_password,
  driverPassword,
);
await me(pending.token, 401);
check(
  (await field()).some((u) => u.id === id),
  "activated driver",
);
await call("/auth/users", one.token, undefined, 403);
await call("/auth/field", one.token, undefined, 403);
await call("/auth/audit", one.token, undefined, 403);
await call("/auth/activate", one.token, target(approval), 403);
await create(one.token, "qa-" + identifier + "x", "admin", 403);
const two = await login(fieldName, driverPassword);
const stale = await account(id);
check(stale.sessions === 2, "concurrent devices");
await call("/auth/revoke", adminToken, target(stale));
await me(one.token, 401);
await me(two.token, 401);
await update(stale, false, "driver", 409);
const three = await login(fieldName, driverPassword);
await update(await account(id), true, "responder");
await me(three.token, 401);
check(
  (await field()).find((u) => u.id === id)?.role === "responder",
  "role changed",
);
const four = await login(fieldName, driverPassword);
await update(await account(id), false);
await me(four.token, 401);
await login(fieldName, driverPassword, 401);
check(!(await field()).some((u) => u.id === id), "disabled profile excluded");
await update(await account(id), true, "auditor");
const auditor = await login(fieldName, driverPassword);
await call("/auth/users", auditor.token, undefined, 403);
await call("/auth/field", auditor.token, undefined, 403);
const entries = await call("/auth/audit", auditor.token);
for (const key of [
  "login",
  "create",
  "activate",
  "revoke",
  "disable",
  "password",
  "update",
])
  check(
    entries.some((e) => e.event === key),
    "missing audit " + key,
  );
const roster = await users();
for (const value of [
  first,
  secret,
  adminToken,
  driverPassword,
  auditor.token,
  driver.temporary_password,
  "verifier",
  "token_hash",
  "temporary_password",
  "salt",
]) {
  check(
    !JSON.stringify([entries, roster]).includes(value),
    "private field detected",
  );
}
const replacement = generate();
const changed = await change(auditor.token, driverPassword, replacement);
await me(auditor.token, 401);
await call("/auth/logout", changed.token, {});
await me(changed.token, 401);
const session = await login(fieldName, replacement);
const reset = await call("/auth/reset", adminToken, target(await account(id)));
await me(session.token, 401);
const resetSession = await login(fieldName, reset.temporary_password);
check(resetSession.must_change, "temporary reset");
await call("/auth/logout", resetSession.token, {});
await me(resetSession.token, 401);
// Construct an authenticator for this single fictitious enrollment. No real
// seed, password or bearer token is printed or accepted from the command line.
function testPin(base32) {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
  const bits = Array.from(base32, (c) =>
    alphabet.indexOf(c).toString(2).padStart(5, "0"),
  ).join("");
  const key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const counter = Buffer.alloc(8);
  counter.writeBigInt64BE(BigInt(Math.floor(Date.now() / 30000)));
  const mac = createHmac("sha1", key).update(counter).digest();
  return String(
    (mac.readUInt32BE(mac[19] & 15) & 0x7fffffff) % 1000000,
  ).padStart(6, "0");
}
const final = generate();
const step = await login(fieldName, reset.temporary_password);
const enrolled = await change(step.token, reset.temporary_password, final);
const proof = { current_password: final };
await call(
  "/auth/mfa/start",
  enrolled.token,
  { current_password: generate() },
  403,
);
const registration = await call("/auth/mfa/start", enrolled.token, proof);
check(
  registration.expires > Date.now() && registration.seed.length === 32,
  "enrollment setup",
);
await call("/auth/mfa/confirm", enrolled.token, { code: "invalid" }, 403);
const pin = testPin(registration.seed);
const activated = await call("/auth/mfa/confirm", enrolled.token, {
  code: pin,
});
await me(enrolled.token, 401);
const mfaToken = activated.session.token;
const codes = activated.recovery_codes;
check(new Set(codes).size === 8, "one-use recovery codes");
const status = await call("/auth/mfa", mfaToken);
check(status.enabled && status.remaining === 8, "MFA status");
await login(fieldName, final, 428);
const withCode = (code, status) =>
  call(
    "/auth/login",
    null,
    { username: fieldName, password: final, code },
    status,
  );
await withCode(pin, 401);
const backup = await withCode(codes[0]);
await withCode(codes[0], 401);
check(
  (await call("/auth/mfa", backup.token)).remaining === 7,
  "recovery consumed",
);
await call("/auth/mfa/disable", backup.token, proof, 428);
const confirmed = await call("/auth/reauth", backup.token, {
  ...proof,
  code: codes[1],
});
await me(backup.token, 401);
const rotated = await call("/auth/mfa/renew", confirmed.token, {
  ...proof,
  code: codes[2],
});
await me(confirmed.token, 401);
await me(mfaToken, 401);
await withCode(codes[3], 401);
const resetMfa = await call(
  "/auth/reset",
  adminToken,
  target(await account(id)),
);
await me(rotated.session.token, 401);
await login(fieldName, resetMfa.temporary_password, 428);
check((await account(id)).mfa, "password reset must preserve MFA");
const tempMfa = await call("/auth/login", null, {
  username: fieldName,
  password: resetMfa.temporary_password,
  code: rotated.recovery_codes[0],
});
const lastPassword = generate();
const lastSession = await call("/auth/password", tempMfa.token, {
  current_password: resetMfa.temporary_password,
  password: lastPassword,
  code: rotated.recovery_codes[1],
});
const off = await call("/auth/mfa/disable", lastSession.token, {
  current_password: lastPassword,
  code: rotated.recovery_codes[2],
});
await me(lastSession.token, 401);
check(
  !(await call("/auth/mfa", off.session.token)).enabled,
  "MFA disabled with proof",
);
await call("/auth/logout", off.session.token, {});
const loginAfter = await login(fieldName, lastPassword);
await call("/auth/logout", loginAfter.token, {});
// Account lockout test is limited to a disposable QA account on loopback.
for (let i = 0; i < 5; i++) await login(fieldName, generate(), 401);
check((await account(id)).locked, "account limited after five failures");
await login(fieldName, lastPassword, 401);
await call("/auth/reset", adminToken, target(await account(id)));
check(!(await account(id)).locked, "reset clears temporary lock");
const history = await call("/auth/audit", adminToken);
for (const event of [
  "mfa_enabled",
  "mfa_renewed",
  "recovery_used",
  "mfa_disabled",
  "reauth",
  "locked",
  "reset",
])
  check(
    history.some((entry) => entry.event === event),
    "security audit missing " + event,
  );
const publicData = JSON.stringify([history, await users(), status]);
for (const secretValue of [
  registration.seed,
  ...codes,
  ...rotated.recovery_codes,
  lastPassword,
  off.session.token,
])
  check(!publicData.includes(secretValue), "secret leaked into history");
console.log(
  "OK · Activación manual, TOTP, recuperación de un solo uso, reautenticación, conservación de MFA y bloqueo",
);
try {
  // Optionally run the related field suites without copying the credential to a command line.
  process.env.FIELD_TOKEN = adminToken;
  for (const suite of (process.env.AUTH_QA_SUITE || "")
    .split(",")
    .filter(Boolean)) {
    if (suite === "field") await import("./field.mjs");
    else if (suite === "gps") await import("./gps.mjs");
    else throw new Error("Unknown QA suite");
  }
} finally {
  delete process.env.FIELD_TOKEN;
  await call("/auth/logout", adminToken, {});
}
await me(adminToken, 401);
console.log(
  "OK · Acceso, cambio obligatorio y voluntario, sesiones, revocación, roles, auditoría y control de versiones",
);
