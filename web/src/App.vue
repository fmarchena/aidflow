<script setup lang="ts">
import { view } from "./lazy";
import { computed, ref, watch } from "vue";
import {
  LayoutDashboard,
  RadioTower,
  CalendarDays,
  UsersRound,
  CalendarPlus,
  LibraryBig,
  SlidersHorizontal,
  History,
  Globe2,
  CircleHelp,
  FlaskConical,
  MapPinned,
  Plus,
  Droplets,
  PackageOpen,
  HeartHandshake,
  Warehouse,
  Truck,
  ArrowRight,
  ArrowUpRight,
  ChartPie,
  ChevronDown,
  Check,
  X,
  RotateCcw,
  Info,
  PackageCheck,
  ArrowDownToLine,
  Scale,
  LoaderCircle,
  MoveRight,
  Download,
  HandHeart,
  Boxes,
  LockKeyhole,
} from "lucide-vue-next";
import { useOperation } from "./useOperation";
import Strategy from "./Strategy.vue";
const GeoMap = view(() => import("./Terrain.vue"));
const Logistics = view(() => import("./Logistics.vue"));
const RouteTable = view(() => import("./RouteTable.vue"));
import { reason, inbound, cities, totalCost, usd, openRun } from "./transport";
import type { Action, Log } from "./api";
const Availability = view(() => import("./Availability.vue"));
const Catalogs = view(() => import("./Catalogs.vue"));
import {
  display,
  dayLabel,
  service,
  policyNotes,
  policyNames,
  pct,
  sum,
  limits,
  type Config,
} from "./scenario";
const { state, busy, error, offline, init, change, previous } = useOperation();
const en = ref(
  (localStorage.getItem("lang") || navigator.language).slice(0, 2) !== "es",
);
const t = (es: string, english: string) => (en.value ? english : es);
watch(
  en,
  () => {
    document.documentElement.lang = t("es", "en");
    localStorage.setItem("lang", t("es", "en"));
  },
  { immediate: true },
);
const sites = computed(
  () => state.value?.config.communities.map((c) => c.name) ?? [],
);
const scenarios = computed(() => [
  t("Crecida del río", "River flooding"),
  t("Tormenta costera", "Coastal storm"),
  t("Sequía regional", "Regional drought"),
]);
const names = computed(
  () => state.value?.config.supplies.map((s) => display(s.name, t)) ?? [],
);
const units = computed(
  () => state.value?.config.supplies.map((s) => display(s.unit, t)) ?? [],
);
const boardKey = ref(0);
const index = ref(0),
  site = ref(0),
  amount = ref(100),
  tab = ref(location.hash === "#operaciones" ? 0 : 4),
  choice = ref(0);
// A restored session can have fewer resources than the one currently displayed.
watch(
  state,
  (snapshot) => {
    if (!snapshot?.resources[index.value]) index.value = 0;
    if (!snapshot?.config.communities[site.value]) site.value = 0;
  },
  { flush: "sync" },
);
const icons = new Map([
  ["Agua potable", Droplets],
  ["Alimentos", PackageOpen],
  ["Higiene", HeartHandshake],
]);
const reviewed = ref(0);
const modal = ref(""),
  box = ref<HTMLDialogElement>(),
  notice = ref("");
watch(
  tab,
  () => {
    notice.value = "";
  },
  { flush: "sync" },
);
const expiry = ref("");
const human = computed(
  () => !!state.value && service(state.value.config.supplies[index.value]),
);
const stats = computed(() => state.value!.availability[index.value]);
const pending = computed(() =>
  state.value!.resources.some((x) => sum(x.transit) > 0),
);
const nextDay = computed(() => {
  if (!state.value) return "";
  const when = new Date(state.value.day + "T00:00:00Z");
  when.setUTCDate(when.getUTCDate() + 1);
  return when.toISOString().slice(0, 10);
});
const changesTomorrow = computed(() =>
  sum(
    state.value!.resources.map((x) =>
      sum(
        x.batches
          .filter((b) => b.expires === state.value!.day)
          .map((b) => (b.amount > 0 ? 1 : 0)),
      ),
    ),
  ),
);
const resource = computed(() => state.value!.resources[index.value]);
const remaining = computed(
  () =>
    10000 -
    (modal.value === "need"
      ? resource.value.need[site.value]
      : resource.value.stock + inbound(state.value!, index.value)),
);
const plan = computed(() => state.value!.plans[index.value]);
const need = computed(() => sum(resource.value.need)),
  received = computed(() => sum(resource.value.received));
const transit = computed(() => sum(resource.value.transit));
const projected = computed(() => transit.value || sum(plan.value));
const fleet = computed(() =>
  human.value
    ? -1
    : state.value!.resources.findIndex(
        (r, i) =>
          !service(state.value!.config.supplies[i]) && sum(r.transit) > 0,
      ),
);
const bound = computed(() => limits(state.value!, index.value, t));
async function launch(config: Config) {
  await init(config);
  if (error.value) {
    window.scrollTo(0, 0);
    return;
  }
  index.value = 0;
  site.value = 0;
  tab.value = 0;

  notify(t("Simulación iniciada", "Simulation started"));
  window.scrollTo(0, 0);
}
const coverage = (i: number) =>
  pct(resource.value.received[i], resource.value.need[i]);
const next = (i: number) =>
  pct(resource.value.received[i] + suggestion(i), resource.value.need[i]);
const suggestion = (i: number) =>
  transit.value ? resource.value.transit[i] : plan.value[i];
const unit = computed(() => units.value[index.value]);
const fmt = (n: number) => n.toLocaleString(t("es-PA", "en-US"));
const qty = (n: number, i = index.value) => fmt(n) + " " + units.value[i];
// Compare the proposed plan with an equal-volume round robin under identical capacity limits.
const even = computed(() => state.value!.equal[index.value]);
const evenCoverage = (i: number) =>
  pct(resource.value.received[i] + even.value[i], resource.value.need[i]);
const status = (i: number) =>
  coverage(i) < 25 ? "red" : coverage(i) < 60 ? "gold" : "green";
