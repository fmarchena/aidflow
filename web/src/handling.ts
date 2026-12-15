import type { Board } from "./field";
export type Facility = {
  point: string;
  kind: string;
  directions: string;
  open: number;
  close: number;
  kg: number;
  cold_kg: number;
  setpoint: number | null;
  unload: number;
  backup: number;
  bays: number;
  road: boolean;
  dock: boolean;
  air: boolean;
  enabled: boolean;
};
export type Spec = {
  item: string;
  reference: string;
  low: number;
  high: number;
  interval: number;
  margin: number;
};
export type Plan = {
  start: number;
  waybill: string;
  seal: string;
  packages: number;
  mode: string;
  minutes: number;
  buffer: number;
  loading: number;
  autonomy: number;
  logger: string;
};
export type Sample = { low: number; high: number; intact: boolean };
export type Control = {
  plan: Plan;
  spec: Spec | null;
  unload: number;
  departed: number | null;
  arrived: number | null;
  readings: { at: number; by: string; stage: string; sample: Sample }[];
  alerts: string[];
  evidence?: {
    serial: string;
    kind: string;
    count: number;
    min_temp: number | null;
    max_temp: number | null;
    min_rh: number | null;
    max_rh: number | null;
    gap: boolean;
    temperature: boolean;
    humidity: boolean;
  }[];
  decision: {
    release: boolean;
    at: number;
    by: string;
    reference: string;
  } | null;
};
export function usage(b: Board, id: string) {
  let kg = 0,
    cold = 0;
  const loads = [
    ...b.lots.filter((l) => l.hub === id),
    ...b.deliveries.filter(
      (j) =>
        !["cancelled", "received"].includes(j.status) &&
        (j.to === id || (j.from === id && j.status === "reserved")),
    ),
  ];
  for (const l of loads) {
    const p = b.items.find((v) => v.id === l.item);
    if (p) {
      const grams = l.qty * p.grams;
      kg += grams;
      if (p.cold) cold += grams;
    }
  }
  return { kg: kg / 1000, cold: cold / 1000 };
}
export const paTime = (s: number) =>
  Number.isFinite(s)
    ? new Date(s * 1000 - 18000000).toISOString().slice(0, 16)
    : "";
export const minute = (s: string) =>
  Number(s.slice(0, 2)) * 60 + Number(s.slice(3));
export const clock = (n: number) =>
  String(Math.floor(n / 60)).padStart(2, "0") +
  ":" +
  String(n % 60).padStart(2, "0");
export const deci = (n: number | string) => Math.round(Number(n) * 10);
export function openAt(f: Facility, start: number, duration: number) {
  const local = minute(paTime(start).slice(11));
  return (
    f.open === f.close ||
    ((1440 + local - f.open) % 1440) + Math.max(1, duration) <=
      (1440 + f.close - f.open) % 1440
  );
}
export function access(f: Facility, kind: string) {
  return (
    f.enabled &&
    (kind === "boat"
      ? f.dock
      : ["plane", "small_plane", "helicopter"].includes(kind)
        ? f.air
        : f.road)
  );
}
export const range = (s: Spec) => s.low / 10 + " a " + s.high / 10 + " °C";
