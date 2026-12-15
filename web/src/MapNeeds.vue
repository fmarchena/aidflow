<script setup lang="ts">
import { ref, computed, watch } from "vue";
import {
  HeartPulse,
  Pencil,
  Ambulance,
  House,
  Send,
  Check,
  X,
  Snowflake,
  ArrowRight,
} from "lucide-vue-next";
import { type NeedLine, unitFor } from "./mapDemand";
import type { Command, Live, Mission, Advice } from "./live";
import type { T } from "./scenario";
import { problem } from "./liveClock";
const props = defineProps<{
  lines: NeedLine[];
  lens: NeedLine["key"] | "all";
  base: number;
  s: Live;
  t: T;
  locked: boolean;
  send: (cmd: Command) => Promise<boolean>;
  advise: (order: Mission) => Promise<Advice>;
  available: (base: number, item: number) => number;
  issue: string;
}>();
const { t } = props;
const emit = defineEmits<{ apply: [order: Mission]; care: []; saved: [] }>();
const editing = ref<NeedLine>();
const qty = ref(0);
const pending = ref<NeedLine["key"]>();
const notice = ref("");
const rows = computed(() =>
  props.lines
    .filter((l) => l.key !== "displaced" && l.key !== "patients")
    .sort(
      (a, b) => Number(b.key === props.lens) - Number(a.key === props.lens),
    ),
);
const care = computed(() =>
  props.lines.filter((l) => l.key === "displaced" || l.key === "patients"),
);
const busy = computed(() => props.locked || pending.value != null);
function edit(line: NeedLine) {
  editing.value = line;
  qty.value = line.goal;
  notice.value = "";
}
async function save(l: NeedLine) {
  if (
    busy.value ||
    !editing.value ||
    l.goal !== editing.value.goal ||
    !Number.isInteger(qty.value) ||
    qty.value < l.received + l.inbound ||
    qty.value > 100000 ||
    qty.value === l.goal
  )
    return;
  const item = typeof l.key === "number" ? l.key : 0;
  const site = props.s.bases[props.base];
  const ok = await props.send({
    type: "set_need",
    base: props.base,
    item,
    qty: l.key === "aid" ? site.need[item] : qty.value,
    aid: l.key === "aid" ? qty.value : site.aid,
  });
  if (ok) {
    editing.value = undefined;
    emit("saved");
  }
}
// The planner validates route, duty, stock and access. Its proposal still
// requires an explicit dispatch. No trip is created by clicking the map.
async function plan(l: NeedLine) {
  if (busy.value || !l.missing) return;
  const item = typeof l.key === "number" ? l.key : 0;
  const { s, base } = props;
  const responder = l.key === "aid";
  const qty = responder
    ? 0
    : Math.min(
        l.missing,
        Math.max(
          0,
          ...s.fleet.map((v, i) => {
            const origin = s.bases[v.base],
              dest = s.bases[base],
              p = s.items[item];
            if (
              (s.machines?.[i]?.ready ?? 0) > s.elapsed ||
              s.trips.some(
                (j) => j.order.vehicle === i && j.back > s.elapsed,
              ) ||
              (p.cold && !v.cold) ||
              (v.kind === "boat" && !(origin.dock && dest.dock)) ||
              ((v.kind === "plane" || v.kind === "small_plane") &&
                !(origin.strip && dest.strip)) ||
              (["truck", "car", "ambulance"].includes(v.kind) &&
                (origin.blocked || dest.blocked))
            )
              return 0;
            return Math.min(
              props.available(v.base, item),
              Math.floor((v.kg * 1000) / p.grams),
            );
          }),
        ),
      );
  if (!responder && !qty) {
    notice.value = t(
      "Sin existencias o transporte compatible. Revisa la flota y el inventario.",
      "No stock or compatible transport. Check the fleet and inventory.",
    );
    return;
  }
  notice.value = "";
  pending.value = l.key;
  try {
    const result = await props.advise({
      from: 0,
      to: base,
      item,
      qty,
      medic: responder ? 0 : null,
      vehicle: 0,
      driver: 0,
    });
    const best = result.options.find((x) => x.order.to === base);
    if (best) emit("apply", best.order);
    else
      notice.value =
        t(
          "Sin viaje viable para esta cantidad. Prueba un envío parcial o ajusta el equipo.",
          "No trip available for this amount. Try a partial shipment or adjust the team.",
        ) +
        " " +
        problem(result.reasons[0], t);
  } catch {
    notice.value = problem("offline", t);
  } finally {
    pending.value = undefined;
  }
}
const pct = (n: number, l: NeedLine) =>
  l.goal ? Math.min(100, (n * 100) / l.goal) + "%" : "0%";
