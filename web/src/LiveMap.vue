<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  Navigation,
  ChevronRight,
  GitFork,
  Globe2,
  MapPinned,
  House,
  Check,
  Truck,
  HeartPulse,
  Plus,
  LocateFixed,
  ScanLine,
  Warehouse,
  ZoomIn,
  ZoomOut,
} from "lucide-vue-next";
import { hazardsByKind, stages, nextPhase } from "./Incidents.vue";
import type { Hazard } from "./live";
import { closureFraction } from "./motion";
import atlas from "./atlas.json";
import { vehicleIcon } from "./fleetIcons";
import { cities } from "./transport";
import type { T } from "./scenario";
import { roadPath, roadCredit, roadLicense } from "./paths";

import type { Demand } from "./mapDemand";
type Base = {
  place: number;
  name: string;
  kind: "hub" | "site";
  demand?: Demand;
};
function status(d?: Demand) {
  return !d
    ? ""
    : d.open
      ? d.urgent
        ? "priority"
        : "open"
      : d.incoming
        ? "inbound"
        : d.covered
          ? "fulfilled"
          : "idle";
}
function describe(base: Base) {
  const { t } = props;
  const { demand: d } = base;
  const city = cities[base.place];
  const parts = [base.name];
  if (city.name !== base.name) parts.push(city.name);
  if (!panama.value)
    parts.push(atlas.countries[city.country as keyof typeof atlas.countries]);
  if (d) {
    if (d.open)
      parts.push(
        d.open +
          " " +
          (d.unit ?? t("tipos sin asignar", "unassigned categories")),
      );
    if (d.incoming) parts.push(d.incoming + " " + t("en ruta", "in transit"));
    if (d.covered) parts.push(d.covered + " " + t("cubiertos", "filled"));
    if (!(d.open + d.incoming + d.covered))
      parts.push(t("Sin solicitudes", "No requests"));
    if (d.label) parts.push(d.label);
  }
  return parts.join(" · ");
}

type Route = {
  probe?: { text: string; status: string };
  id: number;
  from: number;
  to: number;
  kind: string;
  progress: number;
  label: string;
  road: boolean;
  active: boolean;
  path?: [number, number][];
};
type Coord = [number, number]; // longitude, latitude
type Point = { x: number; y: number };
type Rect = Point & { w: number; h: number };
const props = defineProps<{
  t: T;
  bases: Base[];
  routes: Route[];
  selected: number;
  focus: number;
  hazards?: Hazard[];
  time?: number;
  running?: boolean;
}>();
const emit = defineEmits<{ select: [index: number]; focus: [id: number] }>();
const clamp = (n: number, min: number, max: number) =>
  Math.min(max, Math.max(min, n));
const rad = Math.PI / 180;
const coords = (id: number): Coord => [cities[id].lon, cities[id].lat];

function distance(a: Coord, b: Coord) {
  const h =
    Math.sin(((b[1] - a[1]) * rad) / 2) ** 2 +
    Math.cos(a[1] * rad) *
      Math.cos(b[1] * rad) *
      Math.sin(((b[0] - a[0]) * rad) / 2) ** 2;
  return 12742 * Math.asin(Math.min(1, Math.sqrt(h)));
}
// Freehand arcs are visually distinct from the road layer. They are schematic.
function arc([x, y]: Coord, [u, v]: Coord, kind: string): Coord[] {
  const air = ["plane", "small_plane", "helicopter"].includes(kind);
  const bend =
    Math.hypot(u - x, v - y) * (air ? 0.52 : kind === "boat" ? -0.42 : 0.14);
  return Array.from({ length: 49 }, (_, i) => {
    const t = i / 48;
    return [x + (u - x) * t, y + (v - y) * t + 2 * t * (1 - t) * bend];
  });
}
function makeTrack(
  from: number,
  to: number,
  kind: string,
  road: boolean,
  detour?: Coord[],
) {
  const path = detour ?? (road ? roadPath(from, to) : null);
  const mapped = road && !!path && path.length >= 2;
  const points =
    path && path.length >= 2 ? path : arc(coords(from), coords(to), kind);
  const km = [0];
  for (let i = 1; i < points.length; i++)
    km.push(km[i - 1] + distance(points[i - 1], points[i]));
  return { points, km, mapped, detour };
}
type Track = ReturnType<typeof makeTrack>;
// Keep geometry stable while the strategy clock updates progress.
const trackCache = new Map<string, Track>();
const journeys = computed(() => {
  const used = new Set<string>();
  const items = props.routes.flatMap((route) => {
    const from = props.bases[route.from]?.place,
      to = props.bases[route.to]?.place;
    if (!cities[from] || !cities[to]) return [];
    const detour =
      route.path && route.path.length >= 2 ? route.path : undefined;
    const key = [from, to, route.kind, route.road, detour ? route.id : ""].join(
      "/",
    );
    used.add(key);
    let track = trackCache.get(key);
    if (!track || track.detour !== detour) {
      track = makeTrack(from, to, route.kind, route.road, detour);
      trackCache.set(key, track);
    }
    return [{ route, track }];
  });
  for (const key of trackCache.keys())
    if (!used.has(key)) trackCache.delete(key);
  return items.sort(
    (a, b) =>
      Number(a.route.id === props.focus) - Number(b.route.id === props.focus),
  );
});
function position({ points, km }: Track, progress: number) {
  const at = clamp(progress, 0, 1) * km[km.length - 1];
  let lo = 0,
    hi = km.length - 1;
  while (hi - lo > 1) {
    const mid = (lo + hi) >> 1;
    if (km[mid] < at) lo = mid;
    else hi = mid;
  }
  const f = (at - km[lo]) / (km[hi] - km[lo] || 1);
  const a = points[lo],
    b = points[hi];
  const coord: Coord = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
  return { coord, hi };
}

