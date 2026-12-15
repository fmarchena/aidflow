<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  ArrowRight,
  Navigation,
  Undo2,
  Check,
  CheckCircle2,
  ClipboardCheck,
  PackageCheck,
  Route,
  Snowflake,
  Truck,
} from "lucide-vue-next";
import { degree, rh, type Binding, type SensorStatus } from "./telemetry";
import { roadKm } from "./paths";
import { cities } from "./transport";
import { distance } from "./signals";
import { clock, deci, access, usage, range, paTime, openAt } from "./handling";
import { vehicleIcon } from "./fleetIcons";
import { roleName, useAuth } from "./auth";
import { panamaToday, type Delivery, type Detail, type Lot } from "./field";
import type { T } from "./scenario";

const props = defineProps<{
  t: T;
  detail: Detail;
  sensors: (Binding & SensorStatus)[];
  busy: boolean;
  change: (action: Record<string, unknown>) => Promise<boolean>;
}>();
const { t } = props;
const { user } = useAuth();
const board = computed(() => props.detail.board);
const role = computed(() => user.value?.role);
const enabled = computed(() => props.detail.enabled && !!user.value);
const manager = computed(
  () => role.value === "admin" || role.value === "manager",
);
const dispatch = computed(
  () => enabled.value && (manager.value || role.value === "dispatcher"),
);
const receive = computed(
  () => enabled.value && (manager.value || role.value === "warehouse"),
);
const fieldRoles = ["driver", "volunteer", "responder"];
const active = (d: Delivery) =>
  d.status !== "received" && d.status !== "cancelled";
const open = computed(() => board.value.deliveries.filter(active));
const pending = ref(false);
const locked = computed(() => props.busy || pending.value);
const today = ref(panamaToday()),
  now = ref(Date.now() / 1000);
let timer = 0;
onMounted(() => {
  timer = window.setInterval(() => {
    now.value = Date.now() / 1000;
    today.value = panamaToday();
  }, 15000);
});
onUnmounted(() => clearInterval(timer));
const fresh = (lot: Lot) => !lot.expires || lot.expires >= today.value;
const expiry = (l: Lot) => l.expires || t("Sin caducidad", "No expiry");
const mass = (grams: number) =>
  new Intl.NumberFormat(t("es-PA", "en-US"), {
    maximumFractionDigits: 3,
  }).format(grams / 1000) + " kg";
const labels = computed(() => ({
  reserved: t("Reservado", "Reserved"),
  en_route: t("En camino", "En route"),
  arrived: t("En destino", "Arrived"),
  received: t("Recibido", "Received"),
  cancelled: t("Cancelado", "Cancelled"),
}));
const steps = ["reserved", "en_route", "arrived", "received"] as const;
const from = ref(""),
  to = ref(""),
  item = ref(""),
  vehicle = ref(""),
  operator = ref("");
const qty = ref(1);
const hubs = computed(() => board.value.nodes.filter((n) => n.hub));
const destinations = computed(() =>
  board.value.nodes.filter((n) => n.id !== from.value),
);
const destination = computed(() =>
  destinations.value.find((n) => n.id === to.value),
);
const reserved = computed(() => {
  const inTransit = new Map<string, number>();
  for (const d of open.value)
    if (d.to === to.value)
      inTransit.set(d.item, (inTransit.get(d.item) ?? 0) + d.qty);
  return inTransit;
});
const needs = computed(
  () =>
    new Map(
      board.value.needs
        .filter((n) => n.site === to.value)
        .map((n) => [n.item, n]),
    ),
);
const remaining = (id: string) => {
  const n = needs.value.get(id);
  return Math.max(
    0,
    (n?.qty ?? 0) - (n?.served ?? 0) - (reserved.value.get(id) ?? 0),
  );
};
const stock = computed(() => {
  const byItem = new Map<string, number>();
  for (const l of board.value.lots)
    if (l.hub === from.value && fresh(l))
      byItem.set(l.item, (byItem.get(l.item) ?? 0) + l.qty);
  return byItem;
});
const supplies = computed(() =>
  board.value.items.map((p) => ({
    ...p,
    stock: stock.value.get(p.id) ?? 0,
    remaining: remaining(p.id),
  })),
);
const chosenProduct = computed(() =>
  supplies.value.find((p) => p.id === item.value),
);
const team = computed(() =>
  props.detail.crew.filter(
    (p) =>
      p.active &&
      p.ready !== false &&
      fieldRoles.includes(p.role) &&
      !board.value.rides.some((r) => r.driver === p.id) &&
      !open.value.some((d) => d.operator === p.id),
  ),
);
const fleet = computed(() =>
  board.value.vehicles.filter(
    (v) =>
      !board.value.rides.some((r) => r.vehicle === v.id) &&
      !open.value.some((d) => d.vehicle === v.id),
  ),
);
const suitable = computed(() => fleet.value);
const chosenVehicle = computed(() =>
  suitable.value.find((v) => v.id === vehicle.value),
);
function match(value: typeof from, options: { id: string }[]) {
  if (!options.some((x) => x.id === value.value))
    value.value = options[0]?.id ?? "";
}
watch(hubs, (options) => match(from, options), { immediate: true });
watch(destinations, (options) => match(to, options), { immediate: true });
watch(supplies, (options) => match(item, options), { immediate: true });
watch(suitable, (options) => match(vehicle, options), { immediate: true });
watch(team, (options) => match(operator, options), { immediate: true });
const quantityCap = computed(() => {
  const v = chosenVehicle.value,
    p = chosenProduct.value;
  if (!v || !p) return 0;
  return Math.min(
    1_000_000,
    p.stock,
    Math.floor((v.capacity * 1000) / p.grams),
    destination.value?.hub ? Infinity : p.remaining,
  );
});
const load = computed(() =>
  Number.isInteger(qty.value) && qty.value > 0
    ? (chosenProduct.value?.grams ?? 0) * qty.value
    : 0,
);
const waybill = () => "AF-" + crypto.randomUUID().slice(0, 8).toUpperCase();
const draft = ref({
  waybill: waybill(),
  seal: "",
  packages: 1,
  start: paTime(Date.now() / 1000),
  minutes: 60,
  buffer: 15,
  loading: 15,
  mode: "active",
  autonomy: 0,
  logger: "",
});
const source = computed(() =>
  board.value.nodes.find((n) => n.id === from.value),
);
const origin = computed(() =>
    board.value.facilities.find((f) => f.point === from.value),
  ),
  dest = computed(() =>
    board.value.facilities.find((f) => f.point === to.value),
  ),
  spec = computed(() => board.value.specs.find((s) => s.item === item.value));
