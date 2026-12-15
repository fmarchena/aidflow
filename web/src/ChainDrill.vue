<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  Snowflake,
  ChevronDown,
  Warehouse,
  Truck,
  Timer,
} from "lucide-vue-next";
import { exerciseReading } from "./telemetry";
import type { Condition } from "./live";
import { clock, minute } from "./handling";
import type { Live, Command, Mission } from "./live";
import type { T } from "./scenario";
const props = defineProps<{
  s: Live;
  t: T;
  send: (cmd: Command) => Promise<boolean>;
  busy: boolean;
  time: number;
}>();
const emit = defineEmits<{ apply: [m: Mission] }>();
const { t } = props;
const base = ref(0),
  vehicle = ref(0);
const site = computed(() => props.s.bases[base.value]),
  unit = computed(() => props.s.fleet[vehicle.value]);
const start = ref("00:00"),
  end = ref("00:00"),
  unload = ref(10),
  kg = ref(0),
  passive = ref(false),
  reserve = ref(30),
  autonomy = ref(1440);
const config = computed(() =>
  props.s.protections?.find((x) => x.vehicle === vehicle.value),
);
const cold = computed(() => props.s.items.findIndex((i) => i.cold));
const note = ref("");
const conditions: Record<Condition, string> = {
  normal: t("Estable", "Stable"),
  warning: t("Cerca del límite", "Near limit"),
  heat: t("Calor", "Heat"),
  humidity: t("Humedad alta", "High humidity"),
  offline: t("Sin señal", "Offline"),
};
watch(
  [base, () => JSON.stringify(site.value?.window)],
  () => {
    const n = site.value,
      w = n?.window;
    start.value = clock(w?.open ?? 0);
    end.value = clock(w?.close ?? 0);
    unload.value = w?.unload ?? 10;
    kg.value = w?.cold_kg ?? Math.min(50, n?.kg ?? 0);
  },
  { immediate: true },
);
watch(
  [vehicle, () => JSON.stringify(config.value)],
  () => {
    const p = config.value;
    passive.value = p?.passive ?? !unit.value?.cold;
    autonomy.value = p?.autonomy ?? (unit.value?.cold ? 1440 : 120);
    reserve.value = p?.reserve ?? 30;
  },
  { immediate: true },
);
const trips = computed(() =>
  props.s.trips
    .map((j, i) => ({ j, i, c: j.thermal }))
    .filter((x) => !!x.c)
    .reverse(),
);
const used = computed(() =>
  [
    ...site.value.lots,
    ...props.s.trips
      .filter((j) => !j.done && j.order.to === base.value)
      .map((j) => j.order),
  ].reduce(
    (a, l) =>
      a +
      (props.s.items[l.item].cold
        ? (props.s.items[l.item].grams * l.qty) / 1000
        : 0),
    0,
  ),
);
const action = async (cmd: Command) => {
  note.value = "";
  if (await props.send(cmd))
    note.value = t("Cambio aplicado al ejercicio.", "Exercise updated.");
};
function prepare() {
  const from = unit.value.base,
    s = props.s;
  const to = s.bases.findIndex(
    (b, i) =>
      i !== from &&
      b.kind === "site" &&
      b.need[cold.value] > b.served[cold.value],
  );
  const role = ["plane", "helicopter", "small_plane"].includes(unit.value.kind)
    ? "pilot"
    : unit.value.kind === "boat"
      ? "captain"
      : "driver";
  const driver =
    unit.value.owner ??
    s.people.findIndex(
      (p, i) =>
        p.base === from &&
        p.skill === role &&
        !s.fleet.some((v) => v.owner === i),
    );
  if (to < 0 || driver < 0) {
    note.value = t(
      "Revisa personal y demanda de frío.",
      "Check crew and cold demand.",
    );
    return;
  }
  emit("apply", {
    from,
    to,
    driver,
    vehicle: vehicle.value,
    medic: null,
    item: cold.value,
    qty: Math.min(
      8,
      s.bases[to].need[cold.value] - s.bases[to].served[cold.value],
    ),
  });
}
</script>
<template>
  <details v-if="site && unit" class="panel chain">
    <summary>
      <span class="ice-icon"><Snowflake /></span
      ><span class="name"
        ><b>{{ t("Puntos y cadena de frío", "Sites and cold chain") }}</b
        ><small>{{
          t(
            "Horarios, cámaras y autonomía del transporte",
            "Hours, storage and transport autonomy",
          )
        }}</small></span
      >
      <span v-if="trips.length" class="pill"
        >{{ trips.filter((x) => !x.j.done).length }}
        {{ t("en curso", "active") }} ·
        {{ trips.filter((x) => x.c?.held).length }}
        {{ t("retenidos", "held") }}</span
      ><ChevronDown />
    </summary>
    <div class="inside">
      <p>
        {{
          t(
            "Ejercicio con valores ficticios. Ajusta el camión a 120 min de autonomía y 10 de reserva. Prepara el envío a Colón y añade una demora para ver el efecto.",
            "Fictional exercise. Set truck autonomy to 120 min with 10 min reserve. Prepare a shipment to Colón and add a delay to see its impact.",
          )
        }}
      </p>
      <div class="cols">
        <form
          @submit.prevent="
            action({
              type: 'window',
              base,
              window: {
                open: minute(start),
                close: minute(end),
                unload,
                cold_kg: kg,
              },
            })
          "
        >
          <h3><Warehouse />{{ t("Atención del punto", "Site operations") }}</h3>
          <label class="wide"
            >{{ t("Centro o destino", "Hub or destination")
            }}<select name="drill-site" v-model="base">
              <option v-for="(n, i) in s.bases" :key="i" :value="i">
                {{ n.name }}
              </option>
            </select></label
          >
          <label
            >{{ t("Abre", "Opens")
            }}<input type="time" v-model="start" required /></label
          ><label
            >{{ t("Cierra", "Closes")
            }}<input type="time" v-model="end" required
          /></label>
          <label
            >{{ t("Frío (kg)", "Cold (kg)")
            }}<input
              type="number"
              name="drill-kg"
              :min="Math.ceil(used)"
              :max="site.kg"
              required
              v-model.number="kg"
          /></label>
          <label
            >{{ t("Descarga (min)", "Unload (min)")
            }}<input
              type="number"
              name="drill-unload"
              min="1"
              max="480"
              required
              v-model.number="unload"
          /></label>
          <small
            >{{ used }} kg
            {{
              t(
                "ocupados o previstos. Horas iguales equivalen a 24 h.",
                "occupied or expected. Equal hours mean 24 h.",
              )
            }}
            {{
              !site.window
                ? t(
                    "Guarda para aplicar el límite.",
                    "Save to enforce the limit.",
                  )
                : ""
            }}</small
          >
          <button class="secondary wide" :disabled="busy">
            {{ t("Aplicar al punto", "Apply to site") }}
          </button>
        </form>
        <form
          @submit.prevent="
            action({
              type: 'protection',
              setup: { vehicle, autonomy, reserve, passive },
            })
          "
        >
          <h3><Truck />{{ t("Transporte", "Transport") }}</h3>
          <label class="wide"
            >{{ t("Vehículo", "Vehicle")
            }}<select name="drill-vehicle" v-model="vehicle">
              <option v-for="(v, i) in s.fleet" :key="i" :value="i">
                {{ v.name }}
              </option>
            </select></label
          >
          <label class="wide"
            >{{ t("Protección", "Protection")
            }}<select v-model="passive" name="drill-mode">
              <option :value="false" :disabled="!unit.cold">
                {{ t("Refrigeración activa", "Active refrigeration") }}
              </option>
              <option :value="true">
                {{ t("Contenedor pasivo", "Passive container") }}
              </option>
            </select></label
          >
          <label
            >{{ t("Autonomía (min)", "Autonomy (min)")
            }}<input
              type="number"
              min="1"
              max="20160"
              name="drill-autonomy"
              required
              v-model.number="autonomy"
          /></label>
          <label
            >{{ t("Reserva (min)", "Reserve (min)")
            }}<input
              name="drill-reserve"
              type="number"
              min="0"
              :max="Math.min(2880, autonomy - 1)"
              required
              v-model.number="reserve"
          /></label>
          <small>{{
            config
              ? (config.passive
                  ? t("Pasivo", "Passive")
                  : t("Activo", "Active")) +
                " · " +
                config.autonomy +
                " min · " +
                config.reserve +
                " min " +
                t("de reserva", "reserve")
              : unit.cold
                ? t(
                    "Inicialmente 24 h de frío y 30 min de reserva.",
                    "Default 24 h autonomy and 30 min reserve.",
                  )
                : t(
                    "Guarda el contenedor antes de enviar.",
                    "Save the container before dispatch.",
                  )
          }}</small>
          <button class="secondary wide" :disabled="busy">
            {{ t("Aplicar al vehículo", "Apply to vehicle") }}
          </button>
        </form>
      </div>
      <div class="actions">
        <button
          v-if="cold >= 0"
          type="button"
          class="primary prepare"
          :disabled="busy || (!unit.cold && !config)"
          @click="prepare"
        >
          <Snowflake />{{
            t("Preparar envío frío", "Prepare cold shipment")
          }}</button
        ><span role="status">{{ note }}</span>
      </div>
      <template v-for="{ j, i, c } in trips" :key="i"
        ><div
          class="cold-leg"
          v-if="c"
          :class="{
            bad:
              c.held ||
              exerciseReading(j, time, t).status === 'alert' ||
              j.arrive + 60 * c.unload > j.start + 60 * c.setup.autonomy,
          }"
        >
          <b
            ><Timer />{{ s.fleet[j.order.vehicle].name }} →
            {{ s.bases[j.order.to].name }}</b
          >
          <span v-if="j.done">{{
            c.held
              ? t(
                  "Retenido en el ejercicio · sin acreditar",
                  "Held in exercise · not credited",
                )
              : j.lost
                ? t("Con incidencias", "With incidents")
                : t("Recibido", "Received")
          }}</span>
          <template v-else
            ><span
              >{{ t("Autonomía restante", "Autonomy left") }} ·
              {{
                Math.max(
                  0,
                  Math.floor(c.setup.autonomy - (time - j.start) / 60),
                )
              }}
              min</span
            >
            <span
              >{{ t("Margen tras descargar", "Margin after unloading") }} ·
              {{
                c.setup.autonomy -
                c.unload -
                Math.ceil((j.arrive - j.start) / 60)
              }}
              min</span
            >
            <button
              class="secondary"
              :disabled="busy"
              @click="action({ type: 'delay', trip: i, minutes: 60 })"
            >
              {{ t("Simular demora +60 min", "Simulate delay +60 min") }}
            </button></template
          >
          <div class="probe" :class="exerciseReading(j, time, t).status">
            <strong
              >{{ t("Sensor simulado", "Simulated sensor") }} ·
              {{ exerciseReading(j, time, t).text }}</strong
            >
            <span
              >{{ t("Rango del ejercicio", "Exercise range") }} · 2–8 °C · 30–75
              % HR</span
            >
            <p v-if="exerciseReading(j, time, t).status === 'alert'">
              {{
                t(
                  "Incidencia registrada. La carga quedará retenida aunque la señal se normalice.",
                  "Incident recorded. Cargo stays on hold even after recovery.",
                )
              }}
            </p>
            <div v-if="!j.done" class="states">
              <button
                type="button"
                v-for="(name, key) in conditions"
                :key="key"
                :data-probe="key"
                :aria-pressed="(c.probe?.at(-1)?.reading ?? 'normal') === key"
                class="secondary"
                :disabled="busy || (c.probe?.length ?? 0) >= 64"
                @click="action({ type: 'probe', trip: i, reading: key })"
              >
                {{ name }}
              </button>
            </div>
            <small v-if="c.probe?.length">{{
              c.probe
                .slice(-4)
                .map(
                  (x) =>
                    clock(Math.floor(x.at / 60) % 1440) +
                    " · " +
                    conditions[x.reading],
                )
                .join(" / ")
            }}</small>
          </div>
        </div></template
      >
    </div>
  </details>
