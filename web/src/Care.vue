<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  Ambulance,
  BedDouble,
  Check,
  ChevronDown,
  Hospital,
  House,
  Package,
  PlugZap,
  Plus,
  Snowflake,
  Zap,
} from "lucide-vue-next";
import type { T } from "./scenario";
import { display, dayLabel } from "./scenario";
import { duration, clock, iso } from "./liveClock";
import { usd } from "./transport";
import type { Command, Live } from "./live";
import { bedsReserved, powerAt, type CareAction } from "./care";

const props = defineProps<{
  s: Live;
  t: T;
  busy: boolean;
  send: (cmd: Command) => Promise<boolean>;
  time: number;
  initialSite?: number;
}>();
const { t } = props;
const indexed = computed(() =>
  props.s.care?.centers
    ? props.s.bases.map((b, id) => ({ b, id, c: props.s.care.centers[id] }))
    : [],
);
const hubs = computed(() => indexed.value.filter((v) => v.b.kind === "hub"));
const sites = computed(() => indexed.value.filter((v) => v.b.kind === "site"));
const base = ref(hubs.value[0]?.id ?? -1);
const site = ref(
  sites.value.find((v) => v.id === props.initialSite)?.id ??
    sites.value.find((v) => v.c.patients || v.c.displaced)?.id ??
    sites.value[0]?.id ??
    -1,
);
watch(
  () => props.initialSite,
  (id) => {
    if (id != null && sites.value.some((v) => v.id === id)) site.value = id;
  },
);
watch(hubs, (rows) => {
  if (!rows.some((x) => x.id === base.value)) base.value = rows[0]?.id ?? -1;
});
watch(sites, (rows) => {
  if (!rows.some((x) => x.id === site.value))
    site.value =
      rows.find((v) => v.c?.patients || v.c?.displaced)?.id ??
      rows[0]?.id ??
      -1;
});
const center = computed(() => props.s.care?.centers?.[base.value]);
const community = computed(() => props.s.care?.centers?.[site.value]);
const hub = computed(() => props.s.bases[base.value]);
const reserved = computed(() => bedsReserved(props.s, base.value));
const freeBeds = computed(
  () => center.value.beds - center.value.occupied - reserved.value,
);
const freePlaces = computed(() => center.value.places - center.value.guests);
const capacityKg = ref(0),
  capacityBeds = ref(0),
  capacityPlaces = ref(0);
const patients = ref(1),
  displaced = ref(0),
  admit = ref(1),
  leaveBeds = ref(0),
  leavePlaces = ref(0);
const hours = ref(6),
  fuel = ref(4);
const message = ref("");
const transferLog = computed(() =>
  props.s.care.transfers
    .slice()
    .reverse()
    .map((x) => ({
      ...x,
      journey: props.s.trips[x.trip],
    })),
);
const power = computed(() =>
  powerAt(center.value, props.s.elapsed, props.time),
);
const nowLabel = (seconds: number) =>
  dayLabel(iso(props.s.date, seconds), t) + " · " + clock(seconds).slice(0, 5);
const kgText = (grams: number) =>
  (grams / 1000).toLocaleString(t("es-PA", "en-US"), {
    maximumFractionDigits: 3,
  }) + " kg";
const fill = (used: number, total: number) =>
  (total ? Math.min(100, (used / total) * 100) : 0) + "%";
const inventory = computed(() => {
  const { s } = props;
  let stored = 0,
    incoming = 0;
  const stock = s.items.map((item, id) => ({
    item,
    id,
    qty: 0,
    coming: 0,
    lost: center.value.loss[id],
  }));
  for (const lot of hub.value.lots) {
    stored += s.items[lot.item].grams * lot.qty;
    stock[lot.item].qty += lot.qty;
  }
  for (const trip of s.trips) {
    const m = trip.order;
    if (!trip.done && m.to === base.value) {
      incoming += s.items[m.item].grams * m.qty;
      stock[m.item].coming += m.qty;
    }
  }
  return { stored, incoming, cold: stock.filter((row) => row.item.cold) };
});
const usage = computed(() => inventory.value.stored + inventory.value.incoming);
const vehicle = ref(-1),
  driver = ref(-1),
  medic = ref(-1);
