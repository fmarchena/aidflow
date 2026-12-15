import type { Trip } from "./live";
import { roadPath } from "./paths";
import detours from "../../api/src/detours.json";

type Point = [number, number];
type Bypass = {
  cut: number;
  fork: number;
  join: number;
  extra: number;
  points: number[];
};
const paths: Record<string, Bypass> = detours;
const cache = new Map<string, Point[]>();
// Keep the illustrated closure aligned with the simulated disruption point.
export function closureFraction(from: number, to: number): number {
  return (paths[from + "-" + to]?.cut ?? 7000) / 10000;
}
export function viaPath(from: number, to: number): Point[] | undefined {
  const key = from + "-" + to;
  if (cache.has(key)) return cache.get(key);
  const alt = paths[key],
    raw = roadPath(from, to);
  if (!alt || !raw) return;
  const points: Point[] = [];
  for (let i = 0; i < alt.points.length; i += 2)
    points.push([alt.points[i] / 100000, alt.points[i + 1] / 100000]);
  function near([x, y]: Point) {
    let index = 0,
      best = Infinity;
    raw!.forEach(([u, v], i) => {
      const d = (x - u) ** 2 + (y - v) ** 2;
      if (d < best) {
        index = i;
        best = d;
      }
    });
    return index;
  }
  const a = near(points[0]),
    b = near(points[points.length - 1]);
  const line = [...raw.slice(0, a), ...points, ...raw.slice(b + 1)];
  cache.set(key, line);
  return line;
}
export function motionProgress(j: Trip, now: number) {
  if (j.motion.blocked) now = Math.min(now, j.hold);
  const legs = j.motion.legs;
  let meters = 0;
  for (const l of legs) {
    if (now < l.start) break;
    meters =
      l.from +
      (l.to - l.from) *
        Math.min(1, (now - l.start) / Math.max(1, l.end - l.start));
    if (now < l.end) break;
  }
  const km = meters / 1000;
  const returning = km > j.km;
  return {
    returning,
    km,
    p: Math.max(
      0,
      Math.min(1, returning ? (km - j.km) / j.return_km : km / j.km),
    ),
  };
}
