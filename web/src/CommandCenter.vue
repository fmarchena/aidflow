<script setup lang="ts">
import { view } from "./lazy";
import { ref, computed, watch, nextTick } from "vue";
import {
  Radar,
  HeartPulse,
  Truck,
  Waypoints,
  Warehouse,
  ScanSearch,
  X,
  ArrowRight,
  TriangleAlert,
  TimerReset,
  Play,
} from "lucide-vue-next";
import Incidents, {
  hazardsByKind,
  stages,
  nextPhase,
  transitionAt,
} from "./Incidents.vue";
const Care = view(() => import("./Care.vue"));
const LoadingBay = view(() => import("./LoadingBay.vue"));
const FleetOps = view(() => import("./FleetOps.vue"));
import { duration, clock, problem } from "./liveClock";
import { display, type T } from "./scenario";
import { usd } from "./transport";
import type { Live, Command, Mission, Advice } from "./live";
const props = defineProps<{
  s: Live;
  t: T;
  time: number;
  order: Mission;
  busy: boolean;
  issue: string;
  send: (cmd: Command) => Promise<boolean>;
  advise: (order: Mission) => Promise<Advice>;
}>();
const { t } = props;
const emit = defineEmits<{ apply: [m: Mission]; sent: [id: number] }>();
const tabs = computed(() => [
  { id: "events", label: t("Emergencias", "Emergencies"), icon: Radar },
  {
    id: "care",
    label: t("Atención y energía", "Care & power"),
    icon: HeartPulse,
  },
  { id: "fleet", label: t("Flota y turnos", "Fleet & shifts"), icon: Truck },
  { id: "bay", label: t("Almacén", "Storage"), icon: Warehouse },
  { id: "relay", label: t("Transbordo", "Relay"), icon: Waypoints },
  { id: "advice", label: t("Asistente", "Planner"), icon: ScanSearch },
]);
const section = ref(""),
  area = ref<HTMLElement>(),
  waiting = ref(false),
  failure = ref(false),
  result = ref<Advice>(),
  stamp = ref("");
const seed = ref(1 + Math.floor(Math.random() * 99998)),
  count = ref(4);
const alerts = computed(() =>
  props.s.hazards
    .filter((h) => h.stage < 3)
    .sort(
      (a, b) =>
        Number(b.stage === 1) - Number(a.stage === 1) ||
        transitionAt(a) - transitionAt(b),
    ),
);
const urgent = computed(() => alerts.value[0]);
const news = computed(() =>
  [...props.s.bulletins]
    .reverse()
    .find(
      (b) =>
        ["reroute", "wait", "breakdown", "shortage"].includes(b.code) &&
        b.at >= props.time - 21600,
    ),
);
const now = computed(() =>
  [
    props.s.revision,
    props.s.bulletins.at(-1)?.at,
    props.s.next_event,
    JSON.stringify(props.order),
  ].join("-"),
);
const names = computed(() => hazardsByKind(t));
const base = (id: number) => props.s.bases[id]?.name ?? "—";
const summary = computed(
  () =>
    props.order.qty +
    " " +
    display(props.s.items[props.order.item]?.unit ?? "", t) +
    " · " +
    display(props.s.items[props.order.item]?.name ?? "", t),
);
const requestedSite = ref<number>();
async function open(id: string, site?: number) {
  requestedSite.value = site;
  section.value = id;
  await nextTick();
  area.value?.scrollIntoView({ block: "start" });
  if (id === "advice") await compare();
}
defineExpose({ open });
async function compare() {
  if (waiting.value) return;
  waiting.value = true;
  failure.value = false;
  result.value = undefined;
  stamp.value = now.value;
  try {
    result.value = await props.advise({
      ...props.order,
      vehicle: Math.max(0, props.order.vehicle),
      driver: Math.max(0, props.order.driver),
    });
  } catch {
    failure.value = true;
  } finally {
    waiting.value = false;
  }
}
const zone = ref(
    Math.max(
      0,
      props.s.bases.findIndex((b) => b.kind === "site"),
    ),
  ),
  lead = ref(0);
const pending = computed(() => props.busy || waiting.value);
const canRelay = computed(
  () =>
    props.s.bases[props.order.to]?.kind === "hub" &&
    props.order.qty > 0 &&
    props.order.driver >= 0,
);
const stops = computed(() =>
  props.s.bases
    .map((b, i) => ({ b, i }))
    .filter((x) => x.i !== props.order.from && x.i !== props.order.to),
);
const fleet = computed(() =>
  props.s.fleet
    .map((v, i) => ({ v, i }))
    .filter((x) => x.v.base === props.order.to),
);
const dest = ref(-1),
  unit = ref(-1),
  who = ref(-1);
