<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Warehouse, PackageSearch, Timer, ChevronRight } from "lucide-vue-next";
import type { Command, Live, Lot } from "./live";
import { display, type T } from "./scenario";
import { duration, iso } from "./liveClock";

const props = defineProps<{
  s: Live;
  t: T;
  time: number;
  busy: boolean;
  send: (cmd: Command) => Promise<boolean>;
}>();
const { t } = props;
const selected = ref(-1);
const lotId = ref("");
const minutes = ref(5);
const slots = ref(0);
const hold = ref(0);
const saving = ref(false);
const notice = ref("");
const locked = computed(() => props.busy || saving.value);
const now = computed(() => Math.floor(props.time));
const today = computed(() => iso(props.s.date, now.value));
const hubs = computed(() =>
  props.s.bases.flatMap((base, id) => {
    if (base.kind !== "hub") return [];
    const bay = base.bay ?? { minutes: 5, slots: 0, held: [] };
    const trips = props.s.trips.filter((j) => j.order.from === id);
    const pending = trips
      .filter((j) => j.depart > now.value)
      .sort((a, b) => a.depart - b.depart);
    const waiting = pending.filter(
      (j) => now.value < j.start + (j.queue ?? 0),
    ).length;
    // Count only elapsed waiting, never future reservations or loading time.
    const waited = trips.reduce(
      (sum, j) =>
        sum + Math.min(j.queue ?? 0, Math.max(0, now.value - j.start)),
      0,
    );
    return [{ base, id, bay, pending, waiting, waited }];
  }),
);
const hub = computed(
  () => hubs.value.find((h) => h.id === selected.value) ?? hubs.value[0],
);
const lotKey = (lot: Lot) => lot.item + "/" + (lot.expires ?? "");
const lots = computed(() => {
  const h = hub.value;
  if (!h) return [];
  return h.base.lots
    .filter((l) => l.qty > 0)
    .map((l) => {
      const item = props.s.items[l.item];
      const id = lotKey(l);
      const held = h.bay.held.find((other) => lotKey(other) === id)?.qty ?? 0;
      return {
        ...l,
        id,
        held,
        name: display(item.name, t),
        unit: display(item.unit, t),
        expired: !!l.expires && l.expires < today.value,
      };
    });
});
const lot = computed(
  () => lots.value.find((l) => l.id === lotId.value) ?? lots.value[0],
);
watch(
  [
    () => hub.value?.id,
    () => hub.value?.bay.minutes,
    () => hub.value?.bay.slots,
  ],
  ([id, m, n], [old]) => {
    if (id !== old) lotId.value = "";
    minutes.value = m ?? 5;
    slots.value = n ?? 0;
    notice.value = "";
  },
  { immediate: true },
);
watch(
  [() => hub.value?.id, () => lot.value?.id, () => lot.value?.held],
  () => {
    hold.value = lot.value?.held ?? 0;
    notice.value = "";
  },
  { immediate: true },
);
watch([minutes, slots, hold], () => {
  notice.value = "";
});
const within = (n: number, from: number, to: number) =>
  Number.isInteger(n) && n >= from && n <= to;
