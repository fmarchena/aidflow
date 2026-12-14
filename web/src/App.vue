<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  LayoutDashboard,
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
  MapPin,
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
  ZoomIn,
  ZoomOut,
  HandHeart,
  Boxes,
} from "lucide-vue-next";
import { useOperation } from "./useOperation";
import Terrain from "./Terrain.vue";
import type { Action, Log } from "./api";
import Catalogs from "./Catalogs.vue";
import {
  display,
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
const numbered = computed(
  () => sites.value.length > 3 || sites.value.some((s) => s.length > 11),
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
const index = ref(0),
  site = ref(0),
  amount = ref(100),
  tab = ref(0),
  zoom = ref(1),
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
const resource = computed(() => state.value!.resources[index.value]);
const remaining = computed(
  () =>
    10000 -
    (modal.value === "need"
      ? resource.value.need[site.value]
      : resource.value.stock),
);
const plan = computed(() => state.value!.plans[index.value]);
const need = computed(() => sum(resource.value.need)),
  received = computed(() => sum(resource.value.received));
const transit = computed(() => sum(resource.value.transit));
const projected = computed(() => transit.value || sum(plan.value));
const fleet = computed(() =>
  state.value!.resources.findIndex((r) => sum(r.transit) > 0),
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
  zoom.value = 1;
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
  amount.value = type === "donate" ? 100 : 50;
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
  donate: t("Donación recibida", "Donation received"),
  need: t("Necesidad registrada", "Need recorded"),
  dispatch: t("Envío en camino", "Shipment dispatched"),
  receive: t("Entrega confirmada", "Delivery confirmed"),
}));
async function submit() {
  if (modal.value === "reset") {
    if (choice.value >= 3) {
      const item = previous.value[choice.value - 3];
      if (!item) return;
      await init(undefined, item.key);
      if (error.value) choice.value = 0;
    } else await init(choice.value);
    if (!error.value) {
      close();
      index.value = 0;
      tab.value = 0;
      zoom.value = 1;
    }
    return;
  }
  if (
    ["dispatch", "receive", "need", "donate"].includes(modal.value) &&
    state.value?.history.length !== reviewed.value
  ) {
    close();
    error.value = 409;
    return;
  }
  let action: Action;
  switch (modal.value) {
    case "donate":
      action = { type: "donate", amount: amount.value };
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
    notify(actions.value[action.type]);
    if (action.type === "dispatch" && innerWidth < 820)
      document.querySelector("#plan")?.scrollIntoView({ block: "center" });
  }
}
const titles = computed<Record<string, string>>(() => ({
  compare: t("Comparar repartos", "Compare allocations"),
  donate: t("Registrar donación", "Record donation"),
  need: t("Registrar necesidad", "Record need"),
  dispatch: t("Aprobar distribución", "Approve distribution"),
  receive: t("Confirmar entrega", "Confirm delivery"),
  reset: t("Nueva simulación", "New simulation"),
  help: t("Cómo funciona AidFlow", "How AidFlow works"),
  site: sites.value[site.value],
}));
const description = (row: Log) => {
  const a = row.event.action;
  if (a.type === "dispatch")
    return row.amounts.map((x, i) => sites.value[i] + " +" + x).join(" · ");
  return a.type === "donate"
    ? t("Centro de acopio", "Relief hub")
    : sites.value[a.site];
};
const quantity = (row: Log) =>
  qty(
    row.event.action.type === "donate"
      ? row.event.action.amount
      : sum(row.amounts),
    row.event.resource,
  );
