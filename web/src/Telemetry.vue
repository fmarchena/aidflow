<script setup lang="ts">
import { computed, ref, shallowRef, watch, onMounted, onUnmounted } from "vue";
import {
  Thermometer,
  Droplets,
  RefreshCw,
  RadioTower,
  KeyRound,
  Unplug,
  ClipboardCopy,
  Warehouse,
  Truck,
  Package,
  Activity,
  MapPin,
} from "lucide-vue-next";
import { useAuth } from "./auth";
import { api, ApiError } from "./api";
import { cities } from "./transport";
import type { Detail } from "./field";
import type { T } from "./scenario";
import type { Track, Feed } from "./gps";
import GpsMap from "./GpsMap.vue";
import { degree, rh, type Binding, type SensorStatus } from "./telemetry";
import { paTime, deci } from "./handling";
type Row = Binding & SensorStatus;
const props = defineProps<{
  detail: Detail;
  t: T;
  sensors: Row[];
  now: number;
  failed: boolean;
  refresh: () => Promise<void>;
}>();
const { t } = props,
  auth = useAuth(),
  b = computed(() => props.detail.board);
const can = computed(() =>
  ["manager", "admin"].includes(auth.user.value?.role ?? ""),
);
const active = computed(() =>
    props.sensors.filter((s) => s.status !== "closed"),
  ),
  past = computed(() => props.sensors.filter((s) => s.status === "closed"));
const selected = ref(""),
  chosen = computed(
    () =>
      props.sensors.find((s) => s.id === selected.value) ??
      active.value[0] ??
      past.value[0],
  ),
  p = computed(() => chosen.value?.samples.at(-1));
const kinds = {
  vehicle: t("Vehículo", "Vehicle"),
  container: t("Contenedor por guía", "Shipment container"),
  chamber: t("Cámara del punto", "Cold room"),
};
const icons = { vehicle: Truck, container: Package, chamber: Warehouse };
function targetName(s: Binding) {
  return s.kind === "chamber"
    ? b.value.nodes.find((n) => n.id === s.target)?.name
    : s.kind === "vehicle"
      ? b.value.vehicles.find((v) => v.id === s.target)?.name
      : b.value.deliveries.find((d) => d.id === s.target)?.control?.plan
          .waybill;
}
const form = ref({
  kind: "vehicle" as Binding["kind"],
  target: "",
  serial: "",
  hours: 12,
  interval: 5,
  low: "" as number | string,
  high: "" as number | string,
  lower: 0,
  upper: 100,
});
const options = computed(() => {
  const k = form.value.kind;
  const rows =
    k === "vehicle"
      ? b.value.vehicles
      : k === "chamber"
        ? b.value.nodes.filter((n) =>
            b.value.facilities.some(
              (f) => f.point === n.id && f.cold_kg && f.enabled,
            ),
          )
        : b.value.deliveries
            .filter(
              (d) =>
                ["reserved", "en_route"].includes(d.status) && d.control?.spec,
            )
            .map((d) => ({ id: d.id, name: d.control!.plan.waybill }));
  return rows.filter(
    (o) => !active.value.some((s) => s.target === o.id && s.kind === k),
  );
});
watch(
  options,
  (rows) => {
    if (!rows.some((o) => o.id === form.value.target))
      form.value.target = rows[0]?.id ?? "";
  },
  { immediate: true },
);
watch(
  () => form.value.target,
  (id) => {
    const s = b.value.deliveries.find((d) => d.id === id)?.control?.spec;
    form.value.low = s ? s.low / 10 : "";
    form.value.high = s ? s.high / 10 : "";
    if (s) form.value.interval = Math.min(5, s.interval);
  },
);
const gps = shallowRef<Track[]>([]),
  busy = ref(false),
  notice = ref(""),
  issued = ref(""),
  copied = ref(false),
  gpsFailed = ref(false);
let timer = 0,
  keyTimer = 0,
  live = true,
  seq = 0;