watch(
  () => props.base,
  () => {
    editing.value = undefined;
    notice.value = "";
  },
);
</script>
<template>
  <section
    class="need-list"
    :class="{ careFirst: lens === 'patients' || lens === 'displaced' }"
  >
    <div class="guide">
      <span>{{ t("Demanda sin asignar", "Unassigned needs") }}</span>
      <small>{{
        t(
          "Pulsa una cifra para ajustar el total.",
          "Select an amount to edit the target.",
        )
      }}</small>
    </div>
    <div v-for="l in rows" :key="l.key" class="need-row" :data-need="l.key">
      <div class="line">
        <strong
          ><HeartPulse v-if="l.key === 'aid'" />{{ l.name
          }}<Snowflake
            v-if="typeof l.key === 'number' && s.items[l.key].cold"
            :aria-label="t('Frío', 'Cold')"
        /></strong>
        <button
          type="button"
          class="need-edit"
          :aria-label="
            t('Editar demanda de ', 'Edit need for ') +
            l.name +
            ' · ' +
            l.missing +
            ' ' +
            unitFor(l)
          "
          :disabled="busy"
          @click="edit(l)"
        >
          {{ l.missing }} {{ unitFor(l) }} <Pencil />
        </button>
      </div>
      <div v-if="l.goal" class="progress" aria-hidden="true">
        <i :style="{ width: pct(l.received, l) }"></i
        ><i :style="{ width: pct(l.inbound, l) }"></i>
      </div>
      <div class="line">
        <small
          >{{ t("Atendido", "Filled") }} {{ l.received }} / {{ l.goal
          }}<span v-if="l.inbound">
            · {{ l.inbound }} {{ t("en ruta", "in transit") }}</span
          ></small
        >
        <button
          v-if="l.missing"
          type="button"
          class="need-plan"
          :disabled="busy || !!editing"
          @click="plan(l)"
          :aria-label="t('Preparar envío de ', 'Plan shipment of ') + l.name"
        >
          <Send />{{
            pending === l.key
              ? t("Calculando…", "Planning…")
              : t("Preparar", "Plan")
          }}
        </button>
        <span v-else-if="l.goal && !l.inbound" class="fulfilled"
          ><Check />{{ t("Cubierto", "Filled") }}</span
        >
      </div>
      <form
        class="target"
        v-if="editing?.key === l.key"
        @submit.prevent="save(l)"
      >
        <label
          >{{ t("Total solicitado", "Target total") }} · {{ l.unit }}
          <input
            required
            name="target"
            type="number"
            inputmode="numeric"
            v-model.number="qty"
            :min="l.received + l.inbound"
            max="100000"
            step="1"
            :disabled="busy"
          />
        </label>
        <button
          type="submit"
          :disabled="
            busy ||
            editing.goal !== l.goal ||
            qty === l.goal ||
            qty < l.received + l.inbound
          "
          class="primary"
        >
          <Check />{{ t("Guardar", "Save") }}
        </button>
        <button
          type="button"
          :aria-label="t('Cancelar', 'Cancel')"
          @click="editing = undefined"
          :disabled="busy"
        >
          <X />
        </button>
        <small v-if="editing.goal !== l.goal" role="alert">{{
          t(
            "La demanda cambió. Pulsa de nuevo la cifra para actualizar.",
            "Demand changed. Select the amount again to refresh.",
          )
        }}</small>
        <small v-else
          >{{
            t(
              "Mínimo con lo atendido y en ruta",
              "Minimum with fulfilled and inbound quantities",
            )
          }}
          · {{ l.received + l.inbound }}</small
        >
        <small role="alert" v-if="issue">{{ issue }}</small>
      </form>
    </div>
    <div class="need-row care" v-if="care.length">
      <div class="line" v-for="l in care" :key="l.key">
        <strong
          ><Ambulance v-if="l.key === 'patients'" /><House v-else />{{
            l.name
          }}</strong
        ><span
          >{{ l.missing }} {{ unitFor(l) }}
          <small v-if="l.inbound"
            >· {{ l.inbound }} {{ t("en ruta", "in transit") }}</small
          ></span
        >
      </div>
      <button type="button" @click="emit('care')" class="care-open">
        {{ t("Gestionar traslados y refugio", "Manage transfers and shelter")
        }}<ArrowRight />
      </button>
    </div>
    <p role="alert" v-if="notice">{{ notice }}</p>
  </section>
