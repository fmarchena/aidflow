<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ChevronRight,
  CircleAlert,
  Clock3,
  Fuel,
  Gauge,
  Truck,
  UserRoundCheck,
  UsersRound,
  Wrench,
} from "lucide-vue-next";
import type { Command, Kind, Live, Skill, Trip } from "./live";
import { vehicleIcon } from "./fleetIcons";
import { display, type T } from "./scenario";
import { clock, duration, iso } from "./liveClock";
import { usd } from "./transport";

const props = defineProps<{
  s: Live;
  t: T;
  time: number;
  busy: boolean;
  send: (cmd: Command) => Promise<boolean>;
}>();
const { t } = props;
const plate = (id: number) => "AF-" + String(id + 1).padStart(3, "0");
const name = (id: number) => props.s.people[id]?.name ?? "—";
const hub = ref(-1);
const selected = ref(0);
const relief = ref<number | null>(null);
const sending = ref(false);
const saved = ref(false);
const disabled = computed(() => props.busy || sending.value);
const now = computed(() => Math.floor(props.time));
const funds = computed(() => props.s.budget - props.s.spent);
const dateFormat = computed(
  () =>
    new Intl.DateTimeFormat(t("es-PA", "en-US"), {
      day: "numeric",
      month: "short",
      timeZone: "UTC",
    }),
);
function stamp(seconds: number) {
  return (
    dateFormat.value.format(new Date(iso(props.s.date, seconds) + "T00:00Z")) +
    " · " +
    clock(seconds).slice(0, 5)
  );
}
const baseOptions = computed(() =>
  props.s.bases.map((b, i) => ({ b, i })).filter(({ b }) => b.kind === "hub"),
);
const vehicleType = computed(
  () =>
    ({
      truck: [t("Camión", "Truck"), "driver"],
      ambulance: [t("Ambulancia", "Ambulance"), "driver"],
      car: [t("Auto", "Car"), "driver"],
      boat: [t("Lancha", "Boat"), "captain"],
      helicopter: [t("Helicóptero", "Helicopter"), "pilot"],
      plane: [t("Avión", "Plane"), "pilot"],
      small_plane: [t("Avioneta", "Light aircraft"), "pilot"],
    }) as const satisfies Record<Kind, readonly [string, Skill]>,
);
const job = computed(() => ({
  driver: t("Chofer", "Driver"),
  captain: t("Capitán", "Captain"),
  responder: t("Socorrista", "Responder"),
  pilot: t("Piloto", "Pilot"),
}));
const fleet = computed(() =>
  props.s.fleet
    .map((v, id) => {
      const machine = props.s.machines[id];
      const trip = props.s.trips.find(
        (j) => j.order.vehicle === id && j.back > now.value,
      );
      const service = machine.ready > now.value;
      const [kind, skill] = vehicleType.value[v.kind];
      const icon = vehicleIcon(v.kind);
      const fuelRange = Math.floor((100 * machine.fuel) / machine.burn);
      const untilDue = Math.max(0, machine.due - machine.odometer);
      const status = service
        ? trip?.motion.breakdown
          ? t("Avería", "Breakdown")
          : t("En taller", "Servicing")
        : trip
          ? t("En misión", "On duty")
          : !untilDue
            ? t("Revisión pendiente", "Service due")
            : !fuelRange
              ? t("Sin combustible", "Empty tank")
              : t("En base", "At base");
      return {
        v,
        id,
        icon,
        skill,
        kind,
        trip,
        service,
        machine,
        fuelRange,
        untilDue,
        status,
        locked: service || !!trip,
        base: props.s.bases[v.base].name,
      };
    })
    .filter((row) => hub.value === -1 || hub.value === row.v.base),
);
const unit = computed(
  () => fleet.value.find((v) => v.id === selected.value) ?? fleet.value[0],
);
const machine = computed(() => unit.value?.machine);
watch(
  [() => unit.value?.id, () => machine.value?.relief],
  () => {
    relief.value = machine.value?.relief ?? null;
    saved.value = false;
  },
  { immediate: true },
);
watch(hub, () => {
  selected.value = fleet.value[0]?.id ?? -1;
});
const cost = computed(() =>
  machine.value ? (machine.value.capacity - machine.value.fuel) * 120 : 0,
);
const spentFuel = computed(() =>
  props.s.trips.reduce(
    (sum, j) =>
      j.order.vehicle === unit.value?.id ? sum + j.motion.fuel : sum,
    0,
  ),
);
const crewOn = (j: Trip, id: number) =>
  j.order.driver === id || j.order.medic === id || j.motion.relief === id;
