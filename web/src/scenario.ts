import type { Snapshot } from "./api";
export type Policy = "coverage" | "priority" | "per_capita" | "equal";
export type Community = {
  name: string;
  population: number;
  priority: number;
  wait_hours: number;
  accessible: boolean;
};
export type Role =
  "logistics" | "shelter" | "tutoring" | "companionship" | "interpretation";
export type Batch = { expires: string; amount: number };
export type Availability = {
  margin: number;
  usable: number;
  expired: number;
  short_dated: number;
  soon: number;
  undated: number;
  people: number;
  hours: number;
  picks: Batch[];
};
export const service = (x: { role?: Role }) =>
  !!x.role && x.role !== "logistics";
export const roles = (t: T) => ({
  logistics: t("Logística", "Logistics"),
  shelter: t("Refugio", "Shelter support"),
  tutoring: t("Tutoría", "Tutoring"),
  companionship: t("Acompañamiento", "Companionship"),
  interpretation: t("Interpretación", "Interpreting"),
});
export const dayLabel = (day: string, t: T) =>
  new Date(day + "T00:00:00Z").toLocaleDateString(t("es-PA", "en-US"), {
    timeZone: "UTC",
    day: "numeric",
    month: "short",
    year: "numeric",
  });
export type Supply = {
  batches?: Batch[];
  role?: Role;
  used_hours?: number;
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
  role?: Role;
  hours?: number;
  name: string;
  people: number;
  kg_per_person: number;
  active: boolean;
};
export type Config = {
  network?: import("./transport").Network;
  date: string;
  shelf_days: number;
  name: string;
  policy: Policy;
  reserve: number;
  communities: Community[];
  supplies: Supply[];
  hubs: Hub[];
  vehicles: Vehicle[];
  teams: Team[];
};
export type Catalog = Exclude<
  keyof Config,
  "network" | "date" | "shelf_days" | "name" | "policy" | "reserve"
>;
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
    "Red de Panamá": t(s, "Panama network"),
    "Lancha 03": t(s, "Boat 03"),
    "Crecida del río": t(s, "River flooding"),
    "Tormenta costera": t(s, "Coastal storm"),
    "Sequía regional": t(s, "Regional drought"),
    "Agua potable": t(s, "Drinking water"),
    "Raciones frías": t(s, "Chilled meals"),
    raciones: t(s, "meals"),
    Botiquines: t(s, "First aid kits"),
    "Auto solidario": t(s, "Volunteer car"),
    "Avioneta 01": t(s, "Light plane 01"),
    "Avión de carga": t(s, "Cargo plane"),
    "Lancha 01": t(s, "Boat 01"),
    "Ambulancia 01": t(s, "Ambulance 01"),
    "Helicóptero 01": t(s, "Helicopter 01"),
    "Camión 02": t(s, "Truck 02"),
    "Auto 03": t(s, "Car 03"),
    "Refugio comunitario": t(s, "Community shelter"),
    Acompañamiento: t(s, "Companionship"),
    "Red de apoyo": t(s, "Support network"),
    Alimentos: t(s, "Food parcels"),
    Higiene: t(s, "Hygiene kits"),
    cajas: t(s, "boxes"),
    "Camión 01": t(s, "Truck 01"),
    "Camioneta 02": t(s, "Van 02"),
    "Brigada Norte": t(s, "North team"),
    "Brigada Sur": t(s, "South team"),
  };
  if (/^Equipo \d{2}$/.test(s)) return t(s, s.replace("Equipo", "Team"));
  if (/^Socorrista \d+$/.test(s))
    return t(s, s.replace("Socorrista", "Responder"));
  return Object.hasOwn(labels, s) ? labels[s] : s;
};
export const pct = (a: number, b: number) =>
  b ? Math.floor((a * 100) / b) : 100;
export const sum = (v: number[]) => v.reduce((a, b) => a + b, 0);
export function limits(s: Snapshot, i: number, t: T) {
  const c = s.config,
    r = s.resources[i],
    pack = c.supplies[i].grams;
  const a = s.availability[i],
    human = service(c.supplies[i]);
  const inventory = human
    ? a.usable
    : Math.floor((a.usable * (100 - c.reserve)) / 100);
  const trips = sum(
    c.vehicles.map((v) =>
      v.active && !human ? Math.floor((v.kg * 1000) / pack) * v.trips : 0,
    ),
  );
  const available = sum(
    r.need.map((n, j) =>
      c.communities[j].accessible ? n - r.received[j] - r.transit[j] : 0,
    ),
  );
  const caps = human
    ? [
        { name: t("Horas disponibles", "Available hours"), value: a.usable },
        { name: t("Demanda accesible", "Reachable demand"), value: available },
      ]
    : [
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
  if (
    !human &&
    c.network &&
    sum(s.plans[i]) < Math.min(...caps.map((x) => x.value))
  )
    caps.push({
      name: t("Rutas y presupuesto", "Routes and budget"),
      value: sum(s.plans[i]),
    });
  const min = Math.min(...caps.map((x) => x.value));
  return {
    caps,
    min,
    reason: caps
      .filter((x) => x.value === min)
      .map((x) => x.name)
      .join(" · "),
    held: a.usable - inventory,
  };
}
export function fromCurrent(state: Snapshot): Config {
  const config = JSON.parse(JSON.stringify(state.config)) as Config;
  config.date = state.day;
  if (config.network) config.network.opening_cents = state.chain.spent;
  for (const [i, s] of config.supplies.entries()) {
    const r = state.resources[i];
    s.stock = r.stock;
    s.batches = r.batches.map((x) => ({ ...x }));
    s.used_hours = r.used_hours;
    s.need = [...r.need];
    s.received = [...r.received];
  }
  return config;
}
