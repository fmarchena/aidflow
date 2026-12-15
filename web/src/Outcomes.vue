<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  ChartNoAxesCombined,
  ChevronDown,
  Save,
  Trash2,
  UsersRound,
} from "lucide-vue-next";
import type { Live, Trip } from "./live";
import { display, dayLabel, type T } from "./scenario";
import { iso, clock, duration, progress } from "./liveClock";
import { usd } from "./transport";

const props = defineProps<{ s: Live; t: T; time: number }>();
const { t } = props;
const item = ref(0);
watch(
  () => props.s.items.length,
  (n) => {
    if (item.value >= n) item.value = 0;
  },
);
const second = computed(() => Math.floor(props.time));
const hour = 3600;
const day = 24 * hour;
const firstImpact = computed(
  () =>
    props.s.hazards?.reduce<number | null>(
      (at, h) => (at === null || h.start < at ? h.start : at),
      null,
    ) ?? null,
);
const start = computed(() => firstImpact.value ?? 8 * hour);
const lead = computed(() => {
  if (firstImpact.value === null) return -1;
  const { hazards, bulletins = [] } = props.s;
  const first = hazards.find((h) => h.start === start.value)!;
  const notice = bulletins.find(
    (b) =>
      b.code === "warning" &&
      b.base === first.base &&
      b.at + b.minutes * 60 === start.value,
  );
  // At 160 events the beginning of the bulletin history may have been discarded.
  return notice?.minutes ?? (bulletins.length >= 160 ? -2 : 0);
});
const leadText = (minutes: number) =>
  minutes === -1
    ? t("Sin evento", "No event")
    : minutes === -2
      ? t("Aviso desconocido", "Unknown notice")
      : minutes % 60 === 0
        ? minutes / 60 + " h"
        : minutes + " min";
const timestamp = (n: number) =>
  dayLabel(iso(props.s.date, n), t) + " · " + clock(n).slice(0, 5);
const age = computed(() => second.value - start.value);
const windowText = (sec: number) =>
  sec < 0
    ? t("Faltan ", "Starts in ") + duration(-sec)
    : sec < day
      ? duration(sec) + t(" de 24 h", " of 24 h")
      : t("24 h completas", "24 h complete");
const percent = (n: number | null) =>
  n === null ? "—" : Math.floor(n * 100 + 1e-9) + "%";
const ratio = (n: number, d: number) => (d ? n / d : null);
const amount = (n: number) =>
  n.toLocaleString(t("es-PA", "en-US"), { maximumFractionDigits: 1 });
const price = (cents: number, units: number) =>
  !units ? "—" : cents > 0 && cents < units ? "< $0.01" : usd(cents / units);
const resource = computed(() => props.s.items[item.value]);
const coverage = computed(() => {
  const { s } = props;
  const key = item.value;
  const received = s.bases.map(() => 0);
  const costs = s.items.map((p) => ({
    name: display(p.name, t),
    unit: display(p.unit, t),
    cost: 0,
    units: 0,
  }));
  let signed = 0,
    pending = 0,
    differences = 0,
    transfersSigned = 0,
    transfersPending = 0;
  for (const j of s.trips) {
    const m = j.order;
    if (!m.qty) continue;
    costs[m.item].cost += j.cost;
    if (!j.done) continue;
    if (s.bases[m.to].kind === "hub") {
      if (j.receipt == null) transfersPending++;
      else {
        transfersSigned++;
        if (j.receipt < m.qty - j.lost) differences++;
      }
      continue;
    }
    // A receipt is an acknowledgement of an already posted delivery, including zero.
    if (j.receipt == null) pending++;
    else signed++;
    if (
      m.item === key &&
      j.arrive >= start.value &&
      j.arrive <= start.value + day
    )
      received[m.to] += m.qty - j.lost;
  }
  const sites = s.bases.flatMap((b, i) => {
    if (b.kind !== "site") return [];
    costs.forEach((c, k) => (c.units += b.served[k]));
    return [
      {
        name: b.name,
        need: b.need[key],
        received: received[i],
        total: b.served[key],
      },
    ];
  });
  const need = sites.reduce((n, x) => n + x.need, 0);
  const windowQty = sites.reduce((n, x) => n + x.received, 0);
  const active = sites.filter((x) => x.need > 0);
  const min = (k: "received" | "total") =>
    active.length ? Math.min(...active.map((x) => x[k] / x.need)) : null;
  return {
    sites,
    need,
    windowQty,
    units: costs[key].units,
    costs,
    minDay: min("received"),
    minTotal: min("total"),
    signed,
    pending,
    transfersSigned,
    transfersPending,
    differences,
  };
});
const dayRate = (n: number, d: number) => (age.value < 0 ? null : ratio(n, d));

