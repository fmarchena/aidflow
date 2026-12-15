<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted } from "vue";
import { Warehouse } from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import { LocateFixed, Minus, Plus, ScanLine } from "lucide-vue-next";
import atlas from "./atlas.json";
import roads from "./roads.json";
import { cities } from "./transport";
import { lastPoint, recent, type Point, type Track } from "./gps";
import type { T } from "./scenario";
const props = defineProps<{
  tracks: Track[];
  selected: string;
  now: number;
  t: T;
  vehicle: (id: string) => string;
  kind?: (id: string) => string | undefined;
}>();
const emit = defineEmits<{ select: [id: string] }>();
const surface = ref<HTMLElement>();
const width = ref(780),
  height = ref(390),
  zoom = ref(1);
const selectedOnly = ref(false);
const active = computed(() => props.tracks.filter((t) => t.points.length));
const focus = computed(() => active.value.find((a) => a.id === props.selected));
const shown = computed(() =>
  selectedOnly.value && focus.value ? [focus.value] : active.value,
);
const citiesList = Object.values(cities).sort((a, b) => a.rank - b.rank);
const countries = Object.entries(atlas.paths);
// Reuse the embedded OSM corridors. Never expose a viewport or location
// to an external tile service, and never snap a fix to an assumed road.
const corridors = roads.arcs
  .map((arc) => {
    let path = "";
    for (let i = 0; i < arc.length; i += 2)
      path += (i === 0 ? "M" : "L") + arc[i] / 100 + " " + -arc[i + 1] / 100;
    return path;
  })
  .join("");