const vehicles = computed(() =>
  props.s.fleet
    .map((v, id) => ({
      id,
      name: display(v.name, t),
      v,
      locked:
        props.s.trips.some(
          (j) => j.order.vehicle === id && j.back > props.s.elapsed,
        ) || (props.s.machines?.[id]?.ready ?? 0) > props.s.elapsed,
    }))
    .filter(({ v }) => v.base === base.value && v.kind === "ambulance"),
);
const crew = computed(() =>
  props.s.people
    .map((p, id) => ({
      id,
      p,
      name: display(p.name, t),
      locked:
        props.s.duty?.[id]?.available === false ||
        (props.s.duty?.[id]?.until ?? 0) > props.s.elapsed ||
        props.s.trips.some(
          (j) =>
            j.back > props.s.elapsed &&
            (j.order.driver === id ||
              j.order.medic === id ||
              j.motion?.relief === id),
        ),
    }))
    .filter(({ p }) => p.base === base.value),
);
const drivers = computed(() =>
  crew.value.filter(
    ({ id, p }) =>
      p.skill === "driver" && !props.s.fleet.some((v) => v.owner === id),
  ),
);
const medics = computed(() =>
  crew.value.filter(({ p }) => p.skill === "responder"),
);
const options = computed(() => [
  {
    field: "ambulance",
    label: t("Ambulancia", "Ambulance"),
    list: vehicles.value,
    model: vehicle,
  },
  {
    field: "driver",
    label: t("Chofer", "Driver"),
    list: drivers.value,
    model: driver,
  },
  {
    field: "medic",
    label: t("Socorrista", "Responder"),
    list: medics.value,
    model: medic,
  },
]);
watch(
  options,
  (rows) => {
    for (const row of rows) {
      if (!row.list.some((v) => v.id === row.model.value && !v.locked)) {
        row.model.value = row.list.find((v) => !v.locked)?.id ?? -1;
      }
    }
  },
  { immediate: true },
);
const unavailable = computed(() =>
  options.value.some((row) => row.model.value < 0),
);
const travelIssue = computed(() => {
  if (!community.value?.patients)
    return t(
      "Sin traslados pendientes en esta comunidad.",
      "No pending transfers in this community.",
    );
  if (!freeBeds.value)
    return t(
      "No hay camas libres. Selecciona otro centro o ajusta la capacidad.",
      "No free beds. Choose another hub or adjust capacity.",
    );
  if (hub.value.blocked || props.s.bases[site.value].blocked)
    return t("El acceso terrestre está cerrado.", "Road access is closed.");
  if (unavailable.value)
    return t(
      "Falta una ambulancia o personal disponible en este centro. Revisa la flota y el equipo.",
      "This hub needs an available ambulance and crew. Check fleet and staff.",
    );
  return "";
});
watch([base, site], () => {
  message.value = "";
  admit.value = 1;
  leaveBeds.value = leavePlaces.value = 0;
});
watch(
  [
    base,
    () => hub.value?.kg,
    () => center.value?.beds,
    () => center.value?.places,
  ],
  () => {
    capacityKg.value = hub.value?.kg ?? 0;
    capacityBeds.value = center.value?.beds ?? 0;
    capacityPlaces.value = center.value?.places ?? 0;
  },
  { immediate: true },
);
const notifications: Record<CareAction["type"], string> = {
  capacity: t("Capacidad actualizada.", "Capacity updated."),
  request: t("Solicitud registrada.", "Request recorded."),
  ambulance: t(
    "Ambulancia asignada y cama reservada.",
    "Ambulance assigned and bed reserved.",
  ),
  shelter: t("Entrada al refugio confirmada.", "Shelter check-in recorded."),
  release: t("Salidas registradas.", "Departures recorded."),
  outage: t("Estado de la red actualizado.", "Grid status updated."),
  generator: t("Generador actualizado.", "Generator updated."),
  refuel: t("Autonomía añadida.", "Backup power added."),
};
async function submit(action: CareAction) {
  if (props.busy) return;
  message.value = "";
  if (await props.send({ type: "care", action })) {
    message.value = notifications[action.type];
    if (action.type === "release") leaveBeds.value = leavePlaces.value = 0;
    if (action.type === "shelter") admit.value = 1;
  }
}
</script>
<template>
  <section class="care" v-if="hub && center && community">
    <div class="panel overview">
      <div class="title-row">
        <h2>
          <Hospital />{{ t("Centros y atención", "Facilities and care") }}
        </h2>
        <span class="note" role="status" v-if="message"
          ><Check />{{ message }}</span
        >
      </div>
      <p>
        {{
          t(
            "Ejercicio con cifras ficticias. Registra cantidades sin nombres ni datos médicos.",
            "Fictional exercise. Enter counts without names or medical information.",
          )
        }}
      </p>
      <div class="pair selectors">
        <label
          >{{ t("Comunidad que solicita ayuda", "Requesting community") }}
          <select name="care-site" v-model="site" :disabled="busy">
            <option v-for="{ id, b, c } in sites" :key="id" :value="id">
              {{ b.name
              }}{{
                id === site
                  ? ""
                  : " · " +
                    c.patients +
                    " " +
                    t("traslados", "transfers") +
                    " · " +
                    c.displaced +
                    " " +
                    t("sin plaza", "awaiting shelter")
              }}
            </option>
          </select>
        </label>
        <label
          >{{
            t(
              "Centro de acopio, hospital y refugio",
              "Supply hub, hospital and shelter",
            )
          }}
          <select name="care-base" v-model="base" :disabled="busy">
            <option v-for="{ id, b, c } in hubs" :key="id" :value="id">
              {{ b.name
              }}{{
                id === base
                  ? ""
                  : " · " +
                    (c.beds - c.occupied - bedsReserved(s, id)) +
                    " " +
                    t("camas libres", "free beds")
              }}{{ c.until > time ? t(" · Corte", " · Outage") : "" }}
            </option>
          </select>
        </label>
      </div>
      <div class="levels">
        <div>
          <h3><BedDouble />{{ t("Hospital", "Hospital") }}</h3>
          <strong
            >{{ freeBeds }}
            <small
              >{{ t("camas libres de", "free beds of") }}
              {{ center.beds }}</small
            ></strong
          >
          <div class="bar">
            <span :style="{ width: fill(center.occupied, center.beds) }"></span
            ><span
              class="held"
              :style="{ width: fill(reserved, center.beds) }"
            ></span>
          </div>
          <small
            >{{ center.occupied }} {{ t("ocupadas", "occupied") }} ·
            {{ reserved }} {{ t("reservadas", "reserved") }}</small
          >
        </div>
        <div>
          <h3><House />{{ t("Refugio", "Shelter") }}</h3>
          <strong
            >{{ freePlaces }}
            <small
              >{{ t("plazas libres de", "free spaces of") }}
              {{ center.places }}</small
            ></strong
          >
          <div class="bar">
            <span :style="{ width: fill(center.guests, center.places) }"></span>
          </div>
          <small
            >{{ center.guests }}
            {{ t("personas alojadas", "people sheltered") }}</small
          >
        </div>
        <div>
          <h3><Package />{{ t("Almacén", "Warehouse") }}</h3>
          <strong
            >{{ kgText(hub.kg * 1000 - usage) }}
            <small>{{ t("libres", "free") }}</small></strong
          >
          <div class="bar">
            <span
              :style="{ width: fill(inventory.stored, hub.kg * 1000) }"
            ></span
            ><span
              class="held"
              :style="{ width: fill(inventory.incoming, hub.kg * 1000) }"
            ></span>
          </div>
          <small
            >{{ kgText(inventory.stored) }} {{ t("en centro", "in stock") }} ·
            {{ kgText(inventory.incoming) }}
            {{ t("en camino", "inbound") }}</small
          >
        </div>
      </div>
      <details>
        <summary>
          <ChevronDown />{{
            t("Ajustar capacidad del centro", "Edit facility capacity")
          }}
        </summary>
        <form
          @submit.prevent="
            submit({
              type: 'capacity',
              base,
              kg: capacityKg,
              beds: capacityBeds,
              places: capacityPlaces,
            })
          "
        >
          <div class="trio">
            <label
              >{{ t("Camas", "Beds")
              }}<input
                required
                name="beds"
                type="number"
                :min="center.occupied + reserved"
                max="10000"
                v-model.number="capacityBeds"
            /></label>
            <label
              >{{ t("Plazas", "Spaces")
              }}<input
                required
                name="places"
                type="number"
                :min="center.guests"
                max="100000"
                v-model.number="capacityPlaces"
            /></label>
            <label
              >{{ t("Almacén (kg)", "Storage (kg)")
              }}<input
                required
                name="storage"
                type="number"
                :min="Math.max(1, Math.ceil(usage / 1000))"
                max="1000000"
                v-model.number="capacityKg"
            /></label>
          </div>
          <p>
            {{
              t(
                "La capacidad debe incluir las reservas y lo ya ocupado. Usa cero camas o plazas para desactivar ese servicio cuando esté vacío.",
                "Capacity must include current use and reservations. Set empty beds or spaces to zero to disable that service.",
              )
            }}
          </p>
          <button class="secondary" :disabled="busy">
            {{ t("Guardar capacidad", "Save capacity") }}
          </button>
        </form>
      </details>
    </div>
    <div class="columns">
      <div class="panel operations">
        <h2>
          <Ambulance />{{ t("Traslados y refugio", "Transfers and shelter") }}
        </h2>
        <div class="band">
          <strong>{{ s.bases[site].name }}</strong>
          <span
            >{{ community.patients }}
            {{ t("traslados pendientes", "pending transfers") }} ·
            {{ community.displaced }}
            {{ t("sin plaza", "awaiting shelter") }}</span
          >
        </div>
        <details class="request">
          <summary>
            <Plus />{{ t("Agregar solicitudes", "Add requests") }}
          </summary>
          <form
            @submit.prevent="
              submit({ type: 'request', site, patients, displaced })
            "
          >
            <div class="pair">
              <label
                >{{ t("Pacientes por trasladar", "Patients to transfer")
                }}<input
                  name="patients"
                  type="number"
                  min="0"
                  max="100"
                  required
                  v-model.number="patients"
              /></label>
              <label
                >{{ t("Personas sin refugio", "People needing shelter")
                }}<input
                  name="displaced"
                  type="number"
                  min="0"
                  max="10000"
                  required
                  v-model.number="displaced"
              /></label>
            </div>
            <button
              class="secondary"
              :disabled="busy || !(patients > 0 || displaced > 0)"
            >
              {{ t("Registrar solicitud", "Add request") }}
            </button>
          </form>
        </details>
        <form
          @submit.prevent="
            submit({ type: 'ambulance', base, site, vehicle, driver, medic })
          "
        >
          <h3>{{ hub.name }} → {{ s.bases[site].name }} → {{ hub.name }}</h3>
          <p>
            {{
              t(
                "Una cama queda reservada al salir. Se ocupa cuando la ambulancia regresa con una persona.",
                "One bed is reserved on departure and occupied when the ambulance returns with one person.",
              )
            }}
          </p>
          <div class="trio">
            <label v-for="opt in options" :key="opt.field"
              >{{ opt.label }}
              <select
                :name="'care-' + opt.field"
                v-model="opt.model.value"
                required
              >
                <option :value="-1" disabled>
                  {{ t("Sin disponibilidad", "Unavailable") }}
                </option>
                <option
                  v-for="x in opt.list"
                  :key="x.id"
                  :value="x.id"
                  :disabled="x.locked"
                >
                  {{ x.name }}{{ x.locked ? t(" · Ocupado", " · Busy") : "" }}
                </option>
              </select>
            </label>
          </div>
          <button class="primary ambulance" :disabled="busy || !!travelIssue">
            <Ambulance />{{ t("Enviar ambulancia", "Send ambulance") }}
          </button>
          <p class="reason" v-if="travelIssue">{{ travelIssue }}</p>
        </form>
        <form
          class="split"
          @submit.prevent="
            submit({ type: 'shelter', base, site, count: admit })
          "
        >
          <h3>
            {{ t("Confirmar entrada al refugio", "Confirm shelter check-in") }}
          </h3>
          <p>
            {{
              t(
                "Registra solo llegadas ya confirmadas desde la comunidad seleccionada.",
                "Record confirmed arrivals from the selected community.",
              )
            }}
          </p>
          <div class="pair">
            <label
              >{{ t("Personas", "People")
              }}<input
                name="guests"
                type="number"
                min="1"
                :max="Math.min(freePlaces, community.displaced)"
                v-model.number="admit"
                required
            /></label>
            <button
              class="secondary checkin"
              :disabled="busy || !freePlaces || !community.displaced"
            >
              {{ t("Confirmar entrada", "Check in") }}
            </button>
          </div>
        </form>
        <details>
          <summary>
            <ChevronDown />{{
              t("Registrar salidas del centro", "Record departures")
            }}
          </summary>
          <form
            @submit.prevent="
              submit({
                type: 'release',
                base,
                beds: leaveBeds,
                places: leavePlaces,
              })
            "
          >
            <div class="pair">
              <label
                >{{ t("Camas liberadas", "Beds released")
                }}<input
                  type="number"
                  name="leave-beds"
                  min="0"
                  :max="center.occupied"
                  required
                  v-model.number="leaveBeds"
              /></label>
              <label
                >{{ t("Plazas liberadas", "Spaces released")
                }}<input
                  type="number"
                  name="leave-places"
                  min="0"
                  :max="center.guests"
                  required
                  v-model.number="leavePlaces"
              /></label>
            </div>
            <button
              class="secondary"
              :disabled="busy || !(leaveBeds > 0 || leavePlaces > 0)"
            >
              {{ t("Registrar salidas", "Record departures") }}
            </button>
          </form>
        </details>
      </div>

      <div class="panel power">
        <h2>
          <PlugZap />{{ t("Energía y cadena de frío", "Power and cold chain") }}
        </h2>
        <div class="band" :class="{ caution: power.unpowered }">
          <strong>{{
            power.unpowered
              ? t("Sin energía", "No power")
              : power.running
                ? t("Con generador", "On backup")
                : t("Red eléctrica activa", "Grid online")
          }}</strong>
          <span v-if="power.outage"
            >{{ t("Red en", "Grid back in") }}
            {{ duration(power.outage) }}</span
          >
          <span v-else>{{ hub.name }}</span>
        </div>
        <p v-if="power.unpowered" class="critical">
          {{
            power.grace > 0
              ? t(
                  "Carga refrigerada retenida. Baja simulada en ",
                  "Chilled stock on hold. Simulated loss in ",
                ) + duration(power.grace)
              : t(
                  "Se agotó el margen de frío. Las entregas refrigeradas en camino están en riesgo.",
                  "Cold storage grace period ended. Inbound chilled goods are at risk.",
                )
          }}
        </p>
        <button
          type="button"
          class="secondary restore"
          :disabled="busy"
          v-if="power.outage"
          @click="submit({ type: 'outage', base, hours: 0 })"
        >
          {{ t("Restablecer red", "Restore grid") }}
        </button>
        <form
          v-else
          class="pair"
          @submit.prevent="submit({ type: 'outage', base, hours })"
        >
          <label
            >{{ t("Duración del corte (h)", "Outage duration (h)")
            }}<input
              type="number"
              name="outage"
              required
              min="1"
              max="168"
              v-model.number="hours"
          /></label>
          <button class="secondary outage" :disabled="busy">
            {{ t("Simular corte", "Simulate outage") }}
          </button>
        </form>
        <div class="split">
          <h3>
            <Zap />{{ t("Generador", "Generator") }} ·
            {{ duration(power.fuel) }}
          </h3>
          <p>
            {{
              t(
                "La reserva se consume solo durante el corte. Máximo 72 h de autonomía.",
                "Fuel is only used during outages. Maximum runtime is 72 h.",
              )
            }}
          </p>
          <button
            type="button"
            :class="['generator', center.generator ? 'secondary' : 'primary']"
            :disabled="busy || (!center.generator && !power.fuel)"
            @click="
              submit({ type: 'generator', base, enabled: !center.generator })
            "
          >
            {{
              center.generator
                ? t("Desactivar respaldo", "Disable backup")
                : t("Activar respaldo", "Enable backup")
            }}
          </button>
          <form
            class="pair refill"
            @submit.prevent="submit({ type: 'refuel', base, hours: fuel })"
          >
            <label
              >{{ t("Agregar horas · USD 10/h", "Add hours · USD 10/h")
              }}<input
                type="number"
                name="fuel-hours"
                min="1"
                :max="Math.floor(72 - power.fuel / 3600)"
                v-model.number="fuel"
                required
            /></label>
            <button
              class="secondary"
              :disabled="
                busy ||
                fuel * 1000 > s.budget - s.spent ||
                power.fuel + fuel * 3600 > 72 * 3600
              "
            >
              {{ t("Recargar", "Refuel") }} · {{ usd(fuel * 1000) }}
            </button>
          </form>
          <p>
            {{ t("Saldo disponible", "Available funds") }} ·
            {{ usd(s.budget - s.spent) }}
          </p>
        </div>
        <div class="split">
          <h3>
            <Snowflake />{{ t("Inventario refrigerado", "Chilled inventory") }}
          </h3>
          <p>
            {{
              t(
                "En el ejercicio, dos horas seguidas sin energía causan la pérdida del lote en almacén. Es una regla ficticia.",
                "In this exercise, two continuous hours without power write off stored chilled goods. This is a fictional rule.",
              )
            }}
          </p>
          <p v-if="!inventory.cold.length">
            {{
              t(
                "El catálogo actual no incluye suministros refrigerados.",
                "This catalog has no refrigerated supplies.",
              )
            }}
          </p>
          <div class="cold-item" v-for="row in inventory.cold" :key="row.id">
            <strong>{{ display(row.item.name, t) }}</strong>
            <span
              >{{ t("En el centro", "At hub") }}
              <b>{{ row.qty }} {{ display(row.item.unit, t) }}</b></span
            >
            <span
              >{{ t("En tránsito", "Inbound") }} <b>{{ row.coming }}</b></span
            >
            <span :class="{ critical: row.lost }"
              >{{ t("Pérdida por corte", "Outage loss") }}
              <b>{{ row.lost }}</b></span
            >
          </div>
        </div>
      </div>
    </div>
    <div class="panel log" v-if="transferLog.length">
      <h2>
        <Ambulance />{{
          t("Traslados de toda la red", "Network patient transfers")
        }}
      </h2>
      <div
        v-for="{ journey, admitted, trip } in transferLog"
        :key="trip"
        class="transfer"
      >
        <span
          ><b
            >#{{ trip + 1 }} · {{ s.bases[journey.order.to].name }} →
            {{ s.bases[journey.order.from].name }}</b
          ><small
            >{{ display(s.fleet[journey.order.vehicle].name, t) }} ·
            {{ journey.km + journey.return_km }} km ·
            {{ usd(journey.cost) }}</small
          ></span
        >
        <span
          >{{
            admitted
              ? t("Ingreso confirmado", "Admitted")
              : journey.done
                ? t("Recogida confirmada", "Pickup confirmed")
                : t("En camino a la comunidad", "Traveling to community")
          }}<small
            >{{
              admitted
                ? t("Ingreso", "Admission")
                : t("Regreso previsto", "Expected return")
            }}
            · {{ nowLabel(journey.back) }}</small
          ></span
        >
      </div>
    </div>
  </section>
  <p v-else role="status">
    {{
      t(
        "Sincroniza el escenario para ver los centros.",
        "Sync the scenario to view facilities.",
      )
    }}
  </p>