const surface = ref<HTMLElement>();
const width = ref(760),
  height = ref(450);
const compact = computed(() => width.value < 540);
const zoom = ref(1),
  pan = ref({ x: 0, y: 0 });
const view = ref<"local" | "regional" | "route">("local");
const focused = computed(() =>
  journeys.value.find((j) => j.route.id === props.focus),
);
const focusTrack = computed(() => focused.value?.track);
const following = ref(false);
function follow() {
  const enable = !following.value;
  reset("route");
  following.value = enable;
  if (enable) zoom.value = 3;
}
const codes = computed(
  () => new Set(props.bases.map((b) => cities[b.place]?.country)),
);
const panama = computed(() => codes.value.size === 1 && codes.value.has("PAN"));
const borders = Object.entries(atlas.paths);
function reset(mode: typeof view.value = "local") {
  following.value = false;
  view.value = mode;
  zoom.value = 1;
  pan.value = { x: 0, y: 0 };
}
watch(
  () => props.bases.map((b) => b.place).join(),
  () => reset(),
);
watch(
  () => focused.value?.route.id,
  (id) => {
    if (view.value === "route") reset(id == null ? "local" : "route");
  },
);
const observer = new ResizeObserver(([entry]) => {
  const box = entry.contentRect;
  if (box.width && box.height) {
    width.value = box.width;
    height.value = box.height;
  }
});
onMounted(() => observer.observe(surface.value!));
onUnmounted(() => observer.disconnect());
const frame = computed(() => {
  let west = -83.14,
    east = -77.03,
    south = 6.84,
    north = 9.84;
  if (view.value === "regional") {
    west = -119;
    east = -32;
    south = -57;
    north = 34;
  } else if (view.value === "route" || (!panama.value && props.bases.length)) {
    const places =
      view.value === "route" && focusTrack.value
        ? focusTrack.value.points
        : props.bases
            .filter((b) => cities[b.place])
            .map((b) => coords(b.place))
            .concat(...journeys.value.map((j) => j.track.points));
    if (places.length) {
      west = east = places[0][0];
      south = north = places[0][1];
      for (const [x, y] of places) {
        west = Math.min(west, x);
        east = Math.max(east, x);
        south = Math.min(south, y);
        north = Math.max(north, y);
      }
    }
  }
  const center =
    following.value && focused.value
      ? position(focused.value.track, focused.value.route.progress).coord
      : [(west + east) / 2, (north + south) / 2];
  const lat = center[1];
  const aspect = Math.cos(lat * rad);
  const k =
    Math.min(
      Math.max(1, width.value - (compact.value ? 60 : 106)) /
        Math.max(0.12, (east - west) * aspect),
      Math.max(1, height.value - 136) / Math.max(0.08, north - south),
    ) * zoom.value;
  const sx = k * aspect;
  const tx = width.value / 2 - sx * center[0] + pan.value.x;
  const ty = height.value / 2 + lat * k + pan.value.y;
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
      ")scale(" +
      sx / 1000 +
      " " +
      k / 1000 +
      ")",
  };
});
function project([lon, lat]: Coord): Point {
  const { sx, k, tx, ty } = frame.value;
  return { x: tx + lon * sx, y: ty - lat * k };
}
const scaleBar = computed(() => {
  const span = ((compact.value ? 68 : 94) * 111.195) / frame.value.k;
  const base = 10 ** Math.floor(Math.log10(span));
  const km = base * (span / base >= 5 ? 5 : span / base >= 2 ? 2 : 1);
  return {
    pixels: (km / 111.195) * frame.value.k,
    label: km >= 1 ? km + " km" : Math.round(km * 1000) + " m",
  };
});
const pathOf = (points: Point[]) =>
  "M" + points.map((p) => p.x.toFixed(2) + " " + p.y.toFixed(2)).join("L");
const projected = new WeakMap<
  Track,
  { points: Point[]; path: string; transform: string }