const capacityValid = computed(
  () => within(minutes.value, 1, 180) && within(slots.value, 0, 12),
);
const holdValid = computed(
  () => !!lot.value && within(hold.value, 0, lot.value.qty),
);
async function save(cmd: Command, message: string) {
  if (locked.value) return;
  saving.value = true;
  notice.value = "";
  try {
    if (await props.send(cmd)) notice.value = message;
  } finally {
    saving.value = false;
  }
}
function configure() {
  const h = hub.value;
  if (!h || !capacityValid.value) return;
  save(
    { type: "bay", base: h.id, slots: slots.value, minutes: minutes.value },
    t(
      "Turno actualizado para las próximas salidas.",
      "Loading settings updated for new departures.",
    ),
  );
}
function inspect(qty: number) {
  const h = hub.value,
    l = lot.value;
  if (!h || !l || !within(qty, 0, l.qty) || qty === l.held) return;
  save(
    { type: "inspect", base: h.id, item: l.item, expires: l.expires, qty },
    qty
      ? t("Cantidad en revisión actualizada.", "Inspection hold updated.")
      : t("Lote liberado.", "Batch released."),
  );
}
</script>
<template>
  <section v-if="hub" class="loading-bay panel" aria-labelledby="bay-heading">
    <div>
      <h2 id="bay-heading">
        <Warehouse />{{ t("Carga e inspección", "Loading and inspection") }}
      </h2>
      <div class="hubs">
        <button
          v-for="h in hubs"
          :key="h.id"
          :data-base="h.id"
          class="bay-pick"
          type="button"
          :disabled="saving"
          :aria-pressed="hub.id === h.id"
          @click="selected = h.id"
        >
          <strong>{{ h.base.name }}</strong>
          <span
            >{{ h.bay.minutes }} min ·
            {{
              h.bay.slots
                ? t("Puestos", "Bays") + " " + h.bay.slots
                : t("Sin límite", "Unlimited")
            }}</span
          >
          <span
            >{{ t("En carga", "Loading") }}
            <b>{{ h.pending.length - h.waiting }}</b> ·
            <b :class="{ warn: h.waiting }"
              >{{ t("En espera", "Waiting") }} {{ h.waiting }}</b
            ></span
          >
          <span
            >{{ t("Espera acumulada", "Total wait") }}
            <b>{{ duration(h.waited) }}</b><template v-if="h.bay.held.length">
              ·
              <b class="warn"
                >{{ t("Lotes en revisión", "Batches on hold") }}
                {{ h.bay.held.length }}</b
              ></template
            ></span
          >
          <ChevronRight />
        </button>
      </div>
    </div>
    <div class="bay-settings">
      <form @submit.prevent="configure">
        <h3>
          <Timer />{{ t("Turno de carga", "Loading shift") }} ·
          {{ hub.base.name }}
        </h3>
        <div class="fields">
          <label
            >{{ t("Minutos por tanda", "Minutes per batch") }}
            <input
              type="number"
              name="bay-minutes"
              min="1"
              max="180"
              v-model.number="minutes"
              required
              :disabled="saving"
            />
          </label>
          <label
            >{{ t("Vehículos simultáneos", "Concurrent vehicles") }}
            <input
              type="number"
              name="bay-slots"
              min="0"
              max="12"
              v-model.number="slots"
              required
              :disabled="saving"
            />
          </label>
          <button
            class="primary bay-save"
            :disabled="
              locked ||
              !capacityValid ||
              (minutes === hub.bay.minutes && slots === hub.bay.slots)
            "
          >
            {{ t("Guardar turno", "Save shift") }}
          </button>
        </div>
        <p :class="{ warn: !capacityValid }">
          {{
            capacityValid
              ? t(
                  "Con un puesto y tandas de 15 min, el segundo vehículo espera 15 min. Cero puestos permite cargar sin límite. Los turnos reservados se mantienen.",
                  "With one bay and 15-minute loads, the second vehicle waits 15 minutes. Zero allows unlimited loading. Existing bookings stay in place.",
                )
              : t(
                  "Usa de 1 a 180 minutos y de 0 a 12 vehículos.",
                  "Enter 1–180 minutes and 0–12 vehicles.",
                )
          }}
        </p>
        <div v-if="hub.pending.length" class="queue">
          <div v-for="j in hub.pending" :key="j.order.vehicle">
            <strong>{{ display(s.fleet[j.order.vehicle].name, t) }}</strong>
            <span v-if="time < j.start + (j.queue ?? 0)" class="warn"
              >{{ t("Carga en", "Loads in") }}
              {{ duration(j.start + (j.queue ?? 0) - time) }}</span
            >
            <span v-else
              >{{ t("Sale en", "Departs in") }}
              {{ duration(j.depart - time) }}</span
            >
          </div>
        </div>
      </form>
      <form @submit.prevent="inspect(hold)">
        <h3>
          <PackageSearch />{{ t("Inspección de lotes", "Batch inspection") }}
        </h3>
        <template v-if="lot">
          <div class="fields inspect">
            <label
              >{{ t("Producto y caducidad", "Item and expiry") }}
              <select
                name="bay-lot"
                :value="lot.id"
                :disabled="saving"
                @change="lotId = ($event.target as HTMLSelectElement).value"
              >
                <option v-for="l in lots" :key="l.id" :value="l.id">
                  {{ l.name }} ·
                  {{ l.expires ?? t("Sin caducidad", "No expiry") }}
                  {{
                    l.held
                      ? " · " + t("En revisión", "On hold") + " " + l.held
                      : ""
                  }}
                </option>
              </select>
            </label>
            <label
              >{{ t("Total a retener", "Total to hold") }}
              <input
                type="number"
                name="bay-qty"
                v-model.number="hold"
                min="0"
                :max="lot.qty"
                required
                :disabled="saving"
              />
            </label>
            <button
              class="primary bay-hold"
              :disabled="locked || !holdValid || hold === lot.held"
            >
              {{ t("Aplicar", "Apply") }}
            </button>
            <button
              type="button"
              class="secondary bay-release"
              :disabled="locked || !lot.held"
              @click="inspect(0)"
            >
              {{ t("Liberar todo", "Release all") }}
            </button>
          </div>
          <div class="totals">
            <span
              >{{ t("En almacén", "On hand") }}
              <b>{{ lot.qty }} {{ lot.unit }}</b></span
            >
            <span :class="{ warn: lot.held }"
              >{{ t("En revisión", "On hold") }} <b>{{ lot.held }}</b></span
            >
            <span v-if="lot.expired" class="warn">{{
              t("Lote vencido", "Expired batch")
            }}</span>
            <span v-else
              >{{ t("Sin retener", "Unheld") }}
              <b>{{ lot.qty - lot.held }}</b></span
            >
          </div>
          <p v-if="!holdValid" class="warn">
            {{
              t("Indica un entero entre 0 y", "Enter a whole number from 0 to")
            }}
            {{ lot.qty }}.
          </p>
          <p v-else>
            {{
              t(
                "La cantidad en revisión sigue en el almacén y queda fuera de los despachos. Escribe el total que debe quedar retenido, o 0 para liberarlo.",
                "Held stock stays in storage and cannot ship. Enter the total to keep on hold, or 0 to release it.",
              )
            }}
          </p>
        </template>
        <p v-else>
          {{
            t(
              "Este centro no tiene lotes para revisar.",
              "There are no batches to inspect at this hub.",
            )
          }}
        </p>
      </form>
      <strong v-if="notice" role="status">{{ notice }}</strong>
    </div>
  </section>
