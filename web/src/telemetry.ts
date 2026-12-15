import {
  computed,
  onMounted,
  onUnmounted,
  ref,
  shallowRef,
  watch,
  type Ref,
} from "vue";
import type { Detail } from "./field";
import type { Trip } from "./live";
import type { T } from "./scenario";
import { useAuth } from "./auth";
export type Sample = {
  at: number;
  temp: number;
  rh: number;
  mv: number | null;
};
export type Binding = {
  id: string;
  serial: string;
  target: string;
  kind: "vehicle" | "chamber" | "container";
  settings: {
    low: number;
    high: number;
    rh_low: number;
    rh_high: number;
    interval: number;
  };
  started: number;
  expires: number;
  stopped: number | null;
  enabled: boolean;
  samples: Sample[];
};
export type SensorFeed = { now: number; bindings: Binding[] };
export type SensorStatus = {
  status: string;
  text: string;
  description: string;
};
export function exerciseReading(j: Trip, time: number, t: T) {
  const history = j.thermal?.probe ?? [],
    state = history.at(-1)?.reading ?? "normal";
  const age = Math.floor((Math.min(time, j.arrive) - j.start) / 60);
  const wave = Math.sin(age / 6);
  const temp =
    state === "warning" ? 7.7 : state === "heat" ? 11.5 : 5 + wave * 0.4;
  const humidity = state === "humidity" ? 88 : Math.round(55 + wave * 3);
  const alarm = history.some((x) => !["normal", "warning"].includes(x.reading));
  return {
    text:
      state === "offline"
        ? t("Sin señal", "Offline")
        : temp.toFixed(1) + " °C · " + humidity + "%",
    status: alarm ? "alert" : state === "warning" ? "warning" : "ok",
  };
}
export const degree = (n: number) => Number((n / 1000).toFixed(3)) + " °C";
export const rh = (n: number) => Number((n / 1000).toFixed(3)) + "%";
export function monitor(
  b: Binding,
  now: number,
  t: T,
  d: Detail,
): SensorStatus {
  const p = b.samples.at(-1),
    s = b.settings;
  const text = p ? degree(p.temp) + " · " + rh(p.rh) : "—";
  function result(status: string, description: string) {
    return { status, text, description };
  }
  if (b.stopped || now >= b.expires)
    return result("closed", t("Finalizado", "Ended"));
  if (!b.enabled)
    return result("alert", t("Vínculo inactivo", "Inactive assignment"));
  const active = d.board.deliveries.find(
    (j) =>
      ["reserved", "en_route"].includes(j.status) &&
      (b.kind === "container"
        ? j.id === b.target
        : b.kind === "vehicle" && j.vehicle === b.target),
  );
  const profile = active?.control?.spec;
  const span = 60 * Math.min(s.interval, profile?.interval ?? 1440);
  if (now - (p?.at ?? b.started) > span)
    return result("alert", t("Señal atrasada", "Stale readings"));
  if (!p) return result("pending", t("Esperando lectura", "Waiting for data"));
  const stored =
    b.kind === "chamber"
      ? d.board.specs.filter((spec) =>
          d.board.lots.some(
            (l) => l.hub === b.target && l.item === spec.item && l.qty > 0,
          ),
        )
      : [];
  const low =
      Math.max(s.low, profile?.low ?? -1000, ...stored.map((s) => s.low)) * 100,
    high =
      Math.min(s.high, profile?.high ?? 800, ...stored.map((s) => s.high)) *
      100;
  const outside = (x: Sample) =>
    x.temp < low ||
    x.temp > high ||
    x.rh < s.rh_low * 1000 ||
    x.rh > s.rh_high * 1000;
  if (
    (p.temp < low || p.temp > high) &&
    (p.rh < s.rh_low * 1000 || p.rh > s.rh_high * 1000)
  )
    return result(
      "alert",
      t(
        "Temperatura y humedad fuera de rango",
        "Temperature and humidity excursions",
      ),
    );
  if (outside(p))
    return result(
      "alert",
      p.temp < low || p.temp > high
        ? t("Temperatura fuera de rango", "Temperature excursion")
        : t("Humedad fuera de rango", "Humidity excursion"),
    );
  if (
    active?.control?.departed &&
    b.samples.some((x) => x.at >= active.control!.departed! && outside(x))
  )
    return result(
      "alert",
      t("Incidencia durante el viaje", "Incident during transit"),
    );
  const prev = b.samples.at(-2);
  if (prev && p.at - prev.at > span)
    return result("warning", t("Interrupción reciente", "Recent signal gap"));
  if (
    high - p.temp <= 500 ||
    p.temp - low <= 500 ||
    s.rh_high * 1000 - p.rh <= 3000 ||
    p.rh - s.rh_low * 1000 <= 3000
  )
    return result("warning", t("Cerca del límite", "Near limit"));
  // A short trend is only a warning, never a reason to hold a shipment.
  const first = b.samples.at(-3);
  if (first && prev && prev.at - first.at <= span && p.at - first.at >= 20) {
    const increasing = p.temp > prev.temp && prev.temp > first.temp,
      falling = p.temp < prev.temp && prev.temp < first.temp;
    if (increasing || falling) {
      const seconds =
        ((increasing ? high - p.temp : p.temp - low) * (p.at - first.at)) /
        Math.abs(p.temp - first.temp);
      if (seconds > 0 && seconds <= Math.min(600, span))
        return result(
          "warning",
          t("Tendencia al límite en ≈ ", "Trend to limit in ≈ ") +
            Math.ceil(seconds / 60) +
            " min",
        );
    }
  }
  return result("ok", t("En rango", "Within limits"));
}
export function useSensors(detail: Ref<Detail | undefined>, t: T) {
  const auth = useAuth();
  const rows = shallowRef<Binding[]>([]),
    failed = ref(false),
    now = ref(0);
  const scope = computed(() =>
    detail.value?.enabled &&
    auth.user.value &&
    auth.user.value.role !== "observer"
      ? detail.value.id
      : "",
  );
  let version = 0,
    alive = true,
    timer = 0;
  async function refresh() {
    const op = scope.value;
    if (!op || document.hidden || !alive) return;
    const n = ++version;
    try {
      const feed = await auth.request<SensorFeed>("/sensors/list", { op });
      if (n !== version || !alive || op !== scope.value) return;
      now.value = feed.now;
      rows.value = feed.bindings;
      failed.value = false;
    } catch {
      if (n === version && alive) {
        rows.value = [];
        failed.value = true;
      }
    }
  }
  watch(
    scope,
    () => {
      version++;
      rows.value = [];
      failed.value = false;
      void refresh();
    },
    { immediate: true },
  );
  onMounted(() => {
    timer = window.setInterval(refresh, 15000);
    document.addEventListener("visibilitychange", refresh);
  });
  onUnmounted(() => {
    alive = false;
    clearInterval(timer);
    document.removeEventListener("visibilitychange", refresh);
  });
  const sensors = computed(() =>
    detail.value
      ? rows.value.map((b) => ({
          ...b,
          ...monitor(b, now.value, t, detail.value!),
        }))
      : [],
  );
  const warnings = computed(() =>
    sensors.value.filter((s) => s.status === "warning" || s.status === "alert"),
  );
  return { sensors, warnings, now, refresh, failed };
}
