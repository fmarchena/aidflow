<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import {
  ChevronDown,
  CloudRain,
  ExternalLink,
  Radio,
  Wind,
  Thermometer,
  CarFront,
  TriangleAlert,
  RefreshCw,
} from "lucide-vue-next";
import { cities, originPA } from "./transport";
import type { T } from "./scenario";
import type { Live, Command } from "./live";
import {
  reports,
  eventName,
  fetchSignals,
  providers,
  sources,
  type Feed,
  type Provider,
} from "./signals";
import CityPicker from "./CityPicker.vue";

const props = defineProps<{
  t: T;
  s?: Live;
  send?: (c: Command) => Promise<boolean>;
  busy?: boolean;
  places?: number[];
}>();
const { t } = props;
const network = computed(() =>
  [...new Set(props.s?.bases.map((b) => b.place) ?? props.places ?? [])].filter(
    (i) => cities[i],
  ),
);
const selected = ref(network.value[0] ?? originPA);
const city = computed(() => cities[selected.value]);
const feed = shallowRef<Feed>();
const failed = ref(false),
  loading = ref(false);
const now = ref(0);
let clockOffset = 0;
let controller: AbortController | undefined;
let timer: number | undefined;
let nextPoll = 0;
function clock() {
  return Math.floor(Date.now() / 1000);
}
async function refresh() {
  if (loading.value || document.hidden) return;
  loading.value = true;
  const request = new AbortController();
  controller = request;
  const timeout = window.setTimeout(() => request.abort(), 12000);
  try {
    const data = await fetchSignals(request.signal);
    feed.value = data;
    now.value = data.now;
    clockOffset = data.now - clock();
    failed.value = false;
  } catch {
    failed.value = true;
  } finally {
    clearTimeout(timeout);
    loading.value = false;
  }
}
function tick() {
  if (document.hidden) return;
  now.value = clock() + clockOffset;
  if (clock() >= nextPoll) {
    nextPoll = clock() + 120;
    void refresh();
  }
}
onMounted(() => {
  tick();
  timer = window.setInterval(tick, 5000);
  document.addEventListener("visibilitychange", tick);
});
onUnmounted(() => {
  clearInterval(timer);
  controller?.abort();
  document.removeEventListener("visibilitychange", tick);
});
function age(at: number) {
  const minutes = Math.max(0, Math.floor((now.value - at) / 60));
  if (minutes === 0) return t("ahora", "now");
  const duration =
    minutes >= 60
      ? Math.floor(minutes / 60) + " h " + (minutes % 60) + " min"
      : minutes + " min";
  return t("hace " + duration, duration + " ago");
}
function date(at: number) {
  return new Date(at * 1000).toLocaleString(t("es-PA", "en-US"), {
    dateStyle: "medium",
    timeStyle: "short",
  });
}
const fmt = (n: number) =>
  n.toLocaleString(t("es-PA", "en-US"), { maximumFractionDigits: 2 });
const sourceName = (s: string) =>
  s === "community"
    ? t("Reporte vial confirmado", "Confirmed road report")
    : (providers[s as Provider]?.[0] ?? s);
