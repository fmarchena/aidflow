const api =
  import.meta.env.VITE_API_URL || "https://k3s-demo.labsapp.space/api/aidflow";
export type Action =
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
export type Log = { event: Change; at: number; amounts: number[] };
export type Resource = {
  need: number[];
  received: number[];
  stock: number;
  transit: number[];
};
export type Snapshot = {
  scenario: number;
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
export async function request(
  path: "operations" | "operation" | "events",
  data?: Change | { scenario: number },
) {
  const key = localStorage.getItem(storageKey);
  const headers: Record<string, string> = { Accept: "application/json" };
  if (data) headers["Content-Type"] = "application/json";
  if (key && path !== "operations") headers.Authorization = "Bearer " + key;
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