const near = computed(() => {
  const p = focus.value && lastPoint(focus.value);
  if (!p || focus.value?.fixed) return "";
  let best = 120,
    name = "";
  for (const c of citiesList) {
    const km =
      111.195 *
      Math.hypot(
        (p.lon - c.lon) * Math.cos((p.lat * Math.PI) / 180),
        p.lat - c.lat,
      );
    if (km < best) {
      best = km;
      name = c.name;
    }
  }
  if (!name) return "";
  return (
    props.t("Referencia cercana", "Nearby landmark") +
    " · " +
    name +
    " (≈ " +
    (best < 1 ? Math.round(best * 1000) + " m" : best.toFixed(1) + " km") +
    ")"
  );
});
let observer: ResizeObserver;
onMounted(() => {
  observer = new ResizeObserver(([entry]) => {
    if (entry.contentRect.width && entry.contentRect.height) {
      width.value = entry.contentRect.width;
      height.value = entry.contentRect.height;
    }
  });
  observer.observe(surface.value!);
});
onUnmounted(() => observer?.disconnect());
function fit(only: boolean) {
  selectedOnly.value = only;
  zoom.value = 1;
}
watch(
  () => props.selected,
  () => {
    zoom.value = 1;
  },
);
const frame = computed(() => {
  let west = 180,
    east = -180,
    north = -90,
    south = 90;
  for (const a of shown.value)
    for (const p of a.points) {
      west = Math.min(west, p.lon);
      east = Math.max(east, p.lon);
      north = Math.max(north, p.lat);
      south = Math.min(south, p.lat);
    }
  if (!shown.value.length) {
    west = -83.2;
    east = -77.1;
    south = 7.2;
    north = 9.7;
  }
  const follow =
    selectedOnly.value && focus.value && zoom.value > 1
      ? lastPoint(focus.value)
      : undefined;
  const lat = follow?.lat ?? (north + south) / 2,
    lon = follow?.lon ?? (west + east) / 2;
  const aspect = Math.max(0.05, Math.cos((lat * Math.PI) / 180));
  const scale =
    zoom.value *
    Math.min(
      (width.value - 86) / Math.max(0.105, (east - west) * aspect),
      (height.value - 154) / Math.max(0.067, north - south),
    );
  const tx = width.value / 2 - lon * scale * aspect,
    ty = height.value / 2 + lat * scale;
  return {
    transform:
      "translate(" +
      tx +
      " " +
      ty +
      ")scale(" +
      (scale * aspect) / 1000 +
      " " +
      scale / 1000 +
      ")",
    scale,
    point: (p: { lat: number; lon: number }) => ({
      x: tx + p.lon * scale * aspect,
      y: ty - p.lat * scale,
    }),
  };
});
const scaleBar = computed(() => {
  const span = (82 * 111.195) / frame.value.scale;
  const n = 10 ** Math.floor(Math.log10(span));
  const km = n * (span / n >= 5 ? 5 : span / n >= 2 ? 2 : 1);
  return {
    size: (km * frame.value.scale) / 111.195,
    label: km >= 1 ? km + " km" : Math.round(km * 1000) + " m",
  };
});
const markers = computed(() =>
  shown.value
    .map((track) => {
      const last = lastPoint(track)!;
      const position = frame.value.point(last);
      const current = track.fixed || recent(track, props.now),
        chosen = track.id === props.selected;
      let previous: Point | undefined;
      const path = track.points
        .map((p) => {
          const pos = frame.value.point(p);
          const move = !previous || p.at - previous.at > 120000;
          previous = p;
          return (move ? "M" : "L") + pos.x.toFixed(2) + " " + pos.y.toFixed(2);
        })
        .join(" ");
      return {
        ...position,
        path,
        track,
        chosen,
        current,
        color:
          track.telemetry?.status === "alert"
            ? "#ae390e"
            : track.telemetry?.status === "warning"
              ? "#965200"
              : current
                ? chosen
                  ? "#006d58"
                  : "#266f97"
                : "#6a747f",
        accuracy: ((last.accuracy ?? 0) * frame.value.scale) / 111195,
      };
    })
    .sort((a, b) => Number(a.chosen) - Number(b.chosen)),
);
const towns = computed(() => {
  const used: { x: number; y: number; name: string }[] = [];
  for (const c of citiesList) {
    const p = frame.value.point(c);
    if (
      p.x < 43 ||
      p.x > width.value - 43 ||
      p.y < 65 ||
      p.y > height.value - 52
    )
      continue;
    if (
      markers.value.some(
        (m) => Math.abs(m.x - p.x) < 64 && Math.abs(m.y - p.y) < 38,
      )
    )
      continue;
    if (
      !used.some((m) => Math.abs(m.x - p.x) < 115 && Math.abs(m.y - p.y) < 31)
    )
      used.push({ ...p, name: c.name });
    if (used.length === 9) break;
  }
  return used;
});
</script>
<template>
  <div class="gps-map">
    <div class="geo" ref="surface">
      <svg
        class="terrain"
        :viewBox="'0 0 ' + width + ' ' + height"
        aria-hidden="true"
      >
        <g :transform="frame.transform" v-memo="[frame.transform]">
          <path
            v-for="[code, d] in countries"
            :key="code"
            :d="d"
            fill-rule="evenodd"
            fill="#dbead9"
            stroke="#83aa99"
            vector-effect="non-scaling-stroke"
          />
          <path
            :d="atlas.provinces"
            fill="none"
            stroke="#94b6a3"
            vector-effect="non-scaling-stroke"
            stroke-width=".8"
          />
          <path
            :d="corridors"
            fill="none"
            stroke="#a29174"
            stroke-opacity=".8"
            vector-effect="non-scaling-stroke"
            stroke-width="2.6"
          />
          <path
            :d="corridors"
            fill="none"
            stroke="#fffbea"
            vector-effect="non-scaling-stroke"
            stroke-width="1.5"
          />
        </g>
        <g
          v-for="c in towns"
          :key="c.name"
          :transform="'translate(' + c.x + ' ' + c.y + ')'"
        >
          <circle r="2.5" fill="#677f79" />
          <text text-anchor="middle" y="-7">{{ c.name }}</text>
        </g>
        <g v-for="m in markers" :key="m.track.id">
          <path
            :d="m.path"
            fill="none"
            stroke="white"
            stroke-width="6"
            stroke-linejoin="round"
          />
          <path
            :d="m.path"
            fill="none"
            :stroke="m.color"
            :stroke-width="m.chosen ? 3.5 : 2.4"
            stroke-linejoin="round"
          />
          <circle
            v-if="m.accuracy > 3 && m.chosen"
            :cx="m.x"
            :cy="m.y"
            :r="m.accuracy"
            :stroke="m.color"
            :fill="m.color"
            fill-opacity=".12"
          />
          <circle
            v-for="p in m.track.points.slice(-15)"
            :key="p.at"
            :cx="frame.point(p).x"
            :cy="frame.point(p).y"
            r="1.8"
            fill="white"
            :stroke="m.color"
          />
        </g>
      </svg>
      <button
        v-for="m in markers"
        :key="m.track.id"
        type="button"
        class="pin"
        :style="{ left: m.x + 'px', top: m.y + 'px', background: m.color }"
        :aria-pressed="m.chosen"
        :aria-label="vehicle(m.track.vehicle)"
        :title="
          vehicle(m.track.vehicle) +
          (m.track.telemetry
            ? ' · ' +
              m.track.telemetry.text +
              ' · ' +
              m.track.telemetry.description
            : '')
        "
        @click="emit('select', m.track.id)"
      >
        <Warehouse v-if="m.track.fixed" /><component
          v-else
          :is="vehicleIcon(kind?.(m.track.vehicle))"
        /><span
          v-if="m.chosen"
          :class="{ under: m.y < 85 }"
          :style="{
            left: Math.max(67 - m.x, Math.min(0, width - 67 - m.x)) + 'px',
          }"
          >{{ vehicle(m.track.vehicle)
          }}<strong v-if="m.track.telemetry">{{
            m.track.telemetry.text
          }}</strong></span
        >
      </button>
      <div class="modes">
        <button type="button" @click="fit(false)" :aria-pressed="!selectedOnly">
          <ScanLine />{{ t("Flota", "Fleet") }}
        </button>
        <button
          type="button"
          @click="fit(true)"
          :aria-pressed="selectedOnly"
          :disabled="!focus"
        >
          <LocateFixed />{{ t("Seguir", "Follow") }}
        </button>
      </div>
      <div class="zoom">
        <button
          type="button"
          :aria-label="t('Acercar', 'Zoom in')"
          @click="zoom *= 2"
          :disabled="zoom >= 16"
        >
          <Plus />
        </button>
        <button
          type="button"
          :aria-label="t('Alejar', 'Zoom out')"
          @click="zoom /= 2"
          :disabled="zoom <= 0.25"
        >
          <Minus />
        </button>
      </div>
      <span class="scale" :style="{ width: scaleBar.size + 'px' }">{{
        scaleBar.label
      }}</span>
      <b v-if="!markers.length" class="waiting">{{
        t("Esperando posiciones GPS", "Waiting for GPS positions")
      }}</b>
    </div>
    <p>
      <b v-if="near">{{ near }}</b>
      Natural Earth ·
      <a :href="roads.copyright" target="_blank" rel="noopener noreferrer">{{
        roads.attribution
      }}</a>
      ·
      {{
        t(
          "Vías de referencia en Panamá y Costa Rica. La traza GPS se interrumpe tras 2 min sin señal.",
          "Selected roads in Panama and Costa Rica. GPS trails break after 2 minutes without a fix.",
        )
      }}
    </p>
  </div>
