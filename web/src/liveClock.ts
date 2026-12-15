import { computed, ref, onMounted, onUnmounted, shallowRef } from "vue";
import { motionProgress } from "./motion";
import { api, ApiError, storageKey } from "./api";
import type { T } from "./scenario";
import type { Live, Trip, Command, Mission } from "./live";

export function problem(key: string, t: T) {
  const all: Record<string, string> = {
    origin_pa: t(
      "Activa la red de Panamá y selecciona un centro panameño.",
      "Use the Panama network and select a Panamanian hub.",
    ),
    clearance: t(
      "Completa la coordinación de entrada en Panamá → Costa Rica antes de despachar.",
      "Complete entry checks in Panama → Costa Rica before dispatch.",
    ),
    sanitary: t(
      "Confirma la revisión sanitaria simulada para botiquines y carga fría.",
      "Confirm the simulated health review for first aid kits and cold cargo.",
    ),
    offer_limit: t(
      "La oferta supera la demanda sin cubrir o ya hay aportes pendientes.",
      "Offer exceeds unmet demand or pending pledges already cover it.",
    ),
    await_inspection: t(
      "Espera la llegada y completa la inspección en el centro.",
      "Wait for arrival and inspect the goods at the hub.",
    ),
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
    committed: t(
      "El total debe cubrir lo ya atendido y lo asignado a viajes en curso.",
      "The total must cover fulfilled needs and all ongoing dispatches.",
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
    thermal: t(
      "Autonomía insuficiente para la espera, el recorrido, la descarga y la reserva.",
      "Not enough autonomy for waiting, travel, unloading and reserve.",
    ),
    window: t(
      "Fuera del horario de atención del punto.",
      "Outside site service hours.",
    ),
    cold_space: t(
      "Falta espacio refrigerado en el punto.",
      "Insufficient cold space at site.",
    ),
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
    base: t(
      "Selecciona un punto válido para la operación.",
      "Choose a valid location for this operation.",
    ),
    item: t(
      "Elige un recurso del inventario actual.",
      "Choose an item in the current inventory.",
    ),
    speed: t(
      "Elige una velocidad disponible del reloj.",
      "Choose an available clock speed.",
    ),
    trip: t(
      "Comprueba el viaje y el límite de demora permitido.",
      "Check the trip and its allowable delay.",
    ),
    unavailable: t(
      "Esta persona está fuera de turno. Revisa su disponibilidad.",
      "This person is off duty. Check availability.",
    ),
    fatigue: t(
      "La tripulación necesita descanso. Asigna un relevo o espera.",
      "The crew needs rest. Assign relief or wait.",
    ),
    hazard: t(
      "Revisa la ubicación, la intensidad, la duración y la conexión afectada.",
      "Check the affected point, severity, duration and road link.",
    ),
    service: t(
      "El vehículo está en servicio técnico o ya tiene una avería pendiente.",
      "The vehicle is being serviced or has a pending breakdown.",
    ),
    full: t("El tanque ya está lleno.", "The tank is already full."),
    maintenance: t(
      "Haz el mantenimiento del vehículo antes de otro viaje.",
      "Service the vehicle before another trip.",
    ),
    fuel: t(
      "Combustible insuficiente para completar la misión. Reposta o cambia de vehículo.",
      "Not enough fuel for this mission. Refuel or choose another vehicle.",
    ),
    relief: t(
      "Elige un relevo disponible y diferente del conductor principal.",
      "Select available relief staff other than the primary driver.",
    ),
    relay: t(
      "Los dos tramos deben compartir el punto de enlace, la carga y la cantidad.",
      "Both legs must share a transfer point, cargo and quantity.",
    ),
    ambulance: t(
      "Para este traslado elige una ambulancia del centro de salida.",
      "Choose an ambulance at the dispatch center for this transfer.",
    ),
    beds: t(
      "Faltan camas libres al contar las ya reservadas para traslados.",
      "Insufficient beds after accounting for inbound transfers.",
    ),
    patients: t(
      "No hay pacientes pendientes de traslado en este punto.",
      "This location has no patients awaiting transfer.",
    ),
    power: t(
      "Revisa la energía del centro y el combustible del generador.",
      "Check the center’s power supply and generator fuel.",
    ),
    shelter: t(
      "No hay plazas suficientes en el refugio para ese cambio.",
      "There are not enough shelter spaces for that change.",
    ),
    care: t(
      "Revisa las capacidades, las cantidades y el horario de atención.",
      "Check capacities, amounts and service times.",
    ),
    invalid: t(
      "Revisa los campos y los límites del ejercicio.",
      "Check the fields and scenario limits.",
    ),
    bay: t(
      "Revisa los andenes y la duración de la carga.",
      "Check the number of loading bays and loading time.",
    ),
    inspect: t(
      "Revisa el lote retenido, su vigencia y la cantidad a inspeccionar.",
      "Check the held batch, expiry and inspection quantity.",
    ),
    director: t(
      "Revisa la semilla y el número de eventos del simulacro.",
      "Check the seed and the number of exercise events.",
    ),
    receipt: t(
      "Comprueba la llegada, la cantidad y si existe un comprobante. Solo un centro puede declarar diferencias antes de volver a despachar ese producto.",
      "Check the arrival, quantity and existing receipt. Only hubs can report a discrepancy before dispatching that item again.",
    ),
    queued: t(
      "Cambio pendiente en este dispositivo. Se verificará al recuperar conexión.",
      "Saved on this device. The change will be checked when online.",
    ),
    storage: t(
      "No se pudo guardar en este navegador. Revisa el espacio disponible.",
      "Cannot save in this browser. Check available storage.",
    ),
    observer: t(
      "La invitación permite observar el ejercicio.",
      "This invitation is view only.",
    ),
    invitation: t(
      "Comprueba el código y su vigencia. La sala actual se conserva.",
      "Check the code and expiry. Your current room is unchanged.",
    ),
    conflict: t(
      "La sala cambió. Revisa la cola antes de aplicar tus cambios.",
      "The room changed. Review your pending actions before applying them.",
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
type Member = {
  id: string;
  alias: string;
  role: "coordinator" | "observer";
};
type Room = {
  name: string;
  region: string;
  role: "owner" | Member["role"];
  alias: string;
  members: Member[];
  receipts: { trip: number; alias: string; confirmed: number }[];
  expires: number;
};
type Board = { live: Live; room: Room };
type Invitation = Pick<Room, "name" | "region"> & Omit<Member, "id">;
type Entry = { id: string; revision: number; action: Command; at: number };
type Pending = { entry: Entry; problem?: string };
type Cache = Board & { saved: number };
const guestKey = "aidflow.invitation.v1";
const prefix = "aidflow.board.v2.";
const validCode = /^af1-[0-9a-f]{64}-[0-9a-f]{32}$/;

async function profile(key: string) {
  const bytes = new TextEncoder().encode(api + "\n" + key);
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return (
    prefix + Array.from(hash, (n) => n.toString(16).padStart(2, "0")).join("")
  );
}
function saved<T>(storage: Storage, key: string): T | undefined {
  try {
    return JSON.parse(storage.getItem(key) ?? "null") ?? undefined;
  } catch {
    return;
  }
}
function removeCache(storage: Storage, id: string) {
  for (const k of Object.keys(storage))
    if (k === id || k.startsWith(id + ".q.")) storage.removeItem(k);
}
function cleanExpired(storage: Storage) {
  for (const k of Object.keys(storage)) {
    if (!k.startsWith(prefix) || k.includes(".q.")) continue;
    const snapshot = saved<Cache>(storage, k);
    if (!snapshot?.room || snapshot.room.expires <= Date.now())
      removeCache(storage, k);
  }
}

export function liveClock() {
  const s = shallowRef<Live>(),
    room = shallowRef<Room>(),
    busy = ref(false),
    issue = ref(""),
    time = ref(0),
    sync = ref(false),
    guest = ref(false),
    queue = shallowRef<Pending[]>([]),
    blocked = ref(false);
  const readOnly = computed(
    () => blocked.value || !room.value || room.value.role === "observer",
  );
  const session = localStorage.getItem(storageKey);
  let version = 0,
    anchor = 0,
    reading = false,
    dead = false,
    last = 0;
  let key = "",
    id = "",
    ownerId = "",
    storage = localStorage;
  const bus = new BroadcastChannel("aidflow-strategy");

  async function call<R>(
    path: string,
    data?: unknown,
    credential = key,
  ): Promise<R> {
    if (!credential || !session || session !== localStorage.getItem(storageKey))
      throw new ApiError(401);
    if (!navigator.onLine) throw new TypeError("Offline");
    const r = await fetch(api + "/strategy" + path, {
      headers: {
        Accept: "application/json",
        Authorization: "Bearer " + credential,
        ...(data ? { "Content-Type": "application/json" } : {}),
      },
      method: data ? "POST" : "GET",
      cache: "no-store",
      credentials: "omit",
      redirect: "error",
      body: data ? JSON.stringify(data) : undefined,
      signal: AbortSignal.timeout(12000),
    });
    if (!r.ok) throw new ApiError(r.status);
    return await r.json();
  }
  function failure(err: unknown) {
    if (!(err instanceof ApiError)) return "offline";
    switch (err.status) {
      case 401:
        return "session";
      case 403:
        return "observer";
      case 409:
        return "conflict";
      case 429:
        return "limit";
      case 400:
      case 404:
      case 413:
      case 422:
        return "invalid";
      default:
        return "offline";
    }
  }
  function retain() {
    if (!s.value || !room.value || !id) return;
    try {
      storage.setItem(
        id,
        JSON.stringify({ live: s.value, room: room.value, saved: Date.now() }),
      );
    } catch {
      issue.value = "storage";
    }
  }
  function set(board: Board, age = 0) {
    s.value = board.live;
    room.value = board.room;
    anchor = performance.now() - age;
    time.value = board.live.elapsed + (age * board.live.rate) / 1000;
    blocked.value = false;
  }
  function apply(board: Board) {
    if (dead) return;
    set(board);
    sync.value = true;
    if (issue.value === "offline" || issue.value === "queued") issue.value = "";
    retain();
  }
  function fail(err: unknown) {
    const reason = failure(err);
    issue.value = reason;
    if (reason === "offline") sync.value = false;
    if (reason === "session") {
      sync.value = false;
      blocked.value = true;
      if (id) removeCache(storage, id);
      if (guest.value) sessionStorage.removeItem(guestKey);
      s.value = undefined;
      room.value = undefined;
      queue.value = [];
    }
    return reason;
  }
  async function activate(code: string, initial?: Board) {
    const current = ++version;
    const selected = await profile(code);
    if (current !== version || dead) return;
    key = code;
    id = selected;
    guest.value = validCode.test(code);
    storage = guest.value ? sessionStorage : localStorage;
    if (guest.value)
      sessionStorage.setItem(guestKey, JSON.stringify({ ownerId, code }));
    else sessionStorage.removeItem(guestKey);
    sync.value = false;
    blocked.value = false;
    issue.value = "";
    room.value = undefined;
    s.value = undefined;
    queue.value = [];
    if (initial) apply(initial);
    else {
      const cache = saved<Cache>(storage, id);
      if (cache?.room?.expires && cache.room.expires > Date.now()) {
        set(cache, Math.max(0, Date.now() - cache.saved));
      }
    }
    list();
  }

  // Separate records prevent tabs from overwriting each other's offline events.
  // The server replays identical UUIDs and refuses an unexpected revision.
  function list() {
    if (!id) return;
    const entries: Pending[] = [];
    for (const k of Object.keys(storage)) {
      if (!k.startsWith(id + ".q.")) continue;
      const p = saved<Pending>(storage, k);
      if (p?.entry) entries.push(p);
    }
    queue.value = entries.sort(
      (a, b) => a.entry.at - b.entry.at || a.entry.id.localeCompare(b.entry.id),
    );
  }
  function save(entry: Entry, problem?: string) {
    try {
      storage.setItem(
        id + ".q." + entry.id,
        JSON.stringify({ entry, problem }),
      );
      list();
      return true;
    } catch {
      issue.value = "storage";
      return false;
    }
  }
  function discard(entry: Entry) {
    storage.removeItem(id + ".q." + entry.id);
    list();
  }
  async function fetchBoard() {
    const current = version;
    const result = await call<Board>("/session");
    if (dead || current !== version) return false;
    apply(result);
    return true;
  }
  async function flush(direct?: string) {
    list();
    while (queue.value.length && !dead && !readOnly.value) {
      const { entry, problem: hold } = queue.value[0];
      const { id: uuid, revision, action } = entry;
      if (
        action.type === "receipt" &&
        s.value?.trips[action.trip]?.receipt === action.received
      ) {
        discard(entry);
        issue.value = "";
        continue;
      }
      if (hold) {
        issue.value = hold;
        return false;
      }
      try {
        const result = await call<Board & { problem: string | null }>(
          "/events",
          { id: uuid, revision, action },
        );
        if (dead) return false;
        apply(result);
        if (result.problem) {
          if (uuid === direct) discard(entry);
          else save(entry, result.problem);
          issue.value = result.problem;
          return false;
        }
        discard(entry);
        issue.value = "";
        bus.postMessage("refresh");
      } catch (err) {
        const reason = fail(err);
        if (reason === "offline") {
          issue.value = "queued";
          return false;
        }
        if (reason === "conflict") {
          try {
            await fetchBoard();
          } catch (refreshError) {
            fail(refreshError);
          }
          if (blocked.value || dead) return false;
          if (
            action.type === "receipt" &&
            s.value?.trips[action.trip]?.receipt === action.received
          ) {
            discard(entry);
            issue.value = "";
            continue;
          }
        }
        if (reason !== "session") save(entry, reason);
        return false;
      }
    }
    return !queue.value.length;
  }
  async function read() {
    if (
      dead ||
      !id ||
      blocked.value ||
      reading ||
      busy.value ||
      document.hidden
    )
      return;
    reading = true;
    const stamp = version;
    try {
      if (await fetchBoard()) {
        list();
        if (queue.value.length && !readOnly.value) {
          busy.value = true;
          try {
            await flush();
          } finally {
            busy.value = false;
          }
        }
      }
    } catch (err) {
      if (!dead && version === stamp) fail(err);
    } finally {
      reading = false;
    }
  }
  async function send(action: Command) {
    if (!s.value || busy.value || !id) return false;
    if (readOnly.value) {
      issue.value = "observer";
      return false;
    }
    if (room.value && room.value.expires <= Date.now()) {
      fail(new ApiError(401));
      return false;
    }
    list();
    if (queue.value.some((q) => q.problem)) {
      issue.value = "conflict";
      return false;
    }
    const duplicate = queue.value.find(
      (q) => JSON.stringify(q.entry.action) === JSON.stringify(action),
    );
    if (duplicate) {
      issue.value = "queued";
      return false;
    }
    if (queue.value.length >= 50) {
      issue.value = "limit";
      return false;
    }
    const current = queue.value.at(-1)?.entry;
    const entry: Entry = {
      id: crypto.randomUUID(),
      revision: current ? current.revision + 1 : s.value.revision,
      action: JSON.parse(JSON.stringify(action)),
      // Revalidating a stale revision must never move it behind a later action.
      at: Math.max(Date.now(), (current?.at ?? 0) + 1),
    };
    if (!save(entry)) return false;
    version++;
    busy.value = true;
    issue.value = "";
    try {
      return await flush(entry.id);
    } finally {
      busy.value = false;
    }
  }
  async function resolve(how: "retry" | "drop" | "rebase") {
    if (busy.value || !s.value || !queue.value.length || readOnly.value) return;
    const entry = queue.value[0].entry;
    version++;
    busy.value = true;
    issue.value = "";
    try {
      if (how === "drop") discard(entry);
      else if (how === "rebase") {
        // A stale revision was explicitly rejected by the server. Reuse the
        // event ID, so any earlier acceptance still blocks a duplicate write.
        if (!save({ ...entry, revision: s.value.revision })) return;
      } else if (!save(entry)) return;
      await flush();
    } finally {
      busy.value = false;
    }
  }

  async function manage<R>(run: () => Promise<R>, joining = false) {
    if (busy.value) return;
    version++;
    busy.value = true;
    issue.value = "";
    try {
      return await run();
    } catch (err) {
      if (joining && failure(err) === "session") issue.value = "invitation";
      else fail(err);
      return;
    } finally {
      busy.value = false;
    }
  }
  const invite = (details: Invitation) =>
    manage(async () => {
      const result = await call<{ room: Room; code: string }>(
        "/invite",
        details,
      );
      room.value = result.room;
      retain();
      bus.postMessage("refresh");
      return result.code;
    });
  const revoke = (member: string) =>
    manage(async () => {
      room.value = await call<Room>("/revoke", { member });
      retain();
      bus.postMessage("refresh");
      return true;
    });
  const join = (raw: string) =>
    manage(async () => {
      const code = raw.trim();
      if (!validCode.test(code) || queue.value.length) {
        issue.value = "invitation";
        return false;
      }
      const result = await call<Board>("/session", undefined, code);
      await activate(code, result);
      return true;
    }, true);
  async function leave() {
    if (!session || busy.value || queue.value.length || !guest.value) return;
    busy.value = true;
    try {
      removeCache(storage, id);
      await activate(session);
    } finally {
      busy.value = false;
    }
    void read();
  }
  const quote = (order: Mission) =>
    call<{ quote: Trip | null; problem: string | null }>("/quote", order);
  const advise = (order: Mission) =>
    call<import("./live").Advice>("/advise", order);

  function tick() {
    if (room.value && room.value.expires <= Date.now()) {
      fail(new ApiError(401));
      return;
    }
    const board = s.value;
    if (!board || !board.rate || document.hidden) return;
    const stamp = performance.now();
    time.value = board.elapsed + ((stamp - anchor) * board.rate) / 1000;
    if (
      sync.value &&
      stamp - last > 900 &&
      (board.trips.some(
        (j) =>
          (!j.done && j.arrive <= time.value) ||
          (j.back > board.elapsed && j.back <= time.value),
      ) ||
        (board.next_event != null &&
          board.next_event > board.elapsed &&
          time.value >= board.next_event) ||
        Math.floor(time.value / 86400) !== Math.floor(board.elapsed / 86400))
    ) {
      last = stamp;
      void read();
    }
  }
  function offline() {
    sync.value = false;
  }
  function storageChanged(event: StorageEvent) {
    if (event.key === storageKey && event.newValue !== session) {
      version++;
      blocked.value = true;
      sync.value = false;
      issue.value = "session";
      s.value = undefined;
    } else if (event.key?.startsWith(id + ".q.")) list();
  }
  let ticker: number, poll: number;
  onMounted(async () => {
    ticker = window.setInterval(tick, 100);
    poll = window.setInterval(read, 4500);
    bus.onmessage = read;
    document.addEventListener("visibilitychange", read);
    window.addEventListener("offline", offline);
    window.addEventListener("online", read);
    window.addEventListener("storage", storageChanged);
    if (!session) {
      issue.value = "session";
      return;
    }
    try {
      cleanExpired(localStorage);
      cleanExpired(sessionStorage);
      ownerId = await profile(session);
      const info = saved<{ ownerId: string; code: string }>(
        sessionStorage,
        guestKey,
      );
      const code =
        info?.ownerId === ownerId && validCode.test(info.code)
          ? info.code
          : session;
      await activate(code);
      await read();
    } catch {
      issue.value = "storage";
    }
  });
  onUnmounted(() => {
    dead = true;
    version++;
    clearInterval(ticker);
    clearInterval(poll);
    bus.close();
    document.removeEventListener("visibilitychange", read);
    window.removeEventListener("offline", offline);
    window.removeEventListener("online", read);
    window.removeEventListener("storage", storageChanged);
  });
  const today = computed(() => (s.value ? iso(s.value.date, time.value) : ""));
  return {
    s,
    time,
    today,
    send,
    issue,
    busy,
    read,
    quote,
    advise,
    sync,
    readOnly,
    invite,
    revoke,
    join,
    leave,
    guest,
    queue,
    resolve,
    room,
  };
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
  if (j.motion?.legs?.length) return motionProgress(j, now);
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
    "Viaje|Salida|Llegada prevista|Regreso previsto|Origen|Destino|Movimiento|Vehículo|Conductor o piloto|Socorrista|Producto|Unidad|Carga|Peso kg|Lotes|Km ida|Km vuelta|Recorrido ida|USD|Demora min|Entregado|Pérdida|Combustible L|Desvío ida|Desvío vuelta|Descanso h|Relevo|Recibo confirmado|Diferencia en recepción|Espera en cola s|Inicio de preparación|Control documental min|Gestión incluida USD",
    "Trip|Departure|Scheduled arrival|Due back|Origin|Destination|Movement|Vehicle|Driver or pilot|Responder|Product|Unit|Cargo|Weight kg|Batches|Outbound km|Return km|Outbound route|USD|Delay min|Delivered|Lost|Fuel L|Outbound detour|Return detour|Rest h|Relief|Confirmed receipt|Receipt difference|Queue time s|Preparation start|Document checks min|Handling included USD",
  ).split("|");
  const date = (n: number) => iso(s.date, n) + " " + clock(n);
  const rows = s.trips.map((j, i) => {
    const m = j.order,
      b = s.bases[m.to],
      p = s.items[m.item];
    return [
      i + 1,
      date(j.depart),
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
      j.motion?.fuel ?? "",
      j.motion?.detour ? t("Sí", "Yes") : "No",
      j.motion?.reverse ? t("Sí", "Yes") : "No",
      j.motion ? j.motion.rest / 3600 : "",
      j.motion?.relief == null ? "" : (s.people[j.motion.relief]?.name ?? ""),
      j.receipt ?? "",
      j.receipt == null ? "" : m.qty - j.lost - j.receipt,
      j.queue ?? 0,
      date(j.start),
      (j.clearance ?? 0) / 60,
      ((j.border_cost ?? 0) / 100).toFixed(2),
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