// Split person-time into disjoint states. Road detours and pauses may split
// one trip into several moving legs. The return remains part of the mission.
function crewTime(j: Trip, now: number) {
  const elapsed = Math.max(
    0,
    (j.motion?.blocked ? now : Math.min(now, j.back)) - j.start,
  );
  const stop = j.motion?.blocked ? Math.min(now, j.hold) : now;
  const interval = (a: number, b: number) => Math.max(0, Math.min(stop, b) - a);
  const serviceEnd = j.arrive + (j.order.medic == null ? 600 : 1800);
  const legs = j.motion?.legs;
  const travel = legs?.length
    ? legs.reduce(
        (n, l) => n + (l.to > l.from ? interval(l.start, l.end) : 0),
        0,
      )
    : interval(j.depart, j.arrive) + interval(serviceEnd, j.back);
  const service = Math.min(
    interval(j.arrive, serviceEnd),
    Math.max(0, elapsed - travel),
  );
  const waiting = Math.max(0, elapsed - travel - service);
  const active = j.motion?.blocked || now < j.back;
  const driving =
    active &&
    !j.motion?.blocked &&
    (legs?.length
      ? legs.some((l) => l.start <= now && now < l.end && l.to > l.from)
      : now >= j.depart && (now < j.arrive || now >= serviceEnd));
  const serving =
    active && !j.motion?.blocked && now >= j.arrive && now < serviceEnd;
  return { travel, service, waiting, active, driving, serving };
}
const operations = computed(() => {
  let outbound = 0,
    back = 0,
    travel = 0,
    service = 0,
    waiting = 0,
    moving = 0,
    working = 0,
    idle = 0;
  const now = second.value;
  for (const j of props.s.trips) {
    const km = progress(j, now).km;
    outbound += Math.min(j.km, km);
    back += Math.max(0, km - j.km);
    const team =
      1 + Number(j.order.medic != null) + Number(j.motion?.relief != null);
    const stats = crewTime(j, now);
    travel += stats.travel * team;
    service += stats.service * team;
    waiting += stats.waiting * team;
    if (stats.active) {
      if (stats.driving) moving += team;
      else if (stats.serving) working += team;
      else idle += team;
    }
  }
  return { outbound, back, travel, service, waiting, moving, working, idle };
});

const storageKey = "aidflow.outcomes.v1";
const maxSaved = 12;
// A closed vocabulary prevents custom labels, personal data or location names
// from leaking into the saved comparisons. No scenario or session ID is kept.
const catalog = [
  ["Agua potable", "L"],
  ["Alimentos", "cajas"],
  ["Higiene", "kits"],
  ["Botiquines", "kits"],
  ["Raciones frías", "raciones"],
];
const category = (name: string, unit: string) =>
  catalog.findIndex(([label, u]) => label === name && u === unit);
const savedName = (n: number) =>
  catalog[n]
    ? display(catalog[n][0], t) + " · " + display(catalog[n][1], t)
    : t("Personalizado", "Custom");