function downloadReport() {
  const lines = [
    ["#", "UTC", "Action", "Resource", "Quantity", "Details"],
    ...state.value!.history.map((row, i) => [
      String(i + 1),
      new Date(row.at * 1000).toISOString(),
      actions.value[row.event.action.type],
      names.value[row.event.resource],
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
const scaleFactor = () => (innerWidth < 600 ? 1.11 : 1.23);
const points = [
  [23, 30],
  [71, 23],
  [62, 72],
  [27, 77],
  [47, 20],
  [78, 47],
  [15, 54],
  [82, 78],
];
const metrics = computed(
  () =>
    [
      [Boxes, t("Necesidad total", "Total needed"), qty(need.value)],
      [
        Warehouse,
        t("En almacén", "Available stock"),
        qty(resource.value.stock),
      ],
      [Truck, t("En camino", "In transit"), qty(transit.value)],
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
        ><img src="/mark.svg" alt="" />AidFlow</a
      >
      <nav>
        <button
          v-for="(n, i) in [
            t('Operaciones', 'Operations'),
            t('Actividad', 'Activity'),
            t('Catálogos', 'Catalogs'),
          ]"
          :key="i"
          :aria-pressed="tab === i"
          @click="tab = i"
        >
          <component :is="[LayoutDashboard, History, LibraryBig][i]" />{{ n }}
        </button>
      </nav>
      <div class="tools">
        <button
          class="plain"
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
      <div class="page-title">
        <div>
          <div class="eyebrow">
            <FlaskConical /> {{ t("Simulador", "Simulator") }} <span>·</span>
            {{ t("Datos ficticios", "Fictional data") }}
          </div>
          <h1>
            {{
              tab === 2
                ? t("Catálogos y simulación", "Catalogs & simulation")
                : tab
                  ? t("Historial de actividad", "Activity history")
                  : t("Centro de operaciones", "Operations center")
            }}
          </h1>
        </div>
        <div class="buttons" v-if="tab !== 2">
          <button class="secondary" @click="open('reset')">
            <RotateCcw />{{ display(state.config.name, t) }}<ChevronDown />
          </button>
          <button class="primary" v-if="!tab" @click="open('donate')">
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
                  :is="icons.get(state.config.supplies[i].name) ?? Boxes"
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
        </section>
        <div class="board">
          <section class="panel map">
            <div class="panel-title">
              <h2><MapPinned />{{ t("Mapa de cobertura", "Coverage map") }}</h2>
              <button class="text" @click="open('need')">
                <Plus />{{ t("Necesidad", "Add need") }}
              </button>
            </div>
            <div class="mapframe">
              <div class="scene" :style="{ transform: 'scale(' + zoom + ')' }">
                <Terrain
                  :points="points.slice(0, sites.length)"
                  :sites="state.config.communities"
                />
                <button
                  class="depot"
                  @click="open('donate')"
                  :title="t('Centro de acopio', 'Relief hub')"
                >
                  <Warehouse /><span>{{ t("Acopio", "Hub") }}</span>
                </button>
                <button
                  v-for="(s, i) in sites"
                  :key="s"
                  :class="[
                    'point',
                    status(i),
                    {
                      numbered,
                      closed: !state.config.communities[i].accessible,
                    },
                  ]"
                  :title="s"
                  :aria-label="s + ' · ' + coverage(i) + '%'"
                  :style="{ left: points[i][0] + '%', top: points[i][1] + '%' }"
                  @click="open('site', i)"
                >
                  <span class="pin"
                    ><b v-if="numbered">{{ i + 1 }}</b
                    ><MapPin v-else /></span
                  ><span class="maplabel" v-if="!numbered"
                    >{{ s }} <b>{{ coverage(i) }}%</b></span
                  >
                </button>
              </div>
              <div class="zoom">
                <button
                  class="icon"
                  @click="zoom = scaleFactor()"
                  :disabled="zoom > 1"
                  :aria-label="t('Acercar', 'Zoom in')"
                >
                  <ZoomIn /></button
                ><button
                  class="icon"
                  @click="zoom = 1"
                  :disabled="zoom === 1"
                  :aria-label="t('Alejar', 'Zoom out')"
                >
                  <ZoomOut />
                </button>
              </div>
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
                <component :is="transit ? Truck : HandHeart" />{{
                  transit
                    ? t("Entregas en camino", "In transit")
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
                  ? t(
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
                    <i :class="['dot', status(i)]" />{{
                      numbered ? i + 1 + ". " : ""
                    }}{{ s }}
                  </button>
                  <button
                    class="mini"
                    v-if="transit && suggestion(i)"
                    @click="open('receive', i)"
                  >
                    {{ t("Recibir", "Receive") }} {{ qty(suggestion(i)) }}
                    <Check />
                  </button>
                  <b
                    class="added blocked"
                    v-else-if="!state.config.communities[i].accessible"
                    >{{ t("Sin acceso", "Blocked") }}</b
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
            <div class="constraint" v-if="fleet < 0 && received < need">
              <span
                >{{ t("Límite del envío", "Shipment limit") }} ·
                {{ bound.reason }}</span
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
                !transit && !projected && received < need && resource.stock > 0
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
                    ? t("Revisar envío", "Review dispatch") +
                      " · " +
                      qty(projected)
                    : t("Registrar donación", "Record donation")
              }}<ArrowRight />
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
              >{{ actions[row.event.action.type] }} ·
              {{ names[row.event.resource] }}</b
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
            <option v-for="(n, i) in names" :key="i" :value="i">{{ n }}</option>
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
                :value="3 + i"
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
            t(
              "Revisa el reparto antes de sacar los recursos del almacén.",
              "Review allocations before supplies leave the hub.",
            )
          }}
        </p>
        <div class="detail" v-for="(s, i) in sites" :key="s">
          {{ s }} <b>{{ qty(plan[i]) }}</b>
        </div>
        <div class="detail">
          {{ t("Saldo en almacén", "Stock remaining")
          }}<b>{{ qty(resource.stock - sum(plan)) }}</b>
        </div></template
      >
      <template v-else-if="modal === 'receive'"
        ><p>
          {{
            t(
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
        ><p>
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
        <div class="detail" v-for="(r, i) in state.resources" :key="i">
          {{ names[i]
          }}<b>{{ r.received[site] }} / {{ qty(r.need[site], i) }}</b>
        </div></template
      >
      <template v-else
        ><p>
          {{
            t(
              "Elige un recurso, revisa el reparto y confirma cada entrega. En Catálogos puedes ajustar el escenario y probar otro reparto.",
              "Choose a resource, review the plan and confirm each delivery. Use Catalogs to adjust the scenario and test another allocation.",
            )
          }}
        </p>
        <p>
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
        :disabled="busy || (['need', 'donate'].includes(modal) && !remaining)"
      >
        {{
          busy
            ? t("Guardando…", "Saving…")
            : modal === "compare"
              ? t("Volver al plan", "Back to plan")
              : modal === "help"
                ? t("Entendido", "Got it")
                : modal === "dispatch"
                  ? t("Enviar recursos", "Dispatch supplies")
                  : modal === "reset"
                    ? choice >= 3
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
