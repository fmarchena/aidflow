import type { User } from "./auth";
export type Operation = {
  id: string;
  title: string;
  enabled: boolean;
  revision: number;
};
export type Point = { id: string; name: string; place: number; hub: boolean };
export type Vehicle = {
  id: string;
  name: string;
  kind: string;
  capacity: number;
  cold: boolean;
};
export type Item = {
  id: string;
  name: string;
  unit: string;
  grams: number;
  cold: boolean;
};
export type Lot = {
  hub: string;
  item: string;
  code: string;
  expires: string | null;
  qty: number;
};
export type Need = {
  site: string;
  item: string;
  qty: number;
  served: number;
  urgent: boolean;
};
export type Delivery = {
  control?: import("./handling").Control | null;
  id: string;
  from: string;
  to: string;
  operator: string;
  vehicle: string;
  item: string;
  qty: number;
  manifest: Lot[];
  status: "reserved" | "en_route" | "arrived" | "received" | "cancelled";
  received: number;
  loss: number;
  note: string;
};
export type Board = {
  facilities: import("./handling").Facility[];
  specs: import("./handling").Spec[];
  calls: import("./community").Call[];
  rides: { id: string; driver: string | null; vehicle: string | null }[];
  title: string;
  members: string[];
  nodes: Point[];
  vehicles: Vehicle[];
  items: Item[];
  lots: Lot[];
  needs: Need[];
  deliveries: Delivery[];
  policy: DonationPolicy;
  donations: Donation[];
};
export type Detail = {
  id: string;
  enabled: boolean;
  revision: number;
  board: Board;
  crew: (User & { active: boolean; approved?: boolean; ready?: boolean })[];
  directory: User[];
  history: {
    username: string;
    at: string;
    revision: number;
    action: { type: string; [key: string]: unknown };
  }[];
};
export const panamaToday = () =>
  new Date(Date.now() - 5 * 3600000).toISOString().slice(0, 10);
export type DonationPolicy = {
  tracked: boolean;
  requested: boolean;
  min_days: number;
  expiry: boolean;
  local_only: boolean;
  independent: boolean;
};
export type DonationReason =
  | "damage"
  | "cold"
  | "missing"
  | "documents"
  | "expiry"
  | "unneeded"
  | "withdrawn";
export type Donation = {
  id: string;
  author: string;
  offered_on: string;
  closed_on: string | null;
  approved_by: string | null;
  resolved_by: string | null;
  offer: {
    hub: string;
    item: string;
    qty: number;
    code: string;
    expires: string | null;
    reference: string;
    origin: string;
    food: boolean;
    source: "company" | "community" | "organization" | "government";
  };
  status: "offered" | "approved" | "rejected" | "received";
  review: { qty: number; clearance: string } | null;
  receipt: {
    qty: number;
    inspected: boolean;
    temperature_ok: boolean;
    reason: DonationReason | null;
  } | null;
  rejection: DonationReason | null;
};
export function shortage(
  b: Board,
  item: string,
  except = "",
  today = panamaToday(),
) {
  const requested = b.needs.reduce(
    (sum, n) => (n.item === item ? sum + n.qty - n.served : sum),
    0,
  );
  const incoming = b.deliveries.reduce(
    (sum, d) =>
      d.item === item && ["reserved", "en_route", "arrived"].includes(d.status)
        ? sum + d.qty
        : sum,
    0,
  );
  const stock = b.lots.reduce(
    (sum, l) =>
      l.item === item && (!l.expires || l.expires >= today) ? sum + l.qty : sum,
    0,
  );
  const approved = b.donations.reduce(
    (sum, d) =>
      d.id !== except && d.offer.item === item && d.status === "approved"
        ? sum + (d.review?.qty ?? 0)
        : sum,
    0,
  );
  return Math.max(0, requested - incoming - stock - approved);
}
export function demandIndex(b: Board) {
  const result = new Map<
    string,
    Map<string, { need: Need; incoming: number; open: number }>
  >();
  for (const n of b.needs) {
    if (!result.has(n.site)) result.set(n.site, new Map());
    result
      .get(n.site)!
      .set(n.item, { need: n, incoming: 0, open: n.qty - n.served });
  }
  for (const d of b.deliveries) {
    if (d.status === "received" || d.status === "cancelled") continue;
    const row = result.get(d.to)?.get(d.item);
    if (row) {
      row.incoming += d.qty;
      row.open -= d.qty;
    }
  }
  return result;
}
