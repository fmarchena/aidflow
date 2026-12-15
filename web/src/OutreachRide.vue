<script setup lang="ts">
import { ref, computed, watch } from "vue";
import {
  Route,
  CircleCheck,
  ArrowRight,
  CalendarCheck,
  Navigation,
  Undo2,
  Flag,
  XCircle,
  UsersRound,
  ChevronRight,
} from "lucide-vue-next";
import { roleName } from "./auth";
import { vehicleIcon } from "./fleetIcons";
import { cities, duration } from "./transport";
import { roadKm } from "./paths";
import { distance } from "./signals";
import type { T } from "./scenario";
import type { Point, Detail } from "./field";
import type { Entry, Volunteer, Ride } from "./community";

const props = defineProps<{
  t: T;
  detail: Detail;
  entry: Entry;
  inbox: Entry[];
  volunteer: Volunteer;
  today: string;
  site: Point;
  busy: boolean;
  enabled: boolean;
  decide: (
    decision: Record<string, unknown>,
    success: string,
  ) => Promise<boolean>;
}>();
const emit = defineEmits<{ open: [entry: Entry] }>();
const { t } = props;
const board = computed(() => props.detail.board);
const fleetRide = computed(() => props.volunteer.mode === "ride");
const delivery = computed(() =>
  board.value.deliveries.filter(
    (d) => !["received", "cancelled"].includes(d.status),
  ),
);
const fleet = computed(() =>
  board.value.vehicles.filter(
    (v) =>
      !["bike", "truck"].includes(v.kind) &&
      !delivery.value.some((d) => d.vehicle === v.id) &&
      !board.value.rides.some((r) => r.vehicle === v.id),
  ),
);
function qualified(person: Detail["crew"][number]) {
  return (
    person.active &&
    person.ready !== false &&
    person.approved !== false &&
    ["driver", "volunteer", "responder"].includes(person.role)
  );
}
const crew = computed(() =>
  props.detail.crew.filter(
    (p) =>
      qualified(p) &&
      !delivery.value.some((d) => d.operator === p.id) &&
      !board.value.rides.some((r) => r.driver === p.id),
  ),
);
const vehicle = ref("");
const driver = ref("");
const seats = ref(1);
const verified = ref(false);
const ride = computed(() => props.entry.ride);
const from = computed(() => props.volunteer.place);
const to = computed(() => props.site.place);
const join = ref("");
const host = computed(() => props.inbox.find((e) => e.id === ride.value?.join));
const occupants = computed(() => {
  const result = new Map<string, Entry[]>();
  for (const e of props.inbox) {
    const id = e.ride?.join;
    if (!id || e.stage === "cancelled") continue;
    if (!result.has(id)) result.set(id, []);
    result.get(id)!.push(e);
  }
  return result;
});
const companions = computed(() => occupants.value.get(props.entry.id) ?? []);
// A car owner offers spare seats. For a fleet reservation, the first
// passenger already occupies one of the verified non-driver seats.
function additional(e: Entry) {
  if (e.help.type !== "volunteer" || !e.ride || e.ride.join) return 0;
  if (e.help.mode === "own") return e.help.seats;
  return e.help.mode === "ride" ? Math.max(0, e.ride.seats - 1) : 0;
}
const destinations = computed(() => {
  const points = new Map(board.value.nodes.map((n) => [n.id, n.place]));
  return new Map(board.value.calls.map((c) => [c.id, points.get(c.site)]));
});
const options = computed(() => {
  if (!fleetRide.value || props.entry.stage !== "approved") return [];
  return props.inbox
    .flatMap((e) => {
      if (
        e.id === props.entry.id ||
        e.help.type !== "volunteer" ||
        !e.call ||
        e.stage !== "planned" ||
        !e.ride ||
        e.ride.join ||
        e.help.place !== from.value ||
        destinations.value.get(e.call) !== to.value ||
        e.help.date !== props.volunteer.date ||
        e.ride.at.slice(0, 10) !== props.volunteer.date ||
        e.ride.minutes * 2 >= props.volunteer.hours * 60
      )
        return [];
      const free = additional(e) - (occupants.value.get(e.id)?.length ?? 0);
      return free > 0 ? [{ entry: e, ride: e.ride, free }] : [];
    })
    .sort((a, b) => a.ride.at.localeCompare(b.ride.at));
});
const shared = computed(() =>
  options.value.find((o) => o.entry.id === join.value),
);
const alias = (e: Entry) =>
  [e.alias, e.id.slice(0, 8)].filter(Boolean).join(" · ");