const current = computed(() =>
  (feed.value?.rows ?? []).filter((r) => r.until > now.value),
);
const climate = computed(
  () =>
    new Map(
      current.value.flatMap((r) =>
        r.source === "open_meteo" ? [[r.data.place, r.data] as const] : [],
      ),
    ),
);
const weather = computed(() => climate.value.get(selected.value));
const traffic = computed(() =>
  current.value.flatMap((r) => (r.source === "tomtom" ? [r.data] : [])),
);
const flow = computed(() =>
  traffic.value.find((d) => d.place === selected.value),
);
const confirmed = computed(() =>
  current.value.flatMap((r) =>
    r.source === "community" && cities[r.data.place] ? [r.data] : [],
  ),
);
const report = computed(() =>
  confirmed.value.find((r) => r.place === selected.value),
);
const waits = computed(() =>
  current.value.flatMap((r) =>
    r.source === "cbp" && cities[r.data.place] ? [r.data] : [],
  ),
);
const warnings = computed(() => reports(current.value, city.value));
const weatherCount = computed(
  () => network.value.filter((i) => climate.value.has(i)).length,
);
const coverage = computed(
  () => weatherCount.value + "/" + network.value.length,
);
const alertStatus = computed(() =>
  ["gdacs", "usgs", "emsc", "geofon"].some((k) =>
    states.value.some((r) => r.key === k && r.ok),
  ),
);
const states = computed(() =>
  sources.map((key) => {
    const item = feed.value?.sources.find((r) => r.source === key);
    const old = item && now.value - item.fetched > 1800;
    const ok = item?.status === "ok" && !old;
    const state = !item
      ? t("Sin reporte", "No report")
      : item.status === "unconfigured"
        ? t("Sin clave", "No key")
        : old
          ? t("Sin actualizar", "Outdated")
          : !ok
            ? t("Error de consulta", "Fetch error")
            : t("Consultada", "Checked");
    return {
      key,
      ok,
      state,
      at: item?.fetched,
      count: current.value.filter((r) => r.source === key).length,
    };
  }),
);
function unavailable(source: Provider) {
  const expired = feed.value?.rows.some(
    (r) =>
      r.source === source &&
      "place" in r.data &&
      r.data.place === selected.value &&
      r.until <= now.value,
  );
  if (expired) return t("Dato vencido", "Expired reading");
  const result = states.value.find((p) => p.key === source);
  return !result?.ok
    ? result?.state
    : t("Sin muestra local", "No local sample");
}

const radar = computed(() => props.s?.radar);
const on = computed(() => !!radar.value?.enabled);
const selectedCrossing = ref(radar.value?.crossing ?? "");
watch(
  () => radar.value?.crossing,
  (c) => {
    selectedCrossing.value = c ?? "";
  },
);
const choices = computed(() =>
  waits.value.filter((w) => network.value.includes(w.place)),
);
const missing = computed(
  () =>
    !!selectedCrossing.value &&
    !choices.value.some((x) => x.id === selectedCrossing.value),
);
const changed = computed(
  () => selectedCrossing.value !== (radar.value?.crossing ?? ""),
);
const impacts = computed(
  () => radar.value?.conditions.filter((c) => c.until > now.value) ?? [],
);
const sending = ref(false),
  sendFailed = ref(false);
const locked = computed(() => !!props.busy || sending.value);
async function toggle(enabled: boolean) {
  if (locked.value || !props.send || (enabled && missing.value)) return;
  sending.value = true;
  sendFailed.value = false;
  try {
    sendFailed.value = !(await props.send({
      type: "monitor",
      enabled,
      crossing:
        enabled && selectedCrossing.value ? selectedCrossing.value : null,
    }));
  } catch {
    sendFailed.value = true;
  } finally {
    sending.value = false;
  }
}
</script>

