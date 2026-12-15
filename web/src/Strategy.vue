<script setup lang="ts">
import { exerciseReading } from "./telemetry";
import { view } from "./lazy";
import { ref, computed, watch, nextTick, reactive, onUnmounted } from "vue";
import {
  RadioTower,
  FastForward,
  Play,
  Pause,
  Warehouse,
  Route,
  Truck,
  Plus,
  UsersRound,
  MapPin,
  HeartPulse,
  Settings2,
  ArrowRight,
  Box,
  PackagePlus,
  Clock3,
  Download,
  Navigation,
  RotateCcw,
  AlertTriangle,
  CheckCircle2,
  FlaskConical,
  Snowflake,
  Wallet,
  UserRound,
  UserRoundPlus,
  MapPinPlus,
} from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import Signals from "./Signals.vue";
import CommandCenter from "./CommandCenter.vue";
import Cooperation from "./Cooperation.vue";
import { viaPath, pathState, prepareDetours } from "./motion";
import StrategyStats from "./StrategyStats.vue";
import LiveMap from "./LiveMap.vue";
import { siteDemands, summarize, unitFor, type NeedLine } from "./mapDemand";
const MapNeeds = view(() => import("./MapNeeds.vue"));
const ChainDrill = view(() => import("./ChainDrill.vue"));
const InternationalAid = view(() => import("./InternationalAid.vue"));
const LiveEditor = view(() => import("./LiveEditor.vue"));
import { cities, countries, usd } from "./transport";
import { roadKm } from "./paths";
import { display, dayLabel, type T } from "./scenario";
import {
  liveClock,
  problem,
  progress,
  duration,
  iso,
  clock,
  exportTrips,
} from "./liveClock";
import type { Trip, Command, Mission, Editor, Kind, Skill } from "./live";
const props = defineProps<{ t: T; name: string }>();
const { t } = props;
defineEmits<{ scenario: []; catalog: [] }>();
const controller = liveClock();
const { s, send, time, today, read, issue, busy, quote, sync, readOnly, room } =
  controller;
const locked = computed(() => busy.value || readOnly.value);
const center = ref<InstanceType<typeof CommandCenter>>();
function useOrder(m: Mission) {
  Object.assign(order, m);
  selected.value = m.from;
  focus.value = -1;
  pane.value = 0;
  plan();
  showDetail();
}
function followTransfer(id: number) {
  selectTrip(id);
  showDetail();
}

const selected = ref(0),
  pane = ref(0),
  focus = ref(-1),
  editor = ref<Editor>(),
  message = ref(""),
  speed = ref(300),
  auto = ref(true);
const order = reactive<Mission>({
  from: 0,
  to: 1,
  vehicle: 0,
  driver: 0,
  medic: null,
  item: 0,
  qty: 50,
});
const b = computed(() => s.value?.bases[selected.value]);
const demandByBase = computed(() => (s.value ? siteDemands(s.value, t) : []));
const lens = ref<NeedLine["key"] | "all">("all");
const mapDemand = computed(() =>
  demandByBase.value.map((row) => {
    const line = row?.lines.find((l) => l.key === lens.value);
    return row && line
      ? { ...row, lines: [line], demand: summarize([line], line) }
      : row;
  }),
);
const siteFilters = computed(
  () => demandByBase.value.find((row) => row !== undefined)?.lines ?? [],
);
const sitesOnMap = computed(() =>
  mapDemand.value.filter((row) => row !== undefined),
);
const selectedNeeds = computed(() => demandByBase.value[selected.value]);
const mapBases = computed(
  () =>
    s.value?.bases.map((base, i) => ({
      name: base.name,
      kind: base.kind,
      place: base.place,
      demand: mapDemand.value[i]?.demand,
    })) ?? [],
);
const vehicle = computed(() => s.value?.fleet[order.vehicle]);
const item = computed(() => s.value?.items[order.item]);
const destination = computed(() => s.value?.bases[order.to]);
const itemName = (name: string) =>
  name === "Botiquines" ? t(name, "First aid kits") : display(name, t);
const kindName = (k: Kind) =>
  ({
    truck: t("Camión", "Truck"),
    car: t("Auto", "Car"),
    ambulance: t("Ambulancia", "Ambulance"),
    plane: t("Avión", "Plane"),
    small_plane: t("Avioneta", "Light plane"),
    helicopter: t("Helicóptero", "Helicopter"),
    boat: t("Lancha", "Boat"),
  })[k];
const skillName = (k: Skill) =>
  ({
    pilot: t("Piloto", "Pilot"),
    driver: t("Chofer", "Driver"),
    captain: t("Capitán", "Captain"),
    responder: t("Socorrista", "Responder"),
  })[k];
const driverType = computed<Skill>(() =>
  ["plane", "small_plane", "helicopter"].includes(vehicle.value?.kind || "")
    ? "pilot"
    : vehicle.value?.kind === "boat"
      ? "captain"
      : "driver",
);
const running = computed(() =>
  s
    .value!.trips.map((j, id) => ({ j, id }))
    .filter((x) => x.j.back > s.value!.elapsed),
);
const isBusy = (i: number, person = false) =>
  (person
    ? !!s.value?.duty?.[i] &&
      (!s.value.duty[i].available || s.value.duty[i].until > time.value)
    : (s.value?.machines?.[i]?.ready ?? 0) > time.value) ||
  running.value.some(({ j }) =>
    person
      ? j.order.driver === i || j.order.medic === i || j.motion?.relief === i
      : j.order.vehicle === i,
  );
const fleet = computed(() =>
  s
    .value!.fleet.map((v, i) => ({ v, i }))
    .filter((x) => x.v.base === order.from),
);
const crew = computed(() =>
  s
    .value!.people.map((p, i) => ({ p, i }))
    .filter((x) => x.p.base === order.from),
);
const drivers = computed(() =>
  crew.value.filter(
    ({ p, i }) =>
      p.skill === driverType.value &&
      s.value?.machines?.[order.vehicle]?.relief !== i &&
      (vehicle.value?.owner != null
        ? vehicle.value.owner === i
        : !s.value!.fleet.some((v) => v.owner === i)),
  ),
);
const medics = computed(() =>
  crew.value.filter((x) => x.p.skill === "responder"),
);
const available = (base: number, id: number) =>
  s
    .value!.bases[base].lots.filter(
      (l) => l.item === id && (!l.expires || l.expires >= today.value),
    )
    .reduce(
      (n, l) =>
        n +
        l.qty -
        (s.value!.bases[base].bay?.held.find(
          (h) => h.item === l.item && h.expires === l.expires,
        )?.qty ?? 0),
      0,
    );
const incoming = (base: number, id: number) =>
  s
    .value!.trips.filter(
      (j) => !j.done && j.order.to === base && j.order.item === id,
    )
    .reduce((n, j) => n + j.order.qty, 0);
const outstanding = (base: number, id: number) =>
  s.value!.bases[base].need[id] - s.value!.bases[base].served[id];
const capacity = computed(() =>
  vehicle.value && item.value
    ? Math.floor((vehicle.value.kg * 1000) / item.value.grams)
    : 0,
);
const estimate = ref<Trip>(),
  advice = ref(""),
  pending = ref(false);
const routeReady = computed(
  () =>
    s.value &&
    vehicle.value &&
    item.value &&
    order.driver >= 0 &&
    order.from !== order.to &&
    Number.isInteger(order.qty) &&
    order.qty >= 0,
);
let serial = 0,
  timer = 0;
function plan() {
  const seq = ++serial;
  clearTimeout(timer);
  estimate.value = undefined;
  advice.value = "";
  pending.value = false;
  if (!s.value || pane.value !== 0) return;
  if (!routeReady.value) {
    advice.value = !vehicle.value
      ? "vehicle"
      : order.driver < 0
        ? "crew"
        : "amount";
    return;
  }
  pending.value = true;
  timer = window.setTimeout(async () => {
    try {
      const result = await quote({ ...order });
      if (seq === serial) {
        estimate.value = result.quote || undefined;
        advice.value = result.problem || "";
      }
    } catch {
      if (seq === serial) advice.value = "offline";
    } finally {
      if (seq === serial) pending.value = false;
    }
  }, 200);
}
onUnmounted(() => {
  serial++;
  clearTimeout(timer);
});
const preferredDriver = () =>
  drivers.value.find((x) => !isBusy(x.i, true))?.i ?? drivers.value[0]?.i ?? -1;
