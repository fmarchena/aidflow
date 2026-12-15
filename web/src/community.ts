import { api, ApiError } from "./api";
export const skills = [
  "driver",
  "warehouse",
  "first_aid",
  "logistics",
  "translation",
  "other",
] as const;
export type Skill = (typeof skills)[number];
export type Mode = "own" | "ride" | "self"; // own vehicle, needs pickup, independent
export type Call = {
  assigned: number;
  id: string;
  hub: string;
  site: string;
  item: string | null;
  skill: Skill | null;
  seats: number;
  until: string;
  open: boolean;
};
export type Listing = {
  id: string;
  place: number;
  origin: number;
  urgent: boolean;
  until: string;
  goods: null | {
    name: string;
    unit: string;
    qty: number;
    cold: boolean;
    dated: boolean;
    min_days: number;
    local_only: boolean;
  };
  skill: Skill | null;
  seats: number;
};
export type Gift = {
  type: "gift";
  source: "company" | "community";
  origin: string;
  qty: number;
  food: boolean;
  expires: string | null;
};
export type Volunteer = {
  type: "volunteer";
  skill: Skill;
  place: number;
  mode: Mode;
  seats: number;
  kg: number;
  hours: number;
  date: string;
};
export type Help = Gift | Volunteer;
export type Application = {
  call: string | null;
  alias: string;
  email: string;
  consent: boolean;
  help: Help;
};
export type Stage =
  | "pending"
  | "declined"
  | "withdrawn"
  | "adopted"
  | "approved"
  | "planned"
  | "outbound"
  | "serving"
  | "returning"
  | "completed"
  | "cancelled";
export type Ride = {
  join?: string | null;
  vehicle: string | null;
  driver: string | null;
  seats: number;
  at: string;
  minutes: number;
  verified: boolean;
}; // at ISO YYYY-MM-DDTHH:mm Panama; seats incl volunteer, EXCLUDING fleet driver
export type Entry = Application & {
  id: string;
  stage: Stage;
  created: string;
  ride: Ride | null;
  donation: string | null;
  history: { at: string; stage: Stage }[];
};
export type Trace = {
  status: "offered" | "approved" | "received" | "rejected";
  offered: number;
  approved: number;
  accepted: number;
  stored: number;
  reserved: number;
  en_route: number;
  held?: number;
  arrived: number;
  delivered: number;
  lost: number;
  untracked: number;
  destinations: { place: number; qty: number }[];
};
export type Progress = Pick<Entry, "stage" | "created" | "history" | "help"> & {
  place: number | null;
  origin: number | null;
  goods: string | null;
  unit: string | null;
  trace: Trace | null;
  ride: null | { at: string; minutes: number };
};
export async function community<T>(
  endpoint: "map" | "apply" | "track" | "withdraw",
  body?: unknown,
): Promise<T> {
  const res = await fetch(api + "/community/" + endpoint, {
    method: body ? "POST" : "GET",
    redirect: "error",
    cache: "no-store",
    signal: AbortSignal.timeout(16000),
    headers: {
      Accept: "application/json",
      ...(body ? { "Content-Type": "application/json" } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (!res.ok) throw new ApiError(res.status);
  return res.json();
}
import type { T } from "./scenario";
export const skillName = (skill: Skill, t: T) =>
  ({
    driver: t("Conducción", "Driving"),
    warehouse: t("Almacén", "Warehouse"),
    first_aid: t("Primeros auxilios", "First aid"),
    logistics: t("Logística", "Logistics"),
    translation: t("Interpretación", "Interpreting"),
    other: t("Apoyo general", "General support"),
  })[skill];
