import type { Config } from "./scenario";
import { ref, onMounted, onUnmounted } from "vue";
import {
  api,
  ApiError,
  request,
  storageKey,
  type Action,
  type Change,
  type Snapshot,
} from "./api";
const classicPrefix = "aidflow.classic.v1.";
const lifetime = 24 * 60 * 60 * 1000;
type CachedOperation = { started: number; snapshot: Snapshot };

// A classic snapshot is keyed by the classic credential only. Strategy invites
// never replace this credential or grant access to these cached operations.
async function cacheId(key: string) {
  const input = new TextEncoder().encode(api + "\n" + key);
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", input));
  return (
    classicPrefix +
    Array.from(hash, (n) => n.toString(16).padStart(2, "0")).join("")
  );
}
function cached(id: string) {
  try {
    const record: CachedOperation | null = JSON.parse(
      localStorage.getItem(id) ?? "null",
    );
    if (
      record?.snapshot?.config &&
      Array.isArray(record.snapshot.history) &&
      record.started <= Date.now() &&
      Date.now() - record.started < lifetime
    )
      return record;
    localStorage.removeItem(id);
  } catch {
    /* Cache unavailable. The online session remains usable. */
  }
}
async function preserve(key: string | null, snapshot: Snapshot) {
  if (!key) return;
  try {
    const id = await cacheId(key);
    if (key !== localStorage.getItem(storageKey)) return;
    const old = cached(id);
    if (old && old.snapshot.history.length > snapshot.history.length) return;
    localStorage.setItem(
      id,
      JSON.stringify({ started: old?.started ?? Date.now(), snapshot }),
    );
  } catch {
    /* Storage quotas must not discard a confirmed server transition. */
  }
}
async function restoreCache(key: string) {
  try {
    const id = await cacheId(key);
    if (key === localStorage.getItem(storageKey)) return cached(id)?.snapshot;
  } catch {
    /* Offline recovery requires browser storage. */
  }
}
async function forget(key: string | null) {
  if (key)
    try {
      localStorage.removeItem(await cacheId(key));
    } catch {
      /* Storage unavailable. */
    }
}

export function useOperation() {
  type Previous = { key: string; name: string; at: number };
  const archive = "aidflow.previous.v1";
  function recent(): Previous[] {
    try {
      const entries = JSON.parse(localStorage.getItem(archive) || "[]");
      return entries
        .filter(
          (x: Previous) =>
            x &&
            typeof x.name === "string" &&
            typeof x.key === "string" &&
            Date.now() - x.at < 86400000,
        )
        .slice(0, 10);
    } catch {
      return [];
    }
  }
  const previous = ref<Previous[]>(recent());
  function remember(entry?: Previous, except?: string) {
    const list = previous.value.filter(
      (x) => x.key !== except && x.key !== entry?.key,
    );
    if (entry) list.unshift(entry);
    previous.value = list.slice(0, 10);
    try {
      localStorage.setItem(archive, JSON.stringify(previous.value));
    } catch {
      /* The current session still works when recent history cannot be stored. */
    }
  }
  const state = ref<Snapshot>();
  const busy = ref(false);
  const error = ref(0);
  const offline = ref(false);
  let ticker: number,
    version = 0;
  const channel = new BroadcastChannel("aidflow-v1");
  let retry: Change | undefined;
  function failure(e: unknown) {
    return e instanceof ApiError ? e.status : 503;
  }
  async function init(scenario?: number | Config, restore?: string) {
    if (busy.value) return;
    busy.value = true;
    error.value = 0;
    version++;
    try {
      const key = localStorage.getItem(storageKey);
      let prior =
        key && state.value
          ? { key, name: state.value.config.name, at: Date.now() }
          : undefined;
      if (!restore && scenario === undefined && key) {
        try {
          if (!navigator.onLine) throw new ApiError(503);
          state.value = await request("operation");
          await preserve(key, state.value);
          offline.value = false;
          return;
        } catch (e) {
          const code = failure(e);
          if (code >= 500 || code === 429) {
            const snapshot = await restoreCache(key);
            if (snapshot) {
              state.value = snapshot;
              offline.value = true;
              return;
            }
          }
          if (code !== 401) throw e;
          await forget(key);
          prior = undefined;
        }
      }
      if (restore) {
        state.value = await request("operation", undefined, restore);
        localStorage.setItem(storageKey, restore);
      } else
        state.value =
          typeof scenario === "object"
            ? await request("simulations", scenario)
            : await request("operations", { scenario: scenario ?? 4 });
      await preserve(localStorage.getItem(storageKey), state.value);
      remember(prior, restore);
      retry = undefined;
      offline.value = false;
      channel.postMessage("reset");
    } catch (e) {
      error.value = failure(e);
      if (restore && error.value === 401) {
        await forget(restore);
        remember(undefined, restore);
      }
      offline.value = error.value === 503;
    } finally {
      busy.value = false;
    }
  }
  async function refresh() {
    if (busy.value || document.hidden || !state.value) return;
    const ticket = ++version;
    const key = localStorage.getItem(storageKey);
    try {
      const value = await request("operation");
      if (ticket === version && key === localStorage.getItem(storageKey)) {
        void preserve(key, value);
        offline.value = false;
        if (
          value.history.length !== state.value.history.length ||
          value.scenario !== state.value.scenario
        )
          state.value = value;
      }
    } catch (e) {
      if (ticket === version) {
        offline.value = true;
        if (failure(e) === 401) {
          error.value = 401;
          void forget(key);
        }
      }
    }
  }
  async function change(resource: number, action: Action) {
    if (busy.value || !state.value) return false;
    const key = localStorage.getItem(storageKey);
    const revision = state.value.history.length;
    const id =
      retry &&
      retry.revision === revision &&
      retry.resource === resource &&
      JSON.stringify(retry.action) === JSON.stringify(action)
        ? retry.id
        : crypto.randomUUID();
    busy.value = true;
    error.value = 0;
    version++;
    try {
      retry = { revision, resource, id, action };
      state.value = await request("events", retry);
      await preserve(key, state.value);
      retry = undefined;
      offline.value = false;
      channel.postMessage("update");
      return true;
    } catch (e) {
      error.value = failure(e);
      if (error.value === 401) await forget(key);
      if (error.value === 409) {
        state.value = await request("operation").catch(() => state.value);
        if (state.value) await preserve(key, state.value);
      }
      return false;
    } finally {
      busy.value = false;
    }
  }
  channel.onmessage = (e) =>
    e.data === "reset" ? location.reload() : refresh();
  onMounted(() => {
    for (const key of Object.keys(localStorage))
      if (key.startsWith(classicPrefix)) cached(key);
    window.addEventListener("online", refresh);
    init();
    ticker = window.setInterval(refresh, 15000);
    document.addEventListener("visibilitychange", refresh);
  });
  onUnmounted(() => {
    clearInterval(ticker);
    window.removeEventListener("online", refresh);
    channel.close();
    document.removeEventListener("visibilitychange", refresh);
  });
  return { state, busy, error, offline, init, change, refresh, previous };
}