function align() {
  if (!s.value) return;
  if (order.from === order.to)
    order.to = s.value.bases.findIndex((_, i) => i !== order.from);
  order.vehicle =
    fleet.value.find((x) => !isBusy(x.i))?.i ?? fleet.value[0]?.i ?? -1;
  order.driver = preferredDriver();
  order.medic = null;
}
watch(
  () => order.from,
  () => {
    align();
    selected.value = order.from;
  },
  { flush: "sync" },
);
watch(
  () => order.vehicle,
  () => {
    if (s.value) order.driver = preferredDriver();
  },
  { flush: "sync" },
);
watch(
  () => order.to,
  () => {
    if (destination.value?.kind === "hub") order.medic = null;
  },
);
watch(
  [
    () => !!s.value,
    () => room.value?.alias,
    () => room.value?.role,
    () => room.value?.expires,
  ],
  (ok) => {
    if (ok[0]) {
      lens.value = "all";
      selected.value = 0;
      focus.value = -1;
      pane.value = 0;
      editor.value = undefined;
      order.from = 0;
      order.to = 1;
      order.item = 0;
      align();
      plan();
    }
  },
);
watch(
  () => s.value?.machines?.[order.vehicle]?.relief,
  () => {
    if (s.value && !drivers.value.some((d) => d.i === order.driver))
      order.driver = preferredDriver();
  },
);
watch(
  () => s.value?.rate,
  (v) => {
    if (v) speed.value = v;
  },
);
watch(
  [
    order,
    pane,
    () => s.value?.revision,
    () => s.value?.bulletins?.at(-1)?.at,
    () => s.value?.next_event,
    () => s.value?.trips.filter((j) => j.done).length,
    () => s.value?.trips.filter((j) => j.back <= s.value!.elapsed).length,
    today,
  ],
  plan,
  { deep: true },
);
const actions = ref<HTMLElement>(),
  mapPanel = ref<HTMLElement>();