const route = computed(() => {
  const a = source.value?.place,
    b = destination.value?.place,
    k = chosenVehicle.value?.kind;
  if (a == null || b == null || !k) return null;
  const air = ["plane", "small_plane", "helicopter"].includes(k),
    water = k === "boat";
  const road = air || water ? null : roadKm(a, b);
  const km = road ?? distance(cities[a], cities[b]);
  return {
    km: Math.round(km),
    road: road != null,
    estimate: Math.max(1, Math.ceil((km * 60) / (air ? 180 : water ? 20 : 45))),
  };
});
watch(
  [from, to, vehicle, item],
  () => {
    draft.value.minutes = route.value?.estimate || 60;
    draft.value.mode = chosenVehicle.value?.cold ? "active" : "passive";
    draft.value.autonomy = 0;
    draft.value.logger = "";
    draft.value.seal = "";
  },
  { immediate: true },
);
const plan = computed(() => {
  const d = draft.value,
    cold = chosenProduct.value?.cold;
  return {
    ...d,
    start: Date.parse(d.start + ":00-05:00") / 1000,
    mode: cold ? d.mode : "ambient",
    autonomy: cold ? d.autonomy : 0,
    logger: cold ? d.logger : "",
  };
});
const eta = computed(() => plan.value.start + plan.value.minutes * 60),
  unload = computed(() => dest.value?.unload ?? 0),
  requiredMinutes = computed(
    () =>
      plan.value.loading +
      plan.value.minutes +
      plan.value.buffer +
      unload.value,
  );
const earliest = computed(() =>
  paTime(
    Math.max(plan.value.start, Date.now() / 1000) +
      60 * (requiredMinutes.value - plan.value.loading) +
      86400 * (spec.value?.margin ?? 0),
  ).slice(0, 10),
);
const planWarning = computed(() => {
  const a = origin.value,
    b = dest.value,
    v = chosenVehicle.value,
    s = spec.value,
    cold = chosenProduct.value?.cold,
    d = plan.value;
  if (!v) return "";
  if (
    !Number.isFinite(d.start) ||
    d.start < now.value - 900 ||
    d.start > Date.now() / 1000 + 90 * 86400
  )
    return t(
      "Actualiza la salida. Programa hasta 90 días.",
      "Update departure. Schedule up to 90 days ahead.",
    );
  if ((a && !access(a, v.kind)) || (b && !access(b, v.kind)))
    return t(
      "Revisa el acceso y estado de ambos puntos.",
      "Check access and status at both sites.",
    );
  if (
    (a && !openAt(a, d.start - 60 * d.loading, d.loading + 1)) ||
    (b && !openAt(b, eta.value, b.unload + d.buffer))
  )
    return t(
      "Salida o descarga fuera del horario. Incluye la reserva.",
      "Outside service hours including contingency.",
    );
  if (b) {
    const bookings = open.value.flatMap((j) => {
      const c = j.control;
      if (j.to !== b.point || !c) return [];
      const at =
        c.arrived ?? (c.departed ?? c.plan.start) + 60 * c.plan.minutes;
      return [{ start: at, end: at + 60 * (c.plan.buffer + c.unload) }];
    });
    if (
      [eta.value, ...bookings.map((x) => x.start)].some(
        (at) =>
          at >= eta.value &&
          at < eta.value + 60 * (d.buffer + b.unload) &&
          bookings.filter((x) => x.start <= at && x.end > at).length >= b.bays,
      )
    )
      return t(
        "Todos los puestos de descarga están reservados a esa hora.",
        "All receiving bays are booked at that time.",
      );
    const u = usage(board.value, b.point);
    if (
      u.kg + load.value / 1000 > b.kg ||
      (cold && u.cold + load.value / 1000 > b.cold_kg)
    )
      return t(
        "Capacidad insuficiente en destino.",
        "Insufficient space at destination.",
      );
  }
  if (cold) {
    if (
      !s ||
      !a ||
      !b ||
      [a, b].some(
        (f) => f.setpoint == null || f.setpoint < s.low || f.setpoint > s.high,
      )
    )
      return t(
        "Configura la ficha y dos cámaras compatibles en Puntos y frío.",
        "Configure the profile and compatible storage at both sites.",
      );
    if (d.mode === "active" && !v.cold)
      return t(
        "El equipo activo requiere vehículo refrigerado.",
        "Active refrigeration requires a refrigerated vehicle.",
      );
    if (d.autonomy < requiredMinutes.value)
      return t(
        "Falta autonomía para carga, viaje, descarga y reserva.",
        "Insufficient autonomy for loading, travel, unloading and reserve.",
      );
    if (!d.logger || !d.seal)
      return t("Indica registrador y precinto.", "Enter logger and seal.");
  }
  return "";
});
// Preserve the server's stable first-expiry order, with undated lots last.
const projection = computed(() => {
  let left = qty.value,
    expired = 0;
  const list: Lot[] = [];
  const sorted = board.value.lots
    .filter((l) => l.hub === from.value && l.item === item.value)
    .sort((a, b) =>
      (a.expires ?? "9999-12-32").localeCompare(b.expires ?? "9999-12-32"),
    );
  for (const lot of sorted) {
    if (
      !fresh(lot) ||
      (lot.expires ? lot.expires < earliest.value : chosenProduct.value?.cold)
    ) {
      expired += lot.qty;
      continue;
    }
    if (left > 0 && Number.isInteger(left)) {
      const take = Math.min(left, lot.qty);
      list.push({ ...lot, qty: take });
      left -= take;
    }
  }
  return { list, expired, left };
});
const warning = computed(() => {
  if (!hubs.value.length || !destinations.value.length)
    return t(
      "Registra un centro de origen y otro punto de destino.",
      "Register an origin hub and another destination.",
    );
  if (!chosenProduct.value)
    return t("Agrega un producto al inventario.", "Add an inventory item.");
  if (!chosenProduct.value.stock)
    return t(
      "No hay lotes vigentes en el origen para este producto.",
      "No unexpired batches for this item at the origin.",
    );
  if (!destination.value?.hub && !chosenProduct.value.remaining)
    return t(
      "Este destino no tiene demanda pendiente sin asignar para el producto.",
      "This destination has no unassigned demand for the item.",
    );
  if (!fleet.value.length)
    return t(
      "Registra un vehículo o espera a que haya uno libre.",
      "Register a vehicle or wait for a free one.",
    );
  if (!chosenVehicle.value)
    return t(
      "Se necesita un vehículo con refrigeración disponible.",
      "A refrigerated vehicle must be available.",
    );
  if (!team.value.some((p) => p.id === operator.value))
    return t(
      "Asigna personal activo de conducción, voluntariado o primera respuesta que esté libre.",
      "Assign an available driver, volunteer or first responder.",
    );
  if (!quantityCap.value)
    return t(
      "El vehículo no admite el peso de una unidad.",
      "One unit exceeds the vehicle payload.",
    );
  if (
    !Number.isInteger(qty.value) ||
    qty.value < 1 ||
    qty.value > quantityCap.value
  )
    return (
      t(
        "Indica un número entero entre 1 y ",
        "Enter a whole number from 1 to ",
      ) +
      quantityCap.value +
      "."
    );
  if (planWarning.value) return planWarning.value;
  if (projection.value.left > 0)
    return t(
      "No hay suficientes lotes con vida útil hasta la descarga.",
      "Insufficient shelf life through unloading.",
    );
  return "";
});
const selected = ref(""),
  received = ref(0),
  note = ref(""),
  feedback = ref("");
