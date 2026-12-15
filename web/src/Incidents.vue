<script lang="ts">
import {
  Activity,
  CloudRainWind,
  Construction,
  Flame,
  Waves,
} from "lucide-vue-next";
import type { Hazard } from "./live";
import type { T } from "./scenario";

export const hazardsByKind = (t: T) => ({
  flood: { title: t("Inundación", "Flood"), icon: Waves },
  hurricane: { title: t("Huracán", "Hurricane"), icon: CloudRainWind },
  quake: { title: t("Sismo", "Earthquake"), icon: Activity },
  wildfire: { title: t("Incendio", "Wildfire"), icon: Flame },
  bridge: { title: t("Puente cerrado", "Bridge closure"), icon: Construction },
});
export const stages = (t: T) => [
  t("Anunciado", "Scheduled"),
  t("Impacto", "Impact"),
  t("Recuperación", "Recovery"),
  t("Finalizado", "Ended"),
];
export const transitionAt = (event: Hazard) =>
  event.stage === 0
    ? event.start
    : event.stage === 1
      ? event.start + (event.end - event.start) * 0.75
      : event.end;
export function nextPhase(event: Hazard, time: number, t: T) {
  const name =
    event.stage === 2 ? t("Termina", "Ends") : stages(t)[event.stage + 1];
  if (!name) return "";
  const minutes = Math.ceil((transitionAt(event) - time) / 60);
  if (minutes <= 0) return t("Actualizando…", "Updating…");
  const h = Math.floor(minutes / 60),
    m = minutes % 60;
  return (
    name + t(" en ", " in ") + (h ? h + " h " : "") + (m ? m + " min" : "")
  );
}
</script>
<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  BellRing,
  CalendarClock,
  ChevronDown,
  CircleCheck,
  History,
  Radio,
  Siren,
  Timer,
} from "lucide-vue-next";
import { clock, iso } from "./liveClock";
import { cities } from "./transport";
import type { Command, Live } from "./live";

const props = defineProps<{
  s: Live;
  t: T;
  time: number;
  busy: boolean;
  send: (cmd: Command) => Promise<boolean>;
}>();
const { t } = props;
const catalog = computed(() => hazardsByKind(t));
const phase = computed(() => stages(t));
const kind = ref<Hazard["kind"]>("flood");
const base = ref(
  Math.max(
    0,
    props.s.bases.findIndex((b) => b.kind === "site"),
  ),
);
const via = ref(base.value === 0 ? 1 : 0);
const severity = ref(2),
  after = ref(0),
  hours = ref(12);
