import { api } from "./api";
import type { T } from "./scenario";
import type { City } from "./transport";

export const providers = {
  open_meteo: ["Open-Meteo", "https://open-meteo.com/"],
  gdacs: ["GDACS", "https://www.gdacs.org/"],
  emsc: ["EMSC-CSEM", "https://www.seismicportal.eu/"],
  geofon: ["GEOFON", "https://geofon.gfz.de/"],
  usgs: ["USGS", "https://earthquake.usgs.gov/"],
  cbp: ["CBP", "https://bwt.cbp.gov/"],
  tomtom: ["TomTom", "https://www.tomtom.com/traffic-index/"],
} as const;
export type Provider = keyof typeof providers;
export const sources = Object.keys(providers) as Provider[];

type Weather = {
  place: number;
  temp: number;
  mm: number;
  wind: number;
  gust: number;
  code: number;
};
type Alert = {
  id: string;
  kind: string;
  lat: number;
  lon: number;
  radius: number;
  level: number;
  mag: number | null;
  title?: string;
  url?: string;
  group?: string;
};
type Border = { id: string; place: number; title: string; delay: number };
type Flow = {
  place: number;
  speed: number;
  free: number;
  confidence: number;
  closed: boolean;
};
type Data = {
  open_meteo: Weather;
  gdacs: Alert;
  usgs: Alert;
  emsc: Alert;
  geofon: Alert;
  cbp: Border;
  tomtom: Flow;
  community: { place: number; minutes: number; closed: boolean };
};
type Entry<K extends keyof Data> = {
  source: K;
  key: string;
  fetched: number;
  until: number;
  data: Data[K] & { at: number };
};
export type Signal = { [K in keyof Data]: Entry<K> }[keyof Data];
export type Feed = {
  now: number;
  sources: {
    source: Provider;
    fetched: number;
    status: "ok" | "error" | "unconfigured";
  }[];
  rows: Signal[];
};

export async function fetchSignals(signal: AbortSignal): Promise<Feed> {
  const response = await fetch(api + "/signals", {
    signal,
    cache: "no-store",
    credentials: "omit",
    headers: { Accept: "application/json" },
  });
  if (!response.ok) throw new Error("signals");
  const feed: Feed = await response.json();
  if (
    !Number.isSafeInteger(feed.now) ||
    !Array.isArray(feed.sources) ||
    !Array.isArray(feed.rows)
  )
    throw new Error("invalid signals");
  feed.rows = feed.rows.filter(
    (r) =>
      r?.data &&
      (r.source === "community" || sources.includes(r.source)) &&
      Number.isFinite(r.until) &&
      Number.isFinite(r.data.at),
  );
  return feed;
}

// Only allow an official destination for the exact alert being displayed.
type Report = Entry<"gdacs" | "usgs" | "emsc" | "geofon">;
export function alertLink(row: Report) {
  const { id, kind, url } = row.data;
  if (!url || !id || id !== row.key || !url.startsWith("https://")) return;
  if (
    row.source === "emsc" &&
    /^[0-9]{1,32}$/.test(id) &&
    url ===
      "https://www.emsc-csem.org/Earthquake_information/earthquake.php?id=" + id
  )
    return url;
  if (
    row.source === "geofon" &&
    /^[a-zA-Z0-9]{1,32}$/.test(id) &&
    url === "https://geofon.gfz.de/eqinfo/event.php?id=" + id
  )
    return url;
  if (
    row.source === "usgs" &&
    /^[a-zA-Z0-9]{1,32}$/.test(id) &&
    url === providers.usgs[1] + "earthquakes/eventpage/" + id
  )
    return url;
  if (
    row.source === "gdacs" &&
    /^[A-Z]{2}[0-9]{1,30}$/.test(id) &&
    id.startsWith(kind) &&
    url ===
      providers.gdacs[1] +
        "report.aspx?eventtype=" +
        kind +
        "&eventid=" +
        id.slice(2)
  )
    return url;
}

// The API chooses a reference estimate. Always keep the original links and
// magnitudes, including while a primary reading expires between two polls.
export function reports(rows: Signal[], city: City) {
  const groups = new Map<string, Report[]>();
  for (const r of rows) {
    if (
      r.source !== "gdacs" &&
      r.source !== "usgs" &&
      r.source !== "emsc" &&
      r.source !== "geofon"
    )
      continue;
    const key = r.data.group ?? r.source + ":" + r.key;
    const group = groups.get(key) ?? [];
    if (!r.data.group) group.unshift(r);
    else group.push(r);
    groups.set(key, group);
  }
  return Array.from(groups.values(), ([primary, ...others]) => ({
    ...primary,
    km: distance(city, primary.data),
    href: alertLink(primary),
    others: others.map((other) => ({ ...other, href: alertLink(other) })),
  })).sort((a, b) => a.km - b.km);
}

export function distance(city: City, point: { lat: number; lon: number }) {
  const r = Math.PI / 180;
  const h =
    Math.sin(((city.lat - point.lat) * r) / 2) ** 2 +
    Math.cos(city.lat * r) *
      Math.cos(point.lat * r) *
      Math.sin(((city.lon - point.lon) * r) / 2) ** 2;
  return 12742 * Math.asin(Math.min(1, Math.sqrt(h)));
}
export function eventName(kind: string, t: T) {
  const names: Record<string, string> = {
    EQ: t("Sismo", "Earthquake"),
    FL: t("Inundación", "Flood"),
    TC: t("Ciclón tropical", "Tropical cyclone"),
    WF: t("Incendio forestal", "Wildfire"),
    VO: t("Actividad volcánica", "Volcanic activity"),
    DR: t("Sequía", "Drought"),
    TS: "Tsunami",
  };
  return names[kind] ?? t("Evento regional", "Regional event");
}
