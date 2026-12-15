<script setup lang="ts">
import { computed } from "vue";
import { ChartNoAxesCombined, ChevronDown } from "lucide-vue-next";
import type { Live } from "./live";
import { display, pct, type T } from "./scenario";
import { duration, iso, progress } from "./liveClock";
import { usd } from "./transport";
import Outcomes from "./Outcomes.vue";

const props = defineProps<{ s: Live; t: T; time: number }>();
const today = computed(() => iso(props.s.date, props.time));
const km = computed(() =>
  props.s.trips.reduce((sum, trip) => sum + progress(trip, props.time).km, 0),
);
const balance = computed(() => {
  const { s, t } = props;
  const rows = s.items.map((item) => ({
    name: display(item.name, t),
    unit: display(item.unit, t),
    need: 0,
    delivered: 0,
    stock: 0,
    expired: 0,
    moving: 0,
    lost: 0,
  }));
  let requested = 0,
    reached = 0,
    pending = 0;
  const details = s.bases.map((base) =>
    rows.map(({ name, unit }) => ({
      base: base.name,
      name,
      unit,
      onShelf: 0,
      expiredTrip: 0,
      outage: 0,
      rejected: 0,
    })),
  );
  for (const [id, base] of s.bases.entries()) {
    if (base.kind === "hub") {
      for (const lot of base.lots) {
        const column =
          lot.expires && lot.expires < today.value ? "expired" : "stock";
        rows[lot.item][column] += lot.qty;
        if (column === "expired") details[id][lot.item].onShelf += lot.qty;
      }
      // Older boards do not yet have per-hub write-offs.
      rows.forEach((row, i) => {
        const loss = s.care?.centers?.[id]?.loss?.[i] ?? 0;
        row.lost += loss;
        details[id][i].outage = loss;
      });
    } else {
      if (base.aid || base.need.some((n) => n > 0)) requested++;
      if (base.treated || base.served.some((n) => n > 0)) reached++;
      if (
        base.treated < base.aid ||
        base.need.some((n, i) => base.served[i] < n)
      )
        pending++;
      rows.forEach((row, i) => {
        row.need += base.need[i];
        row.delivered += base.served[i];
      });
    }
  }
  // Dispatch debits the origin immediately. At arrival, a transfer is already
  // in the receiving hub's stock. Only sites contribute to delivered units.
  let first = Infinity,
    cost = 0,
    delay = 0;
  const inbound = new Set<number>();
  for (const trip of s.trips) {
    const { to, item, qty } = trip.order;
    const transfer = s.bases[to].kind === "hub";
    cost += trip.cost;
    delay += trip.delay;
    if (!trip.done) {
      rows[item].moving += qty;
      if (transfer) inbound.add(to);
    } else {
      rows[item].lost += trip.lost;
      if (trip.lost > 0) {
        // Classify each lost unit once, even if an expired lot also met a blackout.
        const arrival = iso(s.date, trip.arrive);
        const expired = trip.lots.reduce(
          (n, l) => n + (l.expires && l.expires < arrival ? l.qty : 0),
          0,
        );
        const heatLoss =
          s.items[item].cold && transfer ? Math.max(0, trip.lost - expired) : 0;
        details[to][item].rejected += heatLoss;
        details[to][item].expiredTrip += trip.lost - heatLoss;
      }
      if (!transfer && qty > trip.lost) first = Math.min(first, trip.arrive);
    }
  }
  return {
    rows,
    losses: details
      .flat()
      .filter((d) => d.onShelf || d.expiredTrip || d.outage || d.rejected),
    requested,
    reached,
    pending,
    cost,
    delay,
    incoming: inbound.size,
    first: Number.isFinite(first) ? duration(first - 8 * 3600) : "—",
  };
});
const columns = computed(() => {
  const { t } = props;
  return [
    ["need", t("Necesidad", "Needed")],
    ["delivered", t("Entregado", "Delivered")],
    ["stock", t("En centros", "At hubs")],
    ["expired", t("Vencido", "Expired")],
    ["moving", t("En tránsito", "In transit")],
    ["lost", t("Pérdidas", "Lost")],
  ] as const;
});
</script>