const problems = computed(() =>
  error.value === 401
    ? t(
        "La sesión venció. Inicia otra simulación.",
        "Session expired. Start a new simulation.",
      )
    : error.value === 409
      ? t(
          "Otro cambio llegó primero. Revisa los datos actualizados.",
          "Another change arrived first. Review the latest data.",
        )
      : error.value === 422
        ? t(
            "Revisa la cantidad o el estado de la entrega.",
            "Check the amount or delivery status.",
          )
        : error.value === 429
          ? t(
              "Límite de uso. Espera un momento o cambia de escenario.",
              "Limit reached. Wait a moment or start another scenario.",
            )
          : t(
              "No se pudo conectar. Vuelve a intentarlo.",
              "Connection failed. Please try again.",
            ),
);
function open(type: string, i = 0) {
  reviewed.value = state.value?.history.length ?? 0;
  error.value = 0;
  site.value = i;
  expiry.value = "";
  amount.value = type === "donate" ? 100 : human.value ? 1 : 50;
  choice.value = state.value?.scenario === 3 ? 0 : (state.value?.scenario ?? 0);
  modal.value = type;
  box.value?.showModal();
}
function close() {
  box.value?.close();
  modal.value = "";
  error.value = 0;
}
let timer: number;
function notify(s: string) {
  notice.value = s;
  clearTimeout(timer);
  timer = window.setTimeout(() => (notice.value = ""), 3200);
}
const actions = computed(() => ({
  order: t("Pedido creado", "Order placed"),
  restock: t("Pedido recibido", "Order received"),
  cancel_order: t("Pedido cancelado", "Order canceled"),
  depart: t("Salida confirmada", "Departed"),
  delay: t("Demora registrada", "Delay recorded"),
  settle: t("Entrega cerrada", "Delivery closed"),
  advance: t("Nuevo día", "New day"),
  discard_expired: t("Retiro de vencidos", "Expired stock removed"),
  dated_donation: t("Donación por lote", "Dated donation"),
  donate: t("Donación recibida", "Donation received"),
  need: t("Necesidad registrada", "Need recorded"),
  dispatch: t("Envío en camino", "Shipment dispatched"),
  receive: t("Entrega confirmada", "Delivery confirmed"),
}));
function actionName(type: Action["type"], i: number) {
  if (state.value && service(state.value.config.supplies[i])) {
    if (type === "dispatch") return t("Horas asignadas", "Hours assigned");
    if (type === "receive") return t("Apoyo confirmado", "Support confirmed");
  }
  if (type === "dispatch" && state.value?.config.network)
    return t("Carga preparada", "Packed");
  return actions.value[type];
}
async function submit() {
  if (modal.value === "reset") {
    if (choice.value >= 5) {
      const item = previous.value[choice.value - 5];
      if (!item) return;
      await init(undefined, item.key);
      if (error.value) choice.value = 0;
    } else await init(choice.value);
    if (!error.value) {
      close();
      index.value = 0;
      if (tab.value === 4) boardKey.value++;
      else tab.value = 0;
    }
    return;
  }
  if (
    [
      "dispatch",
      "receive",
      "need",
      "donate",
      "discard_expired",
      "advance",
    ].includes(modal.value) &&
    state.value?.history.length !== reviewed.value
  ) {
    close();
    error.value = 409;
    return;
  }
  let action: Action;
  switch (modal.value) {
    case "advance":
      action = { type: "advance" };
      break;
    case "discard_expired":
      action = { type: "discard_expired" };
      break;
    case "donate":
      action = expiry.value
        ? {
            type: "dated_donation",
            amount: amount.value,
            expires: expiry.value,
          }
        : { type: "donate", amount: amount.value };
      break;
    case "need":
      action = { type: "need", site: site.value, amount: amount.value };
      break;
    case "dispatch":
      action = { type: "dispatch" };
      break;
    case "receive":
      action = { type: "receive", site: site.value };
      break;
    default:
      close();
      return;
  }
  if (await change(index.value, action)) {
    close();
    notify(actionName(action.type, index.value));
    if (action.type === "dispatch" && freight.value) {
      go(3);
      return;
    }
    if (action.type === "dispatch" && innerWidth < 820)
      document.querySelector("#plan")?.scrollIntoView({ block: "center" });
  }
}
const titles = computed<Record<string, string>>(() => ({
  advance: t("Avanzar un día", "Advance one day"),
  discard_expired: t("Retirar vencidos", "Remove expired stock"),
  compare: t("Comparar repartos", "Compare allocations"),
  donate: t("Registrar donación", "Record donation"),
  need: t("Registrar necesidad", "Record need"),
  dispatch: human.value
    ? t("Asignar apoyo humano", "Assign support")
    : t("Aprobar distribución", "Approve distribution"),
  receive: human.value
    ? t("Confirmar horas", "Confirm hours")
    : t("Confirmar entrega", "Confirm delivery"),
  reset: t("Nueva simulación", "New simulation"),
  help: t("Cómo funciona AidFlow", "How AidFlow works"),
  site: sites.value[site.value],
}));
function runFor(row: Log) {
  const s = state.value!;
  const count = s.history
    .slice(0, row.event.revision + 1)
    .filter(
      (h) =>
        h.event.action.type === "dispatch" &&
        !service(s.config.supplies[h.event.resource]),
    ).length;
  return s.chain.runs[count - 1];
}
const description = (row: Log) => {
  const a = row.event.action;
  const pieces = (row.picks ?? []).map((x) => x.expires + " × " + x.amount);
  const stamp = row.day ? [dayLabel(row.day, t)] : [];
  const n = state.value!.config.network;
  switch (a.type) {
    case "order":
      return [
        ...stamp,
        n!.vendors[a.vendor].name,
        usd(n!.vendors[a.vendor].cents * a.amount),
      ].join(" · ");
    case "restock":
    case "cancel_order":
      return [
        ...stamp,
        "#" + (a.order + 1),
        a.type === "restock" && a.expires ? a.expires : "",
      ]
        .filter(Boolean)
        .join(" · ");
    case "delay":
      return [...stamp, sites.value[a.site], a.minutes + " min"].join(" · ");
    case "depart":
      return [...stamp, cities[n!.origin].name].join(" · ");
    case "settle": {
      const leg = runFor(row)?.legs.find((l) => l.site === a.site);
      return [
        ...stamp,
        sites.value[a.site],
        t("Entrega ", "Delivered ") + a.delivered,
        t("Pérdida ", "Loss ") + a.lost,
        t("Retorno ", "Returned ") + (leg?.returned ?? 0),
      ].join(" · ");
    }
    case "advance":
      return [...stamp, t("Disponibilidad renovada", "Shifts renewed")].join(
        " · ",
      );
    case "dispatch":
      return [
        ...stamp,
        ...row.amounts.flatMap((x, i) =>
          x ? [sites.value[i] + " +" + x] : [],
        ),
        ...pieces,
        ...(n && !service(state.value!.config.supplies[row.event.resource])
          ? [usd(totalCost(runFor(row)?.legs ?? []))]
          : []),
      ].join(" · ");
    case "discard_expired":
      return [...stamp, ...pieces].join(" · ");
    case "dated_donation":
      return [...stamp, t("Vence ", "Expires ") + a.expires].join(" · ");
    case "donate":
      return [...stamp, t("Sin caducidad", "No expiry")].join(" · ");
    default:
      return [...stamp, sites.value[a.site]].join(" · ");
  }
};
const quantity = (row: Log) => {
  const a = row.event.action;
  if (a.type === "advance" || a.type === "depart" || a.type === "delay")
    return "—";
  if (a.type === "restock" || a.type === "cancel_order")
    return qty(state.value!.chain.orders[a.order].amount, row.event.resource);
  if (a.type === "order") return qty(a.amount, row.event.resource);
  return qty(
    a.type === "donate" || a.type === "dated_donation"
      ? a.amount
      : a.type === "discard_expired"
        ? sum((row.picks ?? []).map((b) => b.amount))
        : sum(row.amounts),
    row.event.resource,
  );
};
function eventResource(row: Log) {
  return row.event.action.type === "advance"
    ? t("Calendario", "Calendar")
    : names.value[row.event.resource];
}
function downloadReport() {
  const lines = [
    ["#", "UTC", "Action", "Resource", "Quantity", "Details"],
    ...state.value!.history.map((row, i) => [
      String(i + 1),
      new Date(row.at * 1000).toISOString(),
      actionName(row.event.action.type, row.event.resource),
      eventResource(row),
      quantity(row),
      description(row),
    ]),
  ];
  const url = URL.createObjectURL(
    new Blob(
      [
        "\uFEFF" +
          lines
            .map((line) =>
              line.map((v) => '"' + v.replaceAll('"', '""') + '"').join(","),
            )
            .join("\r\n"),
      ],
      { type: "text/csv;charset=utf-8" },
    ),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = "aidflow-simulation.csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1500);
}
function go(target: number, resource?: number) {
  if (resource !== undefined) index.value = resource;
  tab.value = target;
  window.scrollTo(0, 0);
}
const freight = computed(() => !!state.value?.config.network && !human.value);
const packed = computed(
  () =>
    !!(
      state.value &&
      freight.value &&
      transit.value &&
      !openRun(state.value)?.departed
    ),
);
const metrics = computed(
  () =>
    [
      [Boxes, t("Necesidad total", "Total needed"), qty(need.value)],
      [
        human.value ? UsersRound : Warehouse,
        human.value
          ? t("Horas libres", "Hours left")
          : t("Disponible", "Available stock"),
        qty(stats.value.usable),
      ],
      [
        human.value ? HeartHandshake : Truck,
        human.value ? t("Asignadas", "Assigned") : t("En camino", "In transit"),
        qty(transit.value),
      ],
      [
        ChartPie,
        t("Cobertura real", "Actual coverage"),
        pct(received.value, need.value) + "%",
      ],
    ] as const,
);
</script>
<template>
  <header>
    <div class="wrap top">
      <a href="/" class="brand" @click.prevent="tab = 0"
        ><img src="/mark.svg" alt="" width="36" height="36" />AidFlow</a
      >
      <nav class="sim-tabs" :aria-label="t('Simulador', 'Simulator')">
        <button
          v-for="(n, i) in [
            t('Operaciones', 'Operations'),
            t('Actividad', 'Activity'),
            t('Catálogos', 'Catalogs'),
            t('Logística', 'Logistics'),
            t('Estrategia', 'Strategy'),
          ]"
          :key="i"
          :aria-pressed="tab === i"
          @click="tab = i"
        >
          <component
            :is="[LayoutDashboard, History, LibraryBig, Truck, RadioTower][i]"
          />{{ n }}
        </button>
      </nav>
      <div class="tools">
        <a class="field-link community-link" href="#ayudar">
          <HandHeart />{{ t("Ayudar", "Give aid") }}
        </a>
        <a
          class="field-link"
          href="#campo"
          :title="
            t('Acceso a operaciones de campo', 'Field operations sign-in')
          "
        >
          <LockKeyhole />{{ t("Campo", "Field") }}
        </a>
        <button
          class="plain"
          :aria-label="t('Cambiar a inglés', 'Switch to Spanish')"
          @click="en = !en"
          :title="t('Cambiar a inglés', 'Switch to Spanish')"
        >
          <Globe2 />{{ t("EN", "ES") }}
        </button>
        <button
          class="icon"
          @click="open('help')"
          :aria-label="t('Ayuda', 'Help')"
        >
          <CircleHelp />
        </button>
      </div>
    </div>
  </header>
  <main class="wrap">
    <div v-if="!state" class="empty panel" role="status">
      <LoaderCircle v-if="busy" class="spin" />
      <p>
        {{
          busy
            ? t("Preparando tu simulación…", "Preparing your simulation…")
            : problems
        }}
      </p>
      <button v-if="!busy" class="primary" @click="init()">
        {{ t("Reintentar", "Retry") }}
      </button>
    </div>
    <template v-else>
      <Strategy
        :key="boardKey"
        v-if="tab === 4"
        :t="t"
        :name="display(state.config.name, t)"
        @scenario="open('reset')"
        @catalog="go(2)"
      />
      <div v-else class="page-title">
        <div>
          <h1>
            {{
              tab === 3
                ? t("Cadena de suministro", "Supply chain")
                : tab === 2
                  ? t("Catálogos y simulación", "Catalogs & simulation")
                  : tab
                    ? t("Historial de actividad", "Activity history")
                    : t("Centro de operaciones", "Operations center")
            }}
          </h1>
          <div class="eyebrow">
            <FlaskConical /> {{ t("Simulador", "Simulator") }} <span>·</span>
            {{ t("Datos ficticios", "Fictional data") }}
          </div>
        </div>
        <div class="buttons" v-if="tab !== 2">
          <button class="secondary" @click="open('reset')">
            <RotateCcw />{{ display(state.config.name, t) }}<ChevronDown />
          </button>
          <button class="primary" v-if="tab === 3" @click="go(2)">
            <SlidersHorizontal />{{ t("Configurar", "Configure") }}
          </button>
          <button
            class="primary"
            v-else-if="!tab && human"
            @click="open('need')"
          >
            <Plus />{{ t("Solicitar apoyo", "Request support") }}
          </button>
          <button
            class="primary"
            v-else-if="!tab"
            :disabled="freight && !!transit"
            @click="open('donate')"
          >
            <Plus />{{ t("Nueva donación", "New donation") }}
          </button>
          <button
            v-else
            class="primary"
            :disabled="!state.history.length"
            @click="downloadReport"
          >
            <Download />{{ t("Exportar CSV", "Export CSV") }}
          </button>
        </div>
      </div>
      <div v-if="(offline || error) && !modal" class="warning" role="alert">
        {{ problems
        }}<button @click="init()">{{ t("Actualizar", "Refresh") }}</button>
      </div>
      <template v-if="!tab">
        <section class="summary panel">
          <div class="resources">
            <div class="switcher">
              <button
                v-for="(n, i) in names"
                :key="i"
                :aria-pressed="index === i"
                @click="index = i"
              >
                <component
                  :is="
                    service(state.config.supplies[i])
                      ? UsersRound
                      : (icons.get(state.config.supplies[i].name) ?? Boxes)
                  "
                />{{ n
                }}<i v-if="sum(state.resources[i].transit)" class="dot" />
              </button>
            </div>
            <button class="text settings" @click="tab = 2">
              <SlidersHorizontal />{{ t("Parámetros", "Parameters") }}
            </button>
          </div>
          <div class="metrics">
            <div
              class="metric"
              v-for="([icon, label, value], i) in metrics"
              :key="label"
            >
              <span class="tile"><component :is="icon" /></span>
              <div>
                <small>{{ label }}</small><strong>{{ value }}</strong>
              </div>
              <div
                class="dial"
                v-if="i === 3"
                :style="{ '--p': pct(received, need) + '%' }"
              ></div>
            </div>
          </div>
          <div class="live-calendar">
            <div class="clock-row">
              <span
                ><CalendarDays /> {{ t("Día simulado", "Simulation day") }} ·
                <b>{{ dayLabel(state.day, t) }}</b></span
              >
              <button
                v-if="stats.expired"
                class="text discard"
                @click="open('discard_expired')"
                :disabled="busy"
              >
                {{ t("Retirar vencidos", "Remove expired") }} ·
                {{ qty(stats.expired) }}
              </button>
              <button
                class="text advance"
                :disabled="pending || busy || state.day === '9999-12-31'"
                @click="open('advance')"
              >
                <CalendarPlus />{{ t("Avanzar un día", "Advance one day") }}
              </button>
            </div>
            <p v-if="pending">
              {{
                t(
                  "Confirma todas las entregas y las horas asignadas para avanzar de día.",
                  "Confirm pending deliveries and assigned hours before advancing the day.",
                )
              }}
            </p>
            <Availability :state="state" :index="index" :t="t" />
          </div>
        </section>
        <div class="board">
          <section class="panel map">
            <div class="panel-title">
              <h2><MapPinned />{{ t("Mapa de cobertura", "Coverage map") }}</h2>
              <button class="text" @click="open('need')">
                <Plus />{{ t("Necesidad", "Add need") }}
              </button>
            </div>
            <GeoMap
              :state="state"
              :index="index"
              :t="t"
              @site="(i) => open('site', i)"
              @hub="go(state.config.network ? 3 : 2)"
            />
            <div class="site-totals">
              <strong
                >{{ t("Por asignar", "Unassigned") }} ·
                {{ names[index] }}</strong
              >
              <button
                type="button"
                v-for="(name, i) in sites"
                :key="i"
                @click="open('site', i)"
              >
                <span>{{ i + 1 }} · {{ name }}</span>
                <b>{{
                  qty(
                    Math.max(
                      0,
                      resource.need[i] -
                        resource.received[i] -
                        resource.transit[i],
                    ),
                  )
                }}</b>
                <ArrowRight />
              </button>
            </div>
            <div v-if="state.config.network" class="map-summary">
              <span
                >{{ t("Salida", "Origin") }} ·
                <b>{{ cities[state.config.network.origin].name }}</b></span
              ><button class="text" @click="go(3)">
                <Truck />{{ t("Logística", "Logistics") }}<ArrowUpRight />
              </button>
            </div>
            <div class="legend">
              <span v-if="state.config.communities.some((c) => !c.accessible)"
                ><i class="dot" style="background: #5c6670" />{{
                  t("Sin acceso", "Blocked")
                }}</span
              >
              <span
                v-for="(l, i) in [
                  t('Baja', 'Low') + ' <25%',
                  t('Media', 'Medium') + ' 25–59%',
                  t('Alta', 'High') + ' ≥60%',
                ]"
                :key="i"
                ><i :class="['dot', ['red', 'gold', 'green'][i]]" />{{
                  l
                }}</span
              >
            </div>
          </section>
          <section class="panel allocation" id="plan">
            <div class="panel-title">
              <h2>
                <component
                  :is="human ? UsersRound : transit ? Truck : HandHeart"
                />{{
                  human
                    ? transit
                      ? t("Horas asignadas", "Assigned hours")
                      : t("Plan de apoyo", "Support plan")
                    : transit
                      ? packed
                        ? t("Carga preparada", "Packed")
                        : t("Entregas en camino", "In transit")
                      : t("Plan de distribución", "Allocation plan")
                }}
              </h2>
              <button
                class="icon"
                @click="open('help')"
                :aria-label="t('Método', 'Method')"
              >
                <Info />
              </button>
            </div>
            <p class="explanation">
              {{
                transit
                  ? human
                    ? t(
                        "Confirma el trabajo realizado en cada comunidad.",
                        "Confirm hours worked in each community.",
                      )
                    : freight
                      ? t(
                          "En Logística controla la salida, las demoras y las entregas.",
                          "Use Logistics for departures, delays and deliveries.",
                        )
                      : t(
                          "Confirma cada recepción para actualizar el mapa.",
                          "Confirm each receipt to update the map.",
                        )
                  : fleet >= 0
                    ? t(
                        "La flota está en ruta. Confirma las entregas pendientes.",
                        "Fleet in use. Confirm pending deliveries.",
                      )
                    : policyNotes(t)[state.config.policy]
              }}
            </p>
            <button
              v-if="!transit && projected && state.config.policy !== 'equal'"
              class="compare text"
              @click="open('compare')"
            >
              <Scale />{{
                t(
                  "Comparar con un reparto por partes iguales",
                  "Compare with equal shares",
                )
              }}
              <ArrowUpRight />
            </button>
            <div class="rows">
              <div class="row" v-for="(s, i) in sites" :key="s">
                <div class="line">
                  <button class="site" @click="open('site', i)">
                    <i :class="['dot', status(i)]" />{{ i + 1 + ". " }}{{ s }}
                  </button>
                  <button
                    class="mini"
                    v-if="transit && suggestion(i) && !freight"
                    @click="open('receive', i)"
                  >
                    {{
                      human
                        ? t("Confirmar", "Confirm")
                        : t("Recibir", "Receive")
                    }}
                    {{ qty(suggestion(i)) }}
                    <Check />
                  </button>
                  <button
                    v-else-if="transit && suggestion(i) && freight"
                    class="mini"
                    @click="go(3)"
                  >
                    {{ qty(suggestion(i)) }} <ArrowUpRight />
                  </button>
                  <b
                    class="added blocked"
                    v-else-if="!state.config.communities[i].accessible"
                    >{{ t("Sin acceso", "Blocked") }}</b
                  >
                  <b
                    class="added blocked"
                    v-else-if="state.quotes[index]?.[i]?.blocked"
                    >{{ reason(state.quotes[index][i].blocked!, t) }}</b
                  >
                  <b class="added" v-else-if="!resource.need[i]">{{
                    t("Sin demanda", "No need")
                  }}</b>
                  <b class="added" v-else>{{
                    transit
                      ? t("Sin pendientes", "Clear")
                      : "+" + qty(suggestion(i))
                  }}</b>
                </div>
                <div class="bar">
                  <div :style="{ width: coverage(i) + '%' }" />
                  <em :style="{ width: next(i) - coverage(i) + '%' }" />
                </div>
                <div class="figures">
                  <span
                    >{{ fmt(resource.received[i]) }} /
                    {{ qty(resource.need[i]) }}</span
                  ><span
                    >{{ coverage(i) }}% <MoveRight />
                    <b>{{ next(i) }}%</b></span
                  >
                </div>
              </div>
            </div>
            <div class="projection">
              <span>{{
                t("Cobertura prevista", "Projected coverage")
              }}</span><strong
                >{{ pct(received, need) }}% <ArrowRight />
                <b>{{ pct(received + projected, need) }}%</b></strong
              >
            </div>
            <div
              class="constraint"
              v-if="!transit && fleet < 0 && received < need"
            >
              <span
                >{{
                  human
                    ? t("Límite de atención", "Support limit")
                    : t("Límite del envío", "Shipment limit")
                }}
                · {{ bound.reason }}</span
              ><b>{{ qty(bound.min) }}</b>
            </div>
            <button
              v-if="!transit && fleet >= 0"
              class="secondary full"
              @click="index = fleet"
            >
              <Truck />{{ t("Ver envío", "View shipment") }} ·
              {{ names[fleet] }}
            </button>
            <button
              v-else-if="
                human &&
                !transit &&
                !projected &&
                received < need &&
                stats.hours > 0 &&
                !stats.usable
              "
              class="secondary full"
              :disabled="pending || busy || state.day === '9999-12-31'"
              @click="open('advance')"
            >
              <CalendarPlus />{{
                t(
                  "Turno agotado · Avanzar un día",
                  "Shift used · Advance one day",
                )
              }}
            </button>
            <button
              v-else-if="
                !transit &&
                !projected &&
                received < need &&
                (human || stats.usable > 0)
              "
              class="secondary full"
              @click="tab = 2"
            >
              <SlidersHorizontal />{{
                t("Ajustar parámetros", "Adjust parameters")
              }}
            </button>
            <button
              v-else-if="!transit"
              class="primary full"
              :disabled="busy || received === need"
              @click="open(projected ? 'dispatch' : 'donate')"
            >
              {{
                received === need
                  ? t("Necesidad cubierta", "Need fulfilled")
                  : projected
                    ? (human
                        ? t("Asignar horas", "Assign hours")
                        : t("Revisar envío", "Review dispatch")) +
                      " · " +
                      qty(projected)
                    : t("Registrar donación", "Record donation")
              }}<ArrowRight />
            </button>
            <button v-else-if="freight" class="primary full" @click="go(3)">
              <Truck />{{ t("Gestionar envío", "Manage shipment") }}
            </button>
            <button v-else class="secondary full" @click="tab = 1">
              {{ t("Ver actividad", "View activity") }}<ArrowUpRight />
            </button>
          </section>
        </div>
      </template>
      <KeepAlive
        ><Catalogs
          v-if="tab === 2"
          :current="state"
          :t="t"
          :busy="busy"
          @start="launch"
      /></KeepAlive>
      <Logistics
        v-if="tab === 3"
        :state="state"
        :t="t"
        :change="change"
        :busy="busy"
        :problem="error ? problems : ''"
        :index="index"
        @go="go"
        @clear="error = 0"
      />
      <section class="panel history" v-if="tab === 1">
        <div v-if="!state.history.length" class="empty">
          <History />
          <h2>{{ t("Aún no hay movimientos", "No activity yet") }}</h2>
          <p>
            {{
              t(
                "Registra una donación o envía recursos desde el panel.",
                "Record a donation or dispatch supplies from the dashboard.",
              )
            }}
          </p>
          <button class="primary" @click="tab = 0">
            {{ t("Operaciones", "Operations") }}<ArrowRight />
          </button>
        </div>
        <div
          v-else
          class="entry"
          v-for="(row, i) in [...state.history].reverse()"
          :key="row.event.id"
        >
          <span class="tile"
            ><component
              :is="
                row.event.action.type === 'receive'
                  ? PackageCheck
                  : row.event.action.type === 'dispatch'
                    ? Truck
                    : ArrowDownToLine
              "
          /></span>
          <div>
            <b
              >{{ actionName(row.event.action.type, row.event.resource) }} ·
              {{ eventResource(row) }}</b
            >
            <p>{{ description(row) }}</p>
          </div>
          <div>
            <b>{{ quantity(row) }}</b>
            <p>
              #{{ state.history.length - i }} ·
              {{ new Date(row.at * 1000).toLocaleTimeString() }}
            </p>
          </div>
        </div>
      </section>
      <footer>
        <span
          ><i class="dot" :class="offline ? 'red' : 'green'" />{{
            offline
              ? t("Sin conexión", "Disconnected")
              : t("Sesión de simulación · 24 h", "Simulation session · 24h")
          }}</span
        ><button class="text" @click="open('help')">
          {{ t("Cómo funciona", "How it works") }}<ArrowUpRight />
        </button>
      </footer>
    </template>
  </main>
  <dialog
    ref="box"
    aria-labelledby="dialog-title"
    @cancel.prevent="close"
    @click.self="close"
  >
    <form v-if="state && modal" @submit.prevent="submit">
      <div class="panel-title">
        <h2 id="dialog-title">{{ titles[modal] }}</h2>
        <button
          class="icon"
          type="button"
          @click="close"
          :aria-label="t('Cerrar', 'Close')"
        >
          <X />
        </button>
      </div>
      <template v-if="modal === 'donate' || modal === 'need'">
        <label
          >{{ t("Recurso", "Resource")
          }}<select v-model="index">
            <option
              v-for="(n, i) in names"
              :key="i"
              :value="i"
              :disabled="
                modal === 'donate' &&
                (service(state.config.supplies[i]) ||
                  !!(state.config.network && sum(state.resources[i].transit)))
              "
            >
              {{ n }}
            </option>
          </select></label
        >
        <label v-if="modal === 'need'"
          >{{ t("Comunidad", "Community")
          }}<select v-model="site">
            <option v-for="(s, i) in sites" :key="s" :value="i">{{ s }}</option>
          </select></label
        >
        <p v-if="remaining === 0" class="warning">
          {{
            t(
              "Ya se alcanzó el máximo de 10 000 unidades.",
              "The 10,000 unit maximum has been reached.",
            )
          }}
        </p>
        <label v-else
          >{{ t("Cantidad adicional", "Additional quantity") }} ({{
            unit
          }})<input
            type="number"
            inputmode="numeric"
            required
            min="1"
            :max="remaining"
            v-model.number="amount"
        /></label>
        <label v-if="modal === 'donate'"
          >{{ t("Caducidad del lote", "Batch expiration")
          }}<input
            type="date"
            name="donation-date"
            :min="state.day"
            max="9999-12-31"
            v-model="expiry"
        /></label>
        <p v-if="modal === 'donate'">
          {{
            t(
              "Deja la fecha vacía solo para productos sin caducidad. Las cantidades con igual fecha se agrupan.",
              "Leave blank only for goods without an expiry date. Quantities expiring on the same day are grouped.",
            )
          }}
        </p>
        <p
          v-if="
            modal === 'donate' &&
            expiry &&
            resource.batches.length >= 12 &&
            !resource.batches.some((b) => b.expires === expiry)
          "
          class="warning"
        >
          {{
            t(
              "Ya hay 12 fechas. Elige una existente o retira lotes vencidos.",
              "12 dates already recorded. Choose an existing date or remove expired stock.",
            )
          }}
        </p>
        <p>
          {{
            modal === "donate"
              ? t(
                  "El recurso se suma al almacén. La cobertura cambia al confirmar la entrega.",
                  "Stock increases now. Coverage changes when delivery is confirmed.",
                )
              : t(
                  "Se sumará a la necesidad total de la comunidad.",
                  "This increases the total need for this community.",
                )
          }}
        </p>
      </template>
      <template v-else-if="modal === 'advance'">
        <p>{{ dayLabel(state.day, t) }} → {{ dayLabel(nextDay, t) }}</p>
        <p>
          {{
            t(
              "Las brigadas recuperarán sus horas diarias. Se revisará la vigencia de todos los lotes y se conservarán las entregas confirmadas.",
              "Teams will renew their daily hours. All batch dates will be checked and confirmed receipts preserved.",
            )
          }}
        </p>
        <p v-if="changesTomorrow">
          {{
            t(
              "Lotes que vencerán al cambiar de día",
              "Batches expiring as the day changes",
            )
          }}
          · {{ changesTomorrow }}
        </p>
      </template>
      <template v-else-if="modal === 'discard_expired'">
        <p>
          {{
            t(
              "Se descontarán del inventario y quedarán registrados en Actividad.",
              "Expired quantities will leave stock and remain in the activity log.",
            )
          }}
        </p>
        <div
          class="detail"
          v-for="b in resource.batches.filter((b) => b.expires < state!.day)"
          :key="b.expires"
        >
          {{ dayLabel(b.expires, t) }}<b>{{ qty(b.amount) }}</b>
        </div>
      </template>
      <template v-else-if="modal === 'reset'"
        ><p>
          {{
            t(
              "Elige una plantilla para empezar de cero o retoma una sesión reciente. Desde Catálogos puedes crear escenarios propios.",
              "Start fresh from a template or resume a recent session. Use Catalogs to build your own scenario.",
            )
          }}
        </p>
        <label
          >{{ t("Escenario", "Scenario")
          }}<select v-model="choice">
            <option :value="4">
              {{ t("Red de Panamá", "Panama network") }}
            </option>
            <option v-for="(s, i) in scenarios" :key="i" :value="i">
              {{ s }}
            </option>
            <optgroup
              v-if="previous.length"
              :label="t('Retomar sesión', 'Resume session')"
            >
              <option
                v-for="(item, i) in previous"
                :key="item.at"
                :value="5 + i"
              >
                {{ display(item.name, t) }} ·
                {{ new Date(item.at).toLocaleTimeString() }}
              </option>
            </optgroup>
          </select></label
        ></template
      >
      <template v-else-if="modal === 'compare'">
        <p>
          {{
            policyNames(t)[state.config.policy] +
            " · " +
            policyNotes(t)[state.config.policy] +
            " " +
            policyNotes(t).equal
          }}
        </p>
        <div class="comparison">
          <div>
            <span>{{ qty(sum(plan)) }}</span><span>{{
              t("Por igual", "Equal shares")
            }}</span
            ><b>AidFlow</b>
          </div>
          <div v-for="(s, i) in sites" :key="s">
            <b>{{ s }}</b><span
              >{{ evenCoverage(i) }}%<small>+{{ qty(even[i]) }}</small></span
            ><b
              >{{ next(i) }}%<small>+{{ qty(plan[i]) }}</small></b
            >
          </div>
          <div>
            <span>{{ t("Cobertura mínima", "Lowest coverage") }}</span><b
              >{{ Math.min(...sites.map((_, i) => evenCoverage(i))) }}%</b
            ><b>{{ Math.min(...sites.map((_, i) => next(i))) }}%</b>
          </div>
        </div>
      </template>
      <template v-else-if="modal === 'dispatch'"
        ><p>
          {{
            human
              ? t(
                  "Las horas se reservan ahora. Confirma la atención después de realizarla.",
                  "Hours are reserved now. Confirm support after it is provided.",
                )
              : t(
                  "Revisa el reparto antes de sacar los recursos del almacén.",
                  "Review allocations before supplies leave the hub.",
                )
          }}
        </p>
        <p v-if="freight">
          {{
            t(
              "Preparar reserva stock y descuenta el transporte. Da salida a los vehículos desde Logística.",
              "Packing reserves inventory and charges freight. Dispatch vehicles in Logistics.",
            )
          }}
        </p>
        <RouteTable :state="state" :index="index" :t="t" />
        <div class="detail" v-for="(s, i) in sites" :key="s">
          {{ s }} <b>{{ qty(plan[i]) }}</b>
        </div>
        <template v-if="!human && resource.batches.length">
          <p class="subhead">
            {{ t("Salida por caducidad", "Allocation by expiry") }}
          </p>
          <div class="detail" v-for="b in stats.picks" :key="b.expires">
            {{ dayLabel(b.expires, t) }}<b>{{ qty(b.amount) }}</b>
          </div>
          <div
            class="detail"
            v-if="sum(plan) > sum(stats.picks.map((b) => b.amount))"
          >
            {{ t("Sin caducidad", "No expiry")
            }}<b>{{
              qty(sum(plan) - sum(stats.picks.map((b) => b.amount)))
            }}</b>
          </div>
        </template>
        <div class="detail">
          {{
            human
              ? t("Horas libres al asignar", "Hours remaining")
              : t("Disponible después", "Available after dispatch")
          }}<b>{{ qty(stats.usable - sum(plan)) }}</b>
        </div></template
      >
      <template v-else-if="modal === 'receive'"
        ><p>
          {{
            human
              ? t(
                  "Confirma que se prestaron todas las horas asignadas.",
                  "Confirm that all assigned hours were worked.",
                )
              : t(
                  "Confirma que la comunidad recibió el envío completo.",
                  "Confirm the community received the full shipment.",
                )
          }}
        </p>
        <div class="detail">
          {{ sites[site] }}<b>{{ qty(resource.transit[site]) }}</b>
        </div></template
      >
      <template v-else-if="modal === 'site'"
        ><p v-if="state.config.network">
          {{ t("Destino", "Destination") }} ·
          {{ cities[state.config.network.routes[site].place].name }}
        </p>
        <p>
          {{
            t("Cobertura actual por recurso", "Current coverage by resource")
          }}
        </p>
        <p>
          {{ state.config.communities[site].population }}
          {{ t("habitantes", "people") }} · {{ t("Prioridad", "Priority") }}
          {{ state.config.communities[site].priority }} ·
          {{ state.config.communities[site].wait_hours }} h ·
          {{
            state.config.communities[site].accessible
              ? t("Accesible", "Open")
              : t("Sin acceso", "Blocked")
          }}
        </p>
        <button
          type="button"
          class="site-resource"
          v-for="(r, i) in state.resources"
          :key="i"
          @click="
            index = i;
            amount = 1;
            modal = 'need';
          "
        >
          <strong
            >{{ names[i] }} · {{ r.received[site] }} /
            {{ qty(r.need[site], i) }}</strong
          >
          <small
            >{{ t("En camino", "In transit") }} {{ r.transit[site] }} ·
            {{ t("Por asignar", "Unassigned") }}
            {{
              qty(
                Math.max(0, r.need[site] - r.received[site] - r.transit[site]),
                i,
              )
            }}</small
          >
          <span><Plus />{{ t("Añadir", "Add") }}</span>
        </button></template
      >
      <template v-else
        ><p v-if="tab === 4">
          {{
            t(
              "En Estrategia, elige un centro como origen y otro centro o una comunidad como destino. Los traslados reponen inventario. Las entregas reducen necesidades. Los vehículos y el personal vuelven a estar disponibles al regresar a su base.",
              "In Strategy, choose a hub, then another hub or a community. Transfers restock hubs. Deliveries meet demand. Vehicles and crews become available on return.",
            )
          }}
        </p>
        <p v-if="tab === 4">
          {{
            t(
              "Inicia el viaje y elige la velocidad. A 300×, cada segundo equivale a cinco minutos. Pausa antes de salir si quieres detener el reloj. Pulsa Siguiente hito para saltar hasta una llegada o un regreso. Este ejercicio tiene su propio inventario y registra cada recepción automáticamente.",
              "Choose a speed and start a trip. At 300× each second equals five minutes. Pause before leaving to stop the clock. Next event jumps to an arrival or return. The exercise uses its own stock and registers receipts automatically.",
            )
          }}
        </p>
        <p v-else>
          {{
            t(
              "En Catálogos → Logística elige un país, configura las rutas y asigna vehículos. En Operaciones prepara la carga y en Logística registra la salida y las entregas. El mapa muestra conexiones simuladas entre localidades.",
              "Use Catalogs → Logistics to choose a country, configure routes and assign vehicles. Pack goods in Operations, then dispatch and record deliveries in Logistics. The map shows simulated links between towns.",
            )
          }}
        </p>
        <p v-if="tab !== 4">
          {{
            t(
              "Cada envío usa la flota disponible. Los empates siguen el orden de las comunidades. La barra oscura muestra lo recibido y la clara, lo previsto. Una comunidad sin demanda se considera cubierta.",
              "Each dispatch uses the available fleet. Ties follow community order. Dark bars show actual receipts, lighter bars show planned supply. Sites without demand count as covered.",
            )
          }}
        </p>
        <p>
          {{
            t(
              "La simulación no registra donaciones reales. La sesión vence en 24 horas. El borrador de catálogos permanece en este navegador. Usa solo datos ficticios.",
              "The simulation does not collect real donations. Sessions expire after 24 hours. Catalog drafts stay in this browser. Only use fictional data.",
            )
          }}
        </p></template
      >
      <p v-if="error" class="warning" role="alert">{{ problems }}</p>
      <button
        v-if="modal === 'site'"
        type="button"
        class="primary full"
        @click="modal = 'need'"
      >
        {{ t("Registrar necesidad", "Record need") }}
      </button>
      <button
        v-else
        class="primary full"
        :disabled="
          busy ||
          (['need', 'donate'].includes(modal) && !remaining) ||
          (modal === 'advance' && pending) ||
          (modal === 'donate' &&
            !!expiry &&
            resource.batches.length >= 12 &&
            !resource.batches.some((b) => b.expires === expiry))
        "
      >
        {{
          busy
            ? t("Guardando…", "Saving…")
            : modal === "compare"
              ? t("Volver al plan", "Back to plan")
              : modal === "help"
                ? t("Entendido", "Got it")
                : modal === "dispatch"
                  ? human
                    ? t("Asignar horas", "Assign hours")
                    : freight
                      ? t("Preparar carga", "Pack shipment")
                      : t("Enviar recursos", "Dispatch supplies")
                  : modal === "reset"
                    ? choice >= 5
                      ? t("Retomar sesión", "Resume session")
                      : t("Iniciar simulación", "Start simulation")
                    : titles[modal]
        }}
        <ArrowRight />
      </button>
    </form>
  </dialog>
  <div v-if="notice" class="toast" role="status"><Check />{{ notice }}</div>