// A shift is billed to the simulated day of departure. A responder stays on
// duty throughout, while a driver and their relief each reserve half the trip.
function assignedSeconds(j: Trip, id: number) {
  const shared = j.motion.relief != null && j.order.medic !== id;
  return Math.ceil((j.back - j.start) / (shared ? 2 : 1));
}
const restAfter = (seconds: number) =>
  seconds >= 28800 ? 28800 : seconds >= 14400 ? 1800 : 0;
const crew = computed(() =>
  props.s.people.flatMap((p, id) => {
    if (hub.value !== -1 && p.base !== hub.value) return [];
    const duty = props.s.duty[id];
    const trips = props.s.trips.filter((j) => crewOn(j, id));
    const trip = trips.find((j) => j.back > now.value);
    const used = trips
      .filter(
        (j) => Math.floor(j.start / 86400) === Math.floor(now.value / 86400),
      )
      .reduce((n, j) => n + assignedSeconds(j, id), 0);
    const left = Math.max(0, p.hours * 3600 - used);
    const owner = props.s.fleet.findIndex((v) => v.owner === id);
    const reserve = props.s.machines.findIndex((m) => m.relief === id);
    // The clock can cross a return just before the next snapshot arrives.
    const until = trips.reduce(
      (at, j) =>
        j.back > props.s.elapsed && j.back <= now.value
          ? Math.max(at, j.back + restAfter(assignedSeconds(j, id)))
          : at,
      duty.until,
    );
    const rest = trip ? restAfter(assignedSeconds(trip, id)) : 0;
    const available = duty.available && !trip && until <= now.value && left > 0;
    return [
      { p, id, trip, left, used, rest, until, duty, owner, reserve, available },
    ];
  }),
);
const candidates = computed(() =>
  crew.value.filter(
    (c) =>
      unit.value &&
      c.p.base === unit.value.v.base &&
      c.p.skill === unit.value.skill &&
      c.owner < 0 &&
      (c.reserve < 0 || c.reserve === unit.value.id) &&
      (c.available || c.id === machine.value?.relief),
  ),
);
const canAssign = computed(
  () =>
    relief.value === null ||
    candidates.value.some((c) => c.id === relief.value && c.available),
);
const serviceOptions = computed(() => {
  const current = unit.value;
  if (!current) return [];
  return [
    {
      mode: "refuel",
      title: t("Llenar tanque", "Fill tank"),
      icon: Fuel,
      block: current.locked || !cost.value,
      price: cost.value,
      time: 15,
    },
    {
      mode: "maintenance",
      title: t("Hacer revisión", "Service vehicle"),
      icon: Wrench,
      block: current.locked,
      price: 12000,
      time: 60,
    },
    {
      mode: "breakdown",
      title: t("Simular avería", "Simulate breakdown"),
      icon: CircleAlert,
      block: current.service || !!current.trip?.motion.breakdown,
      price: 0,
      time: 90,
    },
  ] as const;
});
async function perform(command: Command) {
  if (disabled.value) return;
  sending.value = true;
  saved.value = false;
  try {
    saved.value = await props.send(command);
  } finally {
    sending.value = false;
  }
}
</script>