const orders = computed(() =>
  [...board.value.deliveries]
    .reverse()
    .sort((a, b) => Number(active(b)) - Number(active(a))),
);
const current = computed(
  () => orders.value.find((d) => d.id === selected.value) ?? orders.value[0],
);
const currentVehicle = computed(() =>
  board.value.vehicles.find((v) => v.id === current.value?.vehicle),
);
const log = computed(() => current.value?.control),
  held = computed(() => !!log.value?.alerts.length && !log.value.decision);
const blank = () => ({
  low: "" as string | number,
  high: "" as string | number,
  intact: false,
  missing: false,
  reference: "",
});
const evidence = ref(blank());
watch(
  [
    () => current.value?.id,
    () => current.value?.status,
    () => log.value?.readings.length,
  ],
  () => {
    evidence.value = blank();
  },
);
const nextCheck = computed(
    () =>
      (log.value?.readings.at(-1)?.at ?? 0) +
      60 * (log.value?.spec?.interval ?? 0),
  ),
  overdue = computed(() => now.value > nextCheck.value);
const sample = computed(() => {
  const r = evidence.value;
  return r.missing
    ? undefined
    : { low: deci(r.low), high: deci(r.high), intact: r.intact };
});
const invalid = computed(() => {
  const s = log.value?.spec,
    r = sample.value;
  if (!s)
    return (
      !!product.value?.cold &&
      !log.value &&
      current.value?.status === "reserved"
    );
  if (!r) return current.value?.status !== "en_route";
  return (
    evidence.value.low === "" ||
    evidence.value.high === "" ||
    r.low > r.high ||
    r.low < -1000 ||
    r.high > 800 ||
    (current.value?.status === "reserved" &&
      (!r.intact || r.low < s.low || r.high > s.high))
  );
});
const alerts: Record<string, string> = {
  sensor_temp: t(
    "Desviación de temperatura del sensor",
    "Sensor temperature excursion",
  ),
  sensor_rh: t("Humedad fuera de rango", "Humidity excursion"),
  sensor_gap: t(
    "Medición incompleta o sensor retirado",
    "Sensor gap or removal",
  ),
  window: t("Llegada fuera de horario", "Outside receiving hours"),
  shelf: t("Vida útil insuficiente", "Short shelf life"),
  range: t("Temperatura fuera de rango", "Temperature excursion"),
  seal: t("Precinto alterado", "Broken seal"),
  gap: t("Lectura tardía", "Overdue reading"),
  missing: t("Sin lectura de llegada", "Missing arrival reading"),
  autonomy: t("Autonomía agotada", "Autonomy exhausted"),
};
function resolveHold(release: boolean) {
  if (current.value && evidence.value.reference)
    return submit(
      {
        type: "disposition",
        id: current.value.id,
        release,
        reference: evidence.value.reference,
      },
      t("Dictamen registrado", "Decision recorded"),
    );
}
const maxReceipt = computed(() =>
  log.value?.decision?.release === false ||
  (!log.value && product.value?.cold && current.value?.status === "arrived")
    ? 0
    : (current.value?.manifest.reduce(
        (sum, l) => sum + (fresh(l) ? l.qty : 0),
        0,
      ) ?? 0),
);
const target = computed(() =>
  board.value.nodes.find((n) => n.id === current.value?.to),
);
const product = computed(() =>
  board.value.items.find((p) => p.id === current.value?.item),
);
const nodeName = (id: string) =>
  board.value.nodes.find((n) => n.id === id)?.name ?? "—";
const responsible = (id: string) =>
  props.detail.crew.find((p) => p.id === id)?.username ??
  t("Exintegrante", "Former member");