<template>
  <details class="panel signals">
    <summary>
      <Radio aria-hidden="true" />
      <strong>{{
        t("Clima, alertas y tránsito", "Weather, alerts and traffic")
      }}</strong>
      <span v-if="feed" class="synopsis">
        <template v-if="network.length"
          >{{ t("Clima en red", "Network weather") }} {{ coverage }} ·
        </template>
        {{ t("Avisos regionales", "Regional reports") }}
        {{ alertStatus || warnings.length ? warnings.length : "—" }}
      </span>
      <span v-else class="synopsis">{{
        failed
          ? t("Sin conexión", "Offline")
          : t("Consultando fuentes…", "Checking sources…")
      }}</span>
      <b class="mode" :class="{ on }">{{
        on
          ? t("Aplicado al ejercicio", "Linked to exercise")
          : t("Solo consulta", "View only")
      }}</b>
      <ChevronDown class="fold" aria-hidden="true" />
    </summary>
    <div class="inside">
      <div class="health">
        <span v-if="failed" role="alert" class="note">{{
          t(
            "No se pudo actualizar. Solo se muestran muestras aún vigentes.",
            "Update failed. Only readings that have not expired are shown.",
          )
        }}</span>
        <span v-else-if="feed"
          >{{ t("Última consulta", "Last check") }} {{ age(feed.now) }} ·
          {{ t("Reloj real", "Real time") }}</span
        >
        <span v-else>{{ t("Consultando…", "Checking…") }}</span>
        <button type="button" :disabled="loading" @click="refresh">
          <RefreshCw />{{ t("Actualizar", "Refresh") }}
        </button>
      </div>
      <div class="split">
        <section class="local">
          <div class="picker">
            <CityPicker
              :t="t"
              v-model="selected"
              :label="t('Localidad', 'Location')"
            />
          </div>
          <div v-if="network.length" class="places">
            <button
              type="button"
              v-for="i in network"
              :key="i"
              :aria-pressed="i === selected"
              @click="selected = i"
            >
              {{ cities[i].name }}
            </button>
          </div>
          <div class="meteo" v-if="weather">
            <div class="readings">
              <div>
                <Thermometer />{{ t("Temperatura", "Temperature")
                }}<strong>{{ fmt(weather.temp) }} °C</strong>
              </div>
              <div>
                <CloudRain />{{ t("Precipitación", "Precipitation")
                }}<strong>{{ fmt(weather.mm) }} mm</strong
                >{{ t("en 15 min", "in 15 min") }}
              </div>
              <div>
                <Wind />{{ t("Viento", "Wind")
                }}<strong>{{ fmt(weather.wind) }} km/h</strong
                >{{ t("Ráfagas", "Gusts") }} {{ fmt(weather.gust) }} km/h
              </div>
            </div>
            <span :title="date(weather.at)"
              >{{ t("Modelo meteorológico", "Weather model") }} ·
              {{ age(weather.at) }}</span
            >
          </div>
          <p class="blank" v-else>
            {{ t("Clima", "Weather") }} · {{ unavailable("open_meteo") }}
          </p>
          <p class="meta">
            {{ climate.size }}/{{ Object.keys(cities).length }}
            {{
              t("localidades con datos vigentes", "locations with current data")
            }}
            · {{ t("Datos adaptados de", "Data adapted from") }}
            <a
              :href="providers.open_meteo[1]"
              target="_blank"
              rel="noopener noreferrer"
              >Open-Meteo</a
            >
            ·
            <a
              href="https://creativecommons.org/licenses/by/4.0/"
              target="_blank"
              rel="noopener noreferrer"
              >CC BY 4.0</a
            >
          </p>
          <h3><CarFront />{{ t("Tránsito local", "Local traffic") }}</h3>
          <div v-if="report" class="confirmed">
            <b>{{ sourceName("community") }}</b> · {{ date(report.at) }} ({{
              age(report.at)
            }})
            <p>
              {{
                report.closed
                  ? t("Cierre informado", "Closure reported")
                  : t("Demora informada", "Reported delay")
              }}
              <template v-if="report.minutes">
                · {{ report.minutes }} min</template
              >
              <template v-if="s && report.closed && report.minutes < 30">
                ·
                {{
                  t(
                    "Al vincular el ejercicio se simulan 30 min de espera.",
                    "30 min wait when linked to the exercise.",
                  )
                }}</template
              >
            </p>
          </div>
          <div v-if="confirmed.length" class="places">
            <button
              v-for="r in confirmed"
              :key="r.place"
              type="button"
              :aria-pressed="selected === r.place"
              @click="selected = r.place"
            >
              {{ cities[r.place].name }} ·
              {{ r.closed ? t("cierre", "closed") : r.minutes + " min" }}
            </button>
          </div>
          <p v-if="flow">
            <b>{{
              flow.closed
                ? t("Cierre informado", "Closure reported")
                : flow.speed + " km/h"
            }}</b>
            · {{ t("Flujo libre", "Free flow") }} {{ flow.free }} km/h ·
            {{ t("Confianza", "Confidence") }}
            {{ Math.round(flow.confidence * 100) }} % <br />© TomTom ·
            {{
              t(
                "Muestra del tramo más cercano",
                "Sample from the nearest road segment",
              )
            }}
            · {{ age(flow.at) }}
          </p>
          <p v-else class="meta">
            TomTom · {{ unavailable("tomtom") }}.
            {{
              t("No se presupone tránsito libre.", "Free flow is not assumed.")
            }}
          </p>
          <div v-if="traffic.length" class="places">
            <button
              v-for="r in traffic"
              type="button"
              :key="r.place"
              @click="selected = r.place"
            >
              {{ cities[r.place]?.name }}
            </button>
          </div>
        </section>
        <section class="regional">
          <h3>
            <TriangleAlert />{{ t("Avisos de la región", "Regional reports") }}
          </h3>
          <p class="meta">
            {{
              t("Últimas 24 h, por distancia a ", "Last 24 h, by distance to ")
            }}{{ city.name }}.
            {{
              t(
                "Los radios son supuestos del ejercicio. Consulta a las autoridades locales.",
                "Radii are exercise assumptions. Check with local authorities.",
              )
            }}
          </p>
          <ul v-if="warnings.length" class="reports">
            <li v-for="entry in warnings" :key="entry.source + entry.key">
              <div class="pair">
                <strong
                  >{{ eventName(entry.data.kind, t) }}
                  <template v-if="entry.data.mag != null"
                    >M {{ fmt(entry.data.mag) }}</template
                  ></strong
                >
                <b :class="'level l' + entry.data.level">{{
                  [
                    t("Sin nivel", "Unrated"),
                    t("Verde", "Green"),
                    t("Amarillo o naranja", "Yellow or orange"),
                    t("Rojo", "Red"),
                  ][entry.data.level]
                }}</b>
              </div>
              <p v-if="entry.data.title" lang="en">{{ entry.data.title }}</p>
              <div class="pair">
                <span
                  >{{ Math.round(entry.km).toLocaleString() }} km ·
                  {{ t("Radio simulado", "Simulated radius") }}
                  {{ entry.data.radius }} km</span
                >
                <span :title="date(entry.data.at)"
                  >{{ age(entry.data.at) }} ·
                  <a
                    v-if="entry.href"
                    :href="entry.href"
                    target="_blank"
                    rel="noopener noreferrer"
                    >{{ sourceName(entry.source) }}<ExternalLink
                  /></a>
                  <template v-else>{{ sourceName(entry.source) }}</template>
                </span>
              </div>
              <div v-if="entry.others.length" class="related">
                <span>{{ t("Posibles coincidencias", "Likely matches") }}</span>
                <span
                  v-for="other in entry.others"
                  :key="other.source + other.key"
                >
                  <a
                    v-if="other.href"
                    :href="other.href"
                    target="_blank"
                    rel="noopener noreferrer"
                  >
                    {{ sourceName(other.source) }}<ExternalLink />
                  </a>
                  <template v-else>{{ sourceName(other.source) }}</template>
                  <template v-if="other.data.mag != null">
                    M {{ fmt(other.data.mag) }}</template
                  >
                </span>
              </div>
            </li>
          </ul>
          <p class="blank" v-else>
            {{
              alertStatus
                ? t(
                    "Sin avisos vigentes en las fuentes consultadas.",
                    "No current reports in the checked sources.",
                  )
                : t(
                    "Sin fuentes de alertas actualizadas.",
                    "No current alert sources.",
                  )
            }}
          </p>
          <p class="meta">
            {{ t("Datos sísmicos adaptados de", "Seismic data adapted from") }}
            <a
              :href="providers.emsc[1]"
              target="_blank"
              rel="noopener noreferrer"
              >EMSC-CSEM SeismicPortal</a
            >
            {{ t("y", "and") }}
            <a
              :href="providers.geofon[1]"
              target="_blank"
              rel="noopener noreferrer"
              >GEOFON (GFZ, GEVN)</a
            >
            ·
            <a
              href="https://creativecommons.org/licenses/by/4.0/"
              target="_blank"
              rel="noopener noreferrer"
              >CC BY 4.0</a
            >
          </p>
          <details class="crossings">
            <summary>
              {{ t("Cruces México → EE. UU.", "Mexico → US crossings") }} · CBP
              ({{ waits.length }})<ChevronDown class="fold" />
            </summary>
            <p class="meta">
              {{
                t(
                  "Espera estimada para autos particulares en carriles estándar abiertos.",
                  "Estimated wait for passenger cars in open standard lanes.",
                )
              }}
            </p>
            <ul v-if="waits.length">
              <li v-for="r in waits" :key="r.id" class="pair">
                <span>{{ cities[r.place].name }} · {{ r.title }}</span
                ><span :title="date(r.at)"
                  ><b>{{ r.delay }} min</b> · {{ age(r.at) }}</span
                >
              </li>
            </ul>
            <p v-else>
              {{ t("Sin estimaciones vigentes.", "No current estimates.") }}
            </p>
          </details>
        </section>
      </div>
      <div v-if="s && send" class="monitor">
        <div>
          <h3>{{ t("Efectos en la simulación", "Simulation effects") }}</h3>
          <p>
            {{
              t(
                "Al vincular, los avisos cercanos pueden crear emergencias y las condiciones locales pueden retrasar viajes. Desvincular conserva los cambios ya aplicados.",
                "Linking can trigger nearby emergencies and delay trips based on local conditions. Unlinking keeps changes already applied.",
              )
            }}
          </p>
          <p v-if="on && radar?.checked">
            {{ t("Última revisión del ejercicio", "Exercise last checked") }}
            {{ age(radar.checked) }}
          </p>
        </div>
        <div class="settings">
          <label v-if="choices.length || selectedCrossing || radar?.crossing"
            >{{ t("Espera fronteriza opcional", "Optional border delay") }}
            <select v-model="selectedCrossing" :disabled="locked">
              <option value="">{{ t("Sin cruce", "No crossing") }}</option>
              <option v-if="missing" disabled :value="selectedCrossing">
                {{
                  t("Cruce sin dato vigente", "Crossing has no current reading")
                }}
              </option>
              <option v-for="r in choices" :key="r.id" :value="r.id">
                {{ cities[r.place].name }} · {{ r.title }} · {{ r.delay }} min
              </option>
            </select>
            <small>{{
              t(
                "Solo autos que terminan la ida en esa ciudad.",
                "Only cars ending their outbound trip in that city.",
              )
            }}</small>
          </label>
          <div class="controls">
            <button
              type="button"
              v-if="!on || changed"
              class="primary"
              :disabled="locked || missing"
              @click="toggle(true)"
            >
              {{
                on
                  ? t("Aplicar cruce", "Apply crossing")
                  : t("Vincular al ejercicio", "Link to exercise")
              }}
            </button>
            <button
              type="button"
              v-if="on"
              class="secondary"
              :disabled="locked"
              @click="toggle(false)"
            >
              {{ t("Desvincular", "Unlink") }}
            </button>
          </div>
          <p v-if="sendFailed" role="alert" class="note">
            {{
              t("No se pudo aplicar el cambio.", "Could not apply the change.")
            }}
          </p>
        </div>
        <div v-if="on" class="effects">
          <p v-if="!impacts.length">
            {{ t("Sin demoras locales vigentes.", "No current local delays.") }}
          </p>
          <template v-else>
            <p>
              {{
                t(
                  "Por trayecto se usa el mayor porcentaje local para la primera hora de viaje restante y, en carretera, la mayor espera fija.",
                  "Each leg uses the highest local increase for up to one remaining travel hour. Road trips also use the longest fixed wait.",
                )
              }}
            </p>
            <div
              v-for="x in impacts"
              :key="x.base + x.source"
              class="pair impact"
            >
              <b>{{ s.bases[x.base]?.name }} · {{ sourceName(x.source) }}</b>
              <span v-if="x.road"
                >{{ t("Tierra", "Road") }} +{{ x.road }}%</span
              >
              <span v-if="x.air">{{ t("Aire", "Air") }} +{{ x.air }}%</span>
              <span v-if="x.sea">{{ t("Agua", "Water") }} +{{ x.sea }}%</span>
              <span v-if="x.minutes"
                >{{ t("Espera", "Wait") }} +{{ x.minutes }} min</span
              >
            </div>
          </template>
        </div>
        <details v-if="radar?.applied.length" class="effects">
          <summary>
            {{
              t("Impactos aplicados por punto", "Applied impacts by location")
            }}
            ({{ radar.applied.length }})<ChevronDown class="fold" />
          </summary>
          <ul>
            <li
              v-for="entry in [...radar.applied].reverse()"
              :key="entry.source + entry.key + '-' + entry.base"
            >
              <b
                >{{ s.bases[entry.base]?.name }} ·
                {{ sourceName(entry.source) }} · {{ entry.key }}</b
              >
              <p>
                {{ t("Evento", "Event") }} {{ date(entry.at) }} ·
                {{ t("Aplicado", "Applied") }} {{ date(entry.stamp) }}
              </p>
            </li>
          </ul>
        </details>
      </div>
      <ul
        class="sources"
        :aria-label="t('Estado de las fuentes', 'Source status')"
      >
        <li v-for="r in states" :key="r.key">
          <a
            :href="providers[r.key][1]"
            target="_blank"
            rel="noopener noreferrer"
            >{{ sourceName(r.key) }}<ExternalLink
          /></a>
          <span :class="{ healthy: r.ok }"
            >{{ r.state
            }}<template v-if="r.at"> · {{ age(r.at) }}</template></span
          >
          <span v-if="r.ok || r.count"
            >{{ r.count }} {{ t("vigentes", "current") }}</span
          >
        </li>
      </ul>
    </div>
  </details>