>();
const lines = computed(() =>
  journeys.value
    .filter((j) => view.value !== "route" || j.route.id === props.focus)
    .map(({ route, track }) => {
      let points = projected.get(track);
      const transform = frame.value.transform;
      if (points?.transform !== transform) {
        const xy = track.points.map(project);
        points = { points: xy, path: pathOf(xy), transform };
        projected.set(track, points);
      }
      const { coord, hi } = position(track, route.progress);
      const raw = project(coord);
      return {
        route,
        raw,
        mapped: track.mapped,
        detour: !!track.detour,
        path: points.path,
        traveled: route.active
          ? pathOf([...points.points.slice(0, hi), raw])
          : "",
        color: track.detour
          ? "#7047b7"
          : route.kind === "ambulance"
            ? "#ad4138"
            : route.kind === "boat"
              ? "#125293"
              : ["plane", "small_plane", "helicopter"].includes(route.kind)
                ? "#6045aa"
                : "#006e7c",
      };
    }),
);
function controls(): Rect[] {
  return [
    { x: width.value / 2, y: 26, w: width.value, h: compact.value ? 50 : 62 },
    { x: 67, y: height.value - 29, w: 134, h: 58 },
    { x: width.value - 60, y: height.value - 19, w: 120, h: 38 },
  ];
}
function inFrame(p: Point, margin = 0) {
  return (
    p.x >= margin &&
    p.x <= width.value - margin &&
    p.y >= margin &&
    p.y <= height.value - margin
  );
}
function overlaps(a: Rect, b: Rect) {
  return (
    Math.abs(a.x - b.x) < (a.w + b.w) / 2 + 3 &&
    Math.abs(a.y - b.y) < (a.h + b.h) / 2 + 3
  );
}
// Collision displacement only moves the badge. A leader line retains the exact
// geographic anchor, including when vehicles share the same point of departure.
function badge(raw: Point, placed: Rect[], size: number) {
  const candidate = { ...raw, w: size, h: size };
  if (!inFrame(raw)) return candidate;
  for (let step = 0; step < 73; step++) {
    let p = candidate;
    if (step) {
      const radius = (size + 6) * Math.ceil(step / 12);
      const angle = ((((step - 1) * 5) % 12) * Math.PI) / 6;
      p = {
        ...candidate,
        x: raw.x + Math.cos(angle) * radius,
        y: raw.y + Math.sin(angle) * radius,
      };
    }
    if (inFrame(p, size / 2 + 1) && !placed.some((r) => overlaps(p, r))) {
      placed.push(p);
      return p;
    }
  }
  return candidate;
}
const overview = computed(() => view.value === "regional" && zoom.value < 3);
const markers = computed(() => {
  const placed = controls();
  const size = compact.value ? 32 : 36;
  const selectedRoute =
    view.value === "route" ? focused.value?.route : undefined;
  const pins = props.bases.flatMap((base, i) => {
    if (!cities[base.place]) return [];

    if (
      view.value === "route" &&
      selectedRoute &&
      selectedRoute.from !== i &&
      selectedRoute.to !== i
    )
      return [];
    const raw = project(coords(base.place));
    if (!inFrame(raw)) return [];
    const city = cities[base.place];
    const name =
      city.name +
      (!panama.value && codes.value.size > 1 ? " · " + city.country : "");
    return [{ base, i, raw, name, anchor: badge(raw, placed, size) }];
  });
  return pins;
});
const catalog = computed(() => hazardsByKind(props.t));
const phase = computed(() => stages(props.t));
const riskColors = ["#a4630b", "#b43328", "#186aa0"];
const currentRisk = ref(-1);
// A bridge event applies to a connection. Its map symbol represents that
// simulated cutoff on the original route, not a surveyed structure.
const warnings = computed(() =>
  (props.hazards || [])
    .flatMap((event, id) => {
      const base = props.bases[event.base];
      if (!base || event.stage >= 3) return [];
      const via =
        event.kind === "bridge" && event.via != null
          ? props.bases[event.via]
          : undefined;
      const center = via
        ? position(
            makeTrack(via.place, base.place, "truck", true),
            closureFraction(via.place, base.place),
          ).coord
        : coords(base.place);
      const name = via ? via.name + " → " + base.name : base.name;
      const item = catalog.value[event.kind];
      return [
        { event, center, name, id, item, color: riskColors[event.stage] },
      ];
    })
    .sort(
      (a, b) =>
        Number(b.event.stage === 1) - Number(a.event.stage === 1) ||
        b.event.severity - a.event.severity ||
        a.event.start - b.event.start,
    ),
);
const selectedWarning = computed(
  () =>
    warnings.value.find((r) => r.id === currentRisk.value) ?? warnings.value[0],
);
function cycleWarning() {
  const i = warnings.value.indexOf(selectedWarning.value);
  currentRisk.value = warnings.value[(i + 1) % warnings.value.length].id;
}
const risks = computed(() => {
  const occupied = [...controls(), ...markers.value.map((m) => m.anchor)];
  return warnings.value.flatMap((r) => {
    const raw = project(r.center);
    if (!inFrame(raw)) return [];
    const anchor = overview.value
      ? { ...raw, w: 8, h: 8 }
      : badge(raw, occupied, compact.value ? 25 : 28);
    return [
      {
        ...r,
        raw,
        anchor,
        radius: overview.value
          ? 8
          : (compact.value ? 19 : 25) +
            r.event.severity * (compact.value ? 5 : 8),
      },
    ];
  });
});
const labels = computed(() => {
  const placed = controls();
  for (const p of [...markers.value, ...risks.value, ...vehicles.value]) {
    placed.push(p.anchor);
    if (p.anchor.x !== p.raw.x || p.anchor.y !== p.raw.y)
      placed.push({ ...p.raw, w: 4, h: 4 });
  }
  return markers.value
    .map((pin) => {
      const size = pin.anchor.w;
      const { x, y } = pin.anchor;
      const w = Math.min(
        140,
        Math.ceil(pin.name.length * (compact.value ? 5.8 : 6.35)) + 13,
      );
      const h = 21;
      const dx = (size + w) / 2 + 4,
        dy = (size + h) / 2 + 5;
      const yFirst =
        pin.base.kind === "site" && pin.raw.y < height.value / 2 ? -dy : dy;
      const candidates = [
        [0, yFirst],
        [0, -yFirst],
        [dx, 0],
        [-dx, 0],
        [w / 2, yFirst],
        [-w / 2, yFirst],
        [w / 2, -yFirst],
        [-w / 2, -yFirst],
        [dx, yFirst],
        [-dx, yFirst],
        [dx, -yFirst],
        [-dx, -yFirst],
      ];
      const label = candidates
        .map(([a, b]) => ({
          x: clamp(x + a, w / 2 + 4, width.value - w / 2 - 4),
          y: y + b,
          w,
          h,
        }))
        .find(
          (r) =>
            r.y > 58 &&
            r.y < height.value - 50 &&
            !placed.some((other) => overlaps(r, other)),
        );
      if (label) placed.push(label);
      return { ...pin, label };
    })
    .filter((p) => p.label);
});
const vehicles = computed(() => {
  if (overview.value) return [];
  const occupied = [
    ...controls(),
    ...[...markers.value, ...risks.value].map((m) => m.anchor),
  ];
  return lines.value
    .filter((l) => l.route.active && inFrame(l.raw))
    .reverse()
    .map((l) => {
      const anchor = badge(l.raw, occupied, compact.value ? 29 : 30);
      return {
        ...l,
        anchor,
        icon: vehicleIcon(l.route.kind),
      };
    });
});
const leaders = computed(() =>
  [...markers.value, ...risks.value, ...vehicles.value].filter(
    (p) => p.anchor.x !== p.raw.x || p.anchor.y !== p.raw.y,
  ),
);
const hasRoad = computed(() => lines.value.some((line) => line.mapped));
const demandKey = computed(() => props.bases.some((b) => b.demand));
const unitPos = (p: Point) => ({
  transform: "translate3d(" + p.x + "px," + p.y + "px,0) translate(-50%,-50%)",
});
const pos = (p: Point) => ({ left: p.x + "px", top: p.y + "px" });
const water: { coord: Coord; es: string; en: string }[] = [
  { coord: [-81.45, 9.38], es: "Mar Caribe", en: "Caribbean Sea" },
  { coord: [-79.25, 7.2], es: "Océano Pacífico", en: "Pacific Ocean" },
];
const regionalLabels = ["MEX", "BRA", "ARG", "PER", "COL", "PAN", "CHL"].map(
  (code) => ({
    name: atlas.countries[code as keyof typeof atlas.countries],
    city: Object.values(cities).find((city) => city.country === code)!,
  }),
);
const countriesInView = computed(() => {
  const occupied = [
    ...controls(),
    ...markers.value.map((m) => m.anchor),
    ...labels.value.map((l) => l.label!),
  ];
  return regionalLabels.filter((c) => {
    const p = project([c.city.lon, c.city.lat]),
      w = c.name.length * 7 + 8;
    const rect = { x: p.x + 8 + w / 2, y: p.y, w, h: 21 };
    if (occupied.some((r) => overlaps(r, rect))) return false;
    occupied.push(rect);
    return p.x + 8 + w < width.value;
  });
});
function offset(x: number, y: number) {
  const maxX = ((zoom.value - 1) * width.value) / 2,
    maxY = ((zoom.value - 1) * height.value) / 2;
  pan.value = { x: clamp(x, -maxX, maxX), y: clamp(y, -maxY, maxY) };
}
function scale(by: number, x = 0, y = 0) {
  if (following.value) {
    x = 0;
    y = 0;
  }
  const old = zoom.value;
  zoom.value = clamp(old * by, 1, 32);
  const ratio = zoom.value / old;
  offset(x + (pan.value.x - x) * ratio, y + (pan.value.y - y) * ratio);
}
function wheel(event: WheelEvent) {
  if (!event.ctrlKey && !event.metaKey) return;
  event.preventDefault();
  const box = surface.value!.getBoundingClientRect();
  scale(
    Math.exp(-event.deltaY * 0.005),
    event.clientX - box.x - box.width / 2,
    event.clientY - box.y - box.height / 2,
  );
}
let drag: { x: number; y: number; pointer: number } | undefined;
function down(event: PointerEvent) {
  if (
    following.value ||
    zoom.value <= 1 ||
    event.button !== 0 ||
    (event.target as Element).closest("button,a")
  )
    return;
  surface.value?.setPointerCapture(event.pointerId);
  drag = {
    x: event.clientX - pan.value.x,
    y: event.clientY - pan.value.y,
    pointer: event.pointerId,
  };
}
function move(event: PointerEvent) {
  if (drag && drag.pointer === event.pointerId)
    offset(event.clientX - drag.x, event.clientY - drag.y);
}
function keyboard(event: KeyboardEvent) {
  if (
    event.target !== surface.value ||
    (following.value && event.key.startsWith("Arrow"))
  )
    return;
  const { x, y } = pan.value;
  switch (event.key) {
    case "+":
    case "=":
      scale(1.5);
      break;
    case "-":
      scale(1 / 1.5);
      break;
    case "Home":
      reset();
      break;
    case "ArrowLeft":
      offset(x + 40, y);
      break;
    case "ArrowRight":
      offset(x - 40, y);
      break;
    case "ArrowDown":
      offset(x, y - 40);
      break;
    case "ArrowUp":
      offset(x, y + 40);
      break;
    default:
      return;
  }
  event.preventDefault();
}
</script>
<template>
  <div class="live-map">
    <div
      class="live-surface"
      ref="surface"
      tabindex="0"
      role="group"
      :aria-label="
        t(
          'Mapa de la red. Usa las teclas más y menos para ampliar o alejar y las flechas para desplazarte.',
          'Network map. Zoom with plus and minus, pan with arrow keys.',
        )
      "
      :class="{ pannable: zoom > 1 && !following }"
      @keydown="keyboard"
      @wheel="wheel"
      @pointerdown="down"
      @pointermove="move"
      @pointerup="drag = undefined"
      @pointercancel="drag = undefined"
      @lostpointercapture="drag = undefined"
    >
      <div
        class="live-tools layers"
        role="group"
        :aria-label="t('Vista del mapa', 'Map view')"
      >
        <button type="button" :aria-pressed="view === 'local'" @click="reset()">
          <MapPinned />{{
            panama ? t("Panamá", "Panama") : t("Red", "Network")
          }}
        </button>
        <button
          type="button"
          :aria-pressed="view === 'regional'"
          @click="reset('regional')"
        >
          <Globe2 />{{ t("Latinoamérica", "Latin America") }}
        </button>
        <button
          type="button"
          v-if="focusTrack"
          :aria-pressed="view === 'route'"
          @click="reset('route')"
          :title="t('Encuadrar la ruta seleccionada', 'Fit selected route')"
        >
          <ScanLine />{{ t("Ruta", "Route") }}
        </button>
      </div>
      <svg
        class="terrain"
        :viewBox="'0 0 ' + width + ' ' + height"
        aria-hidden="true"
      >
        <g :transform="frame.transform" v-memo="[frame.transform, codes]">
          <path
            v-for="[code, d] in borders"
            :key="code"
            :d="d"
            fill-rule="evenodd"
            :fill="codes.has(code) ? '#b0d9ad' : '#e2e8d7'"
            :stroke="codes.has(code) ? '#679871' : '#a6bda8'"
            vector-effect="non-scaling-stroke"
            stroke-width=".95"
          />
          <path
            v-if="codes.has('PAN') && !overview"
            :d="atlas.provinces"
            fill="none"
            stroke="#699c78"
            opacity=".75"
            stroke-width=".8"
            vector-effect="non-scaling-stroke"
          />
        </g>
        <template
          v-if="
            panama &&
            view === 'local' &&
            !compact &&
            !lines.some((l) => !l.mapped)
          "
        >
          <text
            v-for="p in water"
            :key="p.es"
            class="sea"
            :x="project(p.coord).x"
            :y="project(p.coord).y"
          >
            {{ t(p.es, p.en) }}
          </text>
        </template>
        <circle
          v-for="r in risks"
          :key="'halo' + r.id"
          class="risk-halo"
          :cx="r.raw.x"
          :cy="r.raw.y"
          :r="r.radius"
          :stroke="r.color"
          :fill="r.color"
          :fill-opacity="r.event.stage === 1 ? 0.18 : 0.09"
          :stroke-width="selectedWarning?.id === r.id ? 2 : 1.2"
          :stroke-dasharray="r.event.stage === 1 ? undefined : '4 4'"
        />
        <g
          v-for="l in lines"
          :class="{ detour: l.detour }"
          :key="l.route.id"
          fill="none"
          stroke-linejoin="round"
          stroke-linecap="round"
          :opacity="focus >= 0 && focus !== l.route.id ? 0.63 : 1"
        >
          <path
            :d="l.path"
            stroke="#fff"
            :stroke-width="l.route.id === focus ? 7 : 5"
            opacity=".86"
          />
          <path
            :d="l.path"
            :stroke="l.color"
            :stroke-dasharray="l.mapped ? undefined : '5 6'"
            :stroke-width="l.route.id === focus ? 3.7 : 2.8"
            :opacity="l.route.active ? 0.35 : 0.88"
          />
          <path
            v-if="l.traveled"
            class="traveled"
            :d="l.traveled"
            :stroke="l.color"
            :stroke-width="l.route.id === focus ? 4.5 : 3.5"
            :stroke-dasharray="l.mapped ? undefined : '5 6'"
          />
          <path
            v-if="zoom === 1 && l.route.active"
            :d="l.path"
            stroke="transparent"
            stroke-width="13"
            class="hit"
            @click="emit('focus', l.route.id)"
          />
        </g>
        <g
          v-for="(p, i) in leaders"
          :key="i"
          stroke="#234759"
          stroke-width="1.3"
        >
          <line :x1="p.raw.x" :y1="p.raw.y" :x2="p.anchor.x" :y2="p.anchor.y" />
          <circle
            :cx="p.raw.x"
            :cy="p.raw.y"
            r="3.5"
            fill="#234759"
            stroke="#fff"
          />
        </g>
        <template v-if="overview">
          <circle
            v-for="(b, i) in bases"
            :key="i"
            :cx="project(coords(b.place)).x"
            :cy="project(coords(b.place)).y"
            r="4"
            :fill="b.kind === 'hub' ? '#103c46' : '#a6541c'"
            stroke="#fff"
            stroke-width="1.1"
          />
        </template>
      </svg>
      <template v-if="overview">
        <span
          v-for="p in countriesInView"
          :key="p.name"
          class="country-label"
          :style="pos(project([p.city.lon, p.city.lat]))"
          >{{ p.name }}</span
        >
      </template>
      <button
        type="button"
        v-for="p in markers"
        :key="p.i"
        class="location"
        :style="pos(p.anchor)"
        :class="[p.base.kind, status(p.base.demand)]"
        :aria-pressed="selected === p.i"
        :title="describe(p.base)"
        :aria-label="describe(p.base)"
        @click="emit('select', p.i)"
      >
        <Warehouse v-if="p.base.kind === 'hub'" /><House
          v-else-if="!p.base.demand"
        />
        <b
          v-else-if="p.base.demand.open"
          :class="{ wide: p.base.demand.open >= 100 }"
          :key="p.base.demand.open"
          >{{ p.base.demand.open > 999 ? "999+" : p.base.demand.open }}</b
        >
        <Truck v-else-if="p.base.demand.incoming" />
        <Check v-else-if="p.base.demand.covered" />
        <Plus v-else />
      </button>
      <button
        type="button"
        v-for="p in labels"
        :key="'label' + p.i"
        class="city-label"
        :class="{ chosen: p.i === selected }"
        tabindex="-1"
        aria-hidden="true"
        :style="{ ...pos(p.label!), maxWidth: p.label!.w + 'px' }"
        @click="emit('select', p.i)"
      >
        <span>{{ p.name }}</span>
      </button>
      <template v-if="!overview">
        <button
          v-for="r in risks"
          type="button"
          :key="'hazard' + r.id"
          class="risk-pin"
          :style="{ ...pos(r.anchor), '--risk': r.color }"
          :aria-pressed="selectedWarning?.id === r.id"
          :title="r.item.title + ' · ' + r.name + ' · ' + phase[r.event.stage]"
          :aria-label="
            r.item.title + ' · ' + r.name + ' · ' + phase[r.event.stage]
          "
          @click="currentRisk = r.id"
        >
          <component :is="r.item.icon" />
        </button>
      </template>
      <button
        type="button"
        v-for="v in vehicles"
        :key="'v' + v.route.id"
        class="unit"
        :class="{
          incident: v.route.probe?.status === 'alert',
          moving: running && zoom === 1 && !following,
        }"
        :style="{ ...unitPos(v.anchor), '--route-color': v.color }"
        :aria-pressed="v.route.id === focus"
        :title="
          v.route.label +
          ' · ' +
          Math.round(v.route.progress * 100) +
          '%' +
          (v.route.probe ? ' · ' + v.route.probe.text : '')
        "
        :aria-label="
          v.route.label + ' · ' + Math.round(v.route.progress * 100) + '%'
        "
        @click="emit('focus', v.route.id)"
      >
        <component :is="v.icon" /><span
          v-if="v.route.probe"
          class="probe-badge"
          :class="v.route.probe.status"
          >{{ v.route.probe.text }}</span
        >
      </button>
      <div
        class="live-tools controls"
        role="group"
        :aria-label="t('Escala y centro', 'Zoom and center')"
      >
        <button
          type="button"
          :aria-label="t('Acercar', 'Zoom in')"
          @click="scale(1.5)"
          :disabled="zoom >= 32"
        >
          <ZoomIn />
        </button>
        <button
          type="button"
          :aria-label="t('Alejar', 'Zoom out')"
          @click="scale(1 / 1.5)"
          :disabled="zoom <= 1"
        >
          <ZoomOut />
        </button>
        <button
          type="button"
          :aria-label="t('Centrar', 'Recenter')"
          @click="reset(view)"
        >
          <LocateFixed />
        </button>
      </div>
      <div class="scale-bar" :style="{ width: scaleBar.pixels + 'px' }">
        {{ scaleBar.label }}
      </div>
    </div>
    <div v-if="focused?.route.active" class="route-info">
      <div>
        <strong>{{ focused.route.label }}</strong>
        <span
          >{{ cities[bases[focused.route.from].place].name }} →
          {{ cities[bases[focused.route.to].place].name }} ·
          {{ Math.floor(focused.route.progress * 100) }} %
          {{ t("del tramo", "of leg") }}</span
        >
      </div>
      <button
        class="follow-unit"
        type="button"
        :aria-pressed="following"
        @click="follow"
      >
        <Navigation />{{
          following ? t("Ver ruta", "Fit route") : t("Seguir", "Follow")
        }}
      </button>
    </div>
    <div
      v-if="selectedWarning"
      class="risk-info"
      :style="{ '--risk': selectedWarning.color }"
    >
      <component :is="selectedWarning.item.icon" />
      <div>
        <strong
          >{{ selectedWarning.item.title }} · {{ selectedWarning.name }}</strong
        >
        <span
          >{{ phase[selectedWarning.event.stage] }} · {{ t("Nivel", "Level") }}
          {{ selectedWarning.event.severity }} ·
          {{ nextPhase(selectedWarning.event, time ?? 0, t) }}</span
        >
      </div>
      <button
        type="button"
        v-if="warnings.length > 1"
        @click="cycleWarning"
        :aria-label="t('Siguiente aviso', 'Next warning')"
      >
        {{ warnings.indexOf(selectedWarning) + 1 }} / {{ warnings.length
        }}<ChevronRight />
      </button>
    </div>
    <div class="map-key">
      <span><Warehouse />{{ t("Acopio", "Hub") }}</span>
      <span v-if="!demandKey"><House />{{ t("Comunidad", "Community") }}</span>
      <template v-else>
        <span
          ><b class="number-pin">#</b
          >{{
            bases.find((b) => b.demand?.unit)?.demand?.unit ??
            t("Tipos sin asignar", "Unassigned categories")
          }}</span
        >
        <span v-if="bases.some((b) => b.demand?.urgent)" class="urgent-key"
          ><HeartPulse />{{ t("Atención pendiente", "Care needed") }}</span
        >
        <span v-if="bases.some((b) => b.demand?.incoming)" class="blue-key"
          ><Truck />{{ t("En ruta", "In transit") }}</span
        >
        <span
          v-if="bases.some((b) => status(b.demand) === 'fulfilled')"
          class="green-key"
          ><Check />{{ t("Cubierto", "Filled") }}</span
        >
        <span v-if="bases.some((b) => status(b.demand) === 'idle')"
          ><Plus />{{ t("Sin solicitudes", "No requests") }}</span
        >
      </template>
      <span v-if="hasRoad"
        ><i />{{ t("Vía cartografiada", "Mapped road") }}</span
      >
      <span v-if="lines.some((l) => !l.mapped)"
        ><i class="dashed" />{{ t("Trazo estimado", "Estimated path") }}</span
      >
      <span v-if="lines.some((l) => l.detour)" class="detour-label"
        ><GitFork />{{ t("Desvío", "Detour") }}</span
      >
      <span v-if="risks.length" class="illustrative">{{
        t("Halos y puentes ilustrativos", "Illustrative rings and bridges")
      }}</span>
      <small
        >Natural Earth
        <template v-if="hasRoad">
          ·
          <a :href="roadLicense" target="_blank" rel="noopener noreferrer">{{
            roadCredit
          }}</a></template
        ></small
      >
    </div>
  </div>
