<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted } from "vue";
import {
  MapPinned,
  ZoomIn,
  ZoomOut,
  LocateFixed,
  Warehouse,
  Globe2,
} from "lucide-vue-next";
import atlas from "./atlas.json";
import { cities, countries, reference, originPA, openRun } from "./transport";
import { pct, service, type T } from "./scenario";
import type { Snapshot } from "./api";
const props = defineProps<{
  state: Snapshot;
  index: number;
  t: T;
  compact?: boolean;
}>();
const emit = defineEmits<{ site: [i: number]; hub: [] }>();
const net = computed(() => props.state.config.network);
const origin = computed(() => cities[net.value?.origin ?? originPA]);
const regional = ref(false),
  zoom = ref(1),
  pan = ref([0, 0]),
  surface = ref<HTMLElement>();
const ratio = ref(1);
const observer = new ResizeObserver((entries) => {
  const { width, height } = entries[0].contentRect;
  if (width && height) ratio.value = ((height / width) * 800) / 480;
});
onMounted(() => observer.observe(surface.value!));
onUnmounted(() => observer.disconnect());
const points = computed(() =>
  props.state.config.communities.map((c, i) => {
    const city = cities[net.value?.routes[i].place ?? reference[i]];
    const r = props.state.resources[props.index];
    const coverage = pct(r.received[i], r.need[i]);
    const blocked =
      !c.accessible || !!props.state.quotes[props.index]?.[i]?.blocked;
    const active = !!r.transit[i],
      departed =
        service(props.state.config.supplies[props.index]) ||
        openRun(props.state)?.departed;
    return {
      city,
      i,
      name: c.name,
      coverage,
      active,
      blocked,
      departed,
      color: blocked
        ? "#526170"
        : coverage < 25
          ? "#b53b30"
          : coverage < 60
            ? "#956000"
            : "#00745d",
    };
  }),
);
const panama = computed(
  () =>
    origin.value.country === "PAN" &&
    points.value.every((p) => p.city.country === "PAN"),
);
const frame = computed(() => {
  const all = [origin.value, ...points.value.map((p) => p.city)];
  const bounds = regional.value
    ? [-119, -32, -57, 34]
    : panama.value
      ? [-83.16, -77, 6.8, 9.95]
      : [
          Math.min(...all.map((p) => p.lon)),
          Math.max(...all.map((p) => p.lon)),
          Math.min(...all.map((p) => p.lat)),
          Math.max(...all.map((p) => p.lat)),
        ];
  const [west, east, south, north] = bounds;
  const midLat = (north + south) / 2,
    stretch = Math.cos((midLat * Math.PI) / 180) * ratio.value;
  const k =
    Math.min(
      706 / (Math.max(0.7, east - west) * stretch),
      (regional.value ? 332 : 354) / Math.max(0.48, north - south),
    ) * zoom.value;
  const sx = k * stretch,
    tx = 400 - ((west + east) / 2) * sx + pan.value[0],
    ty = (regional.value ? 260 : 240) + midLat * k + pan.value[1];
  return {
    sx,
    k,
    tx,
    ty,
    transform:
      "translate(" +
      tx +
      " " +
      ty +
      ") scale(" +
      sx / 1000 +
      " " +
      k / 1000 +
      ")",
  };
});
function xy(city: { lon: number; lat: number }) {
  const f = frame.value;
  return { x: city.lon * f.sx + f.tx, y: -city.lat * f.k + f.ty };
}
const hub = computed(() => xy(origin.value));
const markers = computed(() => {
  const occupied = [hub.value];
  return points.value.map((p) => {
    const raw = xy(p.city);
    let x = raw.x,
      y = raw.y;
    for (
      let j = 0;
      j < 48 && occupied.some((q) => Math.hypot(x - q.x, y - q.y) < 69);
      j++
    ) {
      const radius = 76 + Math.floor(j / 8) * 62,
        angle = ((j % 8) * Math.PI) / 4 + ((p.i % 2) * Math.PI) / 4;
      x = raw.x + Math.cos(angle) * radius;
      y = raw.y + Math.sin(angle) * radius;
    }
    occupied.push({ x, y });
    const a = hub.value,
      b = raw;
    return {
      ...p,
      x,
      y,
      raw,
      path:
        "M" +
        a.x +
        " " +
        a.y +
        " Q" +
        (a.x + b.x) / 2 +
        " " +
        ((a.y + b.y) / 2 - Math.abs(a.x - b.x) * 0.18) +
        " " +
        b.x +
        " " +
        b.y,
    };
  });
});
const allCountries = computed(() => [
  ...new Set([
    origin.value.country,
    ...points.value.map((p) => p.city.country),
  ]),
]);
const label = computed(() =>
  allCountries.value.length > 1
    ? props.t("Red regional", "Regional network")
    : countries[origin.value.country],
);
const paths = Object.entries(atlas.paths);
const capitals = Object.entries(countries).map(([code, name]) => ({
  code,
  name,
  city: Object.values(cities).find((c) => c.country === code)!,
}));
const regionLabels = ["MEX", "BRA", "COL", "PER", "ARG", "CHL", "CUB", "PAN"];
const captions = [
  { lon: -81.28, lat: 9.45, es: "Mar Caribe", en: "Caribbean Sea" },
  { lon: -79.35, lat: 7.18, es: "Océano Pacífico", en: "Pacific Ocean" },
];
const reset = () => {
  zoom.value = 1;
  pan.value = [0, 0];
};
watch([origin, regional], reset);
function scale(by: number) {
  const old = zoom.value;
  zoom.value = Math.max(1, Math.min(6, old * by));
  pan.value = pan.value.map((x) => (x * zoom.value) / old);
  if (zoom.value === 1) reset();
}
let drag: { x: number; y: number; ox: number; oy: number } | undefined;
function down(e: PointerEvent) {
  if (zoom.value <= 1 || (e.target as Element).closest("button")) return;
  surface.value?.setPointerCapture(e.pointerId);
  drag = { x: e.clientX, y: e.clientY, ox: pan.value[0], oy: pan.value[1] };
}
function move(e: PointerEvent) {
  if (!drag) return;
  const rect = surface.value!.getBoundingClientRect();
  const limit = (x: number, n: number) =>
    Math.min(n * (zoom.value - 1), Math.max(-n * (zoom.value - 1), x));
  pan.value = [
    limit(drag.ox + ((e.clientX - drag.x) * 800) / rect.width, 400),
    limit(drag.oy + ((e.clientY - drag.y) * 480) / rect.height, 240),
  ];
}
const pos = (p: { x: number; y: number }) => ({
  left: p.x / 8 + "%",
  top: p.y / 4.8 + "%",
});
</script>
<template>
  <div class="geo" :class="{ compact }">
    <div
      class="mapTools"
      role="group"
      :aria-label="t('Escala del mapa', 'Map extent')"
    >
      <button
        :aria-pressed="!regional"
        @click="
          regional = false;
          reset();
        "
      >
        <MapPinned />{{ label }}</button
      ><button
        :aria-pressed="regional"
        @click="
          regional = true;
          reset();
        "
      >
        <Globe2 />{{ t("Latinoamérica", "Latin America") }}
      </button>
    </div>
    <div
      ref="surface"
      :class="['surface', { pannable: zoom > 1 }]"
      @pointerdown="down"
      @pointermove="move"
      @pointerup="drag = undefined"
      @pointercancel="drag = undefined"
    >
      <svg
        class="terrain"
        viewBox="0 0 800 480"
        preserveAspectRatio="none"
        aria-hidden="true"
      >
        <g :transform="frame.transform">
          <path
            v-for="[code, d] in paths"
            :key="code"
            :d="d"
            fill-rule="evenodd"
            :fill="allCountries.includes(code) ? '#b0d9ad' : '#e1e8d6'"
            vector-effect="non-scaling-stroke"
            :stroke="allCountries.includes(code) ? '#5c956e' : '#a6bda8'"
            stroke-width="0.9"
          />
          <path
            v-if="!regional && panama"
            :d="atlas.provinces"
            fill="none"
            stroke="#659b75"
            opacity=".68"
            vector-effect="non-scaling-stroke"
            stroke-width=".85"
          />
        </g>
        <template v-if="panama && !regional">
          <text
            v-for="p in captions"
            :key="p.es"
            :x="xy(p).x"
            :y="xy(p).y"
            class="sea"
          >
            {{ t(p.es, p.en) }}
          </text>
        </template>
        <template v-if="!regional">
          <g v-for="p in markers" :key="p.i">
            <path
              :d="p.path"
              stroke="#fff"
              stroke-width="6"
              fill="none"
              opacity=".6"
            />
            <path
              :d="p.path"
              fill="none"
              :stroke="p.blocked ? '#a34538' : p.active ? '#2758a5' : '#086953'"
              :stroke-width="p.active ? 4.5 : 3"
              :class="{ 'route-active': p.active && p.departed && !p.blocked }"
              :stroke-dasharray="
                p.blocked ? '3 9' : p.active && p.departed ? '' : '9 6'
              "
            />
            <line
              v-if="p.x !== p.raw.x || p.y !== p.raw.y"
              :x1="p.x"
              :y1="p.y"
              :x2="p.raw.x"
              :y2="p.raw.y"
              stroke="#294c51"
              stroke-width="1.8"
            />
            <circle :cx="p.raw.x" :cy="p.raw.y" r="4" fill="#294c51" />
          </g>
        </template>
      </svg>
      <template v-if="!regional">
        <button
          class="base"
          :style="pos(hub)"
          :title="origin.name"
          :aria-label="origin.name"
          @click="emit('hub')"
        >
          <Warehouse /><span v-if="!compact && zoom === 1 && panama">{{
            origin.name
          }}</span>
        </button>
        <button
          v-for="p in markers"
          :key="p.i"
          class="point stop"
          :class="{ travel: p.active }"
          :style="{ ...pos(p), '--pin': p.color }"
          :aria-label="
            t('Gestionar demanda', 'Manage demand') +
            ' · ' +
            p.name +
            ' · ' +
            p.city.name +
            ' · ' +
            p.coverage +
            '%'
          "
          :title="p.name + ' · ' + p.city.name + ' · ' + p.coverage + '%'"
          @click="emit('site', p.i)"
        >
          <b>{{ p.i + 1 }}</b><span
            v-if="!compact && panama && markers.length <= 3 && zoom === 1"
            :class="{ last: p.x > 640 }"
            >{{ p.city.name }} · {{ p.coverage }}%</span
          >
        </button>
      </template>
      <template v-else>
        <span
          v-for="{ code, name, city } in capitals"
          :key="code"
          :class="[
            'nation',
            { highlight: allCountries.includes(String(code)) },
          ]"
          :style="pos(xy(city))"
          :title="name"
          ><b
            v-if="
              allCountries.includes(String(code)) ||
              regionLabels.includes(String(code))
            "
            >{{ name }}</b
          ></span
        >
      </template>
    </div>
    <div class="geo-control">
      <button
        class="icon"
        :disabled="zoom === 6"
        @click="scale(1.5)"
        :aria-label="t('Acercar', 'Zoom in')"
      >
        <ZoomIn /></button
      ><button
        class="icon"
        :disabled="zoom === 1"
        @click="scale(1 / 1.5)"
        :aria-label="t('Alejar', 'Zoom out')"
      >
        <ZoomOut /></button
      ><button
        class="icon"
        @click="reset"
        :aria-label="t('Centrar', 'Recenter')"
      >
        <LocateFixed />
      </button>
    </div>
    <div class="credits">
      {{
        net
          ? t("Rutas simuladas", "Simulated routes")
          : t("Ubicaciones de ejemplo", "Example locations")
      }}
      · Natural Earth
    </div>
  </div>