const storage = computed(() => {
  if (!s.value || !b.value) return 0;
  return (
    (b.value.lots.reduce(
      (n, l) => n + l.qty * s.value!.items[l.item].grams,
      0,
    ) +
      s.value.items.reduce(
        (n, p, i) => n + incoming(selected.value, i) * p.grams,
        0,
      )) /
    1000
  );
});
function remaining(id: number) {
  const p = s.value!.people[id];
  const used = s.value!.trips.reduce(
    (n, j) =>
      n +
      ((j.order.driver === id ||
        j.order.medic === id ||
        j.motion?.relief === id) &&
      Math.floor(j.start / 86400) === Math.floor(time.value / 86400)
        ? Math.ceil(
            (j.back - j.start) /
              (j.motion?.relief != null && j.order.medic !== id ? 2 : 1),
          )
        : 0),
    0,
  );
  return Math.max(0, p.hours * 3600 - used);
}
function showDetail() {
  const el = actions.value;
  if (!el) return;
  if (
    el.getBoundingClientRect().top < -100 ||
    el.getBoundingClientRect().top > window.innerHeight - 200
  )
    el.scrollIntoView({ block: "start" });
}
function choose(i: number) {
  selected.value = i;
  pane.value = 1;
  focus.value = -1;
  void nextTick(() => {
    const el = actions.value;
    if (!el) return;
    const r = el.getBoundingClientRect();
    if (r.top < -100 || r.top > window.innerHeight - 340)
      el.scrollIntoView({ block: "start" });
    el.querySelector<HTMLSelectElement>(".pickbase")?.focus({
      preventScroll: true,
    });
  });
}
function selectTrip(id: number) {
  if (id >= 0) {
    focus.value = id;
    pane.value = 2;
  }
}
function edit(mode: Editor) {
  if (readOnly.value) return;
  issue.value = "";
  editor.value = mode;
}
function destinationFor(i: number) {
  if (s.value!.bases[i].kind === "hub") {
    order.from = i;
    align();
  } else order.to = i;
  pane.value = 0;
  focus.value = -1;
}
function compose() {
  align();
  focus.value = -1;
  pane.value = 0;
  plan();
}
const msg = computed(() => problem(issue.value, t));
async function save(cmd: Command) {
  if (!(await send(cmd))) {
    if (issue.value === "queued") editor.value = undefined;
    return;
  }
  editor.value = undefined;
  if (cmd.type === "add_base") {
    choose(s.value!.bases.length - 1);
  } else if (
    cmd.type === "donate" ||
    cmd.type === "access" ||
    cmd.type === "need"
  ) {
    choose(cmd.base);
  } else if (cmd.type === "join" || cmd.type === "fleet") {
    order.from = cmd.type === "join" ? cmd.person.base : cmd.vehicle.base;
    pane.value = 0;
    if (cmd.vehicle) {
      order.vehicle = s.value!.fleet.length - 1;
      order.driver = preferredDriver();
    } else if (cmd.type === "join") {
      const i = s.value!.people.length - 1;
      if (
        cmd.person.skill === "responder" &&
        destination.value?.kind === "site"
      )
        order.medic = i;
      if (drivers.value.some((d) => d.i === i)) order.driver = i;
    }
    if (cmd.type === "join" && cmd.cargo) {
      order.qty = cmd.cargo.qty;
      order.item = cmd.cargo.item;
    }
  }
  message.value = t("Cambios guardados", "Changes saved");
}
async function launch() {
  if (!estimate.value || pending.value) return;
  const play = !s.value!.rate && auto.value;
  if (!(await send({ type: "dispatch", order: { ...order } }))) {
    plan();
    return;
  }
  selectTrip(s.value!.trips.length - 1);
  if (mapPanel.value && mapPanel.value.getBoundingClientRect().top < -50)
    mapPanel.value.scrollIntoView({ block: "start" });
  if (play) await send({ type: "speed", rate: speed.value });
}
function phase(j: Trip) {
  if (j.motion?.blocked) return t("Acceso cerrado", "Access closed");
  if (j.back <= time.value) return t("De vuelta en base", "Back at base");
  if (
    j.motion?.breakdown &&
    s.value!.machines[j.order.vehicle].ready > time.value
  )
    return t("Avería", "Breakdown");
  if (
    j.motion?.legs?.some(
      (l, i, a) =>
        i > 0 &&
        l.start > time.value &&
        a[i - 1].end <= time.value &&
        a[i - 1].end !== j.arrive,
    )
  )
    return t("En espera", "Waiting");
  if (j.hold > time.value) return t("Demora", "Delayed");
  if (time.value < j.start + (j.queue ?? 0)) return t("En cola", "In queue");
  if (
    j.clearance &&
    time.value >= j.depart - j.clearance &&
    time.value < j.depart
  )
    return t("Control documental", "Document checks");
  if (j.depart > time.value) return t("Preparación", "Loading");
  if (j.arrive > time.value) return t("En camino", "En route");
  if (!progress(j, time.value).returning)
    return t("En destino", "At destination");
  return t("Regresando", "Returning");
}
function when(n: number) {
  const extra = Math.floor(n / 86400) - Math.floor(time.value / 86400);
  return clock(n).slice(0, 5) + (extra > 0 ? " (+" + extra + " d)" : "");
}
const tracks = computed(() => {
  const v = s.value!;
  const rows = running.value.map(({ j, id }) => {
    const m = j.order,
      { p, returning } = progress(j, time.value);
    return {
      id,
      from: returning ? m.to : m.from,
      to: returning ? m.from : m.to,
      kind: v.fleet[m.vehicle].kind,
      progress: p,
      label: display(v.fleet[m.vehicle].name, t) + " · " + phase(j),
      probe:
        j.thermal && !j.done ? exerciseReading(j, time.value, t) : undefined,
      road: returning ? j.return_road : j.road,
      path: (returning ? j.motion?.reverse : j.motion?.detour)
        ? viaPath(
            v.bases[returning ? m.to : m.from].place,
            v.bases[returning ? m.from : m.to].place,
          )
        : undefined,
      active: true,
    };
  });
  if (
    pane.value === 0 &&
    vehicle.value &&
    order.from !== order.to &&
    destination.value
  ) {
    rows.push({
      id: -2,
      from: order.from,
      to: order.to,
      kind: vehicle.value.kind,
      progress: 0,
      label: display(vehicle.value.name, t),
      probe: undefined,
      road:
        driverType.value === "driver" &&
        roadKm(v.bases[order.from].place, destination.value.place) != null,
      path: estimate.value?.motion?.detour
        ? viaPath(v.bases[order.from].place, destination.value.place)
        : undefined,
      active: false,
    });
  }
  return rows;
});
const tripList = computed(() =>
  s
    .value!.trips.map((j, id) => ({ j, id }))
    .reverse()
    .sort(
      (a, b) =>
        Number(b.id === focus.value) - Number(a.id === focus.value) ||
        Number(b.j.back > s.value!.elapsed) -
          Number(a.j.back > s.value!.elapsed),
    ),
);
const totals = computed(() => {
  const x = s.value!,
    h = x.bases.filter((v) => v.kind === "hub"),
    sites = x.bases.filter((v) => v.kind === "site");
  const needs = sites.reduce((n, b) => n + b.aid, 0),
    treated = sites.reduce((n, b) => n + b.treated, 0);
  const done = x.trips.filter(
    (j) => j.done && x.bases[j.order.to].kind === "site",
  ).length;
  return [
    [Warehouse, t("Centros", "Hubs"), h.length],
    [
      Truck,
      t("En misión", "On duty"),
      running.value.length + " / " + x.fleet.length,
    ],
    [Box, t("Entregas", "Deliveries"), done],
    [HeartPulse, t("Primeros auxilios", "First aid"), treated + " / " + needs],
    [UsersRound, t("Voluntarios", "Volunteers"), x.people.length],
    [Wallet, t("Saldo USD", "USD left"), usd(x.budget - x.spent)],
  ];
});
watch(message, (v) => {
  if (v)
    setTimeout(() => {
      message.value = "";
    }, 2600);
});
</script>
<template>
  <section class="strategy">
    <div class="page-title">
      <div>
        <h1>{{ t("Red de respuesta", "Response network") }}</h1>
        <div class="eyebrow">
          <RadioTower />{{
            t(
              "Estrategia · Simulación en tiempo real",
              "Strategy · Real-time simulation",
            )
          }}
        </div>
      </div>
      <div class="buttons">
        <button class="secondary scenario" @click="$emit('scenario')">
          <RotateCcw />{{ name }}
        </button>
        <button
          class="secondary join"
          @click="edit('join')"
          :disabled="!s || readOnly"
        >
          <UsersRound />{{ t("Voluntariado", "Volunteers") }}
        </button>
        <button
          class="primary add-base"
          @click="edit('add_base')"
          :disabled="!s || readOnly"
        >
          <MapPinPlus />{{ t("Nuevo punto", "Add location") }}
        </button>
      </div>
    </div>
    <Cooperation :controller="controller" :t="t" />
    <div class="alert5" v-if="msg && !editor" role="alert">
      <AlertTriangle />{{ msg
      }}<button
        class="text"
        @click="
          issue = '';
          read();
          plan();
        "
      >
        {{ t("Actualizar", "Refresh") }}
      </button>
    </div>
    <div class="empty panel" v-if="!s">
      {{ t("Sincronizando la red…", "Syncing network…") }}
    </div>
    <template v-else>
      <div class="panel statrow">
        <div
          v-for="[icon, title, value] in totals"
          :key="String(title)"
          class="stat"
        >
          <component :is="icon" />
          <div>
            <small>{{ title }}</small><strong>{{ value }}</strong>
          </div>
        </div>
      </div>
      <ChainDrill
        :s="s"
        :t
        :send
        :busy="locked"
        :time="time"
        :key="room?.expires"
        @apply="useOrder"
      />
      <InternationalAid
        :is-busy="isBusy"
        :s="s"
        :t="t"
        :send="send"
        :busy="locked"
        :key="room?.expires"
        @select="choose"
        @apply="useOrder"
      />
      <Signals :s="s" :busy="locked" :send="send" :t="t" />
      <CommandCenter
        v-if="s.care"
        :key="room?.expires"
        ref="center"
        :s="s"
        :t="t"
        :time="time"
        :order="order"
        :busy="locked"
        :send="send"
        :advise="controller.advise"
        :issue="msg"
        @apply="useOrder"
        @sent="followTransfer"
      />
      <div class="grid5">
        <section class="panel map5" ref="mapPanel">
          <div class="timebar">
            <div class="stamp">
              <span class="status" :class="{ green: s.rate && sync }"></span>
              <div>
                <strong>{{ clock(time) }}</strong><small
                  >{{ dayLabel(today, t) }} ·
                  {{
                    !sync
                      ? t("Sin conexión", "Offline")
                      : s.rate
                        ? t("En curso", "Running")
                        : t("Pausa", "Paused")
                  }}</small
                >
              </div>
            </div>
            <div class="controls">
              <button
                class="play"
                :disabled="locked"
                @click="send({ type: 'speed', rate: s.rate ? 0 : speed })"
                :title="
                  s.rate
                    ? t('Pausa', 'Pause')
                    : t('Iniciar reloj', 'Start clock')
                "
                :aria-label="
                  s.rate
                    ? t('Pausa', 'Pause')
                    : t('Iniciar reloj', 'Start clock')
                "
              >
                <Pause v-if="s.rate" /><Play v-else />
              </button>
              <select
                name="speed"
                v-model.number="speed"
                :aria-label="t('Velocidad del reloj', 'Clock speed')"
                :disabled="locked"
                @change="s.rate && send({ type: 'speed', rate: speed })"
              >
                <option v-for="v in [1, 60, 300, 900]" :value="v">
                  {{ v }}×
                </option>
              </select>
              <button
                class="next-step"
                :disabled="locked"
                @click="send({ type: 'next' })"
                :title="
                  t(
                    'Avanzar al próximo cambio y pausar',
                    'Jump to next change and pause',
                  )
                "
              >
                <FastForward />{{
                  s.next_event
                    ? t("Siguiente hito", "Next event")
                    : t("Día siguiente", "Next day")
                }}
              </button>
            </div>
          </div>
          <label class="demand-filter" v-if="siteFilters.length">
            {{ t("Ver demanda", "Show needs") }}
            <select name="demand-filter" v-model="lens">
              <option value="all">
                {{ t("Todos los tipos", "All categories") }}
              </option>
              <option v-for="l in siteFilters" :key="l.key" :value="l.key">
                {{ l.name }} · {{ l.unit }}
              </option>
            </select>
          </label>
          <LiveMap
            :bases="mapBases"
            :running="!!s.rate && sync"
            :routes="tracks"
            :time="time"
            :hazards="s.hazards"
            :selected="selected"
            :focus="focus"
            :t="t"
            @select="choose"
            @focus="selectTrip"
          />
          <section v-if="sitesOnMap.length" class="demand-strip">
            <h2>
              <HeartPulse />{{
                t("Demanda por destino", "Demand by destination")
              }}
            </h2>
            <div class="places">
              <button
                v-for="{ base, index, demand, lines } of sitesOnMap"
                :key="index"
                type="button"
                :aria-pressed="pane === 1 && selected === index"
                @click="choose(index)"
              >
                <strong>{{ base.name }} <ArrowRight /></strong>
                <span v-if="demand.open" :class="{ urgent: demand.urgent }"
                  >{{ demand.open }}
                  {{
                    lens !== "all"
                      ? unitFor(lines[0])
                      : t("sin asignar", "unassigned")
                  }}</span
                >
                <span v-else-if="!demand.incoming">{{
                  demand.covered
                    ? t("Cubierto", "Filled")
                    : t("Sin solicitudes", "No requests")
                }}</span>
                <span v-if="demand.incoming" class="blue"
                  >{{ demand.incoming }} {{ t("en ruta", "in transit") }}</span
                >
                <small v-if="lens === 'all'">{{
                  lines
                    .filter((l) => l.missing)
                    .map((l) => l.name + " " + l.missing + " " + unitFor(l))
                    .join(" · ")
                }}</small>
              </button>
            </div>
          </section>
          <div v-if="pathState === 'loading'" class="map-foot" role="status">
            {{ t("Cargando desvíos…", "Loading detours…") }}
          </div>
          <div v-else-if="pathState === 'error'" class="map-foot" role="alert">
            {{
              t(
                "No se pudo mostrar el desvío. Se ve el trazado base.",
                "Detour unavailable. Showing the original path.",
              )
            }}
            <button class="text" @click="prepareDetours">
              {{ t("Reintentar", "Retry") }}
            </button>
          </div>
          <div v-else-if="!sync" class="map-foot">
            {{
              t(
                "Posiciones estimadas desde el último contacto",
                "Positions estimated since last contact",
              )
            }}
            · {{ iso(s.date, s.elapsed) }} {{ clock(s.elapsed) }}
          </div>
          <div v-else class="map-foot">
            <FlaskConical />{{
              t(
                "Posiciones simuladas. Selecciona un punto para ver existencias o necesidades.",
                "Simulated positions. Select a point to see stock or needs.",
              )
            }}
          </div>
        </section>
        <section class="panel actions5" ref="actions">
          <div
            class="panes"
            role="group"
            :aria-label="t('Coordinación', 'Coordination')"
          >
            <button
              v-for="(text, k) in [
                t('Despachar', 'Dispatch'),
                t('Puntos', 'Locations'),
                t('Viajes', 'Trips') + ' (' + s.trips.length + ')',
                t('Equipo', 'Team'),
              ]"
              :key="k"
              :aria-pressed="pane === k"
              @click="k === 0 ? compose() : (pane = k)"
            >
              <component :is="[Navigation, MapPin, Truck, UsersRound][k]" />{{
                text
              }}
            </button>
          </div>
          <div class="inside">
            <form v-if="pane === 0" class="dispatch5" @submit.prevent="launch">
              <h2>
                <Route />{{
                  destination?.kind === "hub"
                    ? t("Traslado entre centros", "Hub transfer")
                    : t("Entrega a comunidad", "Community delivery")
                }}
              </h2>
              <div class="pair">
                <label
                  >{{ t("Origen", "Origin")
                  }}<select name="from" v-model.number="order.from">
                    <template v-for="(base, i) in s.bases" :key="i"
                      ><option v-if="base.kind === 'hub'" :value="i">
                        {{ base.name }}
                      </option></template
                    >
                  </select></label
                >
                <label
                  >{{ t("Destino", "Destination")
                  }}<select name="to" v-model.number="order.to">
                    <optgroup
                      v-for="k in ['hub', 'site']"
                      :key="k"
                      :label="
                        k === 'hub'
                          ? t('Centros', 'Hubs')
                          : t('Comunidades', 'Communities')
                      "
                    >
                      <template v-for="(base, i) in s.bases" :key="i"
                        ><option
                          v-if="base.kind === k && i !== order.from"
                          :value="i"
                        >
                          {{ base.name }}
                        </option></template
                      >
                    </optgroup>
                  </select></label
                >
              </div>
              <div class="pair">
                <label
                  >{{ t("Suministro", "Supply")
                  }}<select name="item" v-model.number="order.item">
                    <option v-for="(p, i) in s.items" :key="i" :value="i">
                      {{ itemName(p.name) }}
                    </option>
                  </select></label
                >
                <label
                  >{{ t("Cantidad", "Amount") }} · {{ display(item!.unit, t)
                  }}<input
                    name="qty"
                    type="number"
                    min="0"
                    max="100000"
                    step="1"
                    v-model.number="order.qty"
                    required
                /></label>
              </div>
              <small class="hint"
                >{{ t("En origen", "At origin") }}
                <b
                  >{{ available(order.from, order.item) }}
                  {{ display(item!.unit, t) }}</b
                >
                ·
                {{
                  destination?.kind === "hub"
                    ? t("En destino", "At destination")
                    : t("Pendiente sin asignar", "Unassigned need")
                }}
                <b
                  >{{
                    destination?.kind === "hub"
                      ? available(order.to, order.item)
                      : outstanding(order.to, order.item) -
                        incoming(order.to, order.item)
                  }}
                  {{ display(item!.unit, t) }}</b
                ></small
              >
              <div class="pair">
                <label
                  >{{ t("Vehículo", "Vehicle")
                  }}<select name="vehicle" v-model.number="order.vehicle">
                    <option v-if="!fleet.length" :value="-1">—</option>
                    <option
                      v-for="{ v, i } in fleet"
                      :key="i"
                      :value="i"
                      :disabled="isBusy(i)"
                    >
                      {{ display(v.name, t) }}
                      {{ isBusy(i) ? t("· ocupado", "· busy") : "" }}
                    </option>
                  </select></label
                >
                <label
                  >{{ skillName(driverType)
                  }}<select name="driver" v-model.number="order.driver">
                    <option v-if="!drivers.length" :value="-1">—</option>
                    <option
                      v-for="{ p, i } in drivers"
                      :key="i"
                      :value="i"
                      :disabled="isBusy(i, true)"
                    >
                      {{ display(p.name, t) }}
                      {{ isBusy(i, true) ? t("· ocupado", "· busy") : "" }}
                    </option>
                  </select></label
                >
              </div>
              <small class="hint" v-if="vehicle"
                ><component :is="vehicleIcon(vehicle.kind)" />
                {{ kindName(vehicle.kind) }} · {{ vehicle.speed }} km/h ·
                {{ vehicle.kg }} kg · {{ t("Máx.", "Max") }} {{ capacity }}
                {{ display(item!.unit, t) }}
                {{
                  vehicle.owner != null ? t("· particular", "· private") : ""
                }}</small
              >
              <label v-if="destination?.kind === 'site'" class="medical"
                >{{ t("Primeros auxilios", "First aid") }} ·
                {{
                  demandByBase[order.to]?.lines.find((l) => l.key === "aid")
                    ?.missing ?? 0
                }}
                {{ t("sin asignar", "unassigned")
                }}<select name="medic" v-model="order.medic">
                  <option :value="null">
                    {{ t("Sin socorrista", "No responder") }}
                  </option>
                  <option
                    v-for="{ p, i } in medics"
                    :key="i"
                    :value="i"
                    :disabled="isBusy(i, true)"
                  >
                    {{ display(p.name, t) }}
                  </option>
                </select></label
              >
              <div v-if="estimate" class="quote5">
                <p v-if="estimate.thermal">
                  <b>{{ t("Cadena de frío", "Cold chain") }}</b> ·
                  {{
                    Math.ceil((estimate.arrive - estimate.start) / 60) +
                    estimate.thermal.unload +
                    estimate.thermal.setup.reserve
                  }}
                  / {{ estimate.thermal.setup.autonomy }} min
                  {{ t("con reserva", "including reserve") }}
                </p>
                <div>
                  <b>{{ estimate.km }} km</b> ·
                  {{
                    estimate.road
                      ? t("Carretera OSM", "OSM road")
                      : t("Trayecto estimado", "Estimated route")
                  }}
                  <strong>{{ usd(estimate.cost) }}</strong>
                </div>
                <div>
                  {{ t("Llegada", "Arrival") }}
                  {{ when(time + estimate.arrive - estimate.start) }} ·
                  {{ duration(estimate.arrive - estimate.start) }}
                  <span
                    >{{
                      ((order.qty * item!.grams) / 1000).toFixed(1)
                    }}
                    kg</span
                  >
                </div>
                <small
                  class="border-offset"
                  v-if="estimate.clearance || estimate.border_cost"
                >
                  {{
                    t("Control documental en origen", "Origin document checks")
                  }}
                  · {{ duration(estimate.clearance ?? 0) }} ·
                  {{ usd(estimate.border_cost ?? 0) }}
                  {{ t("incluidos", "included") }}
                </small>
                <small
                  >{{ t("Ida y vuelta", "Round trip") }}
                  {{ estimate.km + estimate.return_km }} km ·
                  {{ estimate.motion?.fuel }} L ·
                  <b
                    v-if="
                      estimate.motion?.env_out || estimate.motion?.env_return
                    "
                    >{{ t("Entorno", "Conditions") }} +{{
                      duration(
                        (estimate.motion.env_out ?? 0) +
                          (estimate.motion.env_return ?? 0),
                      )
                    }}
                    ·
                  </b>
                  <b v-if="estimate.queue"
                    >{{ t("Cola", "Queue") }} {{ duration(estimate.queue) }} ·
                  </b>
                  <b v-if="estimate.motion?.detour"
                    >{{ t("Desvío", "Detour") }} ·
                  </b>
                  {{ duration(estimate.back - estimate.start) }}</small
                >
              </div>
              <div class="alert5" v-else-if="advice" role="status">
                {{ problem(advice, t) }}
                <button
                  v-if="advice === 'offline'"
                  class="text"
                  type="button"
                  @click="plan"
                >
                  {{ t("Reintentar", "Retry") }}
                </button>
              </div>
              <small v-else>{{
                t("Calculando recorrido…", "Calculating route…")
              }}</small>
              <button
                type="button"
                class="text compare-routes"
                @click="center?.open('advice')"
              >
                <Route />{{
                  t("Comparar opciones de envío", "Compare options")
                }}
              </button>
              <label class="autoplay" v-if="!s.rate"
                ><input type="checkbox" v-model="auto" />{{
                  t("Activar reloj al salir", "Start clock on dispatch")
                }}
                · {{ speed }}×</label
              >
              <button
                class="primary launch5"
                :disabled="!estimate || locked || pending"
              >
                <Navigation />{{ t("Iniciar viaje", "Start trip") }}
              </button>
            </form>
            <template v-else-if="pane === 1 && b">
              <div class="head5">
                <h2>
                  <MapPin />{{
                    b.kind === "hub"
                      ? t("Centro de acopio", "Supply hub")
                      : t("Comunidad", "Community")
                  }}
                </h2>
                <button
                  class="text access"
                  :disabled="locked"
                  @click="edit('access')"
                >
                  <Settings2 />{{ t("Acceso", "Access") }}
                </button>
              </div>
              <select
                class="pickbase"
                v-model.number="selected"
                :aria-label="t('Punto seleccionado', 'Selected location')"
              >
                <option v-for="(base, i) in s.bases" :value="i">
                  {{ base.name }}
                </option>
              </select>
              <small
                >{{ cities[b.place].name }} ·
                {{ countries[cities[b.place].country] }} ·
                {{
                  b.blocked
                    ? t("Vía cerrada", "Road closed")
                    : t("Vía abierta", "Road open")
                }}
                {{ b.strip ? t("· Pista", "· Runway") : "" }}
                {{ b.dock ? t("· Muelle", "· Dock") : "" }}</small
              >
              <MapNeeds
                v-if="selectedNeeds"
                :key="selected"
                :lines="selectedNeeds.lines"
                :lens="lens"
                :base="selected"
                :s="s"
                :t="t"
                :available="available"
                :locked="locked"
                :issue="msg"
                :send="send"
                :advise="controller.advise"
                @care="center?.open('care', selected)"
                @apply="useOrder"
                @saved="message = t('Demanda actualizada', 'Demand updated')"
              />
              <div class="stock5" v-else>
                <div v-for="(p, i) in s.items" :key="i">
                  <div class="head5">
                    <b
                      >{{ itemName(p.name) }}
                      <span v-if="p.cold" class="cold-chain"
                        ><Snowflake />{{ t("Frío", "Cold") }}</span
                      ></b
                    >
                    <strong
                      >{{ available(selected, i) }}
                      {{ display(p.unit, t) }}</strong
                    >
                  </div>
                  <small v-if="incoming(selected, i)"
                    >{{ t("En camino", "Inbound") }} +{{
                      incoming(selected, i)
                    }}</small
                  >
                  <small
                    v-for="l in b.lots.filter((l) => l.item === i && l.expires)"
                    :class="{ lost: l.expires! < today }"
                    >{{ l.qty }} ·
                    {{
                      l.expires! < today
                        ? t("Vencido", "Expired")
                        : t("Vence", "Expires")
                    }}
                    {{ l.expires }}</small
                  >
                </div>
              </div>
              <small v-if="b.kind === 'hub'"
                >{{
                  t("Peso almacenado y en camino", "Stored and incoming weight")
                }}
                {{ storage.toFixed(1) }} / {{ b.kg }} kg</small
              >
              <button
                class="secondary supply-edit"
                :disabled="locked"
                @click="edit(b.kind === 'hub' ? 'donate' : 'need')"
              >
                <PackagePlus />{{
                  b.kind === "hub"
                    ? t("Añadir donación", "Add donation")
                    : t("Registrar necesidad", "Add need")
                }}
              </button>
              <button
                class="primary usepoint"
                @click="destinationFor(selected)"
              >
                {{
                  b.kind === "hub"
                    ? t("Despachar desde aquí", "Ship from here")
                    : t("Enviar ayuda aquí", "Send aid here")
                }}<ArrowRight />
              </button>
            </template>
            <template v-else-if="pane === 2">
              <div class="head5">
                <h2><Truck />{{ t("Viajes", "Trips") }}</h2>
                <button
                  class="text csv5"
                  @click="exportTrips(s, t)"
                  :disabled="!s.trips.length"
                >
                  <Download />CSV
                </button>
              </div>
              <p v-if="!tripList.length">
                {{
                  t(
                    "Haz tu primer despacho para seguir el recorrido.",
                    "Dispatch a vehicle to follow its route.",
                  )
                }}
              </p>
              <div class="tripfeed">
                <div
                  v-for="{ j, id } in tripList"
                  :class="['trip5', { chosen: focus === id }]"
                  :key="id"
                >
                  <button
                    class="triphead"
                    :aria-pressed="focus === id"
                    @click="selectTrip(id)"
                  >
                    <span
                      ><component
                        :is="vehicleIcon(s.fleet[j.order.vehicle].kind)"
                      />
                      #{{ id + 1 }} ·
                      {{ display(s.fleet[j.order.vehicle].name, t) }}</span
                    ><b>{{ phase(j) }}</b>
                  </button>
                  <strong
                    >{{ s.bases[j.order.from].name }} →
                    {{ s.bases[j.order.to].name }}</strong
                  >
                  <small
                    >{{ display(s.people[j.order.driver].name, t) }}
                    {{
                      j.order.medic != null
                        ? " + " + display(s.people[j.order.medic].name, t)
                        : ""
                    }}
                    · {{ usd(j.cost) }}</small
                  >
                  <progress
                    :value="progress(j, time).km"
                    :max="j.km + j.return_km"
                  ></progress>
                  <small
                    >{{ progress(j, time).km.toFixed(1) }} /
                    {{ j.km + j.return_km }} km ·
                    {{
                      j.road
                        ? t("Carretera OSM", "OSM road")
                        : t("Estimado", "Estimate")
                    }}
                    · {{ s.fleet[j.order.vehicle].speed }} km/h</small
                  >
                  <small
                    >{{ itemName(s.items[j.order.item].name) }} ·
                    {{ j.done ? j.order.qty - j.lost : j.order.qty }}
                    {{ display(s.items[j.order.item].unit, t) }}
                    <b v-if="j.done">{{ t("· Recibido", "· Received") }}</b>
                    <b class="lost" v-if="j.lost"
                      >{{ t("· Pérdida", "· Lost") }} {{ j.lost }}</b
                    ></small
                  >
                  <small v-if="j.motion?.blocked">{{
                    t(
                      "Horario pendiente de reapertura",
                      "Times pending reopening",
                    )
                  }}</small>
                  <small v-else
                    >{{ t("Llegada", "Arrival") }} {{ iso(s.date, j.arrive) }}
                    {{ clock(j.arrive).slice(0, 5) }} ·
                    {{ t("Regreso", "Return") }} {{ when(j.back) }}</small
                  >
                  <small v-if="j.motion">
                    <b v-if="j.motion.detour || j.motion.reverse"
                      >{{ t("Desvío OSM", "OSM detour") }} · </b
                    >{{ j.motion.fuel }} L
                    <span v-if="j.motion.env_out || j.motion.env_return">
                      · {{ t("Entorno · ida", "Conditions · outbound") }} +{{
                        duration(j.motion.env_out ?? 0)
                      }}
                      · {{ t("vuelta", "return") }} +{{
                        duration(j.motion.env_return ?? 0)
                      }}</span
                    >
                    <span v-if="j.motion.rest">
                      · {{ t("Pausas", "Breaks") }}
                      {{ duration(j.motion.rest) }}</span
                    >
                    <span v-if="j.motion.relief != null">
                      · {{ t("Relevo", "Relief") }}
                      {{ display(s.people[j.motion.relief].name, t) }}</span
                    >
                    <span v-if="j.motion.handoff != null">
                      · {{ t("Transbordo", "Relay") }} #{{
                        j.motion.handoff + 1
                      }}</span
                    >
                  </small>
                  <small v-if="j.queue"
                    >{{ t("Cola de carga", "Loading queue") }} ·
                    {{ duration(j.queue) }}</small
                  ><small v-if="j.delay"
                    >{{ t("Demora", "Delay") }} +{{ duration(j.delay) }}</small
                  >
                  <button
                    v-if="!j.done"
                    class="text hold"
                    :disabled="locked"
                    @click="send({ type: 'delay', trip: id, minutes: 30 })"
                  >
                    <Clock3 />{{ t("Simular demora", "Simulate delay") }} +30
                    min
                  </button>
                </div>
              </div>
              <button class="primary more5" @click="compose">
                <Plus />{{ t("Otro despacho", "New dispatch") }}
              </button>
            </template>
            <template v-else>
              <div class="head5">
                <h2>
                  <UsersRound />{{ t("Equipo y flota", "Team and fleet") }}
                </h2>
              </div>
              <div class="pair">
                <button
                  class="secondary join2"
                  :disabled="locked"
                  @click="edit('join')"
                >
                  <UserRoundPlus />{{ t("Voluntario", "Volunteer") }}
                </button>
                <button
                  class="secondary fleet5"
                  :disabled="locked"
                  @click="edit('fleet')"
                >
                  <Truck />{{ t("Vehículo", "Vehicle") }}
                </button>
              </div>
              <label
                >{{ t("Centro de acopio", "Supply hub")
                }}<select v-model.number="order.from" name="team-base">
                  <template v-for="(base, i) in s.bases"
                    ><option v-if="base.kind === 'hub'" :value="i">
                      {{ base.name }}
                    </option></template
                  >
                </select></label
              >
              <div class="teamfeed">
                <div v-for="{ v, i } in fleet" class="person5">
                  <b
                    ><component :is="vehicleIcon(v.kind)" />
                    {{ display(v.name, t) }}
                    {{
                      v.owner != null
                        ? "· " + display(s.people[v.owner].name, t)
                        : ""
                    }}</b
                  ><small
                    >{{ kindName(v.kind) }} · {{ v.speed }} km/h · {{ v.kg }} kg
                    · {{ v.cents }} ¢/km
                    <span v-if="v.cold" class="cold-chain"
                      ><Snowflake />{{ t("Frío", "Cold") }}</span
                    ></small
                  ><button
                    class="text"
                    :disabled="isBusy(i)"
                    @click="
                      compose();
                      order.vehicle = i;
                    "
                  >
                    {{ isBusy(i) ? t("Ocupado", "Busy") : t("Usar", "Use") }}
                  </button>
                </div>
                <div v-for="{ p, i } in crew" class="person5">
                  <b><UserRound /> {{ display(p.name, t) }}</b
                  ><small
                    >{{ skillName(p.skill) }} · {{ duration(remaining(i)) }} /
                    {{ p.hours }} h</small
                  ><span>{{
                    isBusy(i, true)
                      ? t("En viaje", "On duty")
                      : remaining(i) === 0
                        ? t("Sin horas", "No hours")
                        : t("Libre", "Free")
                  }}</span>
                </div>
              </div>
            </template>
          </div>
        </section>
      </div>
      <StrategyStats :s="s" :time="time" :t="t" />
      <div class="head5 sub5">
        <h2><Warehouse />{{ t("Inventario por centro", "Stock by hub") }}</h2>
        <button class="text" :disabled="locked" @click="edit('donate')">
          <PackagePlus />{{ t("Donar lote", "Donate stock") }}
        </button>
      </div>
      <div class="gridhubs">
        <template v-for="(base, i) in s.bases" :key="i">
          <button
            v-if="base.kind === 'hub'"
            class="panel card5"
            @click="choose(i)"
          >
            <div class="head5">
              <strong>{{ base.name }}</strong><ArrowRight />
            </div>
            <div v-for="(p, j) in s.items" class="qty5">
              <span>{{ itemName(p.name) }}</span><b
                >{{ available(i, j) }} {{ display(p.unit, t) }}
                <em v-if="incoming(i, j)"
                  >+{{ incoming(i, j) }} {{ t("en ruta", "inbound") }}</em
                ></b
              >
            </div>
          </button></template
        >
      </div>
      <div class="head5 sub5">
        <h2><HeartPulse />{{ t("Necesidades pendientes", "Unmet needs") }}</h2>
        <button class="text" :disabled="locked" @click="edit('need')">
          <Plus />{{ t("Necesidad", "Need") }}
        </button>
      </div>
      <div class="gridhubs">
        <template v-for="(base, i) in s.bases" :key="i">
          <button
            v-if="base.kind === 'site'"
            class="panel card5"
            @click="choose(i)"
          >
            <div class="head5">
              <strong>{{ base.name }}</strong><small
                class="lost"
                v-if="base.blocked"
                >{{ t("Vía cerrada", "Road closed") }}</small
              ><ArrowRight v-else />
            </div>
            <div v-for="(p, j) in s.items" class="qty5">
              <span>{{ itemName(p.name) }}</span><b
                >{{ outstanding(i, j) }} {{ display(p.unit, t) }}
                <em v-if="incoming(i, j)"
                  >{{ incoming(i, j) }} {{ t("en ruta", "inbound") }}</em
                ></b
              >
            </div>
            <div class="qty5">
              <span>{{ t("Primeros auxilios", "First aid") }}</span><b>{{
                base.aid - base.treated
              }}</b>
            </div>
          </button></template
        >
      </div>
      <details class="panel drills">
        <summary>
          {{
            t(
              "Tres ejercicios inspirados en emergencias de Latinoamérica",
              "Three exercises inspired by Latin American emergencies",
            )
          }}
        </summary>
        <div class="gridhubs">
          <div>
            <a
              href="https://elagora.digital/bahia-blanca/solidaridad-inundaciones-transportes-alonso-pedidos-ya/"
              rel="noopener noreferrer"
              target="_blank"
              >Bahía Blanca · Argentina <ArrowRight
            /></a>
            <p>
              {{
                t(
                  "Traslada 50 L a Santiago. Entrega 90 L en Chitré desde allí. Registra un voluntario con auto y otros 10 L para completar la entrega.",
                  "Move 50 L to Santiago. Deliver 90 L from there to Chitré. Register a volunteer with a car and 10 L to finish the delivery.",
                )
              }}
            </p>
          </div>
          <div>
            <a
              href="https://www.presidencia.gob.pa/index.php/publicacion/ayuda-del-gobierno-nacional-llega-a-comunidades-afectadas-por-las-lluvias"
              rel="noopener noreferrer"
              target="_blank"
              >Veraguas · Panamá <ArrowRight
            /></a>
            <p>
              {{
                t(
                  "Con una carretera cerrada, compara la lancha y la avioneta desde Ciudad de Panamá a La Palma. Revisa los kilómetros y el tiempo hasta la llegada.",
                  "With a road closed, compare boat and light plane from Panama City to La Palma. Review arrival time and distance.",
                )
              }}
            </p>
          </div>
          <div>
            <a
              href="https://chile.un.org/es/308852-incendios-forestales-2026-reporte-de-situaci%C3%B3n-n%C2%B02"
              rel="noopener noreferrer"
              target="_blank"
              >Biobío · Chile <ArrowRight
            /></a>
            <p>
              {{
                t(
                  "Envía botiquines sin socorrista. Comprueba qué necesidad queda abierta y organiza el desplazamiento del personal en la siguiente salida.",
                  "Send kits without a responder. Check which need stays open and arrange a responder on the next trip.",
                )
              }}
            </p>
          </div>
        </div>
      </details>
      <p class="note5">
        {{
          t(
            "Este ejercicio usa un inventario independiente por sesión. Las llegadas se registran automáticamente. El reloj sigue activo al salir si lo dejas en marcha.",
            "Each session has separate exercise stock. Receipts are automatic. The clock keeps running when you leave unless paused.",
          )
        }}
        <button class="text" @click="$emit('catalog')">
          {{ t("Ver catálogos", "View catalogs") }}
        </button>
      </p>
      <LiveEditor
        v-if="editor"
        :mode="editor"
        :state="s"
        :selected="selected"
        :busy="locked"
        :problem="msg"
        :t="t"
        :today="today"
        @close="
          editor = undefined;
          issue = '';
        "
        @save="save"
      />
      <div v-if="message" role="status" class="toast">
        <CheckCircle2 />{{ message }}
      </div>
    </template>
  </section>
