import places from "../../api/src/places.json";
import atlas from "./atlas.json";
import type { T, Config } from "./scenario";
import { display as displayName, service, sum } from "./scenario";
import type { Snapshot } from "./api";
export type City = {
  country: string;
  lat: number;
  lon: number;
  name: string;
  rank: number;
};
export const cities: Record<number, City> = places;
export const countries: Record<string, string> = atlas.countries;
export const cityIds = (country: string) =>
  Object.keys(cities)
    .map(Number)
    .filter((i) => cities[i].country === country)
    .sort((a, b) => cities[a].rank - cities[b].rank);
export type Mode = "road" | "river" | "sea" | "air";
export type Carrier = {
  mode: Mode;
  fixed_usd: number;
  cents_km: number;
  speed: number;
  cold: boolean;
};
export type Vendor = {
  name: string;
  lead: number;
  resource: number;
  limit: number;
  active: boolean;
  cents: number;
};
export type Route = {
  place: number;
  vehicle: number | null;
  km: number;
  extra: number;
};
export type Network = {
  origin: number;
  budget_usd: number;
  handling: number;
  routes: Route[];
  fleet: Carrier[];
  vendors: Vendor[];
  cold: boolean[];
  opening_cents: number;
};
export type Quote = {
  per_trip: number;
  trip_cents: number;
  km: number;
  minutes: number;
  blocked: string | null;
};
export type Leg = {
  batches: { amount: number; expires: string }[];
  site: number;
  amount: number;
  minutes: number;
  km: number;
  trips: number;
  cents: number;
  delayed: number;
  done: boolean;
  delivered: number;
  lost: number;
  returned: number;
  spoiled: number;
};
export type Run = {
  resource: number;
  date: string;
  departed: boolean;
  legs: Leg[];
};
export type Order = {
  vendor: number;
  amount: number;
  cents: number;
  due: string;
  received: boolean;
  canceled: boolean;
};
export type Chain = { spent: number; runs: Run[]; orders: Order[] };
export const modes = (t: T) => ({
  road: t("Terrestre", "Road"),
  river: t("Fluvial", "River"),
  sea: t("Marítimo", "Sea"),
  air: t("Aéreo", "Air"),
});
export const reason = (code: string, t: T) =>
  (
    ({
      closed: t("Sin acceso", "Closed"),
      inactive: t("Vehículo inactivo", "Inactive vehicle"),
      cold: t("Falta refrigeración", "Refrigeration required"),
      weight: t("Excede la carga", "Too heavy"),
      unassigned: t("Sin vehículo", "Unassigned"),
    }) as Record<string, string>
  )[code];