</template>
<style scoped>
.signals {
  margin: 14px 0;
  container-type: inline-size;
  overflow-wrap: anywhere;
  font-size: 13px;
  line-height: 1.5;
}
summary,
.pair,
.health,
.places,
.controls,
h3 {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}
summary {
  list-style: none;
  cursor: pointer;
  min-height: 44px;
  font-weight: 650;
  outline-offset: -3px;
}
summary::-webkit-details-marker {
  display: none;
}
summary:focus-visible {
  outline: 2px solid #2280bb;
}
summary:hover {
  color: var(--teal);
}
.signals > summary {
  padding: 13px 18px;
  gap: 10px;
  min-height: 58px;
}
summary strong {
  font:
    800 16px Manrope,
    sans-serif;
  letter-spacing: -0.02em;
}
summary svg,
h3 svg {
  color: var(--teal);
}
.fold {
  margin-left: auto;
}
details[open] > summary > .fold {
  transform: rotate(180deg);
}
.mode,
.level {
  border-radius: 20px;
  background: #edf2f4;
  color: #4c626e;
  padding: 3px 10px;
  font-size: 12px;
  font-weight: 650;
}
.mode {
  margin-left: auto;
}
.mode + .fold {
  margin-left: 0;
}
.on,
.l1 {
  background: var(--pale);
  color: var(--dark);
}
.l2 {
  background: #fff2d6;
  color: #7a4c00;
}
.l3,
.note {
  background: #fff0ea;
  color: #9a3917;
}
.synopsis,
.meta,
.reports .pair:not(:first-child),
.sources,
small {
  font-weight: 450;
  color: #526973;
  font-size: 12px;
}
.inside {
  border-top: 1px solid var(--line);
  padding: 0 18px 14px;
}
.health,
.pair {
  justify-content: space-between;
}
.health {
  font-size: 12px;
  color: var(--muted);
  padding: 6px 0 10px;
}
.health button {
  min-height: 36px;
  color: var(--teal);
}
.health svg,
.sources svg,
.pair a svg {
  width: 14px;
  height: 14px;
}
.split,
.picker,
.readings,
.monitor,
.sources {
  display: grid;
  gap: 15px;
}
.split,
.monitor {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 32px;
}
.picker {
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.picker :deep(label),
.settings label {
  min-width: 0;
  margin: 0;
}
.picker :deep(select),
.settings select {
  min-width: 0;
  padding: 6px 9px;
}
.places {
  gap: 4px;
  margin-top: 8px;
}
.places button {
  font-size: 12px;
  padding: 5px 8px;
  min-height: 34px;
  border: 1px solid var(--line);
  border-radius: 7px;
}
.places button:hover,
.places button[aria-pressed="true"] {
  color: var(--dark);
  background: var(--pale);
  border-color: #a4d6c1;
}
.meteo {
  background: linear-gradient(100deg, #ebf7f5, #eff6fb);
  padding: 14px;
  border-radius: 11px;
  margin: 12px 0 7px;
  font-size: 12px;
  color: #455f6b;
}
.readings {
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 6px;
  margin-bottom: 12px;
}
.readings strong {
  display: block;
  font:
    800 clamp(16px, 2cqw, 22px) Manrope,
    sans-serif;
  color: var(--ink);
  letter-spacing: -0.02em;
}
.readings svg {
  display: block;
  margin-bottom: 6px;
  color: var(--dark);
}
h3 {
  font:
    800 16px Manrope,
    sans-serif;
  margin: 0 0 6px;
  letter-spacing: -0.02em;
}
.local h3 {
  margin-top: 13px;
}
a {
  color: var(--teal);
  text-decoration: underline;
  text-underline-offset: 3px;
  gap: 4px;
}
ul {
  padding: 0;
  margin: 6px 0;
  list-style: none;
  max-height: 275px;
  overflow: auto;
}
li {
  padding: 11px 3px;
}
li + li,
.crossings,
.sources {
  border-top: 1px solid var(--line);
}
.reports {
  max-height: 355px;
}
.reports p {
  margin: 4px 0;
}
.reports strong {
  font-size: 14px;
}
.blank {
  color: var(--muted);
  padding: 16px;
  border: 1px dashed #c4d2d7;
  margin: 10px 0;
  border-radius: 9px;
}
.monitor {
  background: #f1f6f5;
  border-radius: 12px;
  padding: 15px;
  margin-top: 17px;
  align-items: center;
  row-gap: 14px;
}
.monitor p + p {
  margin-top: 4px;
}
.controls {
  justify-content: flex-end;
}
.settings label {
  margin-bottom: 10px;
}
.settings small {
  display: block;
  margin-top: 4px;
}
.effects {
  grid-column: 1/-1;
  border-top: 1px solid #d3e0de;
  padding-top: 10px;
}
.impact {
  margin-top: 6px;
  justify-content: flex-start;
}
.impact span {
  background: white;
  padding: 3px 9px;
  border-radius: 6px;
  color: var(--dark);
}
.related {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  font-size: 12px;
  color: var(--muted);
  margin-top: 6px;
}
.related svg:not(.terrain) {
  width: 13px;
  height: 13px;
}
.confirmed {
  border-left: 3px solid #c48625;
  background: #fff5e3;
  padding: 8px 10px;
  margin-bottom: 6px;
  color: #674200;
}
.local .places {
  margin-bottom: 8px;
}
.sources {
  grid-template-columns: repeat(7, minmax(0, 1fr));
  margin: 16px 0 0;
  max-height: none;
  overflow: visible;
}
.sources li {
  display: flex;
  align-items: start;
  flex-direction: column;
  padding: 10px 0 0;
  border: 0;
}
.healthy {
  color: var(--teal);
}
@container (max-width:900px) {
  .synopsis {
    order: 3;
    flex-basis: 100%;
  }
  .split,
  .monitor {
    gap: 16px;
  }
  .readings {
    grid-template-columns: 1fr;
  }
  .readings div {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .readings svg {
    margin-bottom: 0;
  }
  .readings strong {
    margin-left: auto;
  }
}
@container (max-width:730px) {
  .split,
  .monitor {
    grid-template-columns: minmax(0, 1fr);
  }
  .sources {
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .controls {
    justify-content: flex-start;
  }
  .regional {
    border-top: 1px solid var(--line);
    padding-top: 14px;
  }
}
@container (max-width:510px) {
  .signals > summary {
    padding: 12px;
    gap: 6px;
  }
  .inside {
    padding: 0 12px 12px;
  }
  .mode {
    margin: 0;
    order: 4;
  }
  .fold,
  .mode + .fold {
    margin-left: auto;
  }
  summary strong {
    flex: 1;
  }
  .sources,
  .picker {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .monitor,
  .meteo {
    padding: 11px;
  }
  .controls button {
    padding: 6px 11px;
  }
}
@container (max-width:340px) {
  .picker {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