const vehicleInfo = computed(() =>
  board.value.vehicles.find(
    (v) =>
      v.id ===
      (ride.value?.join
        ? host.value?.ride?.vehicle
        : (ride.value?.vehicle ??
          (join.value ? shared.value?.ride.vehicle : vehicle.value))),
  ),
);
const assignedDriver = computed(() =>
  props.detail.crew.find((p) => p.id === ride.value?.driver),
);
const unavailable = computed(
  () =>
    props.entry.stage === "planned" &&
    fleetRide.value &&
    !ride.value?.join &&
    (!assignedDriver.value || !qualified(assignedDriver.value)),
);
const needsFleet = computed(
  () => fleetRide.value && (!fleet.value.length || !crew.value.length),
);
watch(fleet, (list) => {
  if (!list.some((v) => v.id === vehicle.value)) vehicle.value = "";
});
watch(crew, (list) => {
  if (!list.some((p) => p.id === driver.value)) driver.value = "";
});
const readyFleet = computed(
  () =>
    !fleetRide.value ||
    (fleet.value.some((v) => v.id === vehicle.value) &&
      crew.value.some((p) => p.id === driver.value)),
);
const airborneOrSea = computed(() =>
  ["plane", "small_plane", "helicopter", "boat"].includes(
    vehicleInfo.value?.kind ?? "",
  ),
);
const route = computed(() => {
  const there = roadKm(from.value, to.value);
  const back = roadKm(to.value, from.value);
  if (airborneOrSea.value || there === null || back === null) return null;
  return {
    there,
    back,
    minutes: Math.max(5, Math.ceil((Math.max(there, back) * 60) / 40 / 5) * 5),
  };
});
const straight = computed(() =>
  Math.round(distance(cities[from.value], cities[to.value])),
);
const at = ref("");
const minutes = ref<number | undefined>(route.value?.minutes);
const maximum = computed(() => Math.min(480, props.volunteer.hours * 30 - 1));
const service = computed(
  () =>
    props.volunteer.hours * 60 -
    2 *
      Number(
        ride.value?.minutes ?? shared.value?.ride.minutes ?? minutes.value,
      ),
);
const validMinutes = computed(
  () =>
    Number.isInteger(minutes.value) &&
    Number(minutes.value) > 0 &&
    Number(minutes.value) <= maximum.value,
);
watch(airborneOrSea, () => {
  minutes.value = route.value?.minutes;
});
watch(
  [at, driver, vehicle, minutes, seats, join, () => shared.value?.entry.id],
  () => {
    verified.value = false;
  },
);
const valid = computed(
  () =>
    verified.value &&
    (join.value
      ? !!shared.value
      : readyFleet.value && validMinutes.value && !!at.value),
);
async function plan() {
  if (!valid.value) return;
  const data: Ride = shared.value
    ? {
        join: shared.value.entry.id,
        vehicle: null,
        driver: null,
        seats: 0,
        at: shared.value.ride.at,
        minutes: shared.value.ride.minutes,
        verified: true,
      }
    : {
        vehicle: fleetRide.value ? vehicle.value : null,
        driver: fleetRide.value ? driver.value : null,
        seats: fleetRide.value ? seats.value : 0,
        at: props.volunteer.date + "T" + at.value,
        minutes: Number(minutes.value),
        verified: true,
      };
  await props.decide(
    { type: "plan", id: props.entry.id, ride: data },
    data.join
      ? t(
          "Plaza reservada. La ficha del viaje principal controla las etapas del grupo.",
          "Seat reserved. Update the group from the main trip.",
        )
      : t(
          "Traslado planificado. Confirma cada etapa con el equipo.",
          "Travel planned. Confirm each step with the team.",
        ),
  );
}
const next = computed(
  () =>
    ({
      planned: {
        stage: "outbound",
        label: t("Confirmar salida", "Confirm departure"),
        icon: Navigation,
      },
      outbound: {
        stage: "serving",
        label: t(
          "Confirmar llegada e inicio del servicio",
          "Confirm arrival and start service",
        ),
        icon: Flag,
      },
      serving: {
        stage: "returning",
        label: t("Confirmar salida de regreso", "Confirm return departure"),
        icon: Undo2,
      },
      returning: {
        stage: "completed",
        label: t("Confirmar regreso y cierre", "Confirm safe return and close"),
        icon: CircleCheck,
      },
    })[props.entry.stage as "planned" | "outbound" | "serving" | "returning"],
);
async function step(stage: string) {
  if (
    (ride.value?.join && stage !== "cancelled") ||
    (stage === "cancelled" && companions.value.length)
  )
    return;
  if (
    stage === "cancelled" &&
    !window.confirm(
      t(
        "¿Cancelar esta movilización y liberar las asignaciones?",
        "Cancel this journey and release reservations?",
      ),
    )
  )
    return;
  await props.decide(
    { type: "step", id: props.entry.id, stage },
    stage === "completed"
      ? t(
          "Regreso registrado. Movilización finalizada.",
          "Return recorded. Journey completed.",
        )
      : stage === "cancelled"
        ? t("Movilización cancelada.", "Journey cancelled.")
        : t(
            "Etapa registrada en el seguimiento.",
            "Step recorded in tracking.",
          ),
  );
}
</script>
<template>
  <div class="stack mobility">
    <h2><Route />{{ t("Movilización", "Volunteer travel") }}</h2>
    <div class="path">
      <b>{{ cities[from].name }} <ArrowRight /> {{ cities[to].name }}</b>
      <p v-if="from === to">
        {{
          t(
            "Misma localidad. Acuerda el punto de encuentro y verifica el trayecto local.",
            "Same locality. Agree on a meeting point and check the local route.",
          )
        }}
      </p>
      <p v-else-if="route">
        {{ t("Por carretera", "By road") }} · {{ route.there }} km
        {{ t("ida", "outbound") }} · {{ route.back }} km
        {{ t("regreso", "return") }} · {{ route.there + route.back }} km
        {{ t("en total", "total") }}
      </p>
      <p v-else>
        ≈ {{ straight }} km
        {{
          t(
            "en línea recta. Confirma el recorrido y el tiempo real con el equipo.",
            "in a straight line. Confirm the actual route and duration with the team.",
          )
        }}
      </p>
    </div>
    <p
      v-if="entry.stage === 'approved' && volunteer.date < today"
      class="issue"
    >
      {{
        t(
          "La fecha ofrecida ya pasó. Cancela la movilización para liberar el cupo.",
          "The offered date has passed. Cancel the journey to release this spot.",
        )
      }}
    </p>
    <template v-else-if="entry.stage === 'approved' && enabled">
      <form class="stack" @submit.prevent="plan">
        <template v-if="fleetRide">
          <label
            >{{ t("Cómo movilizar a la persona", "Travel arrangements") }}
            <select name="ride-join" v-model="join">
              <option value="">
                {{
                  t(
                    "Reservar un vehículo de la flota",
                    "Reserve a fleet vehicle",
                  )
                }}
              </option>
              <option v-if="join && !shared" disabled :value="join">
                {{ t("Viaje sin disponibilidad", "Trip no longer available") }}
              </option>
              <option
                v-for="o in options"
                :key="o.entry.id"
                :value="o.entry.id"
              >
                {{ o.ride.at.slice(11) }} · {{ alias(o.entry) }} · {{ o.free }}
                {{ o.free === 1 ? t("libre", "free") : t("libres", "free") }}
              </option>
            </select>
          </label>
          <p v-if="!join">
            {{
              options.length
                ? t(
                    "También puedes reservar una plaza en un viaje de la lista. Coinciden la fecha y las localidades de ida y destino.",
                    "You can also book a seat on a listed trip with a matching date, origin and destination.",
                  )
                : t(
                    "No hay viajes compatibles con plazas libres para esta ruta, fecha y disponibilidad.",
                    "No matching trips have spare seats for this route, date and availability.",
                  )
            }}
          </p>
        </template>
        <template v-if="shared">
          <p>
            <UsersRound />
            {{
              shared.entry.help.type === "volunteer" &&
              shared.entry.help.mode === "own"
                ? t("Vehículo del voluntario", "Volunteer vehicle")
                : vehicleInfo?.name
            }}
            · {{ shared.free }}
            {{
              shared.free === 1
                ? t("plaza disponible", "seat left")
                : t("plazas disponibles", "seats left")
            }}
          </p>
          <p>
            <CalendarCheck /> {{ shared.ride.at.replace("T", " · ") }}
            {{ t("hora de Panamá", "Panama time") }} ·
            {{ shared.ride.minutes }} min {{ t("por trayecto", "each way") }}
          </p>
          <div class="budget" role="status">
            <b
              >{{ duration(service) }}
              {{ t("para el servicio", "for service") }}</b
            >
            <span
              >{{ duration(shared.ride.minutes * 2) }}
              {{ t("de traslado en total", "total travel") }}</span
            >
          </div>
        </template>
        <p v-else-if="join" class="issue" role="alert">
          {{
            t(
              "El viaje ya no admite pasajeros. Selecciona otro traslado.",
              "The ride is no longer available. Choose another trip.",
            )
          }}
        </p>
        <template v-else>
          <template v-if="fleetRide">
            <p>
              {{
                t(
                  "El vehículo y su responsable quedarán reservados hasta el regreso o la cancelación.",
                  "The vehicle and driver will be reserved until return or cancellation.",
                )
              }}
            </p>
            <p v-if="needsFleet" class="issue">
              {{
                t(
                  "Revisa Equipo y flota. Se requiere un vehículo de pasajeros libre y una persona habilitada disponible.",
                  "Check Team & fleet. A free passenger vehicle and an available, qualified operator are required.",
                )
              }}
            </p>
            <div class="pick">
              <label
                >{{ t("Vehículo", "Vehicle")
                }}<select v-model="vehicle" name="ride-vehicle" required>
                  <option disabled value="">
                    {{ t("Selecciona", "Choose") }}
                  </option>
                  <option v-for="v in fleet" :key="v.id" :value="v.id">
                    {{ v.name }}
                  </option>
                </select></label
              >
              <label
                >{{ t("Responsable", "Operator")
                }}<select v-model="driver" name="ride-driver" required>
                  <option disabled value="">
                    {{ t("Selecciona", "Choose") }}
                  </option>
                  <option v-for="p in crew" :key="p.id" :value="p.id">
                    {{ p.username }} · {{ roleName(p.role, t) }}
                  </option>
                </select></label
              >
            </div>
            <label
              >{{
                t(
                  "Plazas para pasajeros, incluida esta persona y sin contar a quien conduce",
                  "Passenger seats including this volunteer, excluding the operator",
                )
              }}<input
                name="ride-seats"
                type="number"
                required
                min="1"
                :max="vehicleInfo?.kind === 'car' ? 8 : 60"
                v-model.number="seats"
            /></label>
          </template>
          <div class="pick">
            <label
              >{{ t("Salida (hora de Panamá)", "Departure (Panama time)")
              }}<input
                name="ride-time"
                type="time"
                step="60"
                required
                v-model="at"
            /></label>
            <label
              >{{ t("Minutos por trayecto", "Minutes each way")
              }}<input
                name="ride-minutes"
                type="number"
                required
                min="1"
                :max="maximum"
                v-model.number="minutes"
            /></label>
          </div>
          <p v-if="route">
            {{
              t(
                "Referencia a 40 km/h para el tramo más largo",
                "Estimate at 40 km/h for the longer leg",
              )
            }}
            · {{ route.minutes }} min.
            {{
              t(
                "Ajusta según condiciones reales.",
                "Adjust for actual conditions.",
              )
            }}
          </p>
          <p v-if="!validMinutes" class="issue">
            {{ t("Indica entre 1 y", "Allow 1 to") }} {{ maximum }}
            {{
              t(
                "minutos por trayecto y reserva tiempo de servicio.",
                "minutes each way and leave time for service.",
              )
            }}
          </p>
          <div v-else class="budget" role="status">
            <b
              >{{ duration(service) }}
              {{ t("para el servicio", "for service") }}</b
            ><span
              >{{ duration(Number(minutes) * 2) }}
              {{ t("de traslado en total", "total travel") }}</span
            >
          </div>
        </template>
        <label class="ice confirm"
          ><input
            name="ride-verified"
            type="checkbox"
            required
            v-model="verified"
          />{{
            join
              ? t(
                  "Confirmé el consentimiento de ambas partes, los permisos, el seguro, la plaza y los acuerdos de ida y regreso.",
                  "I confirmed both parties’ consent, permits, insurance, the seat and round-trip arrangements.",
                )
              : volunteer.mode === "self"
                ? t(
                    "Confirmé el itinerario de ida y regreso con la persona.",
                    "I confirmed the round trip with the volunteer.",
                  )
                : t(
                    "Verifiqué el itinerario de ida y regreso, licencias, seguro y plazas disponibles.",
                    "I verified the round trip, operator credentials, insurance and available seats.",
                  )
          }}</label
        >
        <button class="primary plan-ride" :disabled="busy || !valid">
          <CalendarCheck />{{
            join
              ? t("Reservar plaza compartida", "Book shared seat")
              : t("Confirmar plan de viaje", "Confirm travel plan")
          }}
        </button>
      </form>
    </template>
    <template v-if="ride">
      <p>
        <CalendarCheck /> {{ ride.at.replace("T", " · ") }}
        {{ t("hora de Panamá", "Panama time") }} · {{ ride.minutes }} min
        {{ t("por trayecto", "each way") }}
      </p>
      <p v-if="ride.vehicle">
        <component :is="vehicleIcon(vehicleInfo?.kind)" />
        {{ vehicleInfo?.name }} ·
        {{
          assignedDriver?.username ??
          t("Responsable anterior", "Former operator")
        }}
        · {{ ride.seats }}
        {{ ride.seats === 1 ? t("plaza", "seat") : t("plazas", "seats") }}
      </p>
      <div class="budget">
        <b>{{ duration(service) }} {{ t("para el servicio", "for service") }}</b
        ><span
          >{{ duration(ride.minutes * 2) }}
          {{ t("de traslado en total", "total travel") }}</span
        >
      </div>
      <div v-if="ride.join" class="travel-party">
        <b><UsersRound /> {{ t("Viaje compartido", "Shared ride") }}</b>
        <p v-if="entry.stage !== 'cancelled'">
          {{
            t(
              "Las etapas de todo el grupo se registran desde la ficha principal.",
              "The main trip controls travel updates for the entire group.",
            )
          }}
        </p>
        <button
          v-if="host"
          type="button"
          class="secondary ride-host"
          @click="emit('open', host)"
        >
          {{ t("Viaje principal", "Main trip") }} · {{ alias(host)
          }}<ChevronRight />
        </button>
        <p v-else>
          {{ t("Viaje principal", "Main trip") }} · {{ ride.join.slice(0, 8) }}
        </p>
      </div>
      <div
        v-else-if="additional(entry) && entry.stage !== 'cancelled'"
        class="travel-party"
      >
        <b
          ><UsersRound /> {{ t("Acompañantes", "Other passengers") }} ·
          {{ companions.length }} / {{ additional(entry) }}</b
        >
        <p v-if="entry.stage === 'planned'" class="free-seats">
          {{ t("Plazas adicionales disponibles", "Spare seats available") }} ·
          {{ Math.max(0, additional(entry) - companions.length) }}
        </p>
        <button
          v-for="person in companions"
          :key="person.id"
          class="secondary ride-passenger"
          type="button"
          @click="emit('open', person)"
        >
          {{ alias(person) }}<ChevronRight />
        </button>
        <p v-if="companions.length && entry.stage !== 'completed'">
          {{
            t(
              "Cada etapa que confirmes se registrará para todo el grupo.",
              "Each step you confirm will be recorded for the entire group.",
            )
          }}
        </p>
        <p v-if="companions.length && entry.stage === 'planned'">
          {{
            t(
              "Para cancelar este viaje, cancela primero cada plaza desde la ficha del acompañante.",
              "To cancel this trip, cancel each passenger’s shared seat first.",
            )
          }}
        </p>
      </div>
      <p v-if="unavailable" class="issue">
        {{
          t(
            "La persona asignada ya no está habilitada. Revisa el equipo antes de confirmar la salida.",
            "The assigned operator is no longer active or eligible. Check the team before departure.",
          )
        }}
      </p>
      <template v-else-if="enabled && next && !ride.join">
        <p>
          {{
            t(
              "Registra la etapa solo cuando el equipo confirme que ocurrió.",
              "Record a step only when the team confirms it happened.",
            )
          }}
        </p>
        <button
          type="button"
          class="primary"
          :data-next="next.stage"
          :disabled="busy"
          @click="step(next.stage)"
        >
          <component :is="next.icon" />{{ next.label }}
        </button>
      </template>
    </template>
    <button
      v-if="
        enabled &&
        ['planned', 'approved'].includes(entry.stage) &&
        !companions.length
      "
      type="button"
      data-next="cancelled"
      class="cancel"
      :disabled="busy"
      @click="step('cancelled')"
    >
      <XCircle />{{
        ride?.join
          ? t("Cancelar plaza compartida", "Cancel shared seat")
          : t("Cancelar movilización", "Cancel journey")
      }}
    </button>
  </div>
</template>
<style scoped>
.mobility {
  border-top: 1px solid var(--line);
}
.travel-party {
  display: grid;
  gap: 10px;
  grid-template-columns: minmax(0, 1fr);
  border-top: 1px solid var(--line);
  padding-top: 12px;
}
.travel-party b {
  font-size: 14px;
  color: var(--dark);
}
.travel-party button {
  justify-content: space-between;
  padding: 8px 12px;
  text-align: left;
}
.field .mobility h2 {
  padding-top: 16px;
}
.path {
  display: grid;
  gap: 5px;
}
.path svg {
  color: var(--teal);
}
.budget {
  display: flex;
  gap: 6px 12px;
  justify-content: space-between;
  flex-wrap: wrap;
  background: var(--pale);
  padding: 12px;
  border-radius: 10px;
  font-size: 13px;
  color: var(--dark);
}
.field .confirm {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  line-height: 1.5;
}
.field .confirm input {
  min-height: 17px;
}
.field .cancel,
.field .issue {
  color: #99331c;
}
.cancel {
  min-height: 44px;
}
.field .mobility .primary {
  padding: 8px 14px;
}
.field .mobility input[type="time"] {
  display: block;
  -webkit-appearance: none;
  appearance: none;
}
</style>