</template>

<style scoped>
.field-link {
  color: var(--dark);
  font-size: 13px;
  font-weight: 700;
  padding: 8px 11px;
  background: var(--pale);
  border-radius: 9px;
  gap: 6px;
}
.field-link:hover {
  background: #cceee1;
}
.field-link.community-link {
  background: var(--dark);
  color: white;
}
.field-link.community-link:hover {
  background: #006959;
}
.field-link svg:not(.terrain) {
  width: 15px;
  height: 15px;
}
@media (max-width: 1160px) {
  .top {
    gap: 2%;
  }
  nav {
    gap: 14px;
  }
  .tools {
    gap: 10px;
  }
}
.map-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 6px;
  font-size: 12px;
  padding: 14px 18px 0;
}
/* The simulator keeps all five destinations and their names visible. */
.top .tools > * {
  min-height: 38px;
}
.top .tools .icon {
  width: 38px;
}
.top .brand img {
  height: auto;
}
.sim-tabs button {
  gap: 6px;
}
.sim-tabs button[aria-pressed="true"] {
  font-weight: 750;
}
.sim-tabs button:focus-visible {
  outline-offset: -3px;
  border-radius: 6px;
}
@media (max-width: 1210px) {
  .top {
    flex-wrap: wrap;
    gap: 0;
    height: auto;
  }
  .top > .brand,
  .top > .tools {
    height: 54px;
  }
  .top .sim-tabs {
    order: 3;
    width: 100%;
    height: 46px;
    justify-content: space-between;
    gap: 0;
    flex-wrap: nowrap;
  }
  .sim-tabs button {
    height: 100%;
    width: auto;
    font-size: 13px;
    flex: 1 0 auto;
  }
}
@media (max-width: 670px) {
  .top .sim-tabs {
    height: 54px;
  }
  .top .sim-tabs button {
    flex-direction: column;
    gap: 4px;
    font-size: clamp(10px, 2.95vw, 12px);
    letter-spacing: -0.02em;
    min-width: 0;
    white-space: nowrap;
  }
  .top .sim-tabs svg {
    width: 19px;
    height: 19px;
  }
  .top .tools {
    gap: 6px;
  }
}
@media (max-width: 460px) {
  .top .tools {
    gap: 2px;
  }
  .top .tools > * {
    gap: 4px;
    font-size: 12px;
  }
  .field-link {
    padding-inline: 7px;
  }
  .top .brand {
    font-size: 21px;
    gap: 5px;
  }
  .top .brand img {
    width: 30px;
  }
  .top .field-link svg,
  .top .plain svg {
    display: none;
  }
  .top .tools .plain {
    padding-inline: 5px;
  }
  .top .tools .icon {
    width: 30px;
  }
}
@media (max-width: 348px) {
  .top .brand {
    font-size: 18px;
    gap: 3px;
  }
  .top .brand img {
    width: 24px;
  }
  .top .field-link {
    padding-inline: 5px;
  }
}