<template>
  <div class="fleet-ops">
    <div class="fleet-grid">
      <section class="panel fleet-list">
        <h2><Truck />{{ t("Flota por centro", "Fleet by hub") }}</h2>
        <label class="filter6"
          >{{ t("Centro de acopio", "Supply hub") }}
          <select name="fleet-base" v-model="hub" :disabled="disabled">
            <option :value="-1">
              {{ t("Todos los centros", "All hubs") }}
            </option>
            <option v-for="{ b, i } in baseOptions" :key="i" :value="i">
              {{ b.name }}
            </option>
          </select>
        </label>
        <div class="vehicles6">
          <button
            v-for="v in fleet"
            :key="v.id"
            type="button"
            class="fleet-pick"
            :data-id="v.id"
            :aria-pressed="v.id === unit?.id"
            :disabled="disabled"
            @click="selected = v.id"
          >
            <component :is="v.icon" />
            <span
              ><b>{{ display(v.v.name, t) }}</b
              ><small>{{ plate(v.id) }} · {{ v.base }}</small>
              <small
                :class="{ caution: v.service || !v.untilDue || !v.fuelRange }"
                >{{ v.status }}</small
              ></span
            >
            <ChevronRight />
          </button>
        </div>
        <p class="none" v-if="!fleet.length">
          {{
            t(
              "Agrega un vehículo en Equipo para operar desde este centro.",
              "Add a vehicle in Team to use this hub.",
            )
          }}
        </p>
      </section>
      <section v-if="unit && machine" class="panel operations6">
        <div class="title6">
          <div>
            <h2><component :is="unit.icon" />{{ display(unit.v.name, t) }}</h2>
            <small
              >{{ plate(unit.id) }} · {{ unit.kind }} · {{ unit.base }} ·
              {{ unit.v.kg }} kg · {{ unit.v.speed }} km/h</small
            >
          </div>
          <span class="balance6"
            >{{ t("Saldo USD", "USD left") }} <b>{{ usd(funds) }}</b></span
          >
        </div>
        <div class="meters6">
          <div>
            <span><Fuel />{{ t("Combustible", "Fuel") }}</span>
            <strong>{{ machine.fuel }} / {{ machine.capacity }} L</strong>
            <meter
              min="0"
              :max="machine.capacity"
              :low="machine.capacity * 0.2"
              :optimum="machine.capacity"
              :value="machine.fuel"
              :aria-label="t('Nivel de combustible', 'Fuel level')"
            />
            <small
              >{{ machine.burn }} L/100 km · {{ spentFuel }} L
              {{ t("asignados", "allocated") }}</small
            >
          </div>
          <div>
            <span><Gauge />{{ t("Autonomía", "Fuel range") }}</span>
            <strong>{{ unit.fuelRange }} km</strong>
            <small
              >{{ t("Límite con revisión", "Range before service") }} ·
              {{ Math.min(unit.untilDue, unit.fuelRange) }} km</small
            >
          </div>
          <div>
            <span><Wrench />{{ t("Próxima revisión", "Next service") }}</span>
            <strong :class="{ caution: unit.untilDue === 0 }"
              >{{ t("En", "In") }} {{ unit.untilDue }} km</strong
            >
            <small
              >{{ machine.odometer }} / {{ machine.due }} km
              {{ t("comprometidos", "committed") }}</small
            >
          </div>
        </div>
        <div class="state6">
          <Clock3 />
          <div>
            <b>{{ unit.status }}</b>
            <span v-if="unit.service">
              · {{ t("Fin de servicio", "Service ends") }}
              {{ stamp(machine.ready) }}</span
            >
            <span v-if="unit.trip">
              · {{ t("Regreso", "Return") }} {{ stamp(unit.trip.back) }}</span
            >
            <small v-if="unit.trip"
              >{{ name(unit.trip.order.driver) }} →
              {{ s.bases[unit.trip.order.to].name }} ·
              {{ unit.trip.motion.fuel }} L ·
              {{ t("Pausas en ruta", "Scheduled breaks") }}
              {{ duration(unit.trip.motion.rest) }}</small
            >
          </div>
        </div>
        <div class="services6">
          <button
            v-for="option in serviceOptions"
            :key="option.mode"
            type="button"
            :data-service="option.mode"
            :disabled="disabled || option.block || option.price > funds"
            @click="
              perform({ type: 'service', vehicle: unit.id, mode: option.mode })
            "
          >
            <component :is="option.icon" />
            <span
              >{{ option.title }}
              <small
                >{{ option.time }} min ·
                {{
                  option.mode === "refuel" && !option.price
                    ? t("Tanque lleno", "Tank full")
                    : usd(option.price)
                }}</small
              >
              <small class="caution" v-if="option.price > funds">{{
                t("Saldo insuficiente", "Over budget")
              }}</small>
            </span>
          </button>
        </div>
        <p>
          {{
            t(
              "El despacho reserva combustible y kilómetros para ida y vuelta. Llenar el tanque cuesta USD 1,20 por litro. Una avería detiene el vehículo durante 90 min.",
              "Dispatch reserves round-trip fuel and mileage. Refueling costs USD 1.20 per liter. A breakdown stops the vehicle for 90 minutes.",
            )
          }}
        </p>
        <div class="relief6">
          <h3>
            <UserRoundCheck />{{ t("Relevo de tripulación", "Relief crew") }}
          </h3>
          <p v-if="unit.v.owner != null">
            {{ t("Vehículo de", "Vehicle owned by") }} {{ name(unit.v.owner) }}.
            {{
              t(
                "Viaja con su titular y no admite relevo.",
                "It travels with its owner and cannot take relief crew.",
              )
            }}
          </p>
          <template v-else>
            <div class="assign6">
              <label
                >{{ job[unit.skill] }} · {{ unit.base }}
                <select
                  name="relief"
                  v-model="relief"
                  :disabled="disabled || unit.locked"
                >
                  <option :value="null">
                    {{ t("Sin relevo", "No relief") }}
                  </option>
                  <option
                    v-for="c in candidates"
                    :key="c.id"
                    :value="c.id"
                    :disabled="!c.available"
                  >
                    {{ c.p.name }} ·
                    {{
                      c.available
                        ? duration(c.left)
                        : t("No disponible", "Unavailable")
                    }}
                  </option>
                </select>
              </label>
              <button
                class="secondary save-relief"
                type="button"
                :disabled="
                  disabled ||
                  unit.locked ||
                  !canAssign ||
                  machine.relief === relief
                "
                @click="
                  perform({ type: 'relief', vehicle: unit.id, person: relief })
                "
              >
                {{
                  relief == null
                    ? t("Quitar relevo", "Clear relief")
                    : t("Asignar relevo", "Assign relief")
                }}
              </button>
            </div>
            <p
              v-if="
                machine.relief != null &&
                !candidates.some((c) => c.id === machine!.relief && c.available)
              "
              class="caution"
            >
              {{
                unit.trip
                  ? t("El relevo está en misión.", "Relief crew is on duty.")
                  : t(
                      "Actualiza el relevo antes del despacho.",
                      "Change the relief crew before dispatch.",
                    )
              }}
            </p>
            <p v-else-if="!candidates.length">
              {{
                t(
                  "Necesitas personal libre del mismo perfil en este centro.",
                  "This hub needs an available crew member with the same role.",
                )
              }}
            </p>
            <p v-else>
              {{
                t(
                  "Elige un titular distinto al despachar. Con relevo, cada persona asume la mitad del tiempo. Sin relevo, los trayectos terrestres incluyen 30 min de pausa por cada 5 h continuas de conducción.",
                  "Choose a different lead at dispatch. Relief crew share mission time equally. Without relief, road legs include a 30-minute break after every 5 hours of continuous driving.",
                )
              }}
            </p>
          </template>
        </div>
        <p v-if="saved" role="status">
          {{
            t(
              "Cambio guardado en la simulación.",
              "Change saved in the simulation.",
            )
          }}
        </p>
      </section>
      <section v-else class="panel none">
        {{
          t(
            "Este centro todavía no tiene vehículos.",
            "This hub has no vehicles yet.",
          )
        }}
      </section>
    </div>
    <section class="panel staff6">
      <h2>
        <UsersRound />{{
          t("Disponibilidad y descanso", "Availability and rest")
        }}
      </h2>
      <p>
        {{
          t(
            "El simulador reserva las horas en el día de salida. Al regresar, cada persona descansa 30 min si trabajó entre 4 y 8 h, u 8 h si trabajó 8 h o más.",
            "The simulator reserves hours on the day of departure. After returning, each person rests for 30 min after 4 to under 8 hours of work or for 8 hours after 8 or more hours of work.",
          )
        }}
      </p>
      <p v-if="!crew.length">
        {{
          t(
            "No hay personal asignado a este centro.",
            "No personnel are assigned to this hub.",
          )
        }}
      </p>
      <div v-for="c in crew" :key="c.id" class="crew6">
        <div>
          <b>{{ c.p.name }} · {{ job[c.p.skill] }}</b>
          <small
            >{{ s.bases[c.p.base].name }}
            <template v-if="c.owner >= 0">
              · {{ t("Titular", "Owner") }} {{ plate(c.owner) }}</template
            >
            <template v-if="c.reserve >= 0">
              · {{ t("Relevo", "Relief") }} {{ plate(c.reserve) }}</template
            >
          </small>
        </div>
        <div>
          <b :class="{ caution: c.left === 0 }"
            >{{ duration(c.left) }} {{ t("libres", "left") }}</b
          >
          <small
            >{{ t("Turno", "Shift") }} {{ c.p.hours }} h ·
            {{ duration(c.used) }} {{ t("asignados", "assigned") }}</small
          >
        </div>
        <div>
          <template v-if="c.trip">
            <b
              >{{ plate(c.trip.order.vehicle) }} · {{ t("Regreso", "Return") }}
              {{ stamp(c.trip.back) }}</b
            >
            <small
              >{{ t("Descanso al regresar", "Rest on return") }} ·
              {{ duration(c.rest) }}</small
            >
          </template>
          <template v-else-if="c.until > now">
            <b>{{ t("Descanso hasta", "Rest until") }} {{ stamp(c.until) }}</b>
            <small
              >{{ duration(c.until - now) }}
              {{ t("restantes", "remaining") }}</small
            >
          </template>
          <b v-else>{{
            !c.duty.available
              ? t("Fuera de servicio", "Off duty")
              : !c.left
                ? t("Turno agotado", "Shift exhausted")
                : t("Disponible", "Available")
          }}</b>
        </div>
        <button
          class="duty-toggle"
          type="button"
          :data-id="c.id"
          :disabled="disabled || !!c.trip"
          :aria-label="
            (c.duty.available
              ? t('Retirar del turno', 'Take off duty')
              : t('Activar turno', 'Enable duty')) +
            ' · ' +
            c.p.name
          "
          @click="
            perform({
              type: 'duty',
              person: c.id,
              available: !c.duty.available,
            })
          "
        >
          {{
            c.trip
              ? t("En misión", "On duty")
              : c.duty.available
                ? t("Retirar del turno", "Take off duty")
                : t("Activar turno", "Enable duty")
          }}
        </button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.fleet-ops {
  --edge: #dfebe8;
  --light: #f3f8f7;
  margin: 18px 0;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.fleet-grid {
  display: grid;
  grid-template-columns: minmax(280px, 1fr) minmax(0, 2.6fr);
  gap: 18px;
  align-items: start;
}
.panel,
.title6 > *,
.meters6 > *,
.crew6 > *,
.services6 span,
.state6 > *,
.fleet-pick span {
  min-width: 0;
  overflow-wrap: anywhere;
}
p,
small {
  display: block;
  font-size: 12px;
  line-height: 1.45;
  color: var(--muted);
  font-weight: 500;
}
small {
  margin-top: 3px;
}
h2 {
  font-size: 17px;
}
h3 {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  font-size: 15px;
}
h3 svg {
  color: var(--teal);
}
label {
  min-width: 0;
  margin: 0;
  font-size: 12px;
  font-weight: 600;
  color: #405d65;
}
select {
  min-width: 0;
  min-height: 40px;
  padding: 5px 9px;
  color: var(--ink);
  font-weight: 550;
  font-size: 13px;
  border-color: #cededd;
  text-overflow: ellipsis;
}
button:enabled:hover {
  background: var(--pale);
  color: var(--dark);
}
.caution {
  color: #a94912;
}
.none,
.fleet-list h2 {
  padding: 18px;
}
.filter6 {
  padding: 0 18px 14px;
  border-bottom: 1px solid var(--edge);
}
.vehicles6 {
  max-height: 510px;
  overflow: auto;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.fleet-pick {
  display: grid;
  width: 100%;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  text-align: left;
  padding: 12px 14px;
  border-left: 1px solid transparent;
}
.fleet-pick + .fleet-pick {
  border-top: 1px solid var(--edge);
}
.fleet-pick[aria-pressed="true"] {
  border-left-color: var(--teal);
  background: #e9f6f0;
  color: var(--dark);
}
.fleet-pick svg:first-child {
  padding: 7px;
  width: 34px;
  height: 34px;
  background: var(--light);
  color: #1e6465;
  border-radius: 9px;
}
.fleet-pick[aria-pressed="true"] svg:first-child {
  background: white;
}
.fleet-pick small {
  margin: 1px 0;
}
.fleet-pick:focus-visible {
  outline-offset: -3px;
}
.operations6,
.relief6 {
  display: grid;
  gap: 14px;
  grid-template-columns: minmax(0, 1fr);
}
.operations6,
.staff6 {
  padding: 20px;
}
.title6,
.state6,
.assign6,
.meters6 span {
  display: flex;
  align-items: center;
  gap: 10px;
}
.title6 {
  justify-content: space-between;
}
.balance6 {
  background: var(--pale);
  border-radius: 8px;
  color: var(--dark);
  font-size: 12px;
  padding: 7px 11px;
}
.balance6 b {
  display: block;
  margin-top: 2px;
}
.meters6,
.services6 {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 9px;
}
.meters6 > div {
  padding: 13px;
  background: var(--light);
  border-radius: 10px;
}
.meters6 span {
  color: #355760;
  font-weight: 600;
  font-size: 12px;
  gap: 5px;
}
.meters6 span svg {
  width: 15px;
  height: 15px;
}
.meters6 strong {
  font:
    800 19px Manrope,
    sans-serif;
  letter-spacing: -0.04em;
  display: block;
  line-height: 1.3;
  margin: 7px 0 4px;
}
meter {
  display: block;
  width: 100%;
  height: 9px;
  accent-color: var(--teal);
}
meter::-webkit-meter-bar {
  border: none;
  background: #d6e8e2;
}
meter::-webkit-meter-optimum-value {
  background: var(--teal);
}
meter::-webkit-meter-suboptimum-value {
  background: #d17d1a;
}
.state6 {
  color: #235d6f;
  padding: 0 2px;
}
.services6 button,
.save-relief,
.duty-toggle {
  min-height: 39px;
  padding: 7px 10px;
  font-size: 12px;
  font-weight: 650;
  color: var(--dark);
  border: 1px solid #c7dcd7;
  border-radius: 9px;
}
.services6 button {
  text-align: left;
  min-height: 58px;
}
.services6 button[data-service="breakdown"] {
  color: #a13d26;
  border-color: #efd5c8;
}
.services6 button[data-service="breakdown"]:enabled:hover {
  background: #fff2eb;
}
.services6 small {
  margin-top: 2px;
  font-size: 11px;
}
.relief6 {
  gap: 10px;
  border-top: 1px solid var(--edge);
  padding-top: 16px;
}
.assign6 {
  align-items: end;
}
.assign6 label {
  flex: 1;
}
[role="status"] {
  color: var(--dark);
}
.staff6 {
  margin-top: 18px;
}
.staff6 p {
  margin: 10px 0 16px;
}
.crew6 {
  display: grid;
  grid-template-columns: 1fr 0.9fr 1.2fr 142px;
  align-items: center;
  gap: 14px;
  padding: 13px 0;
  border-top: 1px solid var(--edge);
}
.crew6:last-child {
  padding-bottom: 0;
}
@media (max-width: 960px) {
  .fleet-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .fleet-list h2 {
    padding-bottom: 10px;
  }
  .vehicles6 {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    max-height: 194px;
    background: var(--edge);
    gap: 1px;
  }
  .fleet-pick {
    background: white;
    padding: 10px;
    gap: 7px;
  }
  .fleet-pick + .fleet-pick {
    border-top: 0;
  }
  .fleet-pick svg:last-child {
    display: none;
  }
  .crew6 {
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
}
@media (max-width: 620px) {
  .operations6,
  .staff6,
  .fleet-list h2 {
    padding: 14px;
  }
  .filter6 {
    padding: 0 14px 12px;
  }
  select {
    font-size: 16px;
  }
  .vehicles6 {
    grid-template-columns: 1fr 1fr;
  }
  .fleet-pick {
    grid-template-columns: 20px minmax(0, 1fr);
    font-size: 12px;
    padding: 9px 7px;
    gap: 6px;
  }
  .fleet-pick svg:first-child {
    width: 20px;
    height: 20px;
    padding: 0;
    background: transparent;
    align-self: start;
  }
  .operations6,
  .relief6 {
    gap: 12px;
  }
  .meters6 {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 7px;
  }
  .meters6 > div {
    padding: 10px;
  }
  .meters6 > div:first-child {
    grid-column: 1/-1;
  }
  .meters6 strong {
    font-size: 17px;
  }
  .services6 {
    grid-template-columns: 1fr;
  }
  .services6 button {
    min-height: 40px;
    padding: 8px 10px;
  }
  .services6 span {
    display: flex;
    gap: 2px 8px;
    align-items: center;
    justify-content: space-between;
    flex: 1;
    flex-wrap: wrap;
  }
  .services6 small {
    margin: 0;
  }
  .assign6 {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }
  .assign6 button {
    width: 100%;
  }
}
@media (max-width: 385px) {
  .title6 {
    flex-wrap: wrap;
  }
  .balance6 {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .meters6 span {
    font-size: 11px;
  }
  .crew6 {
    font-size: 12px;
  }
  .fleet-pick small {
    font-size: 11px;
  }
}
</style>