const drivers = computed(() => {
  const v = props.s.fleet[unit.value];
  if (!v) return [];
  const skill = ["plane", "small_plane", "helicopter"].includes(v.kind)
    ? "pilot"
    : v.kind === "boat"
      ? "captain"
      : "driver";
  return props.s.people
    .map((p, i) => ({ p, i }))
    .filter(
      ({ p, i }) =>
        p.base === props.order.to &&
        p.skill === skill &&
        i !== props.s.machines[unit.value]?.relief &&
        (v.owner != null
          ? v.owner === i
          : !props.s.fleet.some((q) => q.owner === i)),
    );
});
watch(
  [
    () => props.order.from,
    () => props.order.to,
    () => props.s.bases.length,
    () => props.s.fleet.length,
  ],
  () => {
    dest.value =
      stops.value.find(
        (x) =>
          x.b.kind === "site" &&
          !x.b.blocked &&
          x.b.need[props.order.item] > 0 &&
          x.i > props.order.to + 2,
      )?.i ??
      stops.value.find((x) => x.b.kind === "site")?.i ??
      stops.value[0]?.i ??
      -1;
    unit.value = fleet.value[0]?.i ?? -1;
  },
  { immediate: true },
);
watch(
  drivers,
  (ds) => {
    if (!ds.some((d) => d.i === who.value)) who.value = ds[0]?.i ?? -1;
  },
  { immediate: true },
);
async function action(cmd: Command) {
  if (pending.value) return;
  waiting.value = true;
  try {
    if (await props.send(cmd)) {
      if (cmd.type === "relay") {
        section.value = "";
        emit("sent", props.s.links.at(-1)!.first);
      }
      if (
        cmd.type === "director" ||
        cmd.type === "exercise" ||
        cmd.type === "hazard"
      )
        section.value = "";
    }
  } finally {
    waiting.value = false;
  }
}
function relay() {
  const first = { ...props.order };
  action({
    type: "relay",
    first,
    second: {
      ...first,
      from: first.to,
      to: dest.value,
      vehicle: unit.value,
      driver: who.value,
    },
  });
}
const liveProps = computed(() => ({
  s: props.s,
  t: props.t,
  time: props.time,
  busy: pending.value,
  send: props.send,
}));
</script>
<template>
  <section ref="area" class="center6">
    <div
      role="navigation"
      class="stations"
      :aria-label="t('Puestos de coordinación', 'Coordination stations')"
    >
      <button
        v-for="tab in tabs"
        :key="tab.id"
        :class="'open-' + tab.id"
        :aria-expanded="section === tab.id"
        @click="section === tab.id ? (section = '') : open(tab.id)"
      >
        <component :is="tab.icon" />{{ tab.label
        }}<b v-if="tab.id === 'events' && alerts.length">{{ alerts.length }}</b>
      </button>
    </div>
    <div class="ticker" :class="{ alarm: urgent?.stage === 1 }">
      <button v-if="urgent" @click="open('events')" class="headline">
        <component :is="names[urgent.kind].icon" /><span
          ><strong
            >{{ names[urgent.kind].title }} · {{ base(urgent.base) }}</strong
          >
          · {{ stages(t)[urgent.stage] }} ·
          {{ nextPhase(urgent, time, t) }}</span
        >
      </button>
      <button v-else-if="s.director" class="headline" @click="open('events')">
        <Radar />{{ t("Imprevistos pendientes", "Surprises remaining") }} ·
        {{ s.director.remaining }} · {{ t("Próximo en", "Next in") }}
        {{ duration(s.director.next - time) }}
      </button>
      <button v-else class="headline" @click="open('events')">
        <Radar /><span>{{
          t(
            "Programar una emergencia o iniciar un simulacro",
            "Schedule an emergency or start a drill",
          )
        }}</span
        ><ArrowRight />
      </button>
      <div class="jump">
        <TimerReset /><button
          class="advance"
          v-for="n in [15, 60, 360, 1440]"
          :data-min="n"
          :disabled="pending"
          @click="action({ type: 'advance', minutes: n })"
        >
          +{{ n === 15 ? "15 min" : n / 60 + " h" }}
        </button>
      </div>
    </div>
    <button class="news6" v-if="news" @click="open('events')">
      <TriangleAlert />{{ clock(news.at).slice(0, 5) }} · {{ base(news.base) }}
      <span v-if="news.trip != null">#{{ news.trip + 1 }}</span> ·
      {{
        news.code === "reroute"
          ? t("Desvío", "Detour")
          : news.code === "breakdown"
            ? t("Avería", "Breakdown")
            : news.code === "shortage"
              ? t("Transbordo pendiente", "Relay pending")
              : t("En espera", "On hold")
      }}
      <span v-if="news.km">+{{ news.km }} km</span
      ><span v-if="news.minutes">+{{ news.minutes }} min</span>
    </button>
    <div v-if="section" class="tool6">
      <p class="news6" v-if="issue" role="alert">{{ issue }}</p>
      <div class="top6">
        <strong>{{ tabs.find((x) => x.id === section)?.label }}</strong><button
          class="text"
          @click="section = ''"
        >
          <X />{{ t("Volver al mapa", "Return to map") }}
        </button>
      </div>
      <template v-if="section === 'events'">
        <div class="panel exercise6">
          <div>
            <h2>
              <Radar />{{ t("Imprevistos en tiempo real", "Surprise events") }}
            </h2>
            <p>
              {{
                s.director
                  ? t("Eventos por ocurrir", "Events remaining") +
                    " · " +
                    s.director.remaining +
                    " · " +
                    duration(s.director.next - time)
                  : t(
                      "El primer incidente llega en 15 minutos de simulación. Con el reloj en marcha, los siguientes surgen cada 40 a 150 minutos según los viajes activos. Repite la semilla y tus decisiones para comparar.",
                      "The first incident occurs after 15 simulated minutes. More follow every 40 to 150 minutes, accounting for active trips. Replay the seed and your decisions to compare.",
                    )
              }}
            </p>
          </div>
          <label v-if="!s.director"
            >{{ t("Semilla", "Seed")
            }}<input
              name="seed"
              min="1"
              max="99999"
              type="number"
              v-model.number="seed"
              :disabled="!!s.director"
          /></label>
          <label v-if="!s.director"
            >{{ t("Incidentes", "Incidents")
            }}<select
              name="incident-count"
              v-model.number="count"
              :disabled="!!s.director"
            >
              <option v-for="i in [1, 2, 4, 8, 12]" :value="i">{{ i }}</option>
            </select></label
          >
          <button
            class="primary director"
            :disabled="
              pending ||
              (!s.director &&
                (!Number.isInteger(seed) || seed < 1 || seed > 99999))
            "
            @click="
              action({
                type: 'director',
                seed: s.director ? 0 : seed,
                count: s.director ? 0 : count,
              })
            "
          >
            {{
              s.director
                ? t("Detener serie", "Stop series")
                : t("Activar serie", "Enable series")
            }}
          </button>
        </div>
        <div class="panel exercise6">
          <div>
            <h2><Radar />{{ t("Tormenta en cadena", "Cascading storm") }}</h2>
            <p>
              {{
                t(
                  "Huracán, inundaciones y cierre de puente en dos zonas. Aprovecha el aviso para mover suministros antes del impacto.",
                  "Hurricane, floods and a bridge closure across two areas. Use the warning to move supplies before impact.",
                )
              }}
            </p>
          </div>
          <label
            >{{ t("Área inicial", "Initial area")
            }}<select v-model.number="zone" name="exercise-zone">
              <option v-for="(b, i) in s.bases" :value="i">{{ b.name }}</option>
            </select></label
          >
          <label
            >{{ t("Aviso previo", "Lead time")
            }}<select v-model.number="lead" name="lead">
              <option v-for="n in [0, 1440, 4320]" :value="n">
                {{ n ? n / 60 + " h" : t("Ahora", "Now") }}
              </option>
            </select></label
          >
          <button
            class="primary start-drill"
            :disabled="pending"
            @click="action({ type: 'exercise', base: zone, after: lead })"
          >
            <Play />{{ t("Simular", "Run drill") }}
          </button>
          <button
            class="text demo-bridge"
            :disabled="pending"
            @click="
              action({
                type: 'hazard',
                kind: 'bridge',
                base: order.to,
                via: order.from,
                after: 15,
                hours: 8,
                severity: 3,
              })
            "
          >
            {{ t("Cerrar puente en 15 min", "Close bridge in 15 min") }} ·
            {{ base(order.from) }} → {{ base(order.to) }}
          </button>
        </div>
        <Incidents v-bind="liveProps" />
      </template>
      <Care
        v-else-if="section === 'care'"
        v-bind="liveProps"
        :initial-site="requestedSite"
      />
      <LoadingBay v-else-if="section === 'bay'" v-bind="liveProps" />
      <FleetOps v-else-if="section === 'fleet'" v-bind="liveProps" />
      <div v-else-if="section === 'relay'" class="panel box6">
        <h2>
          <Waypoints />{{ base(order.from) }} → {{ base(order.to) }} ·
          {{ summary }}
        </h2>
        <p>
          {{
            t(
              "El primer tramo usa la orden del panel Despachar. Al recibir los lotes se verifica otra vez el segundo viaje. Si falta equipo, el centro conserva la carga.",
              "Leg one uses the dispatch form. The onward trip is rechecked at arrival. If a resource is unavailable the hub keeps the cargo.",
            )
          }}
        </p>
        <div v-if="canRelay" class="form6">
          <label
            >{{ t("Destino final", "Final destination")
            }}<select name="relay-to" v-model.number="dest">
              <option v-for="x in stops" :value="x.i">{{ x.b.name }}</option>
            </select></label
          >
          <label
            >{{ t("Segundo vehículo", "Next vehicle")
            }}<select name="relay-vehicle" v-model.number="unit">
              <option v-for="x in fleet" :value="x.i">
                {{ display(x.v.name, t) }}
              </option>
            </select></label
          >
          <label
            >{{ t("Responsable", "Crew")
            }}<select name="relay-driver" v-model.number="who">
              <option v-for="x in drivers" :value="x.i">
                {{ display(x.p.name, t) }}
              </option>
            </select></label
          >
          <button
            class="primary start-relay"
            :disabled="pending || dest < 0 || who < 0 || unit < 0"
            @click="relay"
          >
            {{ t("Iniciar primer viaje", "Start first leg") }}<ArrowRight />
          </button>
        </div>
        <p v-if="!canRelay || who < 0">
          {{
            t(
              "Selecciona un traslado entre dos centros con carga y un equipo en cada origen.",
              "Select a transfer between two hubs with cargo and a crew at each origin.",
            )
          }}
        </p>
        <p v-for="l in s.links" class="link6">
          #{{ l.first + 1 }} → {{ base(l.second.from) }} →
          {{ base(l.second.to) }} ·
          {{
            l.trip != null
              ? "#" + (l.trip + 1)
              : l.outcome === "waiting"
                ? t("Pendiente", "Pending")
                : problem(l.outcome, t)
          }}
        </p>
      </div>
      <div class="panel box6" v-else-if="section === 'advice'">
        <h2><ScanSearch />{{ summary }} → {{ base(order.to) }}</h2>
        <p>
          {{
            t(
              "El asistente simula cada alternativa con los eventos previstos y repite el viaje con una hora extra de interrupción. Prioriza tiempo, conservación de carga y costo. Elegir solo rellena la orden.",
              "The planner tests announced events and an extra hour of disruption. It ranks time, cargo losses and cost. Choosing a plan only fills the dispatch form.",
            )
          }}
        </p>
        <button class="text recalculate" :disabled="waiting" @click="compare">
          {{
            waiting
              ? t("Simulando…", "Simulating…")
              : t("Recalcular", "Recalculate")
          }}
        </button>
        <p v-if="failure">
          {{ t("No se pudo consultar al servidor.", "Server unavailable.") }}
        </p>
        <template v-if="result">
          <p>
            {{ result.evaluated }}
            {{ t("combinaciones evaluadas", "combinations tested") }} ·
            {{
              t("Proyección a la hora de consulta", "Snapshot at request time")
            }}
            <strong v-if="stamp !== now">{{
              t(
                "· La situación cambió. Vuelve a calcular.",
                "· Conditions changed. Recalculate.",
              )
            }}</strong>
          </p>
          <div
            class="proposal"
            v-for="(option, i) in result.options"
            :key="option.order.vehicle"
          >
            <div>
              <strong
                >{{ i + 1 }} · {{ base(option.order.from) }} ·
                {{ display(s.fleet[option.order.vehicle].name, t) }}</strong
              >
              <p>
                {{ display(s.people[option.order.driver].name, t) }} ·
                {{ option.km }} km · {{ option.fuel }} L ·
                {{ usd(option.cost) }}
              </p>
            </div>
            <div>
              <strong
                >{{ duration(option.eta) }} · {{ option.lost }}
                {{ t("perdidas", "lost") }}</strong
              >
              <p>
                {{ t("Con incidente", "Stress test") }} ·
                {{ duration(option.adverse_eta) }} · {{ option.adverse_lost }}
                {{ t("perdidas", "lost") }}
              </p>
            </div>
            <button
              class="secondary use-advice"
              :disabled="pending || stamp !== now"
              @click="
                section = '';
                emit('apply', option.order);
              "
            >
              {{ t("Elegir", "Choose") }} <ArrowRight />
            </button>
          </div>
          <details v-if="result.reasons.length" :open="!result.options.length">
            <summary>
              {{ t("Motivos de descarte", "Rejected options") }}
            </summary>
            <p v-for="why in result.reasons">{{ problem(why, t) }}</p>
          </details>
        </template>
      </div>
    </div>
  </section>