const pending = ref(false);
const status = ref<"ok" | "failed">();
const group = ref("all");
const sending = computed(() => pending.value || props.busy);
const isBridge = computed(() => kind.value === "bridge");
const available = computed(() =>
  props.s.bases.map((b, i) => ({
    name: b.name,
    city: cities[b.place]?.name,
    i,
  })),
);
const place = (i: number) => available.value[i]?.name || "—";
const alternatives = computed(() =>
  available.value.filter((b) => b.i !== base.value),
);
watch(base, () => {
  if (via.value === base.value) via.value = alternatives.value[0]?.i ?? -1;
});
watch([kind, base, via, severity, hours, after], () => {
  status.value = undefined;
});
const ready = computed(
  () =>
    Number.isInteger(hours.value) &&
    hours.value >= 1 &&
    hours.value <= 168 &&
    Number.isInteger(after.value) &&
    after.value >= 0 &&
    after.value <= 10080 &&
    !!available.value[base.value] &&
    (!isBridge.value || alternatives.value.some((b) => b.i === via.value)),
);
const dateFormat = computed(
  () =>
    new Intl.DateTimeFormat(t("es-PA", "en-US"), {
      day: "numeric",
      month: "short",
      timeZone: "UTC",
    }),
);
function stamp(time: number) {
  const date = iso(props.s.date, time);
  return (
    dateFormat.value.format(new Date(date + "T00:00:00Z")) +
    " · " +
    clock(time).slice(0, 5)
  );
}
const forecast = computed(() => {
  if (!ready.value) return [];
  const start = Math.floor(props.time) + after.value * 60;
  return [start, start + hours.value * 2700, start + hours.value * 3600].map(
    (when, i) => ({
      label: i === 2 ? t("Fin", "End") : phase.value[i + 1],
      when: stamp(when),
    }),
  );
});
const current = computed(() =>
  (props.s.hazards ?? [])
    .filter((h) => h.stage < 3)
    .sort(
      (a, b) =>
        Number(b.stage === 1) - Number(a.stage === 1) ||
        Number(a.stage === 0) - Number(b.stage === 0) ||
        transitionAt(a) - transitionAt(b),
    ),
);
const past = computed(() =>
  (props.s.hazards ?? [])
    .filter((h) => h.stage === 3)
    .sort((a, b) => b.end - a.end),
);
const descriptions = computed<Record<string, string>>(() => ({
  signal: t(
    "Demora por condiciones externas",
    "Delay from external conditions",
  ),
  warning: t("Aviso anticipado", "Advance warning"),
  impact: t("Comienza el impacto", "Impact begins"),
  recovery: t("Comienza la recuperación", "Recovery begins"),
  clear: t("Evento finalizado", "Event ended"),
  wait: t("Vehículo en espera", "Vehicle on hold"),
  reroute: t("Desvío de ruta", "Route changed"),
  breakdown: t("Avería en ruta", "Vehicle breakdown"),
  relay: t("Relevo", "Handover"),
  fatigue: t("Fatiga de la tripulación", "Crew fatigue"),
  arrived: t("Llegada a comunidad", "Community arrival"),
  transfer: t("Traslado a centro", "Hub transfer"),
  shortage: t(
    "Falta un recurso para continuar",
    "Missing resource for next leg",
  ),
  repair: t("Reparación", "Repair"),
  outage: t("Corte de energía", "Power outage"),
}));
const log = computed(() =>
  (props.s.bulletins ?? [])
    .slice()
    .reverse()
    .filter(
      (row) =>
        group.value === "all" ||
        (group.value === "trips" ? row.trip !== null : row.trip === null),
    ),
);
async function launch() {
  if (sending.value || !ready.value) return;
  pending.value = true;
  status.value = undefined;
  try {
    const sent = await props.send({
      type: "hazard",
      kind: kind.value,
      base: base.value,
      severity: severity.value,
      after: after.value,
      hours: hours.value,
      via: isBridge.value ? via.value : null,
    });
    status.value = sent ? "ok" : "failed";
  } catch {
    status.value = "failed";
  } finally {
    pending.value = false;
  }
}
</script>

