<script setup lang="ts">
import { Warehouse } from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import { computed } from "vue";
import { cities, usd, duration, totalCost, reason, modes } from "./transport";
import { display, service, type T } from "./scenario";
import type { Snapshot } from "./api";
const props = defineProps<{ state: Snapshot; index: number; t: T }>();
const net = computed(() => props.state.config.network!);
const legs = computed(() => props.state.manifests[props.index]);
const rows = computed(() =>
  props.state.quotes[props.index].map((q, i) => {
    const r = net.value.routes[i],
      v = r.vehicle,
      l = legs.value.find((x) => x.site === i);
    const mode = v === null ? undefined : net.value.fleet[v].mode;
    const text =
      v === null || !mode
        ? ""
        : display(props.state.config.vehicles[v].name, props.t) +
          " · " +
          modes(props.t)[mode];
    return { q, l, city: cities[r.place], text, mode };
  }),
);
</script>
<template>
  <div v-if="net && !service(state.config.supplies[index])" class="triptable">
    <div class="line">
      <b><Warehouse /> {{ cities[net.origin].name }}</b
      ><strong>{{ usd(totalCost(legs)) }}</strong>
    </div>
    <div
      class="routeItem"
      v-for="({ q, l, city, text, mode }, i) in rows"
      :key="i"
    >
      <span
        ><b>{{ i + 1 }} · {{ city.name }}</b> {{ q.km }} km<small v-if="mode"
          ><component :is="vehicleIcon(mode)" /> {{ text }}</small
        ></span
      ><span v-if="l"
        ><b>{{ usd(l.cents) }}</b
        ><small
          >{{ duration(l.minutes) }} · {{ l.trips }}
          {{ t("viaje(s)", "trip(s)") }}</small
        ></span
      ><small v-else>{{
        q.blocked
          ? reason(q.blocked, t)
          : q.trip_cents > net.budget_usd * 100 - state.chain.spent
            ? t("Sin presupuesto", "Over budget")
            : t("Sin carga", "No load")
      }}</small>
    </div>
    <p>
      {{
        t(
          "Kilómetros de ida y tiempo estimado hasta la última entrega. Tarifas de ida y vuelta en USD.",
          "One-way distance and estimated time to final delivery. Round-trip rates in USD.",
        )
      }}
    </p>
  </div>
</template>
<style scoped>
.triptable svg {
  width: 16px;
  height: 16px;
  vertical-align: middle;
  color: var(--dark);
  margin-right: 3px;
}
.triptable {
  margin: 13px 0;
  font-size: 12px;
  overflow-wrap: anywhere;
}
.line {
  gap: 6px;
  padding: 10px;
  background: #eaf3f5;
  border-radius: 8px;
  color: #21525b;
}
.routeItem {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  border-bottom: 1px solid var(--line);
  padding: 10px 3px;
}
.routeItem > *:last-child {
  text-align: right;
}
small {
  display: block;
  margin-top: 3px;
  color: var(--muted);
  font-size: 11px;
}
p {
  margin: 10px 0 0;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.45;
}
</style>