</template>
<style scoped>
.center6 {
  margin-top: 16px;
  scroll-margin-top: 18px;
  font-size: 13px;
}
.stations,
.ticker,
.jump,
.top6,
.news6 {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.stations {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  align-items: stretch;
  gap: 6px;
}
.stations button {
  padding: 10px 6px;
  min-height: 44px;
  gap: 7px;
  min-width: 0;
  line-height: 1.25;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: white;
  color: var(--navy);
  font-size: 13px;
}
.stations button:hover,
.jump button:hover {
  background: #dcf3ec;
}
.stations button[aria-expanded="true"] {
  background: var(--dark);
  border-color: var(--dark);
  color: white;
}
.stations b {
  background: #ffdbab;
  color: #65340d;
  border-radius: 14px;
  padding: 2px 6px;
}
.ticker,
.top6 {
  justify-content: space-between;
}
.ticker {
  padding: 7px 12px;
  border-radius: 10px;
  background: #e5f3ee;
  color: #125749;
  margin-top: 8px;
}
.ticker.alarm,
.news6 {
  background: #ffefd9;
  color: #773c15;
}
.headline,
.news6 {
  text-align: left;
  font-size: 12px;
}
.news6 {
  margin-top: 6px;
  border-radius: 10px;
  padding: 8px 12px;
}
.jump {
  gap: 5px;
}
.jump button {
  background: #ffffffcf;
  border-radius: 6px;
  font-size: 12px;
  padding: 6px 9px;
}
.top6 {
  padding: 14px 2px 4px;
}
.exercise6,
.box6 {
  padding: 18px;
}
.exercise6,
.form6 {
  display: grid;
  grid-template-columns: 2fr minmax(130px, 1fr) minmax(110px, 0.65fr) auto;
  gap: 14px;
  align-items: end;
}
.exercise6 label,
.form6 label {
  min-width: 0;
  display: grid;
  gap: 6px;
}
.demo-bridge {
  grid-column: 1/-1;
  justify-self: start;
  text-align: left;
}
.tool6 {
  display: grid;
  gap: 12px;
  grid-template-columns: minmax(0, 1fr);
}
.box6 {
  display: grid;
  gap: 12px;
  grid-template-columns: minmax(0, 1fr);
}
.box6 h2,
.exercise6 h2 {
  overflow-wrap: anywhere;
}
.box6 p,
.exercise6 p {
  line-height: 1.5;
  color: var(--muted);
  margin: 3px 0 0;
}
.proposal,
.link6 {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  align-items: center;
  justify-content: space-between;
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 10px;
}
.proposal > div {
  flex: 1 1 220px;
}
.proposal:first-of-type {
  background: var(--soft);
  border-color: #85c9bc;
}
.recalculate {
  justify-self: start;
}
summary {
  cursor: pointer;
  color: var(--teal);
  font-weight: 600;
}
@media (max-width: 1120px) {
  .stations {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
@media (max-width: 910px) {
  .exercise6,
  .form6 {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .exercise6 > div {
    grid-column: 1/-1;
  }
}
@media (max-width: 600px) {
  .stations {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .stations button {
    font-size: 12px;
    gap: 4px;
    padding: 9px 4px;
  }

  .headline {
    line-height: 1.5;
  }
  .ticker {
    padding: 10px;
  }
  .jump button {
    font-size: 11px;
    padding: 7px;
  }
  .jump {
    gap: 4px;
  }
  .exercise6,
  .form6 {
    grid-template-columns: minmax(0, 1fr);
  }
  .box6,
  .exercise6 {
    padding: 14px;
  }
}
</style>