<template>
  <div class="incidents">
    <form class="panel prepare" @submit.prevent="launch">
      <h2><Siren />{{ t("Simular un evento", "Simulate an event") }}</h2>
      <fieldset :disabled="sending">
        <legend>{{ t("Tipo de evento", "Event type") }}</legend>
        <div class="choices">
          <button
            type="button"
            v-for="(option, key) in catalog"
            :key="key"
            class="kind"
            :data-kind="key"
            :aria-pressed="kind === key"
            @click="kind = key"
          >
            <component :is="option.icon" />{{ option.title }}
          </button>
        </div>
        <p class="note">
          {{
            isBridge
              ? t(
                  "Interrumpe el enlace terrestre entre dos puntos. Elige los dos extremos.",
                  "Disrupt the road link between two locations. Select both ends.",
                )
              : t(
                  "El impacto puede afectar los viajes, la demanda y el suministro eléctrico del punto elegido.",
                  "The event can affect travel, demand and power at the selected location.",
                )
          }}
        </p>
        <div class="pair" :class="{ wide: !isBridge }">
          <label v-if="isBridge"
            >{{ t("Desde", "From") }}
            <select name="hazard-via" v-model="via" required>
              <option v-for="b in alternatives" :key="b.i" :value="b.i">
                {{ b.name }}
              </option>
            </select>
          </label>
          <label
            >{{
              isBridge
                ? t("Hasta", "To")
                : t("Punto afectado", "Affected location")
            }}
            <select name="hazard-base" v-model="base" required>
              <option v-for="b in available" :key="b.i" :value="b.i">
                {{ b.name }}{{ b.name !== b.city ? " · " + b.city : "" }}
              </option>
            </select>
          </label>
        </div>
        <div class="pair">
          <label
            >{{ t("Intensidad", "Intensity") }}
            <select name="severity" v-model="severity">
              <option :value="1">{{ t("1 · Baja", "1 · Low") }}</option>
              <option :value="2">{{ t("2 · Media", "2 · Medium") }}</option>
              <option :value="3">{{ t("3 · Alta", "3 · High") }}</option>
            </select>
          </label>
          <label
            >{{ t("Duración (h)", "Duration (h)") }}
            <input
              name="hours"
              type="number"
              v-model.number="hours"
              min="1"
              max="168"
              step="1"
              required
            />
          </label>
        </div>
        <div class="timing">
          <div>
            <strong>{{ t("Inicio", "Start") }}</strong>
            <div class="shortcuts">
              <button
                v-for="n in [0, 1440, 4320]"
                :key="n"
                type="button"
                :data-after="n"
                :aria-pressed="after === n"
                @click="after = n"
              >
                {{ n ? "+" + n / 60 + " h" : t("Ahora", "Now") }}
              </button>
            </div>
          </div>
          <label
            >{{ t("En minutos", "In minutes") }}
            <input
              name="after"
              type="number"
              min="0"
              step="1"
              max="10080"
              v-model.number="after"
              required
            />
          </label>
        </div>
        <div v-if="ready" class="forecast6">
          <span v-for="step in forecast" :key="step.label"
            >{{ step.label }}<b>{{ step.when }}</b></span
          >
        </div>
        <p v-else class="note">
          {{
            t(
              "Elige puntos distintos, entre 1 y 168 horas de duración y hasta 10 080 minutos de antelación.",
              "Select distinct locations, a duration of 1 to 168 hours and a lead time of up to 10,080 minutes.",
            )
          }}
        </p>
        <p class="note">
          {{
            t(
              "Horas del simulador. La recuperación empieza al cumplirse el 75 % de la duración.",
              "Simulation time. Recovery starts three quarters of the way through the event.",
            )
          }}
        </p>
        <button
          class="primary hazard-launch"
          type="submit"
          :disabled="!ready || sending"
        >
          <CalendarClock v-if="after" /><Radio v-else />
          {{
            pending
              ? t("Registrando…", "Saving…")
              : after
                ? t("Programar evento", "Schedule event")
                : t("Activar ahora", "Start now")
          }}
        </button>
      </fieldset>
      <p v-if="status" role="status" :class="{ error: status === 'failed' }">
        {{
          status === "ok"
            ? t(
                "Evento registrado en la simulación.",
                "Event recorded in the simulation.",
              )
            : t(
                "No se pudo registrar. Revisa el punto y los tiempos.",
                "Could not save this event. Check the location and timing.",
              )
        }}
      </p>
    </form>
    <div class="activity6">
      <section class="panel">
        <h2>
          <CalendarClock />{{ t("Eventos y previsión", "Events and forecast")
          }}<span class="n">{{ current.length }}</span>
        </h2>
        <div v-if="!current.length" class="empty6">
          {{
            t(
              "Sin eventos activos ni programados. Un aviso anticipado te permite preparar el acopio antes del impacto.",
              "No active or scheduled events. An advance warning lets you stage supplies before impact.",
            )
          }}
        </div>
        <div v-else class="events">
          <article
            class="hazard-event"
            v-for="(event, index) in current"
            :key="index"
            :data-stage="event.stage"
          >
            <component :is="catalog[event.kind].icon" class="symbol" />
            <div>
              <strong
                >{{ catalog[event.kind].title }} ·
                {{ event.via !== null ? place(event.via) + " → " : ""
                }}{{ place(event.base) }}</strong
              >
              <span
                >{{ t("Nivel", "Level") }} {{ event.severity }} ·
                {{ stamp(event.start) }} → {{ stamp(event.end) }}</span
              >
            </div>
            <div class="phase6">
              <b>{{ phase[event.stage] }}</b><span>{{
                nextPhase(event, time, t)
              }}</span>
            </div>
          </article>
        </div>
        <details v-if="past.length">
          <summary>
            <CircleCheck />{{ t("Eventos finalizados", "Ended events") }} ({{
              past.length
            }})<ChevronDown />
          </summary>
          <div class="events">
            <article
              class="hazard-event"
              v-for="(event, index) in past"
              :key="index"
              data-stage="3"
            >
              <component :is="catalog[event.kind].icon" class="symbol" />
              <div>
                <strong
                  >{{ catalog[event.kind].title }} ·
                  {{ event.via !== null ? place(event.via) + " → " : ""
                  }}{{ place(event.base) }}</strong
                >
                <span
                  >{{ t("Nivel", "Level") }} {{ event.severity }} ·
                  {{ stamp(event.start) }} → {{ stamp(event.end) }}</span
                >
              </div>
            </article>
          </div>
        </details>
      </section>
      <section class="panel">
        <h2>
          <BellRing />{{ t("Avisos de la operación", "Operations log") }}
          <select
            v-model="group"
            name="bulletins"
            :aria-label="t('Filtrar avisos', 'Filter log')"
          >
            <option value="all">{{ t("Todos", "All") }}</option>
            <option value="trips">{{ t("Viajes", "Trips") }}</option>
            <option value="other">{{ t("Otros", "Other") }}</option>
          </select>
        </h2>
        <p class="sr" role="status">
          {{
            s.bulletins?.length
              ? t("Último aviso", "Latest update") +
                " · " +
                descriptions[s.bulletins.at(-1)!.code] +
                " · " +
                place(s.bulletins.at(-1)!.base)
              : ""
          }}
        </p>
        <div v-if="!log.length" class="empty6">
          <History />{{
            t(
              "Aquí aparecerán los avisos de la simulación más recientes primero.",
              "The latest simulation updates will appear here first.",
            )
          }}
        </div>
        <div v-else class="events log">
          <div
            v-for="(row, index) in log"
            :key="index"
            class="bulletin"
            :class="{
              urgent: [
                'impact',
                'breakdown',
                'wait',
                'shortage',
                'outage',
              ].includes(row.code),
            }"
          >
            <time>{{ stamp(row.at) }}</time>
            <div>
              <strong>{{
                descriptions[row.code] || t("Actualización", "Update")
              }}</strong>
              <span
                >{{ place(row.base)
                }}<template v-if="row.trip !== null">
                  · {{ t("Viaje", "Trip") }} {{ row.trip + 1 }}</template
                ></span
              >
            </div>
            <div class="numbers" v-if="row.minutes || row.km">
              <span v-if="row.minutes"><Timer />{{ row.minutes }} min</span>
              <span v-if="row.km">{{ row.km }} km</span>
            </div>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