</template>
<style scoped>
@media (prefers-reduced-motion: no-preference) {
  .route-active {
    stroke-dasharray: 13 7;
    animation: forward 1.3s linear infinite;
  }
}
@keyframes forward {
  to {
    stroke-dashoffset: -40;
  }
}
.geo {
  position: relative;
  min-height: 360px;
  overflow: hidden;
  background: linear-gradient(150deg, #b8e0ec, #d5eef4 65%, #c1e4ef);
  flex: 1;
  isolation: isolate;
}
.geo.compact {
  min-height: 254px;
  border-radius: 11px;
}
.surface {
  position: absolute;
  inset: 0;
  overflow: hidden;
}
.pannable {
  touch-action: none;
  cursor: grab;
}
.pannable:active {
  cursor: grabbing;
}
.mapTools,
.geo-control {
  position: absolute;
  z-index: 4;
  display: flex;
  background: white;
  border-radius: 10px;
  box-shadow: 0 2px 8px #112e3920;
  gap: 3px;
  padding: 4px;
  left: 13px;
  top: 12px;
}
.mapTools {
  max-width: calc(100% - 26px);
}
.mapTools button {
  min-height: 34px;
  line-height: 1.2;
  padding: 0 10px;
  font-size: 12px;
  border-radius: 7px;
  gap: 4px;
}
.mapTools button[aria-pressed="true"] {
  background: var(--pale);
  color: var(--dark);
}
.mapTools svg {
  width: 16px;
  height: 16px;
}
.geo-control {
  bottom: 12px;
  top: auto;
}
.geo-control button {
  width: 36px;
  height: 36px;
}
.credits {
  position: absolute;
  max-width: calc(100% - 152px);
  text-align: right;
  right: 8px;
  bottom: 9px;
  color: #476671;
  background: #fff9;
  font-size: 10px;
  padding: 3px 6px;
  border-radius: 4px;
  pointer-events: none;
}
.sea {
  font:
    italic 17px Georgia,
    serif;
  letter-spacing: 2px;
  fill: #3c778b;
  text-anchor: middle;
}
.base,
.point.stop {
  position: absolute;
  transform: translate(-50%, -50%);
  z-index: 2;
  margin: 0;
  box-shadow: 0 2px 5px #16343438;
  border: 2px solid white;
  background: #173943;
  color: white;
  width: 34px;
  height: 34px;
  border-radius: 11px;
}
.point.stop {
  background: var(--pin);
  border-radius: 50%;
  font-size: 13px;
  width: 32px;
  height: 32px;
}
.stop.travel {
  box-shadow: 0 0 0 5px #2a75bd55;
}
.base span,
.stop span {
  position: absolute;
  white-space: nowrap;
  top: calc(100% + 4px);
  background: #fffffff2;
  color: var(--ink);
  padding: 4px 7px;
  border-radius: 5px;
  font-size: 11px;
  box-shadow: 0 1px 6px #1634341f;
}
.base span {
  bottom: calc(100% + 4px);
  top: auto;
}
.stop .last {
  right: -16px;
}
.nation {
  position: absolute;
  width: 6px;
  height: 6px;
  background: #568276;
  border: 1px solid white;
  border-radius: 50%;
  pointer-events: none;
}
.nation b {
  position: absolute;
  left: 8px;
  top: -6px;
  color: #264941;
  font-size: 11px;
  white-space: nowrap;
  text-shadow: 0 1px white;
}
.highlight {
  width: 11px;
  height: 11px;
  background: #00765e;
  z-index: 1;
  box-shadow: 0 0 0 4px #119c7966;
}
.highlight b {
  background: white;
  color: var(--dark);
  border-radius: 5px;
  padding: 3px;
  left: 14px;
}
@media (max-width: 620px) {
  .geo {
    min-height: 272px;
  }
  .mapTools {
    max-width: calc(100% - 14px);
    left: 7px;
    top: 7px;
  }
  .mapTools button {
    font-size: 11px;
    padding: 0 7px;
  }
  .geo-control {
    left: 7px;
    bottom: 7px;
  }
  .point.stop,
  .base {
    width: 27px;
    height: 27px;
    font-size: 11px;
  }
  .stop span,
  .base span {
    display: none;
  }
  .nation:not(.highlight) b {
    display: none;
  }
}
</style>