const driverCanMove = computed(
  () =>
    enabled.value &&
    fieldRoles.includes(role.value ?? "") &&
    current.value?.operator === user.value?.id,
);
const canMove = computed(() => dispatch.value || driverCanMove.value);
const cleanNote = computed(() => note.value.trim().normalize("NFC"));
const receiptValid = computed(
  () =>
    Number.isInteger(received.value) &&
    received.value >= 0 &&
    received.value <= maxReceipt.value,
);
const difference = computed(() => (current.value?.qty ?? 0) - received.value);
const noteValid = computed(() =>
  cleanNote.value
    ? /^[\p{L}\p{N}][\p{L}\p{N} .()/-]{0,119}$/u.test(cleanNote.value)
    : difference.value === 0,
);
watch(
  [() => current.value?.id, () => current.value?.status, maxReceipt],
  () => {
    received.value = maxReceipt.value;
    note.value = "";
  },
  { immediate: true },
);
watch(
  () => props.detail.id,
  () => {
    from.value = hubs.value[0]?.id ?? "";
    to.value = destinations.value[0]?.id ?? "";
    item.value = supplies.value[0]?.id ?? "";
    qty.value = 1;
    selected.value = "";
    feedback.value = "";
  },
);
async function submit(action: Record<string, unknown>, message: string) {
  if (locked.value || !enabled.value) return;
  const op = props.detail.id;
  pending.value = true;
  feedback.value = "";
  try {
    if ((await props.change(action)) && op === props.detail.id) {
      feedback.value = message;
      if (action.type === "dispatch") {
        draft.value = {
          ...draft.value,
          waybill: waybill(),
          start: paTime(Date.now() / 1000),
          seal: "",
          logger: "",
          packages: 1,
          autonomy: 0,
        };
        selected.value = board.value.deliveries.at(-1)?.id ?? "";
        qty.value = 1;
      }
    }
  } finally {
    pending.value = false;
  }
}
function reserve() {
  today.value = panamaToday();
  if (!dispatch.value || warning.value) return;
  return submit(
    {
      type: "dispatch",
      plan: plan.value,
      from: from.value,
      to: to.value,
      item: item.value,
      vehicle: vehicle.value,
      operator: operator.value,
      qty: qty.value,
    },
    t(
      "Carga reservada. Confirma la salida cuando el vehículo parta.",
      "Cargo reserved. Confirm departure when the vehicle leaves.",
    ),
  );
}
function move(status: "cancelled" | "en_route" | "arrived") {
  const d = current.value;
  today.value = panamaToday();
  if (!d || !canMove.value) return;
  if (status === "cancelled" && (!dispatch.value || d.status !== "reserved"))
    return;
  if (
    status === "en_route" &&
    (d.status !== "reserved" || maxReceipt.value < d.qty)
  )
    return;
  if (status === "arrived" && d.status !== "en_route") return;
  return submit(
    {
      type: "move",
      id: d.id,
      status,
      sample:
        status !== "cancelled" && d.control?.spec ? sample.value : undefined,
    },
    status === "cancelled"
      ? t(
          "Reserva cancelada. Los lotes volvieron al origen.",
          "Reservation cancelled. Batches returned to the origin.",
        )
      : status === "en_route"
        ? t("Salida registrada.", "Departure recorded.")
        : t(
            "Llegada registrada. Falta confirmar la recepción.",
            "Arrival recorded. Receipt is still pending.",
          ),
  );
}
function confirmReceipt() {
  today.value = panamaToday();
  if (
    !receive.value ||
    current.value?.status !== "arrived" ||
    !receiptValid.value ||
    !noteValid.value
  )
    return;
  return submit(
    {
      type: "receive",
      id: current.value.id,
      received: received.value,
      note: cleanNote.value,
    },
    target.value?.hub
      ? t(
          "Recepción cerrada. El inventario del destino se actualizó.",
          "Receipt closed. Destination stock updated.",
        )
      : t(
          "Entrega cerrada. Se actualizó la demanda atendida.",
          "Delivery closed. Fulfilled demand updated.",
        ),
  );
}
</script>