<template>
  <details class="panel results">
    <summary>
      <span class="heading"
        ><ChartNoAxesCombined />{{ t("Resultados", "Results") }}<ChevronDown
      /></span>
      <span
        >{{ t("Recorrido", "Distance traveled")
        }}<b>{{ km.toFixed(1) }} km</b></span
      >
      <span
        >{{ t("Primera entrega", "First delivery")
        }}<b>{{ balance.first }}</b></span
      >
      <span
        >{{ t("Comunidades con ayuda", "Communities reached")
        }}<b>{{ balance.reached }} / {{ balance.requested }}</b></span
      >
      <span
        >{{ t("Costo de flota · USD", "Fleet cost · USD")
        }}<b>{{ usd(balance.cost) }}</b></span
      >
    </summary>
    <div class="breakdown">
      <p v-if="!s.trips.length" class="hint">
        {{
          t(
            "Envía el primer vehículo para medir recorridos y tiempos de entrega.",
            "Dispatch a vehicle to start tracking distances and delivery times.",
          )
        }}
      </p>
      <div class="outcomes">
        <span
          >{{
            t(
              "Comunidades con solicitudes pendientes",
              "Communities with open requests",
            )
          }}
          <b>{{ balance.pending }}</b></span
        >
        <span
          >{{ t("Centros a la espera de carga", "Hubs awaiting cargo") }}
          <b>{{ balance.incoming }}</b></span
        >
        <span
          >{{ t("Demora acumulada", "Total delays") }}
          <b>{{ duration(balance.delay) }}</b></span
        >
      </div>
      <table
        :aria-label="
          t(
            'Inventario y cobertura por recurso',
            'Stock and coverage by resource',
          )
        "
      >
        <thead>
          <tr>
            <th scope="col">{{ t("Recurso", "Item") }}</th>
            <th v-for="[key, label] in columns" :key="key" scope="col">
              {{ label }}
            </th>
            <th scope="col">{{ t("Cobertura", "Coverage") }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, i) in balance.rows" :key="i">
            <th scope="row">{{ row.name }} · {{ row.unit }}</th>
            <td
              v-for="[key, label] in columns"
              :key="key"
              :data-label="label"
              :class="{
                loss: (key === 'expired' || key === 'lost') && row[key] > 0,
              }"
            >
              {{ row[key] }}
            </td>
            <td :data-label="t('Cobertura', 'Coverage')" class="coverage">
              {{ row.need ? pct(row.delivered, row.need) + "%" : "—" }}
            </td>
          </tr>
        </tbody>
      </table>
      <section v-if="balance.losses.length" class="loss-details">
        <h3>
          {{
            t(
              "Caducidad y cadena de frío por destino",
              "Expiry and cold chain by destination",
            )
          }}
        </h3>
        <div v-for="(d, i) in balance.losses" :key="i" class="loss-line">
          <b>{{ d.base }} · {{ d.name }} ({{ d.unit }})</b>
          <span v-if="d.onShelf"
            >{{ t("Vencido en almacén", "Expired in storage") }}
            <b>{{ d.onShelf }}</b></span
          >
          <span v-if="d.expiredTrip"
            >{{ t("Vencido en ruta", "Expired in transit") }}
            <b>{{ d.expiredTrip }}</b></span
          >
          <span v-if="d.outage"
            >{{ t("Corte en almacén", "Storage outage") }}
            <b>{{ d.outage }}</b></span
          >
          <span v-if="d.rejected"
            >{{ t("Sin frío al llegar", "No cooling on arrival") }}
            <b>{{ d.rejected }}</b></span
          >
        </div>
        <p>
          {{
            t(
              "Vencido incluye las unidades caducadas que siguen en el almacén. Pérdidas suma las bajas por corte eléctrico y la carga perdida al llegar. Cada unidad figura en una sola categoría.",
              "Expired counts out-of-date units still in storage. Lost includes outage write-offs and cargo lost at arrival. Each unit counts once.",
            )
          }}
        </p>
      </section>
      <Outcomes :s="s" :t="t" :time="time" />
      <p>
        {{
          t(
            "La primera entrega mide el tiempo desde las 08:00 del primer día hasta que una comunidad recibe suministros vigentes. Los traslados entre centros se cuentan en tránsito hasta la recepción. El inventario en centros excluye los lotes vencidos.",
            "First delivery measures time from 08:00 on day one until a community receives unexpired goods. Transfers are in transit until received. Hub stock excludes expired batches.",
          )
        }}
      </p>
      <p>
        {{
          t(
            "Una comunidad cuenta como atendida al recibir suministros o primeros auxilios, aunque queden solicitudes pendientes. El costo incluye el regreso de cada vehículo.",
            "A community is reached when it receives supplies or first aid, even if requests remain open. Fleet cost includes every return trip.",
          )
        }}
      </p>
    </div>
  </details>
