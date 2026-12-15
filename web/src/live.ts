export type Kind =
  | "truck"
  | "car"
  | "ambulance"
  | "plane"
  | "small_plane"
  | "boat"
  | "helicopter";
export type Skill = "driver" | "pilot" | "captain" | "responder";
export type Lot = { item: number; qty: number; expires: string | null };
export type Base = {
  name: string;
  place: number;
  kind: "hub" | "site";
  kg: number;
  strip: boolean;
  dock: boolean;
  blocked: boolean;
  lots: Lot[];
  need: number[];
  served: number[];
  aid: number;
  treated: number;
};
export type Person = {
  base: number;
  name: string;
  skill: Skill;
  hours: number;
};
export type Vehicle = {
  base: number;
  name: string;
  kind: Kind;
  kg: number;
  speed: number;
  cents: number;
  cold: boolean;
  owner?: number | null;
};
export type Mission = {
  from: number;
  to: number;
  vehicle: number;
  driver: number;
  medic: number | null;
  item: number;
  qty: number;
};
export type Trip = {
  order: Mission;
  km: number;
  return_km: number;
  road: boolean;
  return_road: boolean;
  cost: number;
  start: number;
  depart: number;
  arrive: number;
  back: number;
  hold: number;
  delay: number;
  lots: Lot[];
  done: boolean;
  lost: number;
};
export type Live = {
  revision: number;
  epoch: number;
  elapsed: number;
  rate: number;
  date: string;
  budget: number;
  spent: number;
  margin: number;
  items: { name: string; unit: string; grams: number; cold: boolean }[];
  bases: Base[];
  fleet: Vehicle[];
  people: Person[];
  trips: Trip[];
};
export type Editor =
  "add_base" | "donate" | "join" | "fleet" | "access" | "need";
export type Command =
  | {
      type: "add_base";
      name: string;
      place: number;
      kind: "hub" | "site";
      kg: number;
      strip: boolean;
      dock: boolean;
    }
  | { type: "donate"; base: number; lot: Lot }
  | { type: "join"; person: Person; vehicle: Vehicle | null; cargo: Lot | null }
  | { type: "fleet"; vehicle: Vehicle }
  | {
      type: "access";
      base: number;
      blocked: boolean;
      strip: boolean;
      dock: boolean;
    }
  | { type: "need"; base: number; item: number; qty: number; aid: number }
  | { type: "dispatch"; order: Mission }
  | { type: "speed"; rate: number }
  | { type: "delay"; trip: number; minutes: number }
  | { type: "next" };
