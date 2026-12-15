import type { CareState, CareAction } from "./care";
export type Hazard = {
  kind: "flood" | "hurricane" | "quake" | "wildfire" | "bridge";
  base: number;
  start: number;
  end: number;
  severity: number;
  stage: number;
  via: number | null;
};
export type Bulletin = {
  at: number;
  code: string;
  base: number;
  trip: number | null;
  minutes: number;
  km: number;
};
export type Motion = {
  env_out?: number;
  env_return?: number;
  blocked: boolean;
  legs: { start: number; end: number; from: number; to: number }[];
  detour: boolean;
  reverse: boolean;
  fuel: number;
  rest: number;
  relief: number | null;
  due: number;
  handoff: number | null;
  breakdown: boolean;
};
export type Machine = {
  fuel: number;
  capacity: number;
  burn: number;
  odometer: number;
  due: number;
  ready: number;
  relief: number | null;
};
export type Duty = { until: number; available: boolean };
export type Proposal = {
  adverse_eta: number;
  adverse_lost: number;
  order: Mission;
  eta: number;
  cost: number;
  km: number;
  fuel: number;
  delay: number;
  lost: number;
  risk: number;
  via: number | null;
  score: number;
};
export type Advice = {
  options: Proposal[];
  evaluated: number;
  reasons: string[];
};
export type Link = {
  first: number;
  second: Mission;
  outcome: string;
  trip: number | null;
};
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
export type SiteHours = {
  open: number;
  close: number;
  unload: number;
  cold_kg: number;
};
export type Protection = {
  vehicle: number;
  passive: boolean;
  autonomy: number;
  reserve: number;
};
export type Base = {
  window?: SiteHours | null;
  bay?: { minutes: number; slots: number; held: Lot[] };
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
export type Condition = "normal" | "warning" | "heat" | "humidity" | "offline";
export type Trip = {
  thermal?: {
    probe?: { at: number; reading: Condition }[];
    setup: Protection;
    unload: number;
    held: boolean;
  } | null;
  clearance?: number;
  border_cost?: number;
  queue?: number;
  receipt?: number | null;
  motion: Motion;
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
export type EntryChecks = {
  accepted: boolean;
  manifest: boolean;
  entry: boolean;
  health: boolean;
  minutes: number;
  fee: number;
};
export type AidAction =
  | {
      type: "open";
      place: number;
      item: number;
      qty: number;
      kits: number;
      aid: number;
      extra: number;
      after: number;
      hours: number;
    }
  | { type: "clearance"; checks: EntryChecks }
  | { type: "offer"; base: number; lot: Lot; after: number; unit_cents: number }
  | {
      type: "receive";
      id: number;
      qty: number;
      inspected: boolean;
      cold: boolean;
    };
export type Live = {
  protections?: Protection[];
  corridor?: {
    site: number;
    item: number;
    update_at: number;
    updated: boolean;
    extra: number;
    deadline: number;
    result: [number, number, number, number] | null;
    checks: EntryChecks;
    offers: {
      base: number;
      lot: Lot;
      ready: number;
      unit_cents: number;
      received: number | null;
    }[];
  } | null;
  radar?: {
    enabled: boolean;
    crossing: string | null;
    checked: number;
    conditions: {
      base: number;
      source: string;
      road: number;
      air: number;
      sea: number;
      minutes: number;
      until: number;
    }[];
    applied: {
      source: string;
      key: string;
      base: number;
      at: number;
      stamp: number;
    }[];
  };
  director?: { next: number; remaining: number; seed: number } | null;
  care: CareState;
  hazards: Hazard[];
  bulletins: Bulletin[];
  next_event: number | null;
  machines: Machine[];
  duty: Duty[];
  links: Link[];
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
  | { type: "probe"; trip: number; reading: Condition }
  | { type: "window"; base: number; window: SiteHours }
  | { type: "protection"; setup: Protection }
  | { type: "international"; action: AidAction }
  | { type: "set_need"; base: number; item: number; qty: number; aid: number }
  | { type: "monitor"; enabled: boolean; crossing: string | null }
  | { type: "bay"; base: number; minutes: number; slots: number }
  | {
      type: "inspect";
      base: number;
      item: number;
      expires: string | null;
      qty: number;
    }
  | { type: "director"; seed: number; count: number }
  | {
      type: "hazard";
      kind: Hazard["kind"];
      base: number;
      severity: number;
      after: number;
      hours: number;
      via: number | null;
    }
  | { type: "care"; action: CareAction }
  | { type: "receipt"; trip: number; received: number }
  | { type: "duty"; person: number; available: boolean }
  | { type: "relief"; vehicle: number; person: number | null }
  | {
      type: "service";
      vehicle: number;
      mode: "refuel" | "maintenance" | "breakdown";
    }
  | { type: "relay"; first: Mission; second: Mission }
  | { type: "advance"; minutes: number }
  | { type: "exercise"; base: number; after: number }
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