const date = (at: number) => paTime(at).replace("T", " ");
function clear() {
  issued.value = "";
  copied.value = false;
  clearTimeout(keyTimer);
}
async function fixes() {
  if (
    document.hidden ||
    ["warehouse", "auditor"].includes(auth.user.value?.role ?? "")
  )
    return;
  const version = ++seq;
  try {
    const reply = await auth.request<Feed>("/gps/list", {
      op: props.detail.id,
    });
    if (live && version === seq) {
      gps.value = reply.tracks;
      gpsFailed.value = false;
    }
  } catch {
    if (live && version === seq) {
      gps.value = [];
      gpsFailed.value = true;
    }
  }
}
function visibility() {
  if (document.hidden) {
    clear();
    gps.value = [];
    seq++;
  } else void fixes();
}
onMounted(() => {
  void fixes();
  timer = window.setInterval(fixes, 15000);
  document.addEventListener("visibilitychange", visibility);
});
onUnmounted(() => {
  live = false;
  clearInterval(timer);
  clear();
  document.removeEventListener("visibilitychange", visibility);
});
watch(
  () => chosen.value?.id,
  () => {
    if (issued.value && chosen.value?.id !== selected.value) clear();
  },
);
function pick(id: string) {
  if (id !== selected.value) clear();
  selected.value = id;
  notice.value = "";
}
async function refresh() {
  await Promise.all([props.refresh(), fixes()]);
}
const pins = computed<Track[]>(() => {
  const result: Track[] = [];
  for (const s of active.value) {
    const status = {
      status: s.status,
      text: s.text,
      description: s.description,
    };
    if (s.kind === "chamber") {
      const place = b.value.nodes.find((n) => n.id === s.target)?.place;
      if (place === undefined) continue;
      const c = cities[place];
      result.push({
        id: s.id,
        vehicle: s.id,
        actor: "",
        source: "external",
        device: 0,
        accepted: false,
        enabled: false,
        fixed: true,
        expires: s.expires * 1000,
        telemetry: status,
        points: [{ lat: c.lat, lon: c.lon, accuracy: null, at: 0 }],
      });
    } else {
      const job = b.value.deliveries.find((j) => j.id === s.target);
      const vehicle = s.kind === "vehicle" ? s.target : job?.vehicle;
      const track = gps.value.find(
        (g) =>
          g.vehicle === vehicle &&
          g.accepted &&
          g.enabled &&
          g.expires > props.now * 1000 &&
          (!job || g.actor === job.operator),
      );
      if (!track) continue;
      const points = track.points.filter((p) => p.at >= s.started * 1000);
      if (points.length)
        result.push({
          ...track,
          id: s.id,
          vehicle: s.id,
          points,
          telemetry: status,
        });
    }
  }
  return result.sort(
    (a, b) =>
      Number(a.id === chosen.value?.id) - Number(b.id === chosen.value?.id),
  );
});
const pinName = (id: string) => {
  const s = active.value.find((b) => b.id === id);
  return s ? (targetName(s) ?? s.serial) : "—";
};
const position = computed(() =>
  pins.value.find((p) => p.id === chosen.value?.id),
);
async function act(path: "bind" | "stop" | "rotate") {
  if (!can.value || busy.value) return;
  if (
    path !== "bind" &&
    !window.confirm(
      t(
        "La clave anterior dejará de funcionar. ¿Continuar?",
        "This revokes the existing key. Continue?",
      ),
    )
  )
    return;
  clear();
  busy.value = true;
  notice.value = "";
  const f = form.value;
  try {
    const body =
      path === "bind"
        ? {
            serial: f.serial,
            kind: f.kind,
            target: f.target,
            hours: f.hours,
            settings: {
              low: deci(f.low),
              high: deci(f.high),
              interval: f.interval,
              rh_low: f.lower,
              rh_high: f.upper,
            },
          }
        : { id: chosen.value?.id };
    const res = await auth.request<{ key: string; id: string } | boolean>(
      "/sensors/" + path,
      { op: props.detail.id, ...body },
    );
    await refresh();
    if (!live) return;
    if (typeof res !== "boolean") {
      selected.value = res.id;
      if (!document.hidden) {
        issued.value = res.key;
        keyTimer = window.setTimeout(clear, 60000);
      }
    } else {
      selected.value = "";
      notice.value = t(
        "Vínculo cerrado. Ya puedes reutilizar el sensor.",
        "Assignment ended. Sensor available for reuse.",
      );
    }
  } catch (e) {
    notice.value =
      e instanceof ApiError && e.status === 409
        ? t(
            "Revisa si el identificador o el destino ya están vinculados.",
            "Check whether the device or target is already assigned.",
          )
        : t(
            "Revisa permisos, identificador y límites.",
            "Check permissions, identifier and limits.",
          );
  } finally {
    busy.value = false;
  }
}
async function copy() {
  try {
    await navigator.clipboard.writeText(issued.value);
    copied.value = true;
  } catch {
    notice.value = t("Copia la clave manualmente.", "Copy key manually.");
  }
}
const chart = computed(() => {
  const s = chosen.value;
  if (!s || s.samples.length < 2) return [];
  const times = s.samples.map((r) => r.at),
    values = s.samples.map((r) => r.temp / 1000);
  const min = Math.min(s.settings.low / 10, ...values),
    max = Math.max(s.settings.high / 10, ...values);
  const x = (v: number) =>
    4 + (392 * (v - times[0])) / (times.at(-1)! - times[0]);
  const path = (a: number[], lo: number, hi: number) =>
    a
      .map(
        (n, i) =>
          (!i || times[i] - times[i - 1] > 60 * s.settings.interval
            ? "M"
            : "L") +
          x(times[i]) +
          "," +
          (75 - ((n - lo) * 68) / (hi - lo)),
      )
      .join(" ");
  return [
    path(values, min, max),
    path(
      s.samples.map((x) => x.rh / 1000),
      0,
      100,
    ),
  ];
});
</script>
<template>
  <section class="tele">
    <div class="topline">
      <div>
        <h2>
          <RadioTower />{{
            t("Monitoreo ambiental", "Environmental monitoring")
          }}
        </h2>
        <small>{{
          t(
            "Lecturas de equipos · actualización cada 15 s · hora de Panamá",
            "Device readings · refresh every 15 s · Panama time",
          )
        }}</small>
      </div>
      <button
        class="secondary sensor-refresh"
        @click="refresh"
        :disabled="busy"
      >
        <RefreshCw />{{ t("Actualizar", "Refresh") }}
      </button>
    </div>
    <p v-if="failed || gpsFailed" role="alert">
      {{
        failed
          ? t("Sin acceso a lecturas.", "Readings unavailable.")
          : t("Sin señal del servicio GPS.", "GPS service unavailable.")
      }}
    </p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <section v-if="issued" class="key panel block">
      <h3>
        <KeyRound />{{ chosen?.serial }} ·
        {{ t("Clave de envío", "Write key") }}
      </h3>
      <span>{{
        t(
          "Cópiala a la pasarela. Se oculta al minuto o al cambiar de pestaña.",
          "Copy to the gateway. Hidden after one minute or on tab switch.",
        )
      }}</span><code>{{ api }}/sensors/reading</code>
      <input
        readonly
        :value="issued"
        autocomplete="off"
        name="sensor-key"
        @focus="($event.target as HTMLInputElement).select()"
      />
      <div class="toolbar">
        <button class="primary" @click="copy">
          <ClipboardCopy />{{
            copied ? t("Copiada", "Copied") : t("Copiar clave", "Copy key")
          }}</button
        ><button class="secondary" @click="clear">
          {{ t("Ocultar", "Hide") }}
        </button>
      </div>
    </section>
    <div class="layout">
      <div class="stack">
        <article class="panel block">
          <h3>
            <Activity />{{ t("Vínculos activos", "Active assignments") }} ·
            {{ active.length }}
          </h3>
          <p v-if="!active.length">
            {{
              t(
                "Vincula un equipo al vehículo, al contenedor de una guía o a la cámara de un punto.",
                "Pair a device with a vehicle, a shipment container or cold storage.",
              )
            }}
          </p>
          <button
            v-for="s in active"
            :key="s.id"
            class="tile"
            :aria-pressed="chosen?.id === s.id"
            @click="pick(s.id)"
          >
            <component :is="icons[s.kind]" /><span
              ><b>{{ targetName(s) }}</b
              ><small>{{ s.serial }} · {{ s.text }}</small></span
            ><em :class="s.status">{{ s.description }}</em>
          </button>
          <details v-if="past.length">
            <summary>
              {{ t("Vínculos anteriores", "Past assignments") }} ·
              {{ past.length }}
            </summary>
            <button
              class="tile"
              v-for="s in past"
              :key="s.id"
              @click="pick(s.id)"
            >
              <span
                >{{ s.serial }} · {{ targetName(s)
                }}<small>{{ date(s.started) }}</small></span
              >
            </button>
          </details>
        </article>
        <article v-if="can" class="panel block">
          <h3><RadioTower />{{ t("Vincular sensor", "Pair sensor") }}</h3>
          <form class="pair" @submit.prevent="act('bind')">
            <label class="wide"
              >{{ t("Ubicación del sensor", "Sensor placement")
              }}<select v-model="form.kind" name="sensor-kind">
                <option v-for="(name, k) in kinds" :value="k" :key="k">
                  {{ name }}
                </option>
              </select></label
            >
            <p v-if="!options.length" class="wide">
              {{
                t(
                  "Elige otro tipo o crea un destino disponible. Las cámaras requieren capacidad fría y los contenedores una guía refrigerada abierta.",
                  "Choose another type or create a target. A cold room requires cold storage, a container needs an open cold shipment.",
                )
              }}
            </p>
            <template v-else>
              <label class="wide"
                >{{ t("Asignar a", "Assign to")
                }}<select name="sensor-target" v-model="form.target">
                  <option v-for="o in options" :value="o.id" :key="o.id">
                    {{ o.name }}
                  </option>
                </select></label
              >
              <label class="wide"
                >{{ t("Identificador del equipo", "Device identifier")
                }}<input
                  v-model.trim="form.serial"
                  required
                  name="serial"
                  maxlength="36"
                  pattern="[a-zA-Z0-9_.\-]+"
                  placeholder="FR-01"
              /></label>
              <label
                >{{ t("Mín. °C", "Min °C")
                }}<input
                  name="sensor-low"
                  type="number"
                  min="-100"
                  max="80"
                  step=".1"
                  required
                  v-model.number="form.low"
              /></label>
              <label
                >{{ t("Máx. °C", "Max °C")
                }}<input
                  name="sensor-high"
                  type="number"
                  min="-100"
                  max="80"
                  step=".1"
                  required
                  v-model.number="form.high"
              /></label>
              <label
                >{{ t("Mín. HR (%)", "Min RH (%)")
                }}<input
                  type="number"
                  name="rh-low"
                  min="0"
                  max="99"
                  required
                  v-model.number="form.lower"
              /></label>
              <label
                >{{ t("Máx. HR (%)", "Max RH (%)")
                }}<input
                  type="number"
                  name="rh-high"
                  min="1"
                  max="100"
                  required
                  v-model.number="form.upper"
              /></label>
              <label
                >{{ t("Intervalo (min)", "Interval (min)")
                }}<input
                  name="sensor-interval"
                  type="number"
                  min="1"
                  max="1440"
                  required
                  v-model.number="form.interval"
              /></label>
              <label
                >{{ t("Duración (h)", "Duration (h)")
                }}<input
                  type="number"
                  name="sensor-hours"
                  min="1"
                  max="720"
                  required
                  v-model.number="form.hours"
              /></label>
              <small class="wide">{{
                t(
                  "Usa límites documentados. El GPS se autoriza por separado. Una vez vinculado, el sensor debe transmitir antes de la salida en frío.",
                  "Use documented limits. GPS needs separate consent. A bound sensor must report before cold dispatch.",
                )
              }}</small>
              <button
                class="primary wide"
                :disabled="
                  busy ||
                  Number(form.low) >= Number(form.high) ||
                  form.lower >= form.upper
                "
              >
                {{ t("Vincular y emitir clave", "Pair and issue key") }}
              </button>
            </template>
          </form>
        </article>
      </div>
      <div class="stack">
        <article class="panel block" v-if="chosen">
          <div class="topline">
            <h3>{{ chosen.serial }} · {{ targetName(chosen) }}</h3>
            <em :class="chosen.status">{{ chosen.description }}</em>
          </div>
          <div class="metrics">
            <span
              ><Thermometer />{{ t("Temperatura", "Temperature")
              }}<b>{{ p ? degree(p.temp) : "—" }}</b
              ><small
                >{{ chosen.settings.low / 10 }} –
                {{ chosen.settings.high / 10 }} °C</small
              ></span
            >
            <span
              ><Droplets />{{ t("Humedad", "Humidity")
              }}<b>{{ p ? rh(p.rh) : "—" }}</b
              ><small
                >{{ chosen.settings.rh_low }} –
                {{ chosen.settings.rh_high }} %</small
              ></span
            >
          </div>
          <small
            >{{ p ? date(p.at) : t("Sin muestras", "No samples") }}
            {{ p?.mv ? " · " + p.mv / 1000 + " V" : "" }} ·
            {{ t("Intervalo máximo", "Maximum gap") }}
            {{ chosen.settings.interval }} min · {{ t("Fin", "End") }}
            {{ date(chosen.stopped ?? chosen.expires) }}</small
          >
          <small v-if="chart.length">{{
            t(
              "Temperatura en verde y humedad en azul · escalas independientes",
              "Green temperature and blue humidity · independent scales",
            )
          }}</small><svg
            class="sensor-chart"
            v-if="chart.length"
            viewBox="0 0 400 82"
            role="img"
            :aria-label="
              t(
                'Temperatura en verde y humedad en azul, escalas independientes',
                'Temperature in green and humidity in blue, separate scales',
              )
            "
          >
            <path
              v-for="(l, i) in chart"
              :key="i"
              :d="l"
              :stroke="i ? '#2766b5' : '#007973'"
              fill="none"
              stroke-width="2.5"
            />
          </svg>
          <details v-if="chosen.samples.length">
            <summary>
              {{ t("Últimas lecturas", "Latest readings") }} ·
              {{ chosen.samples.length }}
            </summary>
            <div class="history">
              <small v-for="x in chosen.samples.slice().reverse()" :key="x.at"
                >{{ date(x.at) }}:{{ String(x.at % 60).padStart(2, "0") }} ·
                {{ degree(x.temp) }} · {{ rh(x.rh) }}</small
              >
            </div>
          </details>
          <div v-if="can && chosen.status !== 'closed'" class="toolbar">
            <button
              class="secondary rotate-key"
              :disabled="busy"
              @click="act('rotate')"
            >
              <KeyRound />{{ t("Cambiar clave", "Rotate key") }}</button
            ><button
              class="secondary stop-sensor"
              :disabled="busy"
              @click="act('stop')"
            >
              <Unplug />{{ t("Desvincular", "Unpair") }}
            </button>
          </div>
        </article>
        <article class="panel block">
          <h3><MapPin />{{ t("Mapa de sensores", "Sensor map") }}</h3>
          <GpsMap
            v-if="pins.length"
            :tracks="pins"
            :now="now * 1000"
            :selected="chosen?.id ?? ''"
            :t
            :vehicle="pinName"
            @select="pick"
          />
          <p v-if="!position">
            {{
              t(
                "Para ver un vehículo o su carga en el mapa, activa GPS con permiso del responsable y espera una posición nueva. Las cámaras se ubican por localidad.",
                "To map a vehicle or its cargo, obtain GPS consent and wait for a fresh position. Cold rooms use the site locality.",
              )
            }}
          </p>
          <small v-else-if="position.fixed">{{
            t(
              "Ubicación aproximada de la cámara según la localidad del punto.",
              "Approximate cold room location from the site locality.",
            )
          }}</small>
          <small v-else
            >GPS · {{ date(position.points.at(-1)!.at / 1000) }} ·
            {{
              now - position.points.at(-1)!.at / 1000 > 60
                ? t("Posición anterior", "Stale position")
                : t("Posición reciente", "Recent position")
            }}</small
          >
        </article>
      </div>
    </div>
  </section>
