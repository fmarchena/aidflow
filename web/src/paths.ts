import distances from "../../api/src/distances.json";
import atlas from "./roads.json";

type Point = [number, number];
const routes: Record<string, number[]> = atlas.routes;
const lengths: Record<string, number> = distances;
export const roadCredit = atlas.attribution;
export const roadLicense = atlas.copyright;

// Directed paths respect mapped one-way streets. Never infer the reverse path.
export function roadKm(from: number, to: number): number | null {
  return lengths[from + "-" + to] ?? null;
}

/** WGS84 [longitude, latitude] vertices on the mapped road, in travel order. */
export function roadPath(from: number, to: number): Point[] | null {
  const indexes = routes[from + "-" + to];
  if (!indexes) return null;
  const points: Point[] = [];
  for (const index of indexes) {
    // One-based arc IDs. Negative IDs reuse the same road in reverse order.
    const arc = atlas.arcs[Math.abs(index) - 1];
    const step = index < 0 ? -2 : 2;
    const start = index < 0 ? arc.length - 2 : 0;
    for (let i = start; i >= 0 && i < arc.length; i += step) {
      if (i === start && points.length) continue;
      points.push([arc[i] / 100000, arc[i + 1] / 100000]);
    }
  }
  return points;
}
