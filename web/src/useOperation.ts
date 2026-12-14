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
  async function init(scenario?: number) {
    if (busy.value) return;
    busy.value = true;
    error.value = 0;
    version++;
    try {
      if (scenario === undefined && localStorage.getItem(storageKey)) {
        try {
          state.value = await request("operation");
          offline.value = false;
          return;
        } catch (e) {
          if (failure(e) !== 401) throw e;
        }
      }
      state.value = await request("operations", { scenario: scenario ?? 0 });
      retry = undefined;
      offline.value = false;
      channel.postMessage("reset");
    } catch (e) {
      error.value = failure(e);
      offline.value = true;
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
  return { state, busy, error, offline, init, change, refresh };
}