</template>
<style scoped>
.tele .sensor-chart {
  width: 100%;
  height: auto;
  display: block;
  border-radius: 9px;
  background: #f3f8f9;
}

.tele,
.history {
  display: grid;
  gap: 12px;
  min-width: 0;
}
.layout,
.pair,
.metrics {
  display: grid;
  gap: 14px;
  grid-template-columns: minmax(0, 0.82fr) minmax(0, 1.18fr);
  align-items: start;
}
.pair,
.metrics {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.wide {
  grid-column: 1/-1;
}
.layout > *,
.pair > *,
.tele .block {
  min-width: 0;
}
.tele :is(h2, h3, p) {
  margin: 0;
}
.tele h3,
.tele h2,
.toolbar,
.topline,
.tile {
  display: flex;
  gap: 9px;
  align-items: center;
  flex-wrap: wrap;
}
.tele h3 {
  font-size: 16px;
}
.topline {
  justify-content: space-between;
}
.tele small {
  display: block;
  font-size: 13px;
  color: #456269;
}
.tele svg:not([viewBox="0 0 400 82"]) {
  flex-shrink: 0;
}
.tele .tile {
  display: flex;
  text-align: left;
  color: #203f46;
  border: 1px solid #d2e6e6;
  background: #fff;
  border-radius: 12px;
  padding: 12px;
  min-height: 54px;
  width: 100%;
  height: auto;
  white-space: normal;
  overflow-wrap: anywhere;
}
.tile > span {
  flex: 1;
  min-width: 100px;
}
.tele .tile[aria-pressed="true"] {
  background: #eefaf7;
  border-color: #20887e;
}
.tele em {
  font-style: normal;
  font-size: 12px;
  font-weight: 700;
  color: #49616a;
  background: #edf0f3;
  padding: 5px 9px;
  border-radius: 8px;
}
.tele .alert {
  background: #ffeadf;
  color: #a03011;
}
.tele .warning {
  background: #fff1c9;
  color: #845009;
}
.tele .ok {
  background: #d7f3eb;
  color: #126055;
}
.metrics span {
  padding: 15px;
  background: #e8f8f4;
  color: #005e52;
  border-radius: 14px;
  font-size: 13px;
}
.metrics span + span {
  background: #ebf5ff;
  color: #1a5391;
}
.metrics b {
  display: block;
  font-size: clamp(19px, 2.6vw, 28px);
  margin: 6px 0;
}
.metrics svg {
  vertical-align: middle;
  margin-right: 4px;
}
.history {
  max-height: 190px;
  overflow: auto;
  padding: 10px 0;
}
.key {
  border: 1px solid #dba72a;
}
.tele summary {
  cursor: pointer;
  font-weight: 650;
}
.tele :is(.secondary, .primary) {
  min-height: 44px;
  white-space: normal;
  height: auto;
}
.tele code {
  word-break: break-all;
}
@media (max-width: 830px) {
  .layout {
    grid-template-columns: 1fr;
  }
}
@media (max-width: 380px) {
  .metrics,
  .pair {
    grid-template-columns: 1fr;
  }
}
</style>
