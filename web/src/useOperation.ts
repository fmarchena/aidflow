import type { Config } from "./scenario";
import { ref, onMounted, onUnmounted } from "vue";
import {
  ApiError,
  request,
  storageKey,
  type Action,
  type Change,
  type Snapshot,
} from "./api";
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
          state.value = await request("operation");
          offline.value = false;
          return;
        } catch (e) {
          if (failure(e) !== 401) throw e;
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
      remember(prior, restore);
      retry = undefined;
      offline.value = false;
      channel.postMessage("reset");
    } catch (e) {
      error.value = failure(e);
      if (restore && error.value === 401) remember(undefined, restore);
      offline.value = error.value === 503;
    } finally {
      busy.value = false;
    }
  }
  async function refresh() {
    if (busy.value || document.hidden || !state.value) return;
    const ticket = ++version;
    try {
      const value = await request("operation");
      if (ticket === version) {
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
        if (failure(e) === 401) error.value = 401;
      }
    }
  }
  async function change(resource: number, action: Action) {
    if (busy.value || !state.value) return false;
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
      retry = undefined;
      offline.value = false;
      channel.postMessage("update");
      return true;
    } catch (e) {
      error.value = failure(e);
      if (error.value === 409)
        state.value = await request("operation").catch(() => state.value);
      return false;
    } finally {
      busy.value = false;
    }
  }
  channel.onmessage = (e) =>
    e.data === "reset" ? location.reload() : refresh();
  onMounted(() => {
    init();
    ticker = window.setInterval(refresh, 15000);
    document.addEventListener("visibilitychange", refresh);
  });
  onUnmounted(() => {
    clearInterval(ticker);
    channel.close();
    document.removeEventListener("visibilitychange", refresh);
  });
  return { state, busy, error, offline, init, change, refresh, previous };
}