</template>
<style scoped>
.careFirst {
  display: flex;
  flex-direction: column;
}
.careFirst .guide {
  order: -2;
}
.careFirst .care {
  order: -1;
}
.need-list {
  font-size: 12px;
  line-height: 1.4;
  overflow-wrap: anywhere;
  min-width: 0;
}
.guide {
  display: grid;
  gap: 2px;
  padding-bottom: 8px;
  color: var(--dark);
  font-weight: 700;
}
small {
  font-size: 12px;
  color: #476169;
  font-weight: 500;
}
.need-row {
  padding: 9px 0 6px;
  border-top: 1px solid var(--line);
}
.line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  flex-wrap: wrap;
}
.line strong,
.fulfilled,
.line span {
  display: inline-flex;
  gap: 5px;
  align-items: center;
  flex-wrap: wrap;
}
.line strong {
  font-size: 13px;
}
.line svg,
.target svg,
button svg {
  width: 15px;
  height: 15px;
}
.line strong svg {
  color: #a13434;
}
.line strong .lucide-snowflake {
  color: #166494;
}
.line small span {
  font-weight: 700;
  color: #165d91;
}
.need-edit,
.care-open,
.need-plan {
  color: var(--dark);
  gap: 6px;
  padding: 6px 8px;
  border-radius: 7px;
  min-height: 33px;
}
.need-edit,
.care-open {
  background: var(--pale);
}
.need-plan:hover,
.care-open:hover,
.need-edit:hover {
  background: #c7ecdf;
}
.care {
  display: grid;
  gap: 10px;
  padding-bottom: 2px;
}
.fulfilled {
  font-weight: 650;
  color: #00594b;
}
.progress {
  margin: 5px 0;
  display: flex;
  overflow: hidden;
  background: #e8eef0;
  height: 5px;
  border-radius: 5px;
}
.progress i {
  height: 100%;
  background: var(--teal);
}
.progress i + i {
  background: #2679af;
}
.target {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  align-items: end;
  gap: 6px;
  padding: 11px 8px;
  background: #f4f9f8;
  border-radius: 10px;
  margin: 5px 0;
}
.target label {
  margin: 0;
  font-size: 12px;
  font-weight: 650;
  min-width: 0;
}
.target input {
  margin-top: 6px;
  min-width: 0;
  min-height: 38px;
  height: 38px;
  font-size: 16px;
  padding: 5px 8px;
}
.target button {
  min-height: 38px;
  min-width: 32px;
  padding: 5px 7px;
  font-size: 12px;
}
.target small {
  grid-column: 1/-1;
}
[role="alert"] {
  color: #a13a32;
}
@media (prefers-reduced-motion: no-preference) {
  .progress i {
    transition: width 0.2s cubic-bezier(0.23, 1, 0.32, 1);
  }
  .target {
    transition:
      opacity 0.16s ease-out,
      transform 0.16s cubic-bezier(0.23, 1, 0.32, 1);
  }
  @starting-style {
    .target {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
}
</style>