export const usd = (cents: number) =>
  "$" +
  (cents / 100).toLocaleString("en-US", {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
export const duration = (minutes: number) =>
  [
    Math.floor(minutes / 1440) + "d",
    Math.floor((minutes % 1440) / 60) + "h",
    (minutes % 60) + "m",
  ]
    .filter((x) => !x.startsWith("0"))
    .join(" ") || "0m";
export const totalCost = (legs: Leg[]) => sum(legs.map((l) => l.cents));
export const openRun = (s: Snapshot) =>
  s.chain.runs.find((r) => r.legs.some((l) => !l.done));
export const inbound = (s: Snapshot, i: number) =>
  sum(
    s.chain.orders.map((o) =>
      !o.canceled &&
      !o.received &&
      s.config.network?.vendors[o.vendor].resource === i
        ? o.amount
        : 0,
    ),
  );
export const carrier = (): Carrier => ({
  mode: "road",
  fixed_usd: 25,
  cents_km: 45,
  speed: 55,
  cold: false,
});
export const reference = [
  1159149505, 1159136879, 1159136885, 1159146487, 1159128465, 1159136875,
  1159122289, 1159128439,
];
export const originPA = 1159150667;
export function setup(c: Config): Network {
  return {
    origin: originPA,
    budget_usd: 3000,
    opening_cents: 0,
    handling: 45,
    fleet: c.vehicles.map(carrier),
    cold: c.supplies.map(() => false),
    vendors: [],
    routes: c.communities.map((_, i) => ({
      place: reference[i],
      vehicle: c.vehicles.length ? i % c.vehicles.length : null,
      km: 0,
      extra: 0,
    })),
  };
}
// Keep route assignments and purchase references aligned across edits of related catalogs.
export function syncNetwork(
  c: Config,
  kind: string,
  pos: number,
  remove: boolean,
) {
  const n = c.network;
  if (!n) return;
  if (kind === "communities") {
    if (remove) n.routes.splice(pos, 1);
    else if (!n.routes[pos])
      n.routes.push({
        place:
          cityIds(cities[n.origin].country).find(
            (id) => id !== n.origin && !n.routes.some((r) => r.place === id),
          ) ?? reference[pos],
        vehicle: null,
        km: 0,
        extra: 0,
      });
  }
  if (kind === "vehicles") {
    if (remove) {
      n.fleet.splice(pos, 1);
      for (const r of n.routes)
        if (r.vehicle !== null) {
          if (r.vehicle === pos) r.vehicle = null;
          else if (r.vehicle > pos) r.vehicle--;
        }
    } else if (!n.fleet[pos]) n.fleet.push(carrier());
  }
  if (kind === "supplies") {
    if (remove) n.cold.splice(pos, 1);
    else if (!n.cold[pos] || service(c.supplies[pos])) n.cold[pos] = false;
    if (remove || service(c.supplies[pos]))
      n.vendors = n.vendors.filter((v) => v.resource !== pos);
    if (remove)
      n.vendors.forEach((v) => {
        if (v.resource > pos) v.resource--;
      });
  }
}

export function downloadManifest(s: Snapshot, t: T) {
  const n = s.config.network;
  if (!n) return;
  const head = t(
    "Envío|Día|Origen|Comunidad|Destino|País|Vehículo|Modo|Refrigerado|Producto|Unidad|Lotes|Carga|Peso kg|Viajes|Km ida|Km totales|USD|Min previstos|Demora min|Estado|Entregado|Devuelto|Pérdida|Caducado",
    "Shipment|Day|Origin|Community|Destination|Country|Vehicle|Mode|Refrigerated|Product|Unit|Batches|Load|Weight kg|Trips|One-way km|Total km|USD|Planned min|Delay min|Status|Delivered|Returned|Lost|Expired",
  ).split("|");
  const rows = s.chain.runs.flatMap((run, i) =>
    run.legs.map((l) => {
      const r = n.routes[l.site],
        v = r.vehicle!,
        supply = s.config.supplies[run.resource],
        city = cities[r.place];
      const dates = l.batches.map((b) => b.expires + " × " + b.amount);
      const undated = l.amount - sum(l.batches.map((b) => b.amount));
      if (undated)
        dates.push(t("Sin caducidad", "No expiry") + " × " + undated);
      return [
        i + 1,
        run.date,
        cities[n.origin].name,
        s.config.communities[l.site].name,
        city.name,
        countries[city.country],
        displayName(s.config.vehicles[v].name, t),
        modes(t)[n.fleet[v].mode],
        n.fleet[v].cold ? t("Sí", "Yes") : "No",
        displayName(supply.name, t),
        displayName(supply.unit, t),
        dates.join(" / "),
        l.amount,
        (l.amount * supply.grams) / 1000,
        l.trips,
        l.km,
        2 * l.km * l.trips,
        (l.cents / 100).toFixed(2),
        l.minutes,
        l.delayed,
        l.done
          ? t("Cerrado", "Closed")
          : run.departed
            ? t("En ruta", "En route")
            : t("Preparado", "Packed"),
        l.delivered,
        l.returned,
        l.lost,
        l.spoiled,
      ];
    }),
  );
  const blob = new Blob(
    [
      "\uFEFF" +
        [head, ...rows]
          .map((row) =>
            row
              .map((v) => '"' + String(v).replaceAll('"', '""') + '"')
              .join(","),
          )
          .join("\r\n"),
    ],
    { type: "text/csv;charset=utf-8" },
  );
  const url = URL.createObjectURL(blob),
    a = document.createElement("a");
  a.href = url;
  a.download = "aidflow-manifest.csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}