</template>

<style scoped>
.results {
  margin: 18px 0;
  font-variant-numeric: tabular-nums;
  color: var(--muted);
  font-size: 12px;
}
summary {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  padding: 16px 20px;
  align-items: center;
  gap: 12px;
  list-style: none;
  cursor: pointer;
}
summary::-webkit-details-marker {
  display: none;
}
summary:hover {
  background: #f8fbfa;
}
summary:focus-visible {
  outline: 3px solid #2280bb;
  outline-offset: -3px;
}
summary span {
  min-width: 0;
  font-weight: 600;
}
summary b {
  display: block;
  color: var(--ink);
  margin-top: 3px;
  overflow-wrap: anywhere;
  font:
    800 18px/1.3 Manrope,
    sans-serif;
  letter-spacing: -0.035em;
}
.heading {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--teal);
  font-size: 14px;
  font-weight: 700;
}
details[open] .heading svg:last-child {
  transform: rotate(180deg);
}
.breakdown {
  padding: 0 20px 16px;
  border-top: 1px solid var(--line);
}
.outcomes {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 24px;
  margin: 15px 0;
}
.outcomes b {
  color: var(--ink);
  margin-left: 4px;
}
table {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
  text-align: right;
  color: var(--ink);
}
th,
td {
  padding: 10px 8px;
  overflow-wrap: anywhere;
  border-bottom: 1px solid #e7eeee;
}
th:first-child {
  width: 22%;
  text-align: left;
}
thead {
  background: #f2f8f6;
  color: #435f63;
}
.coverage {
  font-weight: 700;
  color: var(--teal);
}
.loss {
  color: #ac372c;
  font-weight: 700;
}
.loss-details {
  margin: 14px 0;
  padding: 12px 14px;
  background: #fff6ea;
  color: #734021;
  border-radius: 10px;
  overflow-wrap: anywhere;
}
.loss-details h3 {
  font-size: 13px;
  margin: 0 0 5px;
}
.loss-line {
  display: flex;
  flex-wrap: wrap;
  gap: 5px 18px;
  padding: 7px 0;
}
.loss-line + .loss-line {
  border-top: 1px solid #eedeca;
}
.loss-line b:first-child {
  min-width: 0;
}
.loss-line span b {
  margin-left: 4px;
}
@media (max-width: 740px) {
  .loss-line > b {
    width: 100%;
  }
}
p {
  line-height: 1.5;
  margin-top: 9px;
}
.hint {
  color: var(--dark);
  font-weight: 600;
}
@media (max-width: 920px) {
  summary {
    grid-template-columns: repeat(4, minmax(0, 1fr));
    padding: 15px;
  }
  .heading {
    grid-column: 1/-1;
  }
  .heading svg:last-child {
    margin-left: auto;
  }
  .breakdown {
    padding: 0 15px 15px;
  }
  th,
  td {
    padding: 8px 4px;
  }
}
@media (max-width: 740px) {
  summary {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    font-size: 11px;
  }
  summary b {
    font-size: 16px;
  }
  thead {
    position: absolute;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    overflow: hidden;
  }
  table,
  tbody {
    display: block;
  }
  tbody tr {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 2px;
  }
  th:first-child {
    width: auto;
    grid-column: 1/-1;
    background: #f2f8f6;
    padding-left: 7px;
  }
  td {
    text-align: left;
    font-weight: 600;
    padding: 7px;
    border: none;
  }
  td::before {
    content: attr(data-label);
    display: block;
    color: var(--muted);
    font-weight: 500;
    font-size: 11px;
    margin-bottom: 3px;
  }
  .coverage {
    grid-column: 1/-1;
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 5px;
  }
}
</style>
