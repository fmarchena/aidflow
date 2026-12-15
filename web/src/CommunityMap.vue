<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { Globe2, LocateFixed, MapPin } from "lucide-vue-next";
import type { T } from "./scenario";
import { cities, type City } from "./transport";
import atlas from "./atlas.json";
import type { Listing } from "./community";

const props = defineProps<{ t: T; requests: Listing[]; selected: number[] }>();
const emit = defineEmits<{ pick: [places: number[]] }>();
const surface = ref<HTMLElement>(),
  wide = ref(false);
const size = ref({ width: 690, height: 400 });
let observer: ResizeObserver;
onMounted(() => {
  observer = new ResizeObserver(
    ([
      {
        contentRect: { width, height },
      },
    ]) => {
      if (width && height) size.value = { width, height };
    },
  );
  observer.observe(surface.value!);
});
onUnmounted(() => observer?.disconnect());
const places = computed(() => [...new Set(props.requests.map((r) => r.place))]);
const active = computed(
  () => new Set(places.value.map((id) => cities[id].country)),
);
const borders = Object.entries(atlas.paths);
const landmarks = Object.values(cities).sort((a, b) => a.rank - b.rank);
watch(
  () => places.value.join(),
  () => (wide.value = false),
);

// Show only approximate city centers. No third-party tiles or geolocation.
const projection = computed(() => {
  const { width, height } = size.value;
  let west = -83.2,
    east = -77,
    south = 6.9,
    north = 9.9;
  if (wide.value) {
    west = -118;
    east = -33;
    south = -56;
    north = 33;
  } else if (
    places.value.length &&
    !(active.value.size === 1 && active.value.has("PAN"))
  ) {
    const points = places.value.map((id) => cities[id]);
    west = Math.min(...points.map((p) => p.lon));
    east = Math.max(...points.map((p) => p.lon));
    south = Math.min(...points.map((p) => p.lat));
    north = Math.max(...points.map((p) => p.lat));
  }
  const lat = (north + south) / 2,
    aspect = Math.cos((lat * Math.PI) / 180);
  const sy = Math.min(
      (width - 72) / Math.max((east - west) * aspect, 3.4),
      (height - 130) / Math.max(north - south, 2.3),
    ),
    sx = sy * aspect;
  const dx = width / 2 - (sx * (east + west)) / 2,
    dy = height / 2 + 10 + lat * sy;
  return {
    transform:
      "translate(" +
      dx +
      " " +
      dy +
      ")scale(" +
      sx / 1000 +
      " " +
      sy / 1000 +
      ")",
    point: (c: City) => ({ x: dx + sx * c.lon, y: dy - sy * c.lat }),
  };
});
type Pin = {
  x: number;
  y: number;
  ids: number[];
  count: number;
  urgent: boolean;
};
type Rect = { x: number; y: number; w: number; h: number };
const layout = computed(() => {
  const { width, height } = size.value;
  const { point } = projection.value;
  const pins: Pin[] = [];
  const byCity = new Map<number, Pin>();
  for (const request of props.requests) {
    const key = request.place;
    let pin = byCity.get(key);
    if (!pin) {
      const { x, y } = point(cities[key]);
      // Collapse overlapping markers and list every matching request together.
      pin = pins.find((p) => Math.abs(p.x - x) < 45 && Math.abs(p.y - y) < 45);
      if (!pin) {
        pin = { x, y, ids: [], count: 0, urgent: false };
        pins.push(pin);
      }
      pin.ids.push(key);
      byCity.set(key, pin);
    }
    pin.count++;
    pin.urgent ||= request.urgent;
  }
  const used: Rect[] = pins.map((p) => ({ x: p.x, y: p.y, w: 45, h: 45 }));
  const labels: { x: number; y: number; name: string; place?: number }[] = [];
  const dots: { x: number; y: number }[] = [];
  function label(x: number, y: number, name: string, place?: number) {
    const active = place !== undefined;
    const w = 12 + name.length * (active ? 7.6 : 6.6);
    const edge = active ? 27 : 6;
    for (const [cx, cy] of [
      [x, y + edge + 12],
      [x, y - edge - 12],
      [x + w / 2 + edge, y],
      [x - w / 2 - edge, y],
    ]) {
      if (
        cx - w / 2 < 5 ||
        cx + w / 2 > width - 5 ||
        cy < 56 ||
        cy > height - 21
      )
        continue;
      if (
        used.some(
          (p) =>
            Math.abs(cx - p.x) < (p.w + w) / 2 + 2 &&
            Math.abs(cy - p.y) < (p.h + 20) / 2 + 1,
        )
      )
        continue;
      used.push({ x: cx, y: cy, w, h: 20 });
      labels.push({ x: cx, y: cy, name, place });
      if (!active) {
        dots.push({ x, y });
        used.push({ x, y, w: 6, h: 6 });
      }
      return;
    }
  }
  for (const p of pins) {
    if (p.ids.length === 1) label(p.x, p.y, cities[p.ids[0]].name, p.ids[0]);
  }
  for (const city of landmarks) {
    if (city.rank > (wide.value ? 0 : 6) || labels.length > 12) break;
    const { x, y } = point(city);
    if (
      x < 5 ||
      y < 48 ||
      x > width - 5 ||
      y > height - 12 ||
      labels.some((v) => v.name === city.name)
    )
      continue;
    if (
      !used.some(
        (p) =>
          Math.abs(x - p.x) < p.w / 2 + 6 && Math.abs(y - p.y) < p.h / 2 + 6,
      )
    )
      label(x, y, city.name);
  }
  return { pins, labels, dots };
});
const pos = (p: { x: number; y: number }) => ({
  left: p.x + "px",
  top: p.y + "px",
});
function title(p: Pin) {
  return (
    p.ids.map((i) => cities[i].name).join(", ") +
    " · " +
    p.count +
    " " +
    props.t("solicitudes", "requests") +
    (p.urgent ? " · " + props.t("Urgente", "Urgent") : "")
  );
}
</script>
<template>
  <section
    class="map-pane"
    :aria-label="t('Mapa de solicitudes por ciudad', 'Requests by city')"
  >
    <div class="surface" ref="surface">
      <div class="range">
        <button type="button" :aria-pressed="!wide" @click="wide = false">
          <LocateFixed />{{ t("Zona", "Area") }}
        </button>
        <button type="button" :aria-pressed="wide" @click="wide = true">
          <Globe2 />{{ t("Latinoamérica", "Latin America") }}
        </button>
      </div>
      <svg class="atlas" aria-hidden="true">
        <g :transform="projection.transform">
          <path
            v-for="[code, d] in borders"
            :key="code"
            :d="d"
            vector-effect="non-scaling-stroke"
            stroke-width="1"
            fill-rule="evenodd"
            :fill="
              active.has(code) || (!requests.length && code === 'PAN')
                ? '#b4dcb8'
                : '#e3ebd9'
            "
            stroke="#89ac96"
          />
          <path
            v-if="!wide"
            :d="atlas.provinces"
            vector-effect="non-scaling-stroke"
            fill="none"
            stroke="#86ad91"
            stroke-width=".8"
          />
        </g>
        <circle
          v-for="(p, i) in layout.dots"
          :key="i"
          :cx="p.x"
          :cy="p.y"
          r="2.5"
          fill="#325960"
          stroke="white"
        />
      </svg>
      <template v-for="(l, i) in layout.labels" :key="i">
        <button
          v-if="l.place"
          type="button"
          class="map-label named"
          :style="pos(l)"
          tabindex="-1"
          @click="emit('pick', [l.place])"
        >
          {{ l.name }}
        </button>
        <span v-else aria-hidden="true" class="map-label" :style="pos(l)">{{
          l.name
        }}</span>
      </template>
      <button
        type="button"
        v-for="p in layout.pins"
        :key="p.ids.join()"
        class="marker"
        :style="pos(p)"
        :title="title(p)"
        :aria-label="title(p)"
        :aria-pressed="p.ids.some((id) => selected.includes(id))"
        @click="emit('pick', p.ids)"
      >
        <span :class="{ priority: p.urgent }">{{
          p.count > 999 ? "999+" : p.count
        }}</span>
      </button>
      <small class="credit">Natural Earth</small>
    </div>
    <div class="key">
      <span v-if="requests.length"
        ><b>#</b>{{ t("Solicitudes", "Requests") }}</span
      >
      <span v-if="requests.some((r) => r.urgent)"
        ><b class="priority">#</b
        >{{ t("Con urgencia", "Includes urgent requests") }}</span
      >
      <span><MapPin />{{ t("Ubicación aproximada", "Approximate area") }}</span>
    </div>
  </section>
