<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ArrowRight, ChartNoAxesCombined, CircleAlert } from "lucide-vue-next";
import RouteTable from "./RouteTable.vue";
import Availability from "./Availability.vue";
import { display, service, limits, sum, pct, type T } from "./scenario";
import type { Snapshot } from "./api";
const props = defineProps<{ t: T; preview: Snapshot }>();
const selected = ref(0);
watch(
  () => props.preview,
  (value) => {
    if (!value.resources[selected.value]) selected.value = 0;
  },
);
const result = computed(() => {
  const s = props.preview,
    i = selected.value;
  const r = s.resources[i],
    plan = s.plans[i],
    unit = display(s.config.supplies[i].unit, props.t);
  const sent = sum(plan),
    received = sum(r.received),
    need = sum(r.need);
  return {
    human: service(s.config.supplies[i]),
    sent,
    unit,
    need,
    received,
    bound: limits(s, i, props.t),
    rows: s.config.communities.map((c, j) => ({
      name: c.name,
      closed: !c.accessible,
      amount: plan[j],
      before: pct(r.received[j], r.need[j]),
      after: pct(r.received[j] + plan[j], r.need[j]),
      demand: r.need[j],
    })),
  };
});
const num = (n: number) => n.toLocaleString(props.t("es-PA", "en-US"));
</script>
<template>
  <div class="forecast">
    <h2>
      <ChartNoAxesCombined />{{
        result.human
          ? t("Apoyo de hoy", "Today’s support")
          : t("Primer envío", "First dispatch")
      }}
    </h2>
    <select
      v-model="selected"
      :aria-label="t('Recurso para simular', 'Preview resource')"
    >
      <option v-for="(s, i) in preview.config.supplies" :key="i" :value="i">
        {{ display(s.name, t) }}
      </option>
    </select>
    <Availability :state="preview" :t="t" :index="selected" />
    <div class="outcome">
      <div>
        <small>{{
          result.human ? t("A asignar", "To assign") : t("A enviar", "To send")
        }}</small><strong>{{ num(result.sent) }} {{ result.unit }}</strong>
      </div>
      <div>
        <small>{{
          t("Cobertura prevista", "Projected coverage")
        }}</small><strong
          >{{ pct(result.received, result.need) }}% <ArrowRight />
          {{ pct(result.received + result.sent, result.need) }}%</strong
        >
      </div>
    </div>
    <div v-for="row in result.rows" :key="row.name" class="share">
      <div class="line">
        <b>{{ row.name }}</b><span>{{
          row.closed
            ? t("Sin acceso", "Blocked")
            : row.demand
              ? "+" + num(row.amount) + " " + result.unit
              : t("Sin demanda", "No demand")
        }}</span
        ><b>{{ row.after }}%</b>
      </div>
      <div class="bar">
        <div :style="{ width: row.before + '%' }" />
        <em :style="{ width: row.after - row.before + '%' }" />
      </div>
    </div>
    <div class="limits">
      <div class="line">
        <b>{{
          result.human
            ? t("Límites de atención", "Support limits")
            : t("Límites por envío", "Dispatch limits")
        }}</b><b>{{ result.unit }}</b>
      </div>
      <div
        v-for="c in result.bound.caps"
        :key="c.name"
        class="line"
        :class="{ binding: c.value === result.bound.min }"
      >
        <span>{{ c.name }}</span><b>{{ num(c.value) }}</b>
      </div>
    </div>
    <RouteTable :state="preview" :index="selected" :t="t" />
    <p v-if="result.bound.held">
      {{ t("En reserva", "Held back") }} · {{ num(result.bound.held) }}
      {{ result.unit }}
    </p>
    <p v-if="!result.sent && result.received < result.need" class="blocked">
      <CircleAlert />
      {{
        result.human
          ? t(
              "Revisa que haya horas, brigadas de esta especialidad y comunidades accesibles.",
              "Check available hours, matching teams and accessible communities.",
            )
          : t(
              "Revisa los límites en cero para habilitar el envío.",
              "Check the zero limits to enable dispatch.",
            )
      }}
    </p>
  </div>
</template>
<style scoped>
.forecast {
  overflow-wrap: anywhere;
}
select {
  margin: 16px 0 12px;
  font-size: 14px;
}
.outcome,
.line {
  gap: 10px;
  font-variant-numeric: tabular-nums;
}
.outcome {
  display: flex;
  justify-content: space-between;
  background: #e8f6f0;
  color: var(--dark);
  padding: 14px;
  border-radius: 10px;
  margin-bottom: 17px;
}
.outcome small {
  display: block;
  margin-bottom: 4px;
}
strong {
  font:
    800 21px Manrope,
    sans-serif;
  display: flex;
  gap: 4px;
  align-items: center;
  letter-spacing: -0.04em;
}
.outcome > div + div {
  flex-shrink: 0;
}
.share,
.limits,
p {
  font-size: 13px;
}
.share {
  margin-bottom: 13px;
}
.line span {
  color: var(--muted);
}
.share span {
  margin-left: auto;
}
.share .line b:last-child {
  min-width: 38px;
  text-align: right;
  color: var(--teal);
}
.limits {
  border-top: 1px solid var(--line);
  margin-top: 19px;
  padding-top: 10px;
}
.limits .line {
  padding: 6px 8px;
  border-radius: 6px;
}
.limits .binding,
.binding span {
  background: #fff3df;
  color: #81511b;
  font-weight: 650;
}
p {
  margin-top: 10px;
  color: var(--muted);
}
p.blocked {
  color: #923829;
  display: flex;
  gap: 6px;
}
@media (max-width: 420px) {
  strong {
    font-size: 17px;
  }
  .outcome {
    padding: 12px 8px;
  }
  .share,
  .limits {
    font-size: 12px;
  }
}
</style>