<template>
  <section class="shipments" :class="{ planner: dispatch }">
    <form v-if="dispatch" class="panel ship-form" @submit.prevent="reserve">
      <h2><Truck />{{ t("Nueva salida", "New shipment") }}</h2>
      <div class="duo">
        <label
          >{{ t("Centro de origen", "Origin hub")
          }}<select name="from" v-model="from" required :disabled="locked">
            <option v-if="!hubs.length" value="">—</option>
            <option v-for="n in hubs" :key="n.id" :value="n.id">
              {{ n.name }}
            </option>
          </select></label
        >
        <label
          >{{ t("Destino", "Destination")
          }}<select name="to" v-model="to" required :disabled="locked">
            <option v-if="!destinations.length" value="">—</option>
            <option v-for="n in destinations" :key="n.id" :value="n.id">
              {{ n.name }} ·
              {{ n.hub ? t("Traslado", "Transfer") : t("Entrega", "Delivery") }}
            </option>
          </select></label
        >
      </div>
      <label
        >{{ t("Producto", "Item")
        }}<select name="item" v-model="item" required :disabled="locked">
          <option v-if="!supplies.length" value="">—</option>
          <option v-for="p in supplies" :key="p.id" :value="p.id">
            {{ p.name }} · {{ p.stock }} {{ p.unit }}
          </option>
        </select></label
      >
      <div v-if="chosenProduct" class="ship-info">
        <span
          >{{ t("Vigente en origen", "Valid at origin") }}
          <b>{{ chosenProduct.stock }} {{ chosenProduct.unit }}</b></span
        >
        <span
          >{{ t("Ya asignado", "Already assigned") }}
          <b>{{ reserved.get(item) ?? 0 }}</b></span
        >
        <span v-if="!destination?.hub"
          >{{ t("Falta asignar", "Unassigned") }}
          <b>{{ chosenProduct.remaining }}</b></span
        >
        <span v-else
          >{{ t("En destino", "At destination") }}
          <b>{{
            board.lots
              .filter((l) => l.hub === to && l.item === item && fresh(l))
              .reduce((a, l) => a + l.qty, 0)
          }}</b></span
        >
      </div>
      <small v-if="projection.expired" class="warn"
        >{{ projection.expired }}
        {{ t("unidades vencidas excluidas", "expired units excluded") }}</small
      >
      <div class="duo">
        <label
          ><component
            v-if="chosenVehicle"
            class="ship-vehicle"
            :is="vehicleIcon(chosenVehicle.kind)"
          />
          {{ t("Vehículo libre", "Available vehicle")
          }}<select
            name="vehicle"
            v-model="vehicle"
            required
            :disabled="locked"
          >
            <option v-if="!suitable.length" value="">—</option>
            <option v-for="v in fleet" :key="v.id" :value="v.id">
              {{ v.name }} · {{ v.capacity }} kg
              {{ v.cold ? t("· Refrigerado", "· Refrigerated") : "" }}
            </option>
          </select></label
        >
        <label
          >{{ t("Responsable libre", "Available operator")
          }}<select
            name="operator"
            v-model="operator"
            required
            :disabled="locked"
          >
            <option v-if="!team.length" value="">—</option>
            <option v-for="p in team" :key="p.id" :value="p.id">
              {{ p.username }} · {{ roleName(p.role, t) }}
            </option>
          </select></label
        >
      </div>
      <div class="duo cargo">
        <label
          >{{ t("Cantidad", "Quantity") }} · {{ chosenProduct?.unit
          }}<input
            name="qty"
            type="number"
            min="1"
            :max="quantityCap || 1"
            step="1"
            v-model.number="qty"
            required
            :disabled="locked"
        /></label>
        <div>
          <button
            type="button"
            class="text"
            :disabled="locked || !quantityCap"
            @click="qty = quantityCap"
          >
            {{ t("Usar máximo", "Use maximum") }} · {{ quantityCap }}
          </button>
          <small :class="{ warn: load > (chosenVehicle?.capacity ?? 0) * 1000 }"
            >{{ mass(load) }} / {{ chosenVehicle?.capacity ?? 0 }} kg</small
          >
        </div>
      </div>
      <p v-if="chosenProduct?.cold" class="cold">
        <Snowflake />{{ t("Requiere refrigeración", "Refrigeration required") }}
      </p>
      <section class="manifest">
        <h3><ClipboardCheck />{{ t("Guía de despacho", "Waybill") }}</h3>
        <label
          >{{ t("Número de guía", "Waybill number")
          }}<input
            name="waybill"
            v-model.trim="draft.waybill"
            required
            maxlength="36"
        /></label>
        <label
          >{{ t("Bultos", "Packages")
          }}<input
            type="number"
            min="1"
            max="1000000"
            name="packages"
            v-model.number="draft.packages"
            required
        /></label>
        <label class="wide"
          >{{ t("Salida prevista · Panamá", "Planned departure · Panama")
          }}<input
            name="start"
            type="datetime-local"
            v-model="draft.start"
            required
        /></label>
        <label
          >{{ t("Carga previa (min)", "Loading (min)")
          }}<input
            name="loading"
            type="number"
            min="0"
            max="480"
            v-model.number="draft.loading"
            required /></label
        ><b
          >{{ t("Cargar desde", "Load from") }}
          {{ paTime(plan.start - 60 * plan.loading).replace("T", " ") }}</b
        >
        <small v-if="route"
          >{{ route.km }} km ·
          {{
            route.road
              ? t("Por carretera", "Road")
              : t("En línea recta", "Straight line")
          }}
          ·
          {{
            t(
              "Tiempo estimado editable. Verifica antes de salir.",
              "Editable estimate. Verify before departure.",
            )
          }}</small
        >
        <label
          >{{ t("Trayecto (min)", "Travel (min)")
          }}<input
            type="number"
            name="minutes"
            min="1"
            max="10080"
            v-model.number="draft.minutes"
            required
        /></label>
        <label
          >{{ t("Reserva (min)", "Buffer (min)")
          }}<input
            type="number"
            name="buffer"
            min="0"
            max="2880"
            v-model.number="draft.buffer"
            required
        /></label>
        <small
          >{{ t("Llegada", "ETA") }} {{ paTime(eta).replace("T", " ") }} ·
          {{ t("Descarga", "Unload") }} {{ unload }} min ·
          {{ t("Hasta", "Until") }}
          {{
            paTime(eta + 60 * (unload + draft.buffer)).replace("T", " ")
          }}</small
        >
        <small v-for="site in [origin, dest].filter(Boolean)" :key="site?.point"
          >{{ site && nodeName(site.point) }} ·
          {{
            site && site.open !== site.close
              ? clock(site.open) + " – " + clock(site.close)
              : "24 h"
          }}
          · {{ site?.directions }}</small
        >
        <label
          >{{ t("Precinto", "Seal")
          }}<input
            name="seal"
            v-model.trim="draft.seal"
            :required="chosenProduct?.cold"
            maxlength="36"
        /></label>
        <template v-if="chosenProduct?.cold">
          <label
            >{{ t("Registrador", "Logger")
            }}<input
              name="logger"
              required
              v-model.trim="draft.logger"
              maxlength="36"
          /></label>
          <label class="wide"
            >{{ t("Protección térmica", "Thermal protection")
            }}<select name="mode" v-model="draft.mode">
              <option value="active" :disabled="!chosenVehicle?.cold">
                {{ t("Refrigeración activa", "Active refrigeration") }}
              </option>
              <option value="passive">
                {{
                  t("Contenedor pasivo validado", "Validated passive container")
                }}
              </option>
            </select></label
          >
          <label
            >{{ t("Autonomía validada (min)", "Validated autonomy (min)")
            }}<input
              name="autonomy"
              type="number"
              required
              :min="requiredMinutes"
              max="20160"
              v-model.number="draft.autonomy"
          /></label>
          <b
            >{{ requiredMinutes }} min {{ t("necesarios", "needed") }}<br />{{
              spec && range(spec)
            }}</b
          >
        </template>
      </section>
      <details v-if="projection.list.length && !warning">
        <summary>
          {{ t("Lotes por orden de caducidad", "Batches by earliest expiry") }}
          ({{ projection.list.length }})
        </summary>
        <ul>
          <li v-for="l in projection.list" :key="l.code">
            <b>{{ l.code }}</b><span>{{ expiry(l) }} · {{ l.qty }}</span>
          </li>
        </ul>
      </details>
      <p v-if="warning" class="warn" role="status">{{ warning }}</p>
      <p v-else>
        {{
          t(
            "Reservar descuenta la carga del centro y ocupa al vehículo y al responsable hasta el cierre.",
            "Reserving debits the hub and books the vehicle and operator until completion.",
          )
        }}
      </p>
      <button class="primary ship-dispatch" :disabled="locked || !!warning">
        {{
          destination?.hub
            ? t("Reservar traslado", "Reserve transfer")
            : t("Reservar entrega", "Reserve delivery")
        }}
        <ArrowRight />
      </button>
    </form>
    <div class="panel ship-monitor">
      <div class="ship-head">
        <h2><Route />{{ t("Seguimiento de envíos", "Shipment tracking") }}</h2>
        <b>{{ open.length }} {{ t("en curso", "active") }}</b>
      </div>
      <p v-if="feedback" role="status" class="success">
        <CheckCircle2 />{{ feedback }}
      </p>
      <p v-if="!current">
        {{
          t(
            "Todavía no hay envíos para mostrar.",
            "There are no shipments to show yet.",
          )
        }}
      </p>
      <template v-else>
        <label
          >{{ t("Envío", "Shipment") }}
          <select
            name="shipment"
            :value="current.id"
            :disabled="locked"
            @change="
              selected = ($event.target as HTMLSelectElement).value;
              feedback = '';
            "
          >
            <option v-for="d in orders" :key="d.id" :value="d.id">
              {{ labels[d.status] }} · {{ nodeName(d.from) }} →
              {{ nodeName(d.to) }} · {{ d.id.slice(0, 8) }}
            </option>
          </select>
        </label>
        <div class="summary-ship">
          <small
            >{{
              target?.hub
                ? t("Traslado entre centros", "Hub transfer")
                : t("Entrega comunitaria", "Community delivery")
            }}
            · {{ current.id.slice(0, 8) }}</small
          >
          <h3>{{ nodeName(current.from) }} → {{ nodeName(current.to) }}</h3>
          <p>
            <component
              v-if="currentVehicle"
              class="ship-vehicle"
              :is="vehicleIcon(currentVehicle.kind)"
            />
            {{ currentVehicle?.name }} ·
            {{ responsible(current.operator) }}
          </p>
          <strong
            >{{ current.qty }} {{ product?.unit }} · {{ product?.name }} ·
            {{ mass((product?.grams ?? 0) * current.qty) }}</strong
          >
          <ol v-if="current.status !== 'cancelled'">
            <li
              v-for="(step, i) in steps"
              :key="step"
              :class="{ done: i <= steps.indexOf(current.status) }"
              :aria-current="step === current.status ? 'step' : undefined"
            >
              {{ labels[step] }}
            </li>
          </ol>
          <p v-else class="warn">
            {{
              t(
                "Reserva cancelada. Los lotes se devolvieron al origen.",
                "Reservation cancelled. Batches returned to origin.",
              )
            }}
          </p>
        </div>
        <details open :key="current.id">
          <summary>
            {{ t("Manifiesto de carga", "Cargo manifest") }} ·
            {{ current.manifest.length }}
          </summary>
          <ul>
            <li
              v-for="l in current.manifest"
              :key="l.code"
              :class="{ warn: active(current) && !fresh(l) }"
            >
              <b>{{ l.code }}</b><span
                >{{ expiry(l) }} · {{ l.qty }} {{ product?.unit }}</span
              >
            </li>
          </ul>
        </details>
        <p
          v-if="
            active(current) &&
            maxReceipt < current.qty &&
            log?.decision?.release !== false
          "
          class="warn"
        >
          {{ current.qty - maxReceipt }}
          {{
            t(
              "unidades vencidas. Solo pueden recibirse lotes vigentes.",
              "expired units. Only unexpired batches can be accepted.",
            )
          }}
        </p>
        <section class="manifest" v-if="log">
          <h3>
            <ClipboardCheck />{{ log.plan.waybill }} · {{ log.plan.packages }}
            {{ t("bultos", "packages") }}
          </h3>
          <small
            >{{ paTime(log.plan.start).replace("T", " ") }} ·
            {{ log.plan.loading }} + {{ log.plan.minutes }} + {{ log.unload }} +
            {{ log.plan.buffer }} min · {{ t("Precinto", "Seal") }}
            {{ log.plan.seal || "—" }}</small
          >
          <small
            v-for="site in board.facilities.filter(
              (f) => f.point === current.from || f.point === current.to,
            )"
            :key="site.point"
            >{{ nodeName(site.point) }} · {{ site.directions || "—" }}</small
          >
          <template v-if="log.spec">
            <h3>
              <Snowflake />{{ range(log.spec) }} · {{ log.spec.reference }}
            </h3>
            <small
              >{{
                log.plan.mode === "active"
                  ? t("Activo", "Active")
                  : t("Pasivo", "Passive")
              }}
              · {{ log.plan.autonomy }} min · {{ log.plan.logger }} ·
              {{ t("Medir cada", "Measure every") }}
              {{ log.spec.interval }} min</small
            >
            <small
              v-if="current.status === 'en_route' && log.departed"
              :class="{ warn: overdue }"
            >
              {{ t("Próxima lectura", "Next reading") }} ·
              {{ paTime(nextCheck).replace("T", " ") }}
              {{ overdue ? t("· Atrasada", "· Overdue") : "" }} ·
              {{ t("Autonomía restante", "Autonomy left") }}
              {{
                Math.max(
                  0,
                  Math.floor(
                    log.plan.autonomy -
                      log.plan.loading -
                      (now - log.departed) / 60,
                  ),
                )
              }}
              min</small
            >
            <small v-for="(r, i) in log.readings" :key="i"
              >{{ paTime(r.at).replace("T", " ") }} ·
              {{
                r.stage === "en_route"
                  ? t("Salida", "Departure")
                  : r.stage === "arrived"
                    ? t("Llegada", "Arrival")
                    : t("Ruta", "Transit")
              }}
              · {{ r.sample.low / 10 }} – {{ r.sample.high / 10 }} °C ·
              {{
                r.sample.intact
                  ? t("Íntegro", "Intact")
                  : t("Alterado", "Broken")
              }}</small
            >
            <template v-if="['reserved', 'en_route'].includes(current.status)"
              ><small
                v-for="s in sensors.filter(
                  (b) =>
                    b.status !== 'closed' &&
                    (b.target === current?.id ||
                      b.target === current?.vehicle ||
                      b.target ===
                        (current?.status === 'reserved'
                          ? current.from
                          : current?.to)),
                )"
                :key="s.id"
                :class="{ warn: s.status !== 'ok' }"
                >{{ s.serial }} · {{ s.text }} · {{ s.description }}</small
              ></template
            >
            <small
              v-for="(e, i) in log.evidence"
              :key="'e' + i"
              :class="{ warn: e.gap || e.temperature || e.humidity }"
              >{{ e.serial }} · {{ e.count }} {{ t("lecturas", "readings")
              }}<template
                v-if="
                  e.min_temp != null &&
                  e.max_temp != null &&
                  e.min_rh != null &&
                  e.max_rh != null
                "
              >
                · {{ degree(e.min_temp) }} – {{ degree(e.max_temp) }} ·
                {{ rh(e.min_rh) }} – {{ rh(e.max_rh) }}</template
              ></small
            >
            <div v-if="log.alerts.length" role="status" class="wide warn">
              <b>{{
                held
                  ? t("En cuarentena", "On hold")
                  : log.decision?.release
                    ? t("Liberado", "Released")
                    : t("No liberar", "Do not release")
              }}</b>
              · {{ log.alerts.map((a) => alerts[a]).join(", ") }}
              {{ log.decision?.reference }}
              <p v-if="held">
                {{
                  t(
                    "Separar e identificar. Esperar dictamen técnico antes de usar.",
                    "Segregate and label. Wait for technical assessment before use.",
                  )
                }}
              </p>
            </div>
            <template
              v-if="
                canMove && ['reserved', 'en_route'].includes(current.status)
              "
            >
              <label v-if="current.status === 'en_route'" class="wide ice"
                ><input
                  name="missing"
                  type="checkbox"
                  v-model="evidence.missing"
                />{{
                  t(
                    "Llegada sin lectura · retener",
                    "No arrival reading · hold",
                  )
                }}</label
              >
              <template v-if="!evidence.missing">
                <small>{{
                  t(
                    "Extremos desde la última lectura. Si solo hay una medición, repite el valor.",
                    "Extremes since last reading. Repeat the value for a single measurement.",
                  )
                }}</small>
                <label
                  >{{ t("Mín. °C", "Min °C")
                  }}<input
                    name="low"
                    type="number"
                    min="-100"
                    max="80"
                    step=".1"
                    v-model.number="evidence.low"
                /></label>
                <label
                  >{{ t("Máx. °C", "Max °C")
                  }}<input
                    name="high"
                    type="number"
                    min="-100"
                    max="80"
                    step=".1"
                    v-model.number="evidence.high"
                /></label>
                <label class="ice wide"
                  ><input
                    type="checkbox"
                    name="intact"
                    v-model="evidence.intact"
                  />{{ t("Precinto íntegro", "Seal intact") }}</label
                >
                <small v-if="current.status === 'reserved' && invalid">{{
                  t(
                    "Para salir registra una lectura válida dentro del rango y confirma el precinto.",
                    "Departure requires a valid in-range reading and an intact seal.",
                  )
                }}</small>
                <button
                  v-if="current.status === 'en_route'"
                  type="button"
                  class="secondary wide"
                  :disabled="invalid || locked"
                  @click="
                    submit(
                      { type: 'sample', id: current.id, sample },
                      t('Lectura guardada', 'Reading saved'),
                    )
                  "
                >
                  {{ t("Registrar control en ruta", "Log transit reading") }}
                </button>
              </template></template
            >
            <template
              v-if="
                held &&
                current.status === 'arrived' &&
                manager &&
                user?.id !== current.operator &&
                enabled
              "
              ><label class="wide"
                >{{
                  t(
                    "Referencia del dictamen técnico",
                    "Technical assessment reference",
                  )
                }}<input
                  name="disposition"
                  maxlength="64"
                  v-model.trim="evidence.reference"
              /></label>
              <button
                type="button"
                class="secondary"
                :disabled="locked || !evidence.reference"
                @click="resolveHold(false)"
              >
                {{ t("No liberar", "Do not release") }}
              </button>
              <button
                type="button"
                class="primary"
                :disabled="locked || !evidence.reference"
                @click="resolveHold(true)"
              >
                {{ t("Autorizar uso", "Release") }}
              </button></template
            >
          </template>
        </section>
        <template v-if="current.status === 'reserved' && canMove">
          <p v-if="maxReceipt < current.qty" class="warn">
            {{
              t(
                "Solicita a despacho que cancele la reserva y prepare otra con lotes vigentes.",
                "Ask dispatch to cancel the reservation and prepare a new one with valid batches.",
              )
            }}
          </p>
          <div class="ship-actions">
            <button
              type="button"
              class="primary ship-depart"
              :disabled="locked || invalid || maxReceipt < current.qty"
              @click="move('en_route')"
            >
              <Navigation />{{ t("Confirmar salida", "Confirm departure") }}
            </button>
            <button
              type="button"
              v-if="dispatch"
              class="secondary ship-cancel"
              :disabled="locked"
              @click="move('cancelled')"
            >
              <Undo2 />{{ t("Cancelar reserva", "Cancel reservation") }}
            </button>
          </div>
        </template>
        <button
          v-if="current.status === 'en_route' && canMove"
          type="button"
          class="primary ship-arrive"
          :disabled="locked || invalid"
          @click="move('arrived')"
        >
          <PackageCheck />{{ t("Registrar llegada", "Mark as arrived") }}
        </button>
        <form
          v-if="current.status === 'arrived' && receive && !held"
          class="receipt"
          @submit.prevent="confirmReceipt"
        >
          <h3>
            <ClipboardCheck />{{ t("Confirmar recepción", "Confirm receipt") }}
          </h3>
          <label
            >{{ t("Cantidad aceptada", "Accepted quantity") }} ·
            {{ product?.unit }}
            <input
              name="received"
              type="number"
              min="0"
              :max="maxReceipt"
              step="1"
              required
              :disabled="locked"
              v-model.number="received"
            />
          </label>
          <p v-if="!receiptValid" class="warn">
            {{
              t(
                "Indica una cantidad entera de 0 a ",
                "Enter a whole number from 0 to ",
              )
            }}{{ maxReceipt }}.
          </p>
          <p v-else-if="difference" class="warn">
            {{
              t(
                "Al cerrar se registrará una pérdida de ",
                "Closing will record a loss of ",
              )
            }}{{ difference }} {{ product?.unit }}.
          </p>
          <label
            >{{
              difference
                ? t("Motivo de la diferencia", "Reason for discrepancy")
                : t("Nota opcional", "Optional note")
            }}
            <input
              name="note"
              type="text"
              maxlength="120"
              v-model="note"
              :required="difference > 0"
              :disabled="locked"
              :placeholder="t('Ej. Embalaje dañado', 'E.g. Damaged packaging')"
            />
          </label>
          <p v-if="cleanNote && !noteValid" class="warn">
            {{
              t(
                "Empieza con una letra o un número. Se admiten espacios y . ( ) - /",
                "Start with a letter or number. Spaces and . ( ) - / are allowed.",
              )
            }}
          </p>
          <p v-else>
            {{
              target?.hub
                ? t(
                    "Solo la cantidad aceptada se sumará al inventario de destino.",
                    "Only accepted units will be credited to the destination hub.",
                  )
                : t(
                    "Solo la cantidad aceptada contará como demanda atendida.",
                    "Only accepted units will count toward demand.",
                  )
            }}
          </p>
          <button
            class="primary ship-receive"
            :disabled="locked || !receiptValid || !noteValid"
          >
            <Check />{{ t("Cerrar recepción", "Close receipt") }}
          </button>
        </form>
        <p v-else-if="current.status === 'arrived'">
          {{
            t(
              "Pendiente de recepción por almacén o dirección.",
              "Awaiting receipt by warehouse staff or management.",
            )
          }}
        </p>
        <div v-if="current.status === 'received'" class="final">
          <strong
            >{{ t("Recibido", "Received") }} {{ current.received }}
            {{ product?.unit }} · {{ t("Pérdida", "Loss") }} {{ current.loss }}
            {{ product?.unit }}</strong
          >
          <p v-if="current.note">{{ current.note }}</p>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.manifest {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
  padding: 14px;
  border: 1px solid #c4dfe5;
  background: #f0f8fa;
  border-radius: 14px;
  align-items: center;
  min-width: 0;
  overflow-wrap: anywhere;
}
.manifest > * {
  min-width: 0;
}
.manifest h3,
.manifest small,
.manifest .wide {
  grid-column: 1/-1;
}
.manifest small {
  font-size: 13px;
  line-height: 1.45;
}
.manifest .ice {
  display: flex;
  gap: 8px;
  align-items: center;
}
.manifest .ice input {
  width: 18px;
  height: 18px;
  padding: 0;
  min-height: 0;
}
@media (max-width: 410px) {
  .manifest {
    grid-template-columns: 1fr;
  }
}