</template>
<style scoped>
.strategy {
  --soft: #f4f9f8;
  --edge: #dfebe8;
  --navy: #133a3a;
}
.demand-filter {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 16px;
  border-top: 1px solid var(--line);
  margin: 0;
  font-weight: 650;
  font-size: 12px;
  color: var(--ink);
}
.demand-filter select {
  margin: 0;
  padding: 6px 8px;
  min-width: 0;
  flex: 1;
  max-width: 260px;
  height: 36px;
  min-height: 36px;
  font-size: 12px;
  text-overflow: ellipsis;
  color: var(--dark);
  background: white;
  border: 1px solid #c9ddda;
  border-radius: 8px;
}
.demand-strip {
  padding: 13px 18px;
  border-top: 1px solid var(--edge);
  container-type: inline-size;
}
.strategy .demand-strip h2 {
  font-size: 14px;
  color: var(--navy);
  gap: 6px;
}
.demand-strip h2 svg {
  color: #a33535;
}
.places {
  margin-top: 9px;
  display: grid;
  gap: 8px;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 190px), 1fr));
  max-height: 265px;
  overflow: auto;
  padding: 2px;
}
.places button {
  border: 1px solid #d2e3e1;
  border-radius: 10px;
  align-content: start;
  align-items: baseline;
  justify-content: start;
  flex-wrap: wrap;
  gap: 4px 10px;
  text-align: left;
  padding: 10px 12px;
  font-size: 12px;
  overflow-wrap: anywhere;
}
.places button:hover,
.places button[aria-pressed="true"] {
  background: #eef9f5;
  border-color: var(--teal);
}
.places strong {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 5px;
  width: 100%;
  font-size: 13px;
}
.places svg {
  width: 15px;
  height: 15px;
  color: var(--teal);
}
.places span {
  color: var(--dark);
  font-weight: 700;
}
.places .urgent {
  color: #a33535;
}
.places .blue {
  color: #155e9a;
}
.places small {
  width: 100%;
}
.places small:empty {
  display: none;
}
@media (max-width: 600px) {
  .demand-strip {
    padding: 10px;
  }
  .places {
    max-height: none;
  }
}
@media (prefers-reduced-motion: no-preference) {
  .places button:active {
    transform: scale(0.98);
  }
  .places button {
    transition:
      transform 0.12s cubic-bezier(0.23, 1, 0.32, 1),
      background-color 0.15s ease;
  }
}
.strategy small,
.strategy p {
  font-size: 12px;
  font-weight: 500;
  color: var(--muted);
  line-height: 1.45;
}
.strategy h2 {
  font-size: 17px;
}
.strategy .text {
  font-size: 12px;
}
.grid5 {
  display: grid;
  grid-template-columns: minmax(0, 1.78fr) minmax(382px, 1fr);
  gap: 20px;
  margin: 18px 0;
  align-items: start;
}
.grid5 > * {
  min-width: 0;
}
.statrow {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  padding: 18px 0;
}
.stat {
  display: flex;
  gap: 12px;
  align-items: center;
  border-right: 1px solid var(--edge);
  padding: 0 9%;
  min-width: 0;
}
.stat:last-child {
  border: 0;
}
.stat svg {
  width: 37px;
  height: 37px;
  padding: 8px;
  border-radius: 11px;
  background: #e2f6ed;
  color: #08755e;
}
.stat:nth-child(2) svg,
.stat:nth-child(5) svg {
  color: #286885;
  background: #e8f3fc;
}
.stat:nth-child(3) svg {
  background: #fff3d6;
  color: #986200;
}
.stat:nth-child(4) svg {
  background: #ffebea;
  color: #b44433;
}
.stat > div {
  min-width: 0;
}
.stat strong {
  font:
    800 22px Manrope,
    sans-serif;
  display: block;
  letter-spacing: -0.04em;
  line-height: 1.32;
  overflow-wrap: anywhere;
}
.stat small {
  font-weight: 600;
}
.timebar,
.head5,
.stamp,
.controls,
.map-foot,
.triphead,
.qty5,
.alert5 {
  display: flex;
  align-items: center;
  gap: 10px;
}
.timebar,
.head5,
.triphead,
.qty5 {
  justify-content: space-between;
}
.timebar {
  padding: 14px 19px;
  flex-wrap: wrap;
}
.stamp strong {
  display: block;
  font:
    800 21px Manrope,
    sans-serif;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.01em;
}
.status {
  border-radius: 50%;
  width: 9px;
  height: 9px;
  background: #c58111;
  box-shadow: 0 0 0 4px #fef4e0;
  margin: 0 4px;
}
.status.green {
  background: #039477;
  box-shadow: 0 0 0 4px #d8f5e8;
}
.controls {
  gap: 6px;
}
.controls > * {
  width: auto;
  min-height: 36px;
  margin-top: 0;
  white-space: nowrap;
  height: 36px;
  border: 1px solid #cededd;
  padding: 0 10px;
  background: white;
  border-radius: 8px;
  color: #244e51;
  font-size: 12px;
  font-weight: 700;
}
.controls .play {
  background: var(--teal);
  color: #fff;
  min-width: 38px;
  border-color: var(--teal);
}
.controls svg {
  height: 16px;
  width: 16px;
}
.map-foot {
  padding: 12px 18px;
  font-size: 12px;
  line-height: 1.5;
  color: #456266;
  background: #f9fbfb;
  border-top: 1px solid var(--edge);
}
.panes {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 4px;
  border-bottom: 1px solid var(--edge);
  padding: 8px;
}
.panes button {
  flex-direction: column;
  min-width: 0;
  font-size: 12px;
  line-height: 1.25;
  min-height: 54px;
  gap: 4px;
  color: #4e666c;
  padding: 6px 2px;
  border-radius: 8px;
}
.panes [aria-pressed="true"],
.panes button:hover {
  background: var(--pale);
  color: var(--dark);
}
.inside,
.dispatch5 {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
}
.inside {
  padding: 19px;
}
.inside label,
.inside select,
.inside input {
  margin: 0;
}
.inside input[type="checkbox"] {
  min-height: initial;
}
.dispatch5 {
  padding: 0;
  gap: 15px;
}
.inside label {
  display: grid;
  min-width: 0;
  gap: 6px;
  font-size: 12px;
  color: #405d65;
  font-weight: 650;
}
.inside select,
.inside input:not([type="checkbox"]) {
  border: 1px solid #cededd;
  border-radius: 8px;
  background: #fff;
  font-weight: 500;
  font-size: 13px;
  min-height: 39px;
  padding: 6px 9px;
  min-width: 0;
  width: 100%;
  color: #1b3941;
  text-overflow: ellipsis;
}
.pair {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
  min-width: 0;
}
.pair > * {
  min-width: 0;
}
.hint {
  margin-top: -8px;
}
.hint b {
  color: #1f4544;
}
.inside .autoplay {
  display: flex;
  align-items: center;
  font-weight: 550;
  gap: 7px;
}
.autoplay input {
  width: 16px;
  height: 16px;
  accent-color: var(--teal);
  margin: 0;
}
.quote5 {
  display: grid;
  gap: 6px;
  background: #eaf6f1;
  border: 1px solid #d3ebe1;
  color: #24504c;
  border-radius: 10px;
  padding: 12px;
  font-size: 13px;
}
.quote5 strong,
.quote5 span {
  float: right;
  color: var(--dark);
  font-weight: 750;
}
.quote5 small {
  color: #35645b;
}
.alert5 {
  padding: 12px;
  color: #865007;
  background: #fff6e2;
  border: 1px solid #f3dfb6;
  font-size: 13px;
  font-weight: 550;
  border-radius: 9px;
  line-height: 1.45;
}
.strategy > .alert5 {
  margin-bottom: 14px;
}
.stock5 > div,
.person5 {
  padding: 11px 0;
  border-bottom: 1px solid var(--edge);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.stock5 small {
  display: block;
}
.stock5 strong {
  color: var(--teal);
}
.strategy .lost {
  color: #af3c30;
}
.person5 {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 4px;
}
.person5 > b svg,
.triphead span svg,
.hint svg {
  vertical-align: middle;
  color: var(--teal);
  margin-right: 3px;
}
.person5 small {
  grid-row: 2;
}
.person5 button,
.person5 > span {
  grid-row: 1/3;
  grid-column: 2;
  align-self: center;
  color: var(--teal);
  font-size: 12px;
}
.tripfeed,
.teamfeed {
  display: grid;
  gap: 9px;
  max-height: 410px;
  overflow-y: auto;
  min-width: 0;
}
.teamfeed {
  max-height: 335px;
  gap: 3px;
}
.trip5 {
  display: grid;
  gap: 6px;
  border-radius: 10px;
  border: 1px solid var(--edge);
  padding: 13px;
  overflow-wrap: anywhere;
  font-size: 13px;
}
.trip5.chosen {
  border-color: #68ab9a;
  background: #f3fbf8;
}
.trip5 progress {
  width: 100%;
  height: 9px;
  accent-color: var(--teal);
}
.triphead {
  text-align: left;
  font-size: 12px;
  color: var(--muted);
}
.triphead b {
  color: var(--teal);
  text-align: right;
}
.hold {
  justify-self: start;
  padding: 6px 0;
}
.sub5 {
  margin: 25px 0 13px;
}
.gridhubs {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 16px;
}
.card5 {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  padding: 16px 19px;
  gap: 8px;
  align-content: start;
  text-align: left;
  font-size: 13px;
  overflow-wrap: anywhere;
  color: #44616b;
}
.card5:hover {
  border-color: #57ad93;
}
.card5 .head5 {
  color: var(--navy);
  padding-bottom: 11px;
  border-bottom: 1px solid var(--edge);
  margin-bottom: 2px;
  font-size: 15px;
}
.card5 svg {
  color: var(--teal);
}
.qty5 span {
  font-weight: 500;
}
.qty5 b {
  text-align: right;
  color: #1e4141;
}
.qty5 em {
  color: #0868a2;
  font-size: 11px;
  font-style: normal;
  display: block;
}
.strategy .note5 {
  margin: 18px 0;
}
@media (max-width: 1350px) {
  .stat {
    padding: 0 7%;
    gap: 6px;
  }
  .stat svg {
    width: 20px;
    height: 20px;
    padding: 0;
  }
  .stat:nth-child(n) svg {
    background: transparent;
  }
  .stat strong {
    font-size: 20px;
  }
}
@media (min-width: 921px) and (max-width: 1024px) {
  .stat {
    padding-inline: 5%;
  }
  .stat strong {
    font-size: 18px;
  }
}
@media (max-width: 1120px) {
  .grid5 {
    gap: 14px;
  }
  .controls > * {
    padding-inline: 7px;
  }
}
@media (max-width: 920px) {
  .grid5 {
    grid-template-columns: 1fr;
  }
  .statrow {
    grid-template-columns: repeat(3, 1fr);
    row-gap: 18px;
  }

  .stat:nth-child(3) {
    border: 0;
  }
  .gridhubs {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .strategy .page-title {
    align-items: flex-start;
    flex-direction: column;
  }
  .strategy .buttons {
    flex-wrap: wrap;
    width: auto;
  }
}
@media (max-width: 620px) {
  .stat svg {
    width: 17px;
    height: 17px;
  }
  .stat {
    padding: 0 5%;
  }
  .stat strong {
    font-size: 17px;
  }
  .stat small {
    font-size: 11px;
  }
  .gridhubs {
    grid-template-columns: 1fr;
  }
  .strategy .buttons {
    gap: 6px;
    width: 100%;
  }
  .strategy .buttons button {
    flex: 1 1 auto;
    padding: 6px 9px;
    min-height: 38px;
  }
  .strategy .scenario {
    width: 100%;
    justify-content: flex-start;
    max-width: none;
  }
  .strategy .buttons svg {
    margin: 0;
  }
  .timebar {
    padding: 12px 14px;
    gap: 12px;
  }
  .stamp > div {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .controls {
    width: 100%;
  }
  .controls > * {
    min-height: 39px;
  }
  .controls .next-step {
    flex: auto;
  }
  .inside {
    padding: 15px;
  }
  .panes {
    gap: 1px;
    padding: 6px 4px;
  }

  .pair {
    gap: 7px;
  }
  .inside select {
    padding-left: 6px;
    font-size: 12px;
  }
  .statrow {
    row-gap: 12px;
    padding: 13px 0;
  }
  .map-foot {
    font-size: 11px;
    padding: 10px 11px;
  }
  .strategy h2 {
    font-size: 15px;
  }
  .sub5 {
    flex-wrap: wrap;
  }
  .grid5 {
    margin-top: 12px;
  }
  .strategy .secondary {
    padding-inline: 8px;
    font-size: 12px;
  }
  .strategy .eyebrow {
    font-size: 11px;
    letter-spacing: 0;
  }
}
@media (max-width: 520px) {
  .statrow {
    grid-template-columns: repeat(2, 1fr);
  }
  .stat:nth-child(3) {
    border-right: 1px solid var(--edge);
  }
  .stat:nth-child(2n) {
    border-right: 0;
  }
}
@media (max-width: 370px) {
  .controls > * {
    font-size: 11px;
    padding: 0 5px;
  }
  .panes button {
    font-size: 11px;
  }
}
.drills {
  margin-top: 20px;
  padding: 16px 18px;
}
.drills summary {
  cursor: pointer;
  color: var(--dark);
  font-weight: 650;
  line-height: 1.45;
}
.drills .gridhubs {
  margin-top: 15px;
}
.drills a {
  font-weight: 650;
  color: var(--teal);
  font-size: 13px;
}
.drills p {
  margin-top: 5px;
  line-height: 1.6;
}
</style>
