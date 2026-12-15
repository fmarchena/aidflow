import { api } from "./api";
import type { T } from "./scenario";

export type Source = "phone" | "external" | "traccar";
export type Point = {
  lat: number;
  lon: number;
  at: number;
  accuracy: number | null;
};
export type Track = {
  fixed?: boolean;
  telemetry?: import("./telemetry").SensorStatus;
  id: string;
  vehicle: string;
  actor: string;
  source: Source;
  device: number;
  expires: number;
  accepted: boolean;
  enabled: boolean;
  points: Point[];
};
export type Feed = { now: number; tracks: Track[] };
export type Issued = { id: string; key?: string };
export const lastPoint = (track: Track) => track.points.at(-1);
export const recent = (track: Track, now: number) =>
  now - (lastPoint(track)?.at ?? 0) <= 60_000;
export const sourceLabel = (source: Source, t: T) =>
  ({
    phone: t("Teléfono", "Phone"),
    external: t("Equipo HTTPS", "HTTPS tracker"),
    traccar: "Traccar",
  })[source];
export function trackLabel(track: Track, now: number, t: T) {
  if (!track.accepted) return t("Por aceptar", "Awaiting consent");
  if (!track.enabled) return t("Falta emitir clave", "Needs a key");
  const last = lastPoint(track);
  if (!last) return t("Sin posiciones", "No positions");
  const seconds = Math.max(0, Math.floor((now - last.at) / 1000));
  return recent(track, now)
    ? t("Hace ", "") + seconds + " s" + t("", " ago")
    : t("Sin señal reciente · ", "Stale · ") +
        Math.floor(seconds / 60) +
        " min";
}

export function locationFix(): Promise<Point> {
  // One fix per request. No service worker, background watch or local storage.
  return new Promise((resolve, reject) => {
    navigator.geolocation.getCurrentPosition(
      ({ coords, timestamp }) =>
        resolve({
          lat: coords.latitude,
          lon: coords.longitude,
          at: Math.floor(timestamp),
          accuracy: coords.accuracy,
        }),
      reject,
      { maximumAge: 0, enableHighAccuracy: true, timeout: 14_000 },
    );
  });
}

// Lifecycle cleanup may run while the document is being unloaded. Keep the
// bearer in the request header even then. Unsent locations are never queued.
export async function revokePhone(op: string, id: string, token: string) {
  if (!token) return false;
  try {
    const response = await fetch(api + "/gps/stop", {
      method: "POST",
      cache: "no-store",
      credentials: "omit",
      keepalive: true,
      referrerPolicy: "no-referrer",
      redirect: "error",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
        Accept: "application/json",
      },
      body: JSON.stringify({ op, id }),
      signal: AbortSignal.timeout(8000),
    });
    return response.ok || response.status === 404;
  } catch {
    return false;
  }
}