</template>
<style scoped>
.probe {
  display: grid;
  gap: 6px;
  width: 100%;
  padding: 12px;
  border-radius: 12px;
  background: #fff;
  color: #155963;
}
.probe.alert {
  background: #fff6ee;
  color: #903407;
}
.probe.warning {
  background: #fff5ce;
  color: #765006;
}
.states {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
}
.states button {
  font-size: 13px;
  min-height: 40px;
}
.states button[aria-pressed="true"] {
  background: #125958;
  color: #fff;
}
.probe small {
  overflow-wrap: anywhere;
}
.chain {
  background: linear-gradient(110deg, #f1faff, white);
  border: 1px solid #bfdee9;
  min-width: 0;
  color: #133b51;
}
.chain summary,
.actions,
h3,
.cold-leg,
.cold-leg b {
  display: flex;
  align-items: center;
  gap: 10px;
}
.chain summary {
  list-style: none;
  padding: 14px 18px;
  cursor: pointer;
}
.chain summary::-webkit-details-marker {
  display: none;
}
.name {
  display: grid;
  gap: 2px;
  flex: 1;
}
.ice-icon {
  padding: 10px;
  border-radius: 12px;
  display: flex;
  background: #dbf0f9;
  color: #12688c;
}
.chain[open] summary > svg {
  transform: rotate(180deg);
}
.inside {
  padding: 0 18px 16px;
  display: grid;
  gap: 14px;
}
.inside p,
h3 {
  margin: 0;
  font-size: 0.93rem;
}
.cols,
form {
  display: grid;
  gap: 12px;
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
form {
  align-items: end;
  background: white;
  border: 1px solid #cce2eb;
  border-radius: 14px;
  padding: 14px;
}
label {
  min-width: 0;
  display: grid;
  gap: 5px;
  font-size: 0.82rem;
  font-weight: 650;
}
select,
input {
  background: white;
  color: #1a4051;
  border: 1px solid #c0d5db;
  border-radius: 9px;
  width: 100%;
  min-width: 0;
  font: inherit;
  padding: 10px;
  min-height: 44px;
}
h3,
.wide,
small {
  grid-column: 1/-1;
}
small {
  font-size: 0.8rem;
  color: #456578;
}
.cold-leg,
.pill {
  background: #dff3f1;
  color: #13554c;
  padding: 9px 12px;
  border-radius: 12px;
  font-size: 0.85rem;
}
.cold-leg,
.actions {
  flex-wrap: wrap;
  justify-content: space-between;
}
.bad {
  background: #fff1e9;
  color: #923f17;
}
@media (max-width: 700px) {
  .cols {
    grid-template-columns: 1fr;
  }
  .chain summary {
    flex-wrap: wrap;
    padding: 12px;
  }
  .pill {
    order: 4;
    width: 100%;
  }
  .inside {
    padding: 0 10px 12px;
  }
  .chain button {
    white-space: normal;
    height: auto;
    min-height: 44px;
  }
  .name small {
    font-size: 0.75rem;
  }
  form {
    padding: 10px;
    gap: 8px;
  }
}
@media (max-width: 365px) {
  form {
    grid-template-columns: 1fr;
  }
}
</style>
