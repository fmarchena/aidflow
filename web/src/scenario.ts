import type { Snapshot } from "./api";
export type Policy = "coverage" | "priority" | "per_capita" | "equal";
export type Community = {
  name: string;
  population: number;
  priority: number;
  wait_hours: number;
  accessible: boolean;
};
export type Supply = {
  name: string;
  unit: string;
  grams: number;
  stock: number;
  need: number[];
  received: number[];
};
export type Hub = { name: string; kg: number; active: boolean };
export type Vehicle = Hub & { trips: number };
export type Team = {
  name: string;
  people: number;
  kg_per_person: number;
  active: boolean;
};
export type Config = {
  name: string;
  policy: Policy;
  reserve: number;
  communities: Community[];
  supplies: Supply[];
  hubs: Hub[];
  vehicles: Vehicle[];
  teams: Team[];
};
export type Catalog = Exclude<keyof Config, "name" | "policy" | "reserve">;
export type T = (es: string, en: string) => string;
export const policyNames = (t: T) => ({
  coverage: t("Menor cobertura", "Lowest coverage"),
  priority: t("Urgencia y espera", "Urgency and wait"),
  per_capita: t("Por habitante", "Per capita"),
  equal: t("Turnos iguales", "Equal turns"),
});
export const policyNotes = (t: T) => ({
  coverage: t(
    "Primero las comunidades con menor porcentaje cubierto.",
    "Start with the lowest percentage covered.",
  ),
  priority: t(
    "Se prioriza la menor cobertura ajustada por prioridad y espera. Con 24 h de espera, el peso de la demanda se duplica.",
    "Start with the lowest coverage adjusted for priority and waiting time. A 24-hour wait doubles the demand weight.",
  ),
  per_capita: t(
    "Primero quien tenga menos unidades recibidas por persona.",
    "Serve the lowest number of units received per person first.",
  ),
  equal: t(
    "Una unidad por turno en cada comunidad, hasta cubrir su necesidad.",
    "One unit per turn per community until its need is covered.",
  ),
});
export const display = (s: string, t: T) => {
  const labels: Record<string, string> = {
    "Crecida del río": t(s, "River flooding"),
    "Tormenta costera": t(s, "Coastal storm"),
    "Sequía regional": t(s, "Regional drought"),
    "Agua potable": t(s, "Drinking water"),
    Alimentos: t(s, "Food parcels"),
    Higiene: t(s, "Hygiene kits"),
    cajas: t(s, "boxes"),
    "Camión 01": t(s, "Truck 01"),
    "Camioneta 02": t(s, "Van 02"),
    "Brigada Norte": t(s, "North team"),
    "Brigada Sur": t(s, "South team"),
  };
  return Object.hasOwn(labels, s) ? labels[s] : s;
};
export const pct = (a: number, b: number) =>
  b ? Math.floor((a * 100) / b) : 100;
export const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
export function limits(s: Snapshot, i: number, t: T) {
  const c = s.config,
    r = s.resources[i],
    pack = c.supplies[i].grams;
  const inventory = Math.floor((r.stock * (100 - c.reserve)) / 100);
  const trips = sum(
    c.vehicles.map((v) =>
      v.active ? Math.floor((v.kg * 1000) / pack) * v.trips : 0,
    ),
  );
  const available = sum(
    r.need.map((n, j) =>
      c.communities[j].accessible ? n - r.received[j] - r.transit[j] : 0,
    ),
  );
  const caps = [
    {
      name: t("Existencias tras la reserva", "Stock after reserve"),
      value: inventory,
    },
    { name: t("Transporte", "Vehicles"), value: trips },
    {
      name: t("Centros de acopio", "Relief hubs"),
      value: Math.floor((s.capacity.hubs * 1000) / pack),
    },
    {
      name: t("Voluntariado", "Volunteers"),
      value: Math.floor((s.capacity.teams * 1000) / pack),
    },
    { name: t("Demanda accesible", "Reachable demand"), value: available },
  ];
  const min = Math.min(...caps.map((x) => x.value));
  return {
    caps,
    min,
    reason: caps
      .filter((x) => x.value === min)
      .map((x) => x.name)
      .join(" · "),
    held: r.stock - inventory,
  };
}
export function fromCurrent(state: Snapshot): Config {
  const config = JSON.parse(JSON.stringify(state.config)) as Config;
  for (const [i, s] of config.supplies.entries()) {
    const r = state.resources[i];
    s.stock = r.stock;
    s.need = [...r.need];
    s.received = [...r.received];
  }
  return config;
}