svg.ship-vehicle {
  color: var(--teal);
  vertical-align: middle;
  margin-right: 3px;
}
.shipments {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 16px;
  align-items: start;
  margin: 16px 0;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}
.planner {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.18fr);
}
.ship-form,
.ship-monitor,
.receipt,
.summary-ship {
  padding: 18px;
  display: grid;
  gap: 14px;
  grid-template-columns: minmax(0, 1fr);
  min-width: 0;
}
.receipt {
  padding: 14px 0 0;
  border-top: 1px solid var(--line);
}
h3,
.ship-head,
.ship-actions,
.cold,
.success,
ul li {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
}
h3 {
  font-size: 15px;
}
h3 svg {
  color: var(--teal);
}
label {
  font-size: 12px;
  margin: 0;
  min-width: 0;
  color: #385560;
}
select,
input {
  font-size: 13px;
  padding: 7px 10px;
  min-height: 41px;
  min-width: 0;
  text-overflow: ellipsis;
  color: var(--ink);
}
p,
small {
  display: block;
  line-height: 1.5;
  font-size: 12px;
  color: var(--muted);
  margin: 0;
}
.duo {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.cargo {
  align-items: end;
}
.cargo button {
  min-height: 25px;
  justify-content: start;
  text-align: left;
}
.ship-info,
.summary-ship,
.final {
  background: #f2f7f6;
  border-radius: 10px;
  padding: 13px;
  gap: 6px;
}
.ship-info {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  font-size: 12px;
  color: #3e585f;
}
.ship-info b {
  display: block;
  color: var(--ink);
  font-size: 14px;
  margin-top: 4px;
}
.warn,
ul li.warn {
  color: #9c420f;
}
.cold {
  color: #1d648a;
}
summary {
  cursor: pointer;
  font-size: 13px;
  color: var(--dark);
  font-weight: 650;
}
ul {
  margin: 7px 0 0;
  padding: 0;
  max-height: 156px;
  overflow: auto;
}
ul li {
  justify-content: space-between;
  border-top: 1px solid var(--line);
  padding: 8px 0;
  font-size: 12px;
  color: #39525b;
}
ul li span {
  text-align: right;
}
.ship-head,
.ship-actions {
  justify-content: space-between;
  flex-wrap: wrap;
}
.ship-head b,
.success {
  background: var(--pale);
  color: var(--dark);
  padding: 7px 10px;
  border-radius: 8px;
  font-size: 12px;
}
.ship-actions > * {
  flex: 1 1 140px;
  padding: 6px 12px;
}
ol {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  list-style: none;
  margin: 8px 0 0;
  padding: 0;
  gap: 5px;
}
ol li {
  font-size: 11px;
  color: #5c7278;
  border-top: 4px solid #d7e2e0;
  padding-top: 6px;
}
ol li.done {
  border-color: var(--teal);
  color: var(--dark);
}
ol li[aria-current] {
  font-weight: 750;
}
@media (max-width: 960px) {
  .planner {
    grid-template-columns: minmax(0, 1fr);
  }
}
@media (max-width: 565px) {
  .shipments {
    gap: 12px;
  }
  .ship-form,
  .ship-monitor {
    padding: 14px;
    gap: 12px;
  }
  select,
  input {
    font-size: 16px;
  }
  .duo:not(.cargo) {
    grid-template-columns: minmax(0, 1fr);
  }
  .ship-info {
    gap: 12px;
  }
  .cargo {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr);
  }
}
@media (max-width: 410px) {
  ol {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    row-gap: 10px;
  }
  .ship-info {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