.live-calendar {
  border-top: 1px solid var(--line);
  padding: 10px 22px;
}
.clock-row,
.clock-row span {
  display: flex;
  align-items: center;
  gap: 8px 15px;
  flex-wrap: wrap;
}
.clock-row span {
  gap: 6px;
  color: var(--muted);
  font-size: 13px;
}
.clock-row b {
  color: var(--ink);
}
.clock-row button {
  min-height: 32px;
}
.advance {
  margin-left: auto;
}
.discard {
  color: #9e4131;
}
.live-calendar p {
  font-size: 12px;
  color: var(--muted);
  line-height: 1.5;
}
.subhead {
  margin: 14px 0 8px;
  font-weight: 600;
}
@media (max-width: 680px) {
  .live-calendar {
    padding: 12px;
  }
  .clock-row {
    gap: 6px 15px;
  }
  .clock-row span {
    width: 100%;
  }
  .advance {
    margin: 0;
  }
  .clock-row button {
    font-size: 12px;
  }
}
.site-totals {
  padding: 14px 18px;
  display: grid;
  gap: 5px;
  border-top: 1px solid var(--line);
  font-size: 13px;
}
.site-totals button,
.site-resource {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  min-height: 42px;
  width: 100%;
  text-align: left;
  align-items: center;
  gap: 8px;
  border-bottom: 1px solid var(--line);
  overflow-wrap: anywhere;
}
.site-totals b,
.site-resource span {
  color: var(--teal);
}
.site-resource {
  padding: 10px 0;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 5px;
}
.site-resource small {
  color: var(--muted);
}
.site-resource span {
  display: flex;
  gap: 3px;
  align-items: center;
  grid-row: 1/3;
  grid-column: 2;
  font-size: 13px;
}
.site-totals button:hover,
.site-resource:hover {
  background: var(--pale);
}
</style>
