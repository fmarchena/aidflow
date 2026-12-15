import type { Config, Availability, Batch } from "./scenario";
import type { Chain, Leg, Quote } from "./transport";
export const api =
  import.meta.env.VITE_API_URL || "https://k3s-demo.labsapp.space/api/aidflow";
export type Action =
  | { type: "order"; vendor: number; amount: number }
  | { type: "restock"; order: number; expires: string | null }
  | { type: "cancel_order"; order: number }
  | { type: "depart" }
  | { type: "delay"; site: number; minutes: number }
  | { type: "settle"; site: number; delivered: number; lost: number }
  | { type: "advance" }
  | { type: "discard_expired" }
  | { type: "dated_donation"; amount: number; expires: string }
  | { type: "donate"; amount: number }
  | { type: "need"; site: number; amount: number }
  | { type: "dispatch" }
  | { type: "receive"; site: number };
export type Change = {
  action: Action;
  id: string;
  revision: number;
  resource: number;
};
export type Log = {
  day?: string;
  picks?: Batch[];
  event: Change;
  at: number;
  amounts: number[];
};
export type Resource = {
  batches: Batch[];
  used_hours: number;
  need: number[];
  received: number[];
  stock: number;
  transit: number[];
};
export type Snapshot = {
  chain: Chain;
  quotes: Quote[][];
  manifests: Leg[][];
  day: string;
  availability: Availability[];
  scenario: number;
  config: Config;
  equal: number[][];
  capacity: { hubs: number; vehicles: number; teams: number; limit: number };
  resources: Resource[];
  plans: number[][];
  history: Log[];
};
export class ApiError extends Error {
  constructor(public status: number) {
    super(String(status));
  }
}
export const storageKey = "aidflow.session.v1";
export async function templates(): Promise<Config[]> {
  const res = await fetch(api + "/templates", {
    cache: "no-store",
    headers: { Accept: "application/json" },
    signal: AbortSignal.timeout(12000),
  });
  if (!res.ok) throw new ApiError(res.status);
  return res.json();
}
export async function request(
  path: "operations" | "operation" | "events" | "preview" | "simulations",
  data?: Change | { scenario: number } | Config,
  override?: string,
) {
  const key = override || localStorage.getItem(storageKey);
  const headers: Record<string, string> = { Accept: "application/json" };
  if (data) headers["Content-Type"] = "application/json";
  if (key && (path === "operation" || path === "events"))
    headers.Authorization = "Bearer " + key;
  const result = await fetch(api + "/" + path, {
    method: data ? "POST" : "GET",
    cache: "no-store",
    headers,
    body: data ? JSON.stringify(data) : undefined,
    signal: AbortSignal.timeout(12000),
  });
  if (!result.ok) throw new ApiError(result.status);
  const { token, ...snapshot } = (await result.json()) as Snapshot & {
    token?: string;
  };
  if (token) localStorage.setItem(storageKey, token);
  return snapshot;
}