</template>
<style scoped>
.unit.incident {
  box-shadow: 0 0 0 4px #ffbd9688;
}
.probe-badge {
  position: absolute;
  top: calc(100% + 3px);
  left: 50%;
  transform: translateX(-50%);
  padding: 4px 6px;
  background: #104857;
  color: white;
  font-size: 10px;
  font-weight: 750;
  line-height: 1.2;
  border-radius: 6px;
  white-space: nowrap;
  pointer-events: none;
}
.probe-badge.alert {
  background: #ac3916;
}
.probe-badge.warning {
  background: #885006;
}
.live-map {
  container-type: inline-size;
  width: 100%;
  min-width: 0;
  color: var(--ink);
}
.live-surface {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  user-select: none;
  height: clamp(340px, 60cqw, 460px);
  background: linear-gradient(155deg, #b2dce8, #d5eef4 64%, #bee3ee);
}
.live-surface:focus-visible {
  outline: 3px solid #2686b5;
  outline-offset: -3px;
}
.pannable {
  touch-action: none;
  cursor: grab;
}
.pannable:active {
  cursor: grabbing;
}
.hit {
  cursor: pointer;
}
.live-tools {
  z-index: 5;
  display: flex;
  position: absolute;
  left: 12px;
  gap: 3px;
  border-radius: 11px;
  padding: 4px;
  background: white;
  box-shadow: 0 2px 9px #14384320;
}
.live-tools button {
  border-radius: 8px;
  min-height: 36px;
  gap: 5px;
}
.live-tools button:hover:not(:disabled) {
  background: #f0f5f5;
}
.live-tools button[aria-pressed="true"] {
  background: var(--pale);
  color: var(--dark);
}
.layers {
  top: 12px;
}
.layers button {
  font-size: 12px;
  padding: 0 10px;
}
.layers svg {
  width: 15px;
  height: 15px;
}
.controls {
  bottom: 12px;
}
.controls button {
  width: 32px;
}
.scale-bar {
  position: absolute;
  bottom: 18px;
  right: 17px;
  text-align: center;
  font:
    650 11px Inter,
    sans-serif;
  color: #214351;
  text-shadow: 0 1px 2px #fff;
  white-space: nowrap;
  pointer-events: none;
}
.scale-bar::after {
  content: "";
  display: block;
  height: 4px;
  border: solid #214351;
  border-width: 0 1px 2px;
  box-shadow: 0 1px #ffffffe8;
}
.sea {
  fill: #467d90;
  font:
    italic 16px Georgia,
    serif;
  letter-spacing: 1.7px;
  text-anchor: middle;
  pointer-events: none;
}
.location,
.unit,
.city-label,
.country-label {
  position: absolute;
  transform: translate(-50%, -50%);
  box-shadow: 0 2px 5px #17364636;
}
.location,
.unit {
  width: 34px;
  height: 34px;
  border: 2px solid white;
  color: white;
  z-index: 2;
  background: var(--symbol);
  border-radius: 10px;
}
.hub {
  --symbol: #153e49;
}
.site {
  --symbol: #a54f22;
  border-radius: 50%;
}
.unit {
  --symbol: var(--route-color);
  width: 30px;
  height: 30px;
  z-index: 3;
  border-radius: 50%;
}
.unit {
  left: 0;
  top: 0;
}
.location {
  width: 36px;
  height: 36px;
}
.location b {
  font-variant-numeric: tabular-nums;
  font-size: 15px;
}
.location b.wide {
  font-size: 11px;
  letter-spacing: -0.5px;
}
.priority {
  --symbol: #ae3431;
}
.inbound {
  --symbol: #155e9a;
}
.fulfilled {
  --symbol: #006b53;
}
.idle {
  --symbol: #46656d;
}
.number-pin {
  background: #a54f22;
  color: white;
  font-size: 11px;
  height: 17px;
  min-width: 17px;
  border-radius: 50%;
  display: grid;
  place-items: center;
}
.map-key .urgent-key,
.map-key .urgent-key svg {
  color: #a42e2b;
}
.map-key .blue-key,
.map-key .blue-key svg {
  color: #155e9a;
}
.map-key .green-key,
.map-key .green-key svg {
  color: #006b53;
}
@media (prefers-reduced-motion: no-preference) {
  .unit.moving {
    transition: transform 0.1s linear;
  }
  .location {
    transition:
      background-color 0.18s ease,
      box-shadow 0.16s ease;
  }
  .location b,
  .unit svg,
  .traveled {
    transition: opacity 0.18s ease-out;
  }
  .location b,
  .unit svg {
    transition:
      opacity 0.18s ease-out,
      transform 0.18s cubic-bezier(0.23, 1, 0.32, 1);
  }
  @starting-style {
    .location b,
    .unit svg {
      opacity: 0;
      transform: scale(0.94);
    }
    .traveled {
      opacity: 0;
    }
  }
}
@media (prefers-reduced-motion: reduce) {
  .unit,
  .location,
  .live-tools button {
    transition: none;
  }
}
.location:is(:hover, [aria-pressed="true"]),
.unit:is(:hover, [aria-pressed="true"]) {
  box-shadow:
    0 0 0 2px var(--symbol),
    0 0 0 6px color-mix(in srgb, var(--symbol) 22%, transparent),
    0 3px 5px #16343833;
}
.city-label,
.country-label {
  color: #1a3740;
  background: #fffffff7;
  border-radius: 5px;
  padding: 4px 5px;
  font-size: 11px;
  font-weight: 680;
  letter-spacing: -0.2px;
  white-space: nowrap;
}
.location:focus-visible,
.unit:focus-visible,
.city-label:focus-visible,
.risk-pin:focus-visible {
  outline: 3px solid #104a99;
  outline-offset: 2px;
  z-index: 6;
}
.city-label span {
  overflow: hidden;
  text-overflow: ellipsis;
}
.city-label:hover,
.chosen {
  background: #153e49;
  color: white;
}
.country-label {
  transform: translate(8px, -50%);
  background: transparent;
  box-shadow: none;
  font-size: 11px;
  pointer-events: none;
  text-shadow:
    0 1px white,
    1px 0 white;
}
.map-key {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px 16px;
  padding: 13px 18px;
  color: #415c65;
  background: white;
  font-size: 12px;
  font-weight: 550;
}
.map-key span {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.map-key svg {
  width: 16px;
  height: 16px;
  color: #153e49;
  stroke-width: 2.1;
}
.map-key span:nth-child(2) svg {
  color: #a54f22;
}
.map-key i {
  width: 22px;
  border-top: 3px solid #006e7c;
  border-radius: 1px;
}
.map-key .dashed {
  border-top-style: dashed;
}
.map-key small {
  font-size: 11px;
  font-weight: 450;
  margin-left: auto;
}
.map-key a {
  font-weight: 500;
  text-decoration: underline;
}
@container (max-width:540px) {
  .live-tools {
    left: 7px;
  }
  .layers {
    top: 7px;
  }
  .controls {
    bottom: 7px;
  }
  .layers button {
    font-size: 11px;
    padding: 0 7px;
    gap: 3px;
  }
  .location,
  .unit {
    width: 32px;
    height: 32px;
  }
  .unit {
    width: 29px;
    height: 29px;
  }
  .location svg,
  .unit svg {
    width: 15px;
    height: 15px;
  }
  .city-label {
    font-size: 10px;
    padding: 3px 4px;
  }
  .map-key {
    padding: 12px;
    gap: 7px 11px;
    font-size: 11px;
  }
  .map-key small {
    margin-left: 0;
    font-size: 10px;
  }
}
@container (max-width:315px) {
  .layers {
    max-width: calc(100% - 14px);
    gap: 1px;
  }
  .layers svg {
    width: 14px;
    height: 14px;
  }
  .layers button {
    padding: 0 4px;
    gap: 3px;
  }
}
.risk-pin {
  position: absolute;
  z-index: 3;
  transform: translate(-50%, -50%);
  border: 2px solid white;
  border-radius: 9px;
  color: white;
  background: var(--risk);
  width: 28px;
  height: 28px;
  box-shadow: 0 2px 5px #17364636;
}
.risk-pin[aria-pressed="true"] {
  box-shadow:
    0 0 0 2px var(--risk),
    0 2px 6px #17364640;
}
.risk-pin svg {
  width: 16px;
  height: 16px;
}
.risk-info,
.route-info {
  display: flex;
  gap: 12px;
  align-items: center;
  padding: 12px 18px;
  font-size: 12px;
  border-bottom: 1px solid var(--line);
  font-variant-numeric: tabular-nums;
}
.route-info {
  background: #f5f9f9;
}
.risk-info {
  color: var(--risk);
  background: color-mix(in srgb, var(--risk) 6%, white);
}
.risk-info div,
.route-info div {
  min-width: 0;
  overflow-wrap: anywhere;
}
.risk-info span,
.route-info span {
  display: block;
  margin-top: 3px;
  color: #405961;
  line-height: 1.35;
}
.risk-info button,
.follow-unit {
  margin-left: auto;
  white-space: nowrap;
  gap: 4px;
  font-size: 12px;
  min-height: 32px;
  border-radius: 8px;
  flex-shrink: 0;
}
.follow-unit {
  color: var(--dark);
  padding: 6px 10px;
  background: white;
  border: 1px solid #bed5ce;
}
.follow-unit[aria-pressed="true"] {
  background: var(--teal);
  color: white;
}
.follow-unit svg {
  width: 14px;
  height: 14px;
}
.map-key .detour-label,
.map-key .detour-label svg {
  color: #7047b7;
}
.illustrative {
  font-size: 11px;
}
@container (max-width:540px) {
  .risk-pin {
    width: 25px;
    height: 25px;
    border-radius: 7px;
  }
  .risk-pin svg {
    width: 14px;
    height: 14px;
  }
  .route-info,
  .risk-info {
    padding: 10px 12px;
    gap: 8px;
    font-size: 11px;
  }
  .follow-unit {
    font-size: 11px;
    padding: 5px 8px;
  }
}
</style>
