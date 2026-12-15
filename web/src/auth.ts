import { ref } from "vue";
import { api, ApiError } from "./api";
import type { T } from "./scenario";

export const roles = [
  "admin",
  "manager",
  "dispatcher",
  "warehouse",
  "driver",
  "volunteer",
  "responder",
  "observer",
  "auditor",
] as const;
export type Role = (typeof roles)[number];
export type User = { id: string; username: string; role: Role };
export const roleName = (role: Role, t: T) =>
  ({
    admin: t("Administración", "Administrator"),
    manager: t("Dirección de operaciones", "Operations manager"),
    dispatcher: t("Despacho", "Dispatcher"),
    warehouse: t("Almacén", "Warehouse"),
    driver: t("Conducción", "Driver"),
    volunteer: t("Voluntariado", "Volunteer"),
    responder: t("Primera respuesta", "First responder"),
    observer: t("Observación", "Observer"),
    auditor: t("Auditoría", "Auditor"),
  })[role];

type Session = {
  token: string;
  user: User;
  must_change: boolean;
  expires: number;
};
const user = ref<User>();
const pending = ref<User>();
const token = ref("");
const busy = ref(false);
const expires = ref(0);
const signedOut = ref(false);
let timeout: ReturnType<typeof setTimeout> | undefined;
let generation = 0;
let idleUntil = 0;
const interaction = ["pointerdown", "keydown", "wheel", "touchstart"] as const;
function expire() {
  generation++;
  clearTimeout(timeout);
  interaction.forEach((name) =>
    window.removeEventListener(name, interact, true),
  );
  document.removeEventListener("visibilitychange", checkIdle);
  window.removeEventListener("pageshow", checkIdle);
  signedOut.value = !!token.value;
  token.value = "";
  user.value = undefined;
  pending.value = undefined;
  expires.value = 0;
  idleUntil = 0;
}
function accept(session: Session) {
  signedOut.value = false;
  expires.value = session.expires;
  token.value = session.token;
  pending.value = session.must_change ? session.user : undefined;
  user.value = session.must_change ? undefined : session.user;
  interaction.forEach((name) =>
    window.addEventListener(name, interact, { capture: true, passive: true }),
  );
  document.addEventListener("visibilitychange", checkIdle);
  window.addEventListener("pageshow", checkIdle);
  touch();
}
// Background GPS refreshes and list polling must never extend an unattended session.
function checkIdle() {
  if (!token.value) return false;
  if (Date.now() >= idleUntil) {
    void closeSession(true);
    return false;
  }
  return true;
}
function interact(event: Event) {
  if (event.isTrusted && !document.hidden && checkIdle()) touch();
}
function touch() {
  clearTimeout(timeout);
  idleUntil = Math.min(expires.value, Date.now() + 30 * 60 * 1000);
  timeout = setTimeout(
    () => void closeSession(true),
    Math.max(0, idleUntil - Date.now()),
  );
}
async function send<T>(
  path: string,
  body: unknown,
  credential: string,
): Promise<T> {
  if (!path.startsWith("/") || path.includes("..")) throw new ApiError(400);
  const headers: Record<string, string> = { Accept: "application/json" };
  if (credential) headers.Authorization = "Bearer " + credential;
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const res = await fetch(api + path, {
    method: body === undefined ? "GET" : "POST",
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
    cache: "no-store",
    credentials: "omit",
    redirect: "error",
    keepalive: path === "/auth/logout",
    referrerPolicy: "no-referrer",
    signal: AbortSignal.timeout(15000),
  });
  if (!res.ok) throw new ApiError(res.status);
  return res.json();
}
async function request<T>(path: string, body?: unknown): Promise<T> {
  const key = token.value;
  if (!key || !checkIdle()) throw new ApiError(401);
  try {
    const result = await send<T>(path, body, key);
    if (key !== token.value || !checkIdle()) throw new ApiError(401);
    return result;
  } catch (error) {
    if (
      key === token.value &&
      error instanceof ApiError &&
      error.status === 401
    )
      expire();
    throw error;
  }
}
async function login(username: string, password: string, code = "") {
  if (busy.value || token.value) throw new ApiError(409);
  const started = generation;
  busy.value = true;
  try {
    const session = await send<Session>(
      "/auth/login",
      { username: username.trim().toLowerCase(), password, code },
      "",
    );
    if (started !== generation) {
      await send("/auth/logout", {}, session.token);
      return;
    }
    accept(session);
  } finally {
    busy.value = false;
  }
}
async function changePassword(
  current_password: string,
  password: string,
  code = "",
) {
  if (busy.value) throw new ApiError(409);
  busy.value = true;
  try {
    accept(
      await request<Session>("/auth/password", {
        current_password,
        password,
        code,
      }),
    );
  } finally {
    busy.value = false;
  }
}
async function reauthenticate(current_password: string, code: string) {
  accept(await request<Session>("/auth/reauth", { current_password, code }));
}
async function factor(
  action: "confirm" | "renew" | "disable",
  code: string,
  current_password: string,
) {
  const data = await request<{ session: Session; recovery_codes: string[] }>(
    "/auth/mfa/" + action,
    action === "confirm" ? { code } : { code, current_password },
  );
  accept(data.session);
  return data.recovery_codes;
}
async function refresh() {
  const current = await request<User>("/auth/me");
  user.value = current;
  return current;
}
async function logout() {
  await closeSession(false);
}
async function closeSession(expired: boolean) {
  const key = token.value;
  expire();
  signedOut.value = expired;
  if (!key) return;
  try {
    await send("/auth/logout", {}, key);
  } catch (error) {
    if (!(error instanceof ApiError && error.status === 401) && !token.value)
      signedOut.value = true;
  }
}
export function useAuth() {
  return {
    user,
    token,
    pending,
    busy,
    expires,
    signedOut,
    login,
    logout,
    changePassword,
    reauthenticate,
    factor,
    refresh,
    request,
    expire,
  };
}