</template>
<style scoped>
.care {
  --gap: 16px;
  display: grid;
  gap: var(--gap);
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
  min-width: 0;
}
.panel {
  padding: 22px;
  min-width: 0;
}
h2 {
  font-size: 18px;
}
h3 {
  margin: 0;
  font-size: 14px;
  line-height: 1.5;
}
h3,
.title-row,
.band,
.note,
summary {
  display: flex;
  gap: 8px;
  align-items: center;
}
h3 svg,
summary svg,
.note {
  color: var(--teal);
}
.title-row,
.band {
  justify-content: space-between;
  flex-wrap: wrap;
}
small,
.note,
p,
.band {
  font-size: 13px;
  line-height: 1.5;
}
small,
p {
  color: var(--muted);
}
p {
  margin: 6px 0 13px;
}
form {
  padding: 0;
  margin: 0;
}
label {
  min-width: 0;
  margin-bottom: 0;
}
select,
input {
  min-width: 0;
  padding: 7px 8px;
  font-size: 14px;
}
button {
  min-width: 0;
  font-size: 13px;
}
.columns,
.pair,
.trio,
.levels {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--gap);
}
.trio,
.levels {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.pair,
.trio {
  align-items: end;
  gap: 12px;
  margin-bottom: 14px;
}
.selectors {
  margin: 16px 0 22px;
}
.levels > div + div {
  border-left: 1px solid var(--line);
  padding-left: var(--gap);
}
.levels strong {
  display: block;
  font-family: Manrope, sans-serif;
  font-weight: 800;
  font-size: 21px;
  margin: 5px 0;
}
.levels strong small {
  font-family: Inter, sans-serif;
  font-weight: 500;
}
.bar {
  height: 7px;
  border-radius: 8px;
  background: #e9f0ef;
  display: flex;
  overflow: hidden;
  margin: 8px 0 5px;
}
.bar span {
  background: var(--teal);
}
.bar .held {
  background: #c58529;
}
.band {
  padding: 11px 13px;
  background: var(--pale);
  color: var(--dark);
  border-radius: 10px;
  margin: 15px 0;
}
.caution,
.reason {
  background: #fff3e4;
  color: #754216;
}
.critical {
  color: #a63520;
}
.reason {
  border-radius: 8px;
  padding: 9px 12px;
  margin: 12px 0 0;
}
.split,
details,
.transfer {
  border-top: 1px solid var(--line);
  margin-top: 17px;
  padding-top: 16px;
}
.request {
  border-top: 0;
  margin: 0 0 16px;
  padding: 0;
}
summary {
  min-height: 34px;
  font-size: 13px;
  font-weight: 650;
  color: var(--teal);
  cursor: pointer;
  list-style: none;
}
summary::-webkit-details-marker {
  display: none;
}
details[open] > summary svg {
  transform: rotate(180deg);
}
.request[open] > summary svg {
  transform: rotate(45deg);
}
details form,
.refill {
  margin-top: 14px;
}
.cold-item,
.transfer {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 10px;
}
.cold-item {
  font-size: 13px;
  padding: 12px;
  background: #f2f7f7;
  border-radius: 8px;
  margin-top: 9px;
}
.cold-item strong {
  flex-basis: 100%;
}
.cold-item b {
  margin-left: 4px;
}
.transfer small {
  display: block;
  margin-top: 4px;
}
@media (max-width: 1080px) {
  .trio {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .trio label:last-child {
    grid-column: 1/-1;
  }
  .pair button {
    padding: 0 8px;
  }
}
@media (max-width: 830px) {
  .columns {
    grid-template-columns: minmax(0, 1fr);
  }
  .panel {
    padding: 17px;
  }
  input,
  select {
    font-size: 16px;
  }
}
@media (max-width: 650px) {
  .levels {
    grid-template-columns: 1fr;
  }
  .levels > div + div {
    padding-left: 0;
    border: 0;
  }
  .selectors {
    grid-template-columns: minmax(0, 1fr);
  }
  .band span {
    flex-basis: 100%;
  }
  .care {
    --gap: 12px;
  }
  .panel {
    padding: 14px;
  }
  .levels strong {
    font-size: 18px;
  }
}
@media (max-width: 425px) {
  .care {
    grid-template-columns: minmax(0, 1fr);
  }
  .pair,
  .trio {
    grid-template-columns: minmax(0, 1fr);
  }
  button {
    width: 100%;
  }
}
</style>