function snapshot() {
  const { need, windowQty, units, minDay, minTotal, costs, signed, pending } =
    coverage.value;
  const { outbound, back, travel, service, waiting } = operations.value;
  const p = resource.value;
  return {
    category: category(p.name, p.unit),
    lead: lead.value,
    age: age.value,
    need,
    windowQty,
    units,
    minDay: minDay ?? -1,
    minTotal: minTotal ?? -1,
    cost: costs[item.value].cost,
    signed,
    pending,
    outbound,
    back,
    travel,
    service,
    waiting,
  };
}
type Snapshot = ReturnType<typeof snapshot>;
const saved = ref<Snapshot[]>([]);
const notice = ref("");
const unavailable = ref(false);
function readSaved() {
  try {
    const raw = localStorage.getItem(storageKey);
    const value: unknown = raw ? JSON.parse(raw) : [];
    const fields = Object.keys(snapshot());
    if (
      !Array.isArray(value) ||
      value.length > maxSaved ||
      value.some(
        (row) =>
          !row ||
          typeof row !== "object" ||
          Object.keys(row).length !== fields.length ||
          fields.some(
            (k) => !Number.isFinite(row[k]) || Math.abs(row[k]) > 1e15,
          ),
      )
    )
      throw new Error();
    saved.value = value;
    unavailable.value = false;
  } catch {
    unavailable.value = true;
    notice.value = t(
      "El navegador no permite leer las comparaciones guardadas.",
      "This browser cannot read saved comparisons.",
    );
  }
}
function storageChange(e: StorageEvent) {
  if (!e.key || e.key === storageKey) readSaved();
}
onMounted(() => {
  readSaved();
  window.addEventListener("storage", storageChange);
});
onUnmounted(() => window.removeEventListener("storage", storageChange));
function persist(remove?: number) {
  const selected = remove == null ? undefined : saved.value[remove];
  readSaved();
  if (unavailable.value) return;
  const rows = [...saved.value];
  if (remove != null) {
    if (JSON.stringify(rows[remove]) !== JSON.stringify(selected)) return;
    rows.splice(remove, 1);
  } else {
    if (rows.length >= maxSaved) return;
    rows.unshift(snapshot());
  }
  try {
    localStorage.setItem(storageKey, JSON.stringify(rows));
    saved.value = rows;
    notice.value =
      remove != null
        ? t("Medición eliminada.", "Snapshot removed.")
        : t("Medición guardada.", "Snapshot saved.");
  } catch {
    notice.value = t(
      "No se pudo guardar en este navegador.",
      "Cannot save in this browser.",
    );
  }
}
</script>
<template>
  <section class="outcome-board">
    <div class="head">
      <h3>
        <ChartNoAxesCombined />{{
          t("Resultados de las primeras 24 horas", "First 24 hours")
        }}
      </h3>
      <select
        name="outcome-item"
        v-model="item"
        :aria-label="t('Recurso para comparar', 'Resource to compare')"
      >
        <option v-for="(p, i) in coverage.costs" :key="i" :value="i">
          {{ p.name }} · {{ p.unit }}
        </option>
      </select>
    </div>
    <p>
      {{
        firstImpact === null
          ? t("Desde el inicio", "From start")
          : t("Primer impacto", "First impact")
      }}
      · {{ timestamp(start) }} · {{ windowText(age) }}
      <template v-if="firstImpact !== null">
        · {{ t("Aviso previo", "Lead time") }} {{ leadText(lead) }}</template
      >
    </p>
    <div class="figures24">
      <span
        >{{ t("Cobertura en 24 h", "24 h coverage")
        }}<b>{{ percent(dayRate(coverage.windowQty, coverage.need)) }}</b></span
      >
      <span
        >{{
          t(
            "Mínimo por comunidad en 24 h",
            "Lowest community coverage in 24 h",
          )
        }}<b>{{ percent(age < 0 ? null : coverage.minDay) }}</b></span
      >
      <span
        >{{ t("Cobertura acumulada", "Cumulative coverage")
        }}<b>{{ percent(ratio(coverage.units, coverage.need)) }}</b></span
      >
      <span
        >{{ t("Mínimo acumulado", "Lowest cumulative coverage")
        }}<b>{{ percent(coverage.minTotal) }}</b></span
      >
    </div>
    <ul class="sites">
      <li v-for="(x, i) in coverage.sites" :key="i">
        <div>
          <strong>{{ x.name }}</strong><small
            >{{ t("Demanda", "Need") }} · {{ x.need }}
            {{ display(resource.unit, t) }}</small
          >
        </div>
        <div v-for="period in ['day', 'total'] as const" :key="period">
          <span>{{
            period === "day" ? t("En 24 h", "In 24 h") : t("Acumulado", "Total")
          }}</span>
          <strong v-if="x.need && (period === 'total' || age >= 0)"
            >{{ period === "day" ? x.received : x.total }} ·
            {{
              percent(ratio(period === "day" ? x.received : x.total, x.need))
            }}</strong
          >
          <strong v-else>—</strong>
          <div class="meter">
            <i
              :class="period"
              :style="{
                width: percent(
                  ratio(period === 'day' ? x.received : x.total, x.need) ?? 0,
                ),
              }"
            ></i>
          </div>
        </div>
      </li>
    </ul>
    <p>
      {{
        t(
          "Se cuentan las llegadas netas a comunidades durante las primeras 24 horas y durante todo el ejercicio. Ambos porcentajes usan la demanda actual, que puede cambiar después del corte. Las comunidades sin demanda se excluyen del mínimo.",
          "Net deliveries to communities are counted for the first 24 hours and the entire exercise. Both percentages use current demand, which can change after the cutoff. Communities with no demand are excluded from the minimum.",
        )
      }}
    </p>
    <div class="outcome-grid">
      <div>
        <h4>
          {{
            t("Transporte por unidad entregada", "Freight per delivered unit")
          }}
        </h4>
        <dl>
          <template v-for="(p, i) in coverage.costs" :key="i">
            <dt>{{ p.name }} · {{ p.unit }}</dt>
            <dd>{{ price(p.cost, p.units) }}</dd>
          </template>
        </dl>
        <p>
          {{
            t(
              "Incluye viajes con carga ya cobrados, traslados y regreso. Se divide por lo recibido en comunidades hasta ahora.",
              "All cargo trips charged so far include transfers and return travel. Costs are divided by net units received at communities.",
            )
          }}
        </p>
      </div>
      <div>
        <h4>{{ t("Recorrido y recepción", "Distance and receipts") }}</h4>
        <dl>
          <dt>{{ t("Ida recorrida", "Outbound distance") }}</dt>
          <dd>{{ amount(operations.outbound) }} km</dd>
          <dt>{{ t("Retorno recorrido", "Return distance") }}</dt>
          <dd>{{ amount(operations.back) }} km</dd>
          <dt>{{ t("Entregas con acuse", "Acknowledged deliveries") }}</dt>
          <dd>{{ coverage.signed }}</dd>
          <dt>
            {{
              t(
                "Entregas pendientes de acuse",
                "Deliveries awaiting acknowledgement",
              )
            }}
          </dt>
          <dd>{{ coverage.pending }}</dd>
          <dt>{{ t("Traslados con acuse", "Acknowledged transfers") }}</dt>
          <dd>{{ coverage.transfersSigned }}</dd>
          <dt>
            {{
              t(
                "Traslados pendientes de acuse",
                "Transfers awaiting acknowledgement",
              )
            }}
          </dt>
          <dd>{{ coverage.transfersPending }}</dd>
          <template v-if="coverage.differences">
            <dt>
              {{ t("Acuses con diferencia", "Transfers with discrepancies") }}
            </dt>
            <dd>{{ coverage.differences }}</dd>
          </template>
        </dl>
        <p>
          {{
            t(
              "El acuse documenta la llegada. Las existencias ya se actualizaron al recibir.",
              "Acknowledgements document arrivals. Inventory was updated on receipt.",
            )
          }}
        </p>
      </div>
      <div>
        <h4>
          <UsersRound />{{ t("Personal en misión", "Staff on missions") }}
        </h4>
        <dl>
          <dt>{{ t("En desplazamiento", "Traveling") }}</dt>
          <dd>
            {{ operations.moving }} · {{ amount(operations.travel / hour) }} h
          </dd>
          <dt>{{ t("En servicio", "In service") }}</dt>
          <dd>
            {{ operations.working }} · {{ amount(operations.service / hour) }} h
          </dd>
          <dt>{{ t("En espera", "Waiting") }}</dt>
          <dd>
            {{ operations.idle }} · {{ amount(operations.waiting / hour) }} h
          </dd>
        </dl>
        <p>
          {{
            t(
              "Personas ahora y horas-persona acumuladas. El servicio se estima por tiempo en destino. La espera incluye preparación, pausas y demoras.",
              "People now and cumulative person-hours. Service uses estimated time at destination. Waiting includes preparation, breaks and delays.",
            )
          }}
        </p>
      </div>
    </div>
    <div class="head">
      <h3>{{ t("Comparar simulacros", "Compare drills") }}</h3>
      <button
        class="secondary save-outcome"
        :disabled="unavailable || saved.length >= maxSaved"
        @click="persist()"
      >
        <Save />{{ t("Guardar medición", "Save snapshot") }}
      </button>
    </div>
    <p>
      {{
        t(
          "Repite el ejercicio con avisos de 0, 24 y 72 h. Guarda el mismo recurso en el mismo momento relativo al impacto. Se conservan hasta 12 mediciones agregadas en este navegador, sin nombres ni lugares.",
          "Repeat with 0, 24 and 72 h of notice. Save the same item at the same point after impact. This browser stores up to 12 aggregate snapshots without names or locations.",
        )
      }}
    </p>
    <p role="status" v-if="notice || saved.length >= maxSaved">
      {{
        saved.length >= maxSaved
          ? t(
              "Elimina una medición para guardar otra.",
              "Remove one snapshot to save another.",
            )
          : notice
      }}
    </p>
    <details
      v-for="(row, i) in saved"
      :key="saved.length + '-' + i"
      class="snapshot"
    >
      <summary>
        <b
          >{{ savedName(row.category)
          }}<small
            >{{ t("Aviso", "Notice") }} · {{ leadText(row.lead) }}</small
          ></b
        >
        <span
          >{{ t("Tiempo", "Elapsed")
          }}<b>{{
            row.age < 0 ? windowText(row.age) : duration(row.age)
          }}</b></span
        >
        <span
          >{{ t("En 24 h", "In 24 h")
          }}<b>{{
            percent(row.age < 0 ? null : ratio(row.windowQty, row.need))
          }}</b></span
        >
        <span
          >{{ t("Mín. 24 h", "Min. 24 h")
          }}<b>{{
            percent(row.age < 0 || row.minDay < 0 ? null : row.minDay)
          }}</b></span
        >
        <span
          >{{ t("Acumulado", "Total")
          }}<b>{{ percent(ratio(row.units, row.need)) }}</b></span
        >
        <span
          >{{ t("USD por unidad", "USD per unit")
          }}<b>{{ price(row.cost, row.units) }}</b></span
        >
        <ChevronDown />
      </summary>
      <div class="saved-detail">
        <span
          >{{ t("Demanda", "Demand") }} <b>{{ row.need }}</b></span
        >
        <span
          >{{ t("Entregado en 24 h", "Delivered in 24 h") }}
          <b>{{ row.age < 0 ? "—" : row.windowQty }}</b></span
        >
        <span
          >{{ t("Total entregado", "Total delivered") }}
          <b>{{ row.units }}</b></span
        >
        <span
          >{{ t("Mínimo acumulado", "Lowest cumulative") }}
          <b>{{ percent(row.minTotal < 0 ? null : row.minTotal) }}</b></span
        >
        <span
          >{{ t("Ida y vuelta (km)", "Outbound and return (km)") }}
          <b>{{ amount(row.outbound) }} / {{ amount(row.back) }}</b></span
        >
        <span
          >{{
            t(
              "Entregas con acuse y pendientes",
              "Acknowledged and pending deliveries",
            )
          }}
          <b>{{ row.signed }} / {{ row.pending }}</b></span
        >
        <span
          >{{
            t(
              "Horas-persona en viaje, servicio y espera",
              "Person-hours traveling, serving and waiting",
            )
          }}
          <b
            >{{ amount(row.travel / hour) }} /
            {{ amount(row.service / hour) }} /
            {{ amount(row.waiting / hour) }}</b
          ></span
        >
        <button class="text" @click="persist(i)">
          <Trash2 />{{ t("Eliminar medición", "Remove snapshot") }}
        </button>
      </div>
    </details>
  </section>