</template>
<style scoped>
.map-pane {
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.surface {
  position: relative;
  background: #c6e5ee;
  overflow: hidden;
  isolation: isolate;
  flex: 1;
  min-height: clamp(340px, 35vw, 500px);
}
.atlas {
  display: block;
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
.range {
  position: absolute;
  z-index: 1;
  top: 9px;
  left: 10px;
  padding: 3px;
  display: flex;
  gap: 2px;
  background: white;
  border-radius: 10px;
  box-shadow: 0 2px 8px #17475924;
}
.range button {
  color: #435c60;
  min-height: 36px;
  padding: 0 10px;
  font-size: 13px;
  border-radius: 7px;
  gap: 6px;
}
.range button[aria-pressed="true"] {
  background: var(--pale);
  color: var(--dark);
}
.range svg,
.key svg {
  height: 16px;
  width: 16px;
}
.map-label,
.marker {
  position: absolute;
  transform: translate(-50%, -50%);
  white-space: nowrap;
}
.map-label {
  font-size: 11.5px;
  color: #325960;
  font-weight: 600;
  text-shadow: 0 1px white;
  pointer-events: none;
}
.named {
  pointer-events: auto;
  font-size: 12px;
  background: white;
  color: var(--ink);
  font-weight: 700;
  border-radius: 5px;
  padding: 3px 6px;
  box-shadow: 0 2px 4px #0c364117;
}
.marker {
  width: 44px;
  height: 44px;
  border-radius: 50%;
}
.marker span,
.key b {
  background: #006951;
  border-radius: 50%;
  display: inline-grid;
  place-items: center;
  color: white;
  font-weight: 750;
  font-variant-numeric: tabular-nums;
}
.marker span {
  width: 36px;
  height: 36px;
  border: 2px solid white;
  box-shadow: 0 2px 6px #183b424d;
  transition: transform 0.18s ease-out;
}
.marker .priority,
.key .priority {
  background: #ac3a20;
}
.marker[aria-pressed="true"] span {
  outline: 2px solid #162e38;
}
.marker:hover span {
  transform: scale(1.1);
}
.credit {
  position: absolute;
  right: 8px;
  bottom: 4px;
  color: #304957;
  font-size: 11px;
}
.key,
.key span {
  display: flex;
  align-items: center;
  gap: 6px;
}
.key {
  font-size: 12px;
  flex-wrap: wrap;
  padding: 11px 16px;
  gap: 8px 15px;
  color: #445d64;
}
.key b {
  width: 17px;
  height: 17px;
  font-size: 11px;
}
@media (max-width: 760px) {
  .surface {
    min-height: clamp(245px, 66vw, 350px);
  }
  .key {
    padding: 10px 12px;
  }
}
</style>
