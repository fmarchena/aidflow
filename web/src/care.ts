import type { Live } from "./live";

export type Center = {
  beds: number;
  occupied: number;
  places: number;
  guests: number;
  patients: number;
  displaced: number;
  until: number;
  generator: boolean;
  fuel: number;
  warm: number;
  loss: number[];
};
export type CareState = {
  centers: Center[];
  transfers: { trip: number; admitted: boolean }[];
};
export type CareAction =
  | { type: "capacity"; base: number; kg: number; beds: number; places: number }
  | { type: "request"; site: number; patients: number; displaced: number }
  | { type: "shelter"; base: number; site: number; count: number }
  | { type: "release"; base: number; beds: number; places: number }
  | {
      type: "ambulance";
      base: number;
      site: number;
      vehicle: number;
      driver: number;
      medic: number;
    }
  | { type: "outage"; base: number; hours: number }
  | { type: "generator"; base: number; enabled: boolean }
  | { type: "refuel"; base: number; hours: number };

export function bedsReserved(s: Live, base: number) {
  return s.care.transfers.filter(
    (x) => !x.admitted && s.trips[x.trip].order.from === base,
  ).length;
}

// Extrapolate the running clock for display. The server settles losses, fuel
// and admissions when it processes the next event or refreshes the board.
export function powerAt(c: Center, elapsed: number, time: number) {
  const elapsedOutage = Math.max(0, Math.min(time, c.until) - elapsed);
  const backup = c.generator ? Math.min(c.fuel, elapsedOutage) : 0;
  const fuel = Math.max(0, c.fuel - backup);
  const outage = Math.max(0, c.until - time);
  const running = outage > 0 && c.generator && fuel > 0;
  const unpowered = outage > 0 && !running;
  const warm = unpowered
    ? (backup > 0 ? 0 : c.warm) + elapsedOutage - backup
    : 0;
  return { fuel, outage, running, unpowered, grace: Math.max(0, 7200 - warm) };
}