</template>
<style scoped>
.outcome-board {
  margin: 20px 0 15px;
  border-block: 1px solid var(--line);
  padding: 18px 0;
  overflow-wrap: anywhere;
  color: var(--muted);
  font-size: 13px;
}
.head,
h3,
h4,
.sites li > div:not(:first-child) {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.head {
  justify-content: space-between;
}
h3,
h4,
strong,
b {
  margin: 0;
  color: var(--ink);
}
h3 {
  font-size: 16px;
}
h4 {
  font-size: 14px;
}
h3 svg,
h4 svg,
summary svg {
  color: var(--teal);
}
p {
  line-height: 1.55;
  font-size: 12px;
  margin-top: 9px;
}
select {
  width: auto;
  max-width: 100%;
  margin: 0;
  min-height: 39px;
  font-size: 14px;
}
.figures24 {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
  background: #eef8f4;
  border-radius: 10px;
  padding: 14px;
  margin-top: 12px;
}
.figures24 b {
  display: block;
  font:
    800 20px Manrope,
    sans-serif;
  color: var(--dark);
}
.sites {
  list-style: none;
  margin: 6px 0;
  padding: 0;
}
.sites li {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 20px;
  padding: 12px 5px;
  border-bottom: 1px solid var(--line);
}
small {
  display: block;
  margin-top: 4px;
  font-size: 12px;
  color: var(--muted);
  font-weight: 500;
}
.sites li > div:not(:first-child) {
  justify-content: space-between;
  gap: 4px;
}
.meter {
  flex-basis: 100%;
  height: 6px;
  border-radius: 8px;
  overflow: hidden;
  background: #e7efec;
}
.meter i {
  display: block;
  height: 100%;
  background: var(--teal);
}
.meter .day {
  background: #326b94;
}
.outcome-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 25px;
  border-block: 1px solid var(--line);
  padding: 17px 0;
  margin: 16px 0;
}
dl {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 8px 10px;
  margin: 14px 0;
}
dd {
  text-align: right;
  font-weight: 650;
  color: var(--ink);
  margin: 0;
}
[role="status"] {
  font-weight: 650;
  color: var(--teal);
}
.snapshot {
  border-top: 1px solid var(--line);
  margin-top: 12px;
  padding-top: 12px;
}
summary {
  display: grid;
  align-items: center;
  cursor: pointer;
  list-style: none;
  gap: 12px;
  grid-template-columns: minmax(0, 2fr) repeat(5, minmax(0, 1fr)) auto;
}
summary::-webkit-details-marker {
  display: none;
}
summary span b {
  display: block;
  margin-top: 4px;
}
summary:focus-visible {
  outline: 3px solid #2280bb;
  outline-offset: 2px;
}
.snapshot[open] summary svg {
  transform: rotate(180deg);
}
.saved-detail {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 14px;
  margin-top: 14px;
  background: #f3f7f7;
  padding: 13px;
  border-radius: 9px;
}
.saved-detail button {
  color: #9b3720;
  min-height: 34px;
  margin-left: auto;
}
@media (max-width: 850px) {
  .outcome-grid {
    grid-template-columns: 1fr;
    gap: 15px;
  }
  .outcome-grid > div + div {
    border-top: 1px solid var(--line);
    padding-top: 16px;
  }
  summary {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  summary > b {
    grid-column: span 2;
  }
  summary svg {
    grid-column: 3;
    grid-row: 1;
    justify-self: end;
  }
}
@media (max-width: 640px) {
  .figures24 {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .sites li {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 9px;
  }
  .sites li > div:first-child {
    grid-column: 1/-1;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  .sites small {
    margin: 0;
  }
  select,
  button.secondary {
    width: 100%;
    font-size: 16px;
  }
  .saved-detail {
    display: grid;
    gap: 8px;
  }
  .outcome-board {
    font-size: 12px;
  }
  .saved-detail button {
    margin: 0;
  }
  .saved-detail span {
    display: flex;
    gap: 8px;
    justify-content: space-between;
  }
  .saved-detail span b {
    flex: none;
  }
}
@media (max-width: 400px) {
  summary {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  summary > b {
    grid-column: 1;
  }
  summary svg {
    grid-column: 2;
  }
}
</style>