</template>
<style scoped>
.loading-bay {
  margin: 18px 0;
  display: grid;
  grid-template-columns: minmax(268px, 1fr) minmax(0, 2.6fr);
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}
.loading-bay > div:first-child {
  border-right: 1px solid var(--line);
}
h2 {
  padding: 18px;
  font-size: 17px;
}
.hubs {
  overflow: auto;
  max-height: 450px;
  scrollbar-width: thin;
}
.bay-pick {
  display: grid;
  width: 100%;
  text-align: left;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 3px 6px;
  padding: 11px 13px;
  border-top: 1px solid var(--line);
  border-left: 4px solid transparent;
}
.bay-pick > * {
  grid-column: 1;
}
.bay-pick svg {
  grid-column: 2;
  grid-row: 1/5;
  color: var(--teal);
}
.bay-pick:focus-visible {
  outline-offset: -3px;
}
.bay-pick:enabled:hover,
.bay-pick[aria-pressed="true"] {
  background: #e9f6f0;
  border-left-color: var(--teal);
  color: var(--dark);
}
.bay-pick span,
p {
  color: var(--muted);
  font-size: 12px;
  font-weight: 500;
  line-height: 1.45;
}
.bay-pick b {
  color: var(--ink);
}
.bay-settings {
  padding: 19px;
  min-width: 0;
}
form {
  padding: 0;
}
p {
  margin: 0;
}
h3 {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 15px;
  margin: 0;
}
h3 svg,
[role="status"] {
  color: var(--teal);
}
.fields {
  display: grid;
  grid-template-columns: 1fr 1fr auto;
  align-items: end;
  gap: 9px;
  margin: 12px 0 8px;
}
.inspect {
  grid-template-columns: minmax(0, 1fr) 115px auto auto;
}
label {
  min-width: 0;
  margin: 0;
  color: #405d65;
  font-size: 12px;
}
input,
select,
.fields button {
  font-size: 13px;
  min-height: 40px;
  min-width: 0;
  padding: 6px 10px;
  text-overflow: ellipsis;
}
select {
  color: var(--ink);
}
form + form {
  border-top: 1px solid var(--line);
  margin-top: 16px;
  padding-top: 15px;
}
.totals,
.queue > div {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px 14px;
  font-size: 12px;
}
.totals {
  background: #f2f8f6;
  border-radius: 8px;
  margin: 8px 0;
  padding: 9px 11px;
  color: #39595d;
}
.queue {
  max-height: 125px;
  overflow: auto;
}
.queue > div {
  border-top: 1px solid var(--line);
  margin-top: 8px;
  padding-top: 8px;
  justify-content: space-between;
}
.warn,
.bay-pick b.warn {
  color: #9b450d;
}
[role="status"] {
  display: block;
  margin-top: 10px;
}
@media (max-width: 1020px) {
  .inspect {
    grid-template-columns: minmax(0, 1fr) minmax(118px, 0.5fr);
  }
}
@media (max-width: 860px) {
  .loading-bay {
    grid-template-columns: minmax(0, 1fr);
  }
  .loading-bay > div:first-child {
    border: 0;
    border-bottom: 1px solid var(--line);
  }
  .hubs {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 210px), 1fr));
    max-height: 368px;
  }
}
@media (max-width: 560px) {
  .bay-settings {
    padding: 15px;
  }
  .fields {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .bay-save,
  .inspect label {
    grid-column: 1/-1;
  }
  input,
  select {
    font-size: 16px;
  }
  .fields button {
    padding: 6px 4px;
    min-height: 44px;
  }
}
</style>
