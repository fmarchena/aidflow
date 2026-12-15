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
export type Need = { site: string; item: string; qty: number; served: number };
export type Delivery = {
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
  title: string;
  members: string[];
  nodes: Point[];
  vehicles: Vehicle[];
  items: Item[];
  lots: Lot[];
  needs: Need[];
  deliveries: Delivery[];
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
