<script setup lang="ts">
import { computed } from "vue";
import { CalendarClock, UsersRound, ChevronDown } from "lucide-vue-next";
import { display, roles, service, dayLabel, sum, type T } from "./scenario";
import type { Snapshot } from "./api";
const props = defineProps<{ state: Snapshot; index: number; t: T }>();
const item = computed(() => props.state.config.supplies[props.index]);
const live = computed(() => props.state.resources[props.index]);
const stats = computed(() => props.state.availability[props.index]);
const unit = computed(() => display(item.value.unit, props.t));
const teams = computed(() =>
  props.state.config.teams.filter(
    (x) => x.active && x.role === item.value.role,
  ),
);
const undatedPick = computed(
  () =>
    sum(props.state.plans[props.index]) -
    sum(stats.value.picks.map((x) => x.amount)),
);
function status(day: string) {
  const { t, state } = props;
  const days = Math.round((Date.parse(day) - Date.parse(state.day)) / 86400000);
  if (days < 0) return t("Vencido", "Expired");
  if (days < state.config.shelf_days)
    return t("Fuera de margen", "Below margin");
  return days === 0
    ? t("Vence hoy", "Expires today")
    : days + " " + t("días", "days");
}
</script>
<template>
  <details
    v-if="service(item) || live.batches.length"
    class="audit"
    :key="index"
  >
    <summary>
      <template v-if="service(item)">
        <UsersRound /><b>{{ roles(t)[item.role!] }}</b>
        <span>{{ stats.people }} {{ t("personas", "people") }}</span>
        <span
          >{{ live.used_hours }} / {{ stats.hours }} h
          {{ t("asignadas", "assigned") }}</span
        >
        <strong v-if="!stats.people">{{
          t("Falta una brigada activa", "No active team")
        }}</strong>
      </template>
      <template v-else>
        <CalendarClock /><b
          >{{ t("Lotes", "Batches") }} · {{ live.stock }} {{ unit }}</b
        >
        <strong v-if="stats.expired" class="bad"
          >{{ stats.expired }} {{ t("vencidas", "expired") }}</strong
        >
        <strong v-if="stats.short_dated"
          >{{ stats.short_dated }}
          {{ t("fuera de margen", "below margin") }}</strong
        >
        <span v-if="stats.soon"
          >{{ stats.soon }}
          {{ t("vencen en 7 días o menos", "expire within 7 days") }}</span
        >
      </template>
      <ChevronDown class="chev" />
    </summary>
    <div v-if="service(item)" class="inside">
      <p>
        {{
          t(
            "Solo cuentan las brigadas activas de esta especialidad. Las horas disponibles se renuevan cada día simulado.",
            "Only active teams with this skill count. Available hours renew each simulated day.",
          )
        }}
      </p>
      <div v-for="team in teams" :key="team.name" class="pair">
        <b>{{ display(team.name, t) }}</b
        ><span>{{ team.people }} × {{ team.hours }} h</span>
      </div>
    </div>
    <div v-else class="inside">
      <p>
        {{
          t(
            "Se usa primero lo que vence antes. Vigencia mínima en días",
            "Earliest eligible expiration first. Minimum remaining days",
          )
        }}
        · {{ state.config.shelf_days }}
      </p>
      <div class="batch">
        <b>{{ t("Caducidad", "Expiry") }}</b
        ><b>{{ t("Saldo", "Stock") }}</b
        ><b>{{ t("Salida", "Pick") }}</b>
      </div>
      <div class="batch" v-for="b in live.batches" :key="b.expires">
        <span
          >{{ dayLabel(b.expires, t)
          }}<small>{{ status(b.expires) }}</small></span
        >
        <span>{{ b.amount }}</span>
        <b>{{
          stats.picks.find((x) => x.expires === b.expires)?.amount ?? 0
        }}</b>
      </div>
      <div v-if="stats.undated" class="batch">
        <span>{{ t("Sin caducidad", "No expiry") }}</span
        ><span>{{ stats.undated }}</span
        ><b>{{ undatedPick }}</b>
      </div>
    </div>
  </details>
</template>
<style scoped>
.audit {
  border-radius: 10px;
  background: #f2f7f6;
  color: #345059;
  overflow-wrap: anywhere;
  font-size: 12px;
  margin: 12px 0;
}
summary,
.pair {
  display: flex;
  align-items: center;
  gap: 8px 13px;
  flex-wrap: wrap;
}
summary {
  list-style: none;
  padding: 11px 13px;
  cursor: pointer;
}
summary::-webkit-details-marker {
  display: none;
}
summary:hover {
  color: var(--teal);
}
summary b,
summary svg {
  color: var(--teal);
}
.chev {
  margin-left: auto;
}
[open] .chev {
  transform: rotate(180deg);
}
strong {
  font-weight: 650;
  color: #865311;
  background: #ffedce;
  border-radius: 6px;
  padding: 4px 7px;
}
.bad {
  color: #932a20;
  background: #ffe6e2;
}
.inside {
  padding: 3px 14px 12px;
}
p {
  line-height: 1.5;
  margin-bottom: 9px;
}
.batch,
.pair {
  border-top: 1px solid #dbe7e5;
  padding: 8px 0;
}
.pair {
  justify-content: space-between;
}
.batch {
  display: grid;
  grid-template-columns: 1fr 24% 24%;
  align-items: center;
}
.batch > * + * {
  text-align: right;
}
.batch b:last-child {
  color: var(--dark);
}
small {
  display: block;
  font-size: 11px;
  color: var(--muted);
  margin-top: 3px;
}
</style>