<style scoped>
.incidents {
  display: grid;
  grid-template-columns: minmax(0, 0.94fr) minmax(0, 1.06fr);
  align-items: start;
  gap: 18px;
  margin: 18px 0;
  font-size: 13px;
  --border: var(--edge, #dfebe8);
  font-variant-numeric: tabular-nums;
}
.activity6,
.prepare fieldset,
.prepare label,
.prepare {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 14px;
}
.panel {
  min-width: 0;
}
h2 {
  min-height: 60px;
  padding: 14px 20px;
  font-size: 17px;
  border-bottom: 1px solid var(--border);
}
.n {
  margin-left: auto;
  border-radius: 12px;
  background: var(--pale);
  color: var(--dark);
  padding: 4px 10px;
  font:
    700 13px Inter,
    sans-serif;
}
.prepare {
  padding: 0 0 19px;
}
fieldset {
  margin: 0;
  padding: 0 20px;
  border: 0;
  min-width: 0;
}
legend,
label,
.timing strong {
  color: #405d65;
  font-size: 12px;
  padding: 0;
  font-weight: 650;
  margin: 0;
}
legend {
  margin-bottom: 8px;
}
.prepare label {
  gap: 6px;
  min-width: 0;
}
input,
select {
  min-width: 0;
  min-height: 40px;
  padding: 6px 9px;
  font-size: 13px;
  border-color: #cededd;
  margin: 0;
  font-weight: 500;
  color: #1b3941;
  text-overflow: ellipsis;
}
.choices {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 5px;
}
.kind,
.shortcuts button {
  font-size: 12px;
  color: #405d65;
  padding: 6px;
  min-height: 40px;
  border-radius: 9px;
  border: 1px solid #cededd;
}
.kind {
  min-height: 76px;
  flex-direction: column;
  font-size: 11.5px;
  gap: 5px;
}
.kind svg {
  width: 21px;
  height: 21px;
}
.kind:hover,
.shortcuts button:hover {
  border-color: #529584;
}
.prepare button[aria-pressed="true"] {
  border-color: var(--teal);
  color: var(--dark);
  background: var(--pale);
}
.pair,
.timing {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.pair.wide {
  grid-template-columns: minmax(0, 1fr);
}
.note,
.empty6,
[role="status"] {
  font-size: 12px;
  line-height: 1.5;
  color: var(--muted);
  margin: 0;
}
[role="status"] {
  color: var(--teal);
  padding: 0 20px;
}
[role="status"].error {
  color: #a53c23;
}
.sr {
  position: absolute;
  overflow: hidden;
  clip-path: inset(50%);
  height: 1px;
  width: 1px;
}
.timing {
  grid-template-columns: 1.8fr 1fr;
  align-items: end;
}
.shortcuts {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 5px;
  margin-top: 6px;
}
.shortcuts button {
  white-space: nowrap;
}
.forecast6 {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 10px;
  padding: 13px;
  border-radius: 10px;
  background: #f0f6f5;
  color: #51696c;
  font-size: 12px;
  font-weight: 550;
}
.forecast6 span + span {
  padding-left: 10px;
  border-left: 1px solid #d2e6df;
}
.forecast6 b {
  display: block;
  color: #184743;
  margin-top: 4px;
  font-size: 12px;
}
.hazard-launch {
  margin: 0;
}
.empty6 {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 20px;
}
.events {
  max-height: 300px;
  overflow: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.events.log {
  max-height: 338px;
}
.hazard-event,
.bulletin {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  gap: 10px;
  align-items: center;
  min-height: 67px;
  padding: 13px 20px;
  overflow-wrap: anywhere;
}
.hazard-event {
  --color: #935400;
  --tone: #fff3d5;
}
.hazard-event[data-stage="1"] {
  --color: #a33829;
  --tone: #ffeee9;
}
.hazard-event[data-stage="2"] {
  --color: #135f90;
  --tone: #ebf5ff;
}
.hazard-event[data-stage="3"] {
  --color: var(--dark);
  --tone: var(--pale);
}
.hazard-event + .hazard-event,
.bulletin + .bulletin,
details {
  border-top: 1px solid var(--border);
}
.symbol {
  padding: 7px;
  background: var(--tone);
  color: var(--color);
  border-radius: 10px;
  width: 34px;
  height: 34px;
}
.hazard-event span,
.bulletin span,
time {
  display: block;
  font-size: 12px;
  color: var(--muted);
  margin-top: 3px;
  line-height: 1.45;
}
.phase6,
.numbers {
  text-align: right;
}
.phase6 b {
  font-size: 11px;
  padding: 4px 8px;
  color: var(--color);
  background: var(--tone);
  border-radius: 6px;
  display: inline-block;
}
.phase6 span {
  font-size: 11px;
}
summary {
  padding: 14px 20px;
  list-style: none;
  cursor: pointer;
  display: flex;
  align-items: center;
  gap: 9px;
  color: var(--dark);
  font-weight: 650;
}
summary::-webkit-details-marker {
  display: none;
}
summary svg:last-child {
  margin-left: auto;
}
details[open] summary svg:last-child {
  transform: rotate(180deg);
}
h2 select {
  width: auto;
  min-height: 34px;
  margin-left: auto;
}
.bulletin time {
  min-width: 105px;
  margin: 0;
}
.urgent strong {
  color: #a33829;
}
.numbers span {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
  color: var(--ink);
  font-weight: 650;
}
.numbers svg {
  width: 14px;
  height: 14px;
}
@media (max-width: 1040px) {
  .hazard-event {
    grid-template-columns: auto minmax(0, 1fr);
  }
  .phase6 {
    grid-column: 2;
    text-align: left;
    display: flex;
    gap: 8px;
    align-items: baseline;
    flex-wrap: wrap;
  }
  .choices {
    grid-template-columns: repeat(3, 1fr);
  }
  .kind {
    min-height: 59px;
  }
}
@media (max-width: 860px) {
  .incidents {
    grid-template-columns: minmax(0, 1fr);
  }
  .choices {
    grid-template-columns: repeat(5, 1fr);
  }
  .kind {
    min-height: 74px;
  }
}
@media (max-width: 540px) {
  .choices {
    grid-template-columns: repeat(3, 1fr);
  }
  .kind {
    min-height: 65px;
    font-size: 11px;
  }
  fieldset {
    padding: 0 13px;
  }
  h2 {
    padding: 11px 13px;
    font-size: 15px;
    gap: 6px;
  }
  h2 select {
    font-size: 12px;
  }
  .prepare input,
  .prepare select {
    font-size: 16px;
  }
  .timing {
    grid-template-columns: minmax(0, 1fr) minmax(76px, 30%);
  }
  .shortcuts button {
    padding: 4px;
    font-size: 11px;
  }
  .forecast6 {
    grid-template-columns: 1fr;
    gap: 7px;
  }
  .forecast6 span + span {
    border: 0;
    padding: 0;
  }
  .forecast6 span {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .forecast6 b {
    margin: 0;
  }
  .hazard-event,
  .bulletin,
  .empty6,
  summary {
    padding: 13px;
  }
  .bulletin {
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 3px;
  }
  time {
    grid-column: 1/-1;
  }
}
@media (max-width: 375px) {
  .timing {
    grid-template-columns: minmax(0, 1fr);
  }
  .kind {
    font-size: 10px;
    padding: 5px;
  }
}
</style>
