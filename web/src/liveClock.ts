import { computed, ref, onMounted, onUnmounted, shallowRef } from "vue";
import { api, ApiError, storageKey } from "./api";
import type { T } from "./scenario";
import type { Live, Trip, Command, Mission } from "./live";

export function problem(key: string, t: T) {
  const all: Record<string, string> = {
    access: t(
      "Acceso terrestre cerrado. Prueba otro medio o cambia los accesos.",
      "Road closed. Try another mode or edit access.",
    ),
    dock: t(
      "La lancha necesita muelle en ambos puntos.",
      "A boat requires docks at both ends.",
    ),
    strip: t(
      "Falta una pista en el origen o el destino.",
      "A runway is missing at one end.",
    ),
    vehicle: t(
      "Selecciona un vehículo del centro de salida.",
      "Select a vehicle at the origin.",
    ),
    crew: t(
      "Selecciona personal con el perfil adecuado en el origen.",
      "Select qualified people at the origin.",
    ),
    hours: t(
      "El viaje de ida y vuelta supera el turno disponible.",
      "Round trip exceeds remaining shift.",
    ),
    owner: t(
      "Este auto y su titular deben viajar juntos.",
      "This car and its owner must travel together.",
    ),
    weight: t(
      "La carga supera la capacidad del vehículo.",
      "Cargo exceeds payload.",
    ),
    stock: t(
      "Faltan existencias con vigencia suficiente para la llegada.",
      "Not enough stock within the required shelf life at arrival.",
    ),
    space: t(
      "El centro no tiene espacio suficiente, contando lo que viene en camino.",
      "Insufficient storage after inbound reservations.",
    ),
    aid: t(
      "Este destino no tiene solicitudes de primeros auxilios sin asignar.",
      "No unassigned first aid requests at this destination.",
    ),
    need: t(
      "Reduce la cantidad. Parte de la necesidad ya está cubierta o en camino.",
      "Reduce quantity. Some demand is met or already in transit.",
    ),
    budget: t(
      "El presupuesto no alcanza para el viaje completo.",
      "Insufficient funds for the round trip.",
    ),
    busy: t(
      "El vehículo o el personal sigue en otra misión.",
      "Vehicle or crew is still on another trip.",
    ),
    expired: t("La fecha del lote ya pasó.", "Batch has already expired."),
    cold: t("El recurso requiere refrigeración.", "Refrigeration required."),
    duplicate: t(
      "El nombre o la localidad ya existe.",
      "Name or location already in use.",
    ),
    amount: t(
      "Indica una cantidad válida o asigna un socorrista.",
      "Enter a valid quantity or assign a responder.",
    ),
    same: t(
      "El destino debe ser diferente del origen.",
      "Choose another destination.",
    ),
    conflict: t(
      "Se actualizó la sesión desde otra pestaña. Revisa los datos.",
      "Another tab changed this session. Review the update.",
    ),
    limit: t(
      "Se alcanzó un límite. Espera un momento o inicia otro escenario.",
      "Limit reached. Wait a moment or start another scenario.",
    ),
    offline: t(
      "No se pudo sincronizar con la API. Reintenta la conexión.",
      "Cannot sync with the API. Retry the connection.",
    ),
    session: t(
      "La sesión cambió o venció. Vuelve a abrir el escenario.",
      "Session changed or expired. Reopen the scenario.",
    ),
  };
  return key
    ? all[key] ||
        t(
          "Revisa las cantidades, la disponibilidad y el destino.",
          "Check amounts, availability and destination.",
        )
    : "";
}
export function liveClock() {
  const s = shallowRef<Live>(),
    busy = ref(false),
    issue = ref(""),
    time = ref(0),
    sync = ref(false);
  const session = localStorage.getItem(storageKey);
  let version = 0,
    anchor = 0,
    reading = false,
    dead = false,
    last = 0;
  let retry: { revision: number; id: string; action: Command } | undefined;
  const bus = new BroadcastChannel("aidflow-strategy");
  async function call<R>(path = "", data?: unknown): Promise<R> {
    if (!session || session !== localStorage.getItem(storageKey))
      throw new ApiError(401);
    const r = await fetch(api + "/strategy" + path, {
      headers: {
        Accept: "application/json",
        Authorization: "Bearer " + session,
        ...(data ? { "Content-Type": "application/json" } : {}),
      },
      method: data ? "POST" : "GET",
      cache: "no-store",
      body: data ? JSON.stringify(data) : undefined,
      signal: AbortSignal.timeout(12000),
    });
    if (!r.ok) throw new ApiError(r.status);
    return await r.json();
  }
  function set(v: Live) {
    anchor = performance.now();
    s.value = v;
    time.value = v.elapsed;
    sync.value = true;
  }
  function failure(err: unknown) {
    const n = err instanceof ApiError ? err.status : 0;
    return n === 409
      ? "conflict"
      : n === 429
        ? "limit"
        : n === 401
          ? "session"
          : n === 422
            ? "invalid"
            : "offline";
  }
  async function read() {
    if (dead || reading || busy.value || document.hidden) return;
    reading = true;
    const stamp = version;
    try {
      const current = await call<Live>();
      if (version === stamp && !dead) {
        set(current);
        if (issue.value === "offline") issue.value = "";
      }
    } catch (err) {
      if (version === stamp) {
        sync.value = false;
        issue.value = failure(err);
      }
    } finally {
      reading = false;
    }
  }
  async function send(action: Command) {
    if (!s.value || busy.value) return false;
    const revision = s.value.revision;
    busy.value = true;
    version++;
    issue.value = "";
    if (
      !retry ||
      retry.revision !== revision ||
      JSON.stringify(action) !== JSON.stringify(retry.action)
    )
      retry = {
        revision,
        id: crypto.randomUUID(),
        action: JSON.parse(JSON.stringify(action)),
      };
    try {
      const r = await call<{ live: Live; problem: string | null }>(
        "/events",
        retry,
      );
      retry = undefined;
      set(r.live);
      if (r.problem) {
        issue.value = r.problem;
        return false;
      }
      bus.postMessage("refresh");
      return true;
    } catch (err) {
      issue.value = failure(err);
      return false;
    } finally {
      busy.value = false;
      if (issue.value === "conflict") void read();
    }
  }
  const quote = (order: Mission) =>
    call<{ quote: Trip | null; problem: string | null }>("/quote", order);
  function tick() {
    const board = s.value;
    if (!board || !board.rate || document.hidden) return;
    const stamp = performance.now();
    time.value = board.elapsed + ((stamp - anchor) * board.rate) / 1000;
    if (
      stamp - last > 900 &&
      (board.trips.some(
        (j) =>
          (!j.done && j.arrive <= time.value) ||
          (j.back > board.elapsed && j.back <= time.value),
      ) ||
        Math.floor(time.value / 86400) !== Math.floor(board.elapsed / 86400))
    ) {
      last = stamp;
      void read();
    }
  }
  let ticker: number, poll: number;
  onMounted(() => {
    void read();
    ticker = window.setInterval(tick, 100);
    poll = window.setInterval(read, 10000);
    bus.onmessage = read;
    document.addEventListener("visibilitychange", read);
  });
  onUnmounted(() => {
    dead = true;
    clearInterval(ticker);
    clearInterval(poll);
    bus.close();
    document.removeEventListener("visibilitychange", read);
  });
  const today = computed(() => (s.value ? iso(s.value.date, time.value) : ""));
  return { s, time, today, send, issue, busy, read, quote, sync };
}
export function iso(start: string, time: number) {
  return new Date(Date.parse(start + "T00:00:00Z") + Math.floor(time) * 1000)
    .toISOString()
    .slice(0, 10);
}
export function clock(time: number) {
  return new Date(Math.floor(time) * 1000).toISOString().slice(11, 19);
}
export function duration(time: number) {
  const mins = Math.max(0, Math.ceil(time / 60));
  return (
    (mins >= 60 ? Math.floor(mins / 60) + " h " : "") + (mins % 60) + " min"
  );
}
export function progress(j: Trip, now: number) {
  const returning = now >= j.arrive + (j.order.medic === null ? 600 : 1800);
  const start = returning
    ? j.arrive + (j.order.medic === null ? 600 : 1800)
    : j.depart;
  const end = returning ? j.back : j.arrive;
  const p = Math.max(
    0,
    Math.min(1, (Math.max(now, j.hold) - start) / (end - start)),
  );
  return {
    returning,
    p,
    km: (returning ? j.km : 0) + (returning ? j.return_km : j.km) * p,
  };
}
export function exportTrips(s: Live, t: T) {
  const header = t(
    "Viaje|Salida|Llegada prevista|Regreso previsto|Origen|Destino|Movimiento|Vehículo|Conductor o piloto|Socorrista|Producto|Unidad|Carga|Peso kg|Lotes|Km ida|Km vuelta|Recorrido ida|USD|Demora min|Recibido|Pérdida",
    "Trip|Departure|Scheduled arrival|Due back|Origin|Destination|Movement|Vehicle|Driver or pilot|Responder|Product|Unit|Cargo|Weight kg|Batches|Outbound km|Return km|Outbound route|USD|Delay min|Received|Lost",
  ).split("|");
  const date = (n: number) => iso(s.date, n) + " " + clock(n);
  const rows = s.trips.map((j, i) => {
    const m = j.order,
      b = s.bases[m.to],
      p = s.items[m.item];
    return [
      i + 1,
      date(j.start),
      date(j.arrive),
      date(j.back),
      s.bases[m.from].name,
      b.name,
      b.kind === "hub" ? t("Traslado", "Transfer") : t("Entrega", "Delivery"),
      s.fleet[m.vehicle].name,
      s.people[m.driver].name,
      m.medic === null ? "" : s.people[m.medic].name,
      p.name,
      p.unit,
      m.qty,
      (m.qty * p.grams) / 1000,
      j.lots
        .map(
          (l) => (l.expires || t("Sin caducidad", "No expiry")) + " × " + l.qty,
        )
        .join(" / "),
      j.km,
      j.return_km,
      j.road ? "OpenStreetMap" : t("Estimado", "Estimate"),
      (j.cost / 100).toFixed(2),
      j.delay / 60,
      j.done ? m.qty - j.lost : "",
      j.done ? j.lost : "",
    ];
  });
  const csv = [header, ...rows]
    .map((row) =>
      row.map((v) => '"' + String(v).replaceAll('"', '""') + '"').join(","),
    )
    .join("\r\n");
  const url = URL.createObjectURL(
    new Blob(["\uFEFF", csv], { type: "text/csv;charset=utf-8" }),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = "aidflow-viajes.csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1500);
}