</template>
<style scoped>
.gps-map {
  min-width: 0;
  overflow: hidden;
  border-radius: 12px;
  border: 1px solid var(--line);
}
.geo {
  height: 378px;
  position: relative;
  isolation: isolate;
  background: #ceebf2;
  overflow: hidden;
}
svg.terrain {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
text {
  fill: #445e59;
  stroke: #f9fcfa;
  stroke-width: 3;
  paint-order: stroke;
  font-size: 11px;
  font-weight: 650;
}
.pin {
  position: absolute;
  transform: translate(-50%, -50%);
  border: 2px solid white;
  width: 32px;
  height: 32px;
  border-radius: 50%;
  box-shadow: 0 2px 6px #1843444d;
  color: white;
}
.pin[aria-pressed="true"] {
  box-shadow: 0 0 0 5px #13544438;
}
.pin span {
  position: absolute;
  bottom: 36px;
  min-width: 120px;
  max-width: 120px;
  left: 0;
  transform: translateX(-46px);
  color: white;
  background: #113945;
  padding: 5px;
  border-radius: 6px;
  font-size: 11px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.pin span strong {
  display: block;
  font-size: 10px;
}
.pin span.under {
  top: 36px;
  bottom: auto;
}
.modes,
.zoom,
.waiting {
  position: absolute;
  display: flex;
  gap: 2px;
  background: white;
  border-radius: 10px;
  box-shadow: 0 2px 10px #13333423;
  padding: 3px;
  left: 10px;
}
.modes {
  top: 10px;
}
.zoom {
  bottom: 10px;
}
.geo .modes button,
.geo .zoom button {
  height: 34px;
  padding: 0 9px;
  min-width: 34px;
  font-size: 12px;
  border-radius: 8px;
}
.modes button[aria-pressed="true"],
.zoom button:hover {
  background: var(--pale);
  color: var(--dark);
}
.waiting {
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  padding: 10px 14px;
  width: max-content;
  max-width: 85%;
  text-align: center;
  color: var(--dark);
}
.scale {
  position: absolute;
  right: 16px;
  bottom: 18px;
  text-align: center;
  font-size: 11px;
  font-weight: 650;
  border-bottom: 2px solid var(--ink);
  white-space: nowrap;
  text-shadow: 0 0 3px #fff;
}
.gps-map p {
  padding: 9px 12px;
  margin: 0;
  font-size: 11px;
  line-height: 1.45;
  color: #4c6870;
}
.gps-map p b {
  display: block;
  color: var(--ink);
  margin-bottom: 3px;
}
.gps-map a {
  text-decoration: underline;
  display: inline;
}
@media (max-width: 580px) {
  .geo {
    height: 300px;
  }
}
</style>
