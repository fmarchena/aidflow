<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import {
  ArrowRight,
  Check,
  Clipboard,
  Clock3,
  MapPin,
  RefreshCw,
  ShieldCheck,
  Truck,
} from "lucide-vue-next";
import { ApiError } from "./api";
import {
  community,
  skillName,
  type Help,
  type Listing,
  type Progress,
  type Stage,
  type Trace,
} from "./community";
import { cities, countries } from "./transport";
import type { T } from "./scenario";

const props = defineProps<{
  t: T;
  en: boolean;
  code: string;
  demo: boolean;
  preview?: Help;
  request?: Listing;
}>();
const { t } = props;
const emit = defineEmits<{ lock: [busy: boolean] }>();
const key = ref(props.code);
const copied = ref(""),
  warning = ref(""),
  busy = ref(false),
  confirming = ref(false);
const record = ref<Progress>();
const trace = computed(() => record.value?.trace);
const town = (id: number) =>
  cities[id].name + " · " + countries[cities[id].country];
const stamp = (s: string) =>
  new Date(s).toLocaleString(props.en ? "en-US" : "es-PA", {
    dateStyle: "medium",
    timeStyle: "short",
    timeZone: "America/Panama",
  });
const qty = (q: number) => (q + " " + (record.value?.unit || "")).trim();
function stage(s: Stage) {
  return {
    pending: t("Pendiente de revisión", "Awaiting review"),
    approved: t("Voluntariado aprobado", "Volunteer approved"),
    adopted: t("Oferta en evaluación", "Offer under review"),
    declined: t("Oferta no aceptada", "Offer declined"),
    withdrawn: t("Oferta retirada", "Offer withdrawn"),
    planned: t("Movilización programada", "Travel scheduled"),
    outbound: t("En camino al servicio", "Outbound"),
    serving: t("En servicio", "On duty"),
    returning: t("De regreso", "Returning"),
    completed: t("Servicio completado", "Service completed"),
    cancelled: t("Movilización cancelada", "Travel cancelled"),
  }[s];
}
const status = computed(() => {
  const x = trace.value;
  if (!x) return record.value ? stage(record.value.stage) : "";
  if (x.status === "rejected")
    return t("Donación rechazada", "Donation declined");
  if (x.status === "offered")
    return t("Donación en revisión", "Donation under review");
  if (x.status === "approved")
    return t("Aprobada para recepción", "Approved for intake");
  if (x.held) return t("En revisión de calidad", "Under quality review");
  if (x.untracked) return t("Trazabilidad parcial", "Partial traceability");
  if (x.delivered > 0 && x.delivered === x.accepted)
    return t("Entrega confirmada", "Delivery confirmed");
  if (x.delivered > 0) return t("Entrega parcial", "Partially delivered");
  if (x.arrived)
    return t(
      "Llegada pendiente de confirmación",
      "Awaiting receipt confirmation",
    );
  if (x.en_route) return t("En camino", "In transit");
  if (x.reserved) return t("Reservada para despacho", "Reserved for dispatch");
  if (x.lost === x.accepted && x.accepted > 0)
    return t("Pérdida registrada", "Loss recorded");
  return t("Recibida en acopio", "Received at hub");
});
const balances = computed(() => {
  const x = trace.value;
  if (!x) return [];
  return [
    [t("En acopio", "At hub"), x.stored],
    [t("Reservado", "Reserved"), x.reserved],
    [t("En camino", "In transit"), x.en_route],
    [
      t("Llegó, pendiente de recepción", "Arrived, awaiting acceptance"),
      x.arrived,
    ],
    [t("Pérdidas registradas", "Reported losses"), x.lost],
    [t("Sin atribución confirmada", "Unconfirmed allocation"), x.untracked],
  ] as [string, number][];
});
function preview() {
  const help =
    props.preview ??
    ({
      type: "gift",
      source: "company",
      origin: "PAN",
      qty: 24,
      food: false,
      expires: null,
    } as Help);
  const request = props.request;
  const place = request?.place ?? 1159146487;
  const created = new Date().toISOString();
  const q = help.type === "gift" ? help.qty : 0;
  const trace: Trace | null = q
    ? {
        status: "received",
        offered: q,
        approved: q,
        accepted: q,
        stored: 0,
        reserved: 0,
        en_route: 0,
        arrived: 0,
        delivered: q,
        lost: 0,
        untracked: 0,
        destinations: [{ place, qty: q }],
      }
    : null;
  const sample: Stage[] = trace
    ? ["pending", "adopted"]
    : [
        "pending",
        "approved",
        "planned",
        "outbound",
        "serving",
        "returning",
        "completed",
      ];
  record.value = {
    created,
    help,
    trace,
    place,
    origin: request?.origin ?? 1159150667,
    goods: request?.goods?.name ?? t("Agua potable", "Drinking water"),
    unit: request?.goods?.unit ?? "L",
    stage: sample.at(-1)!,
    history: sample.map((stage) => ({ at: created, stage })),
    ride: null,
  };
}
onMounted(() => {
  if (props.demo) preview();
  else if (props.code) void lookup();
});
async function copy() {
  try {
    await navigator.clipboard.writeText(props.code);
    copied.value = t("Código copiado.", "Code copied.");
  } catch {
    copied.value = t(
      "Selecciona y copia el código manualmente.",
      "Select and copy your code manually.",
    );
  }
}
async function lookup(withdraw = false) {
  if (busy.value || props.demo) return;
  if (!/^[0-9a-f]{48}$/i.test(key.value)) {
    warning.value = t(
      "Ingresa los 48 caracteres del código.",
      "Enter all 48 characters of the code.",
    );
    return;
  }
  busy.value = true;
  emit("lock", true);
  warning.value = "";
  confirming.value = false;
  try {
    record.value = await community<Progress>(withdraw ? "withdraw" : "track", {
      code: key.value,
    });
  } catch (error) {
    const http = error instanceof ApiError ? error.status : 0;
    if (http === 404 || http === 409) record.value = undefined;
    warning.value =
      http === 404
        ? t(
            "No se encontró la oferta. Comprueba el código.",
            "Offer not found. Check your code.",
          )
        : http === 409
          ? t(
              "La oferta ya no se puede retirar. Actualiza el seguimiento.",
              "The offer can no longer be withdrawn. Refresh tracking.",
            )
          : t(
              "No se pudo confirmar el estado. Comprueba tu conexión y consulta de nuevo.",
              "Could not confirm the status. Check your connection and try again.",
            );
  } finally {
    busy.value = false;
    emit("lock", false);
  }
}
</script>
<template>
  <div class="tracker">
    <div class="ticket" v-if="code && record?.stage !== 'withdrawn'">
      <strong
        ><ShieldCheck />{{ t("Oferta registrada", "Offer registered") }}</strong
      >
      <p>
        {{
          t(
            "Guarda este código en privado antes de cerrar. Quien lo tenga puede consultar la oferta y retirarla mientras esté pendiente.",
            "Save your private code before closing. Anyone with it can check the offer and withdraw it while pending.",
          )
        }}
      </p>
      <code data-ticket>{{ code }}</code>
      <button class="secondary" @click="copy">
        <Clipboard />{{ t("Copiar código", "Copy code") }}
      </button>
      <small role="status">{{ copied }}</small>
    </div>
    <form
      v-else-if="!demo && !record"
      @submit.prevent="lookup()"
      autocomplete="off"
    >
      <label
        >{{ t("Código privado de seguimiento", "Private tracking code") }}
        <input
          name="code"
          v-model.trim="key"
          type="password"
          autocomplete="off"
          autocapitalize="none"
          :spellcheck="false"
          minlength="48"
          maxlength="48"
          required
          :disabled="busy"
          :placeholder="t('48 caracteres', '48 characters')"
          :aria-description="t('48 caracteres', '48 characters')"
        />
      </label>
      <button class="primary" :disabled="busy">
        {{ t("Consultar estado", "Check status") }}<ArrowRight />
      </button>
    </form>
    <p v-if="warning" role="alert">{{ warning }}</p>
    <p v-if="busy" role="status">{{ t("Consultando…", "Checking…") }}</p>
    <template v-if="record">
      <h3 aria-live="polite" data-status>{{ status }}</h3>
      <p v-if="record.place">
        <MapPin />
        {{
          record.help.type === "gift"
            ? t("Destino solicitado", "Requested destination")
            : t("Destino del servicio", "Service destination")
        }}
        · {{ town(record.place) }}
      </p>
      <p v-if="record.origin">
        {{ t("Centro", "Hub") }} · {{ town(record.origin) }}
      </p>
      <template v-if="record.help.type === 'gift'">
        <h4>
          {{ record.goods || t("Donación", "Donation") }} ·
          {{ qty(record.help.qty) }} {{ t("ofrecidos", "offered") }}
        </h4>
        <template v-if="trace"
          ><p v-if="trace.held">
            {{ qty(trace.held) }} ·
            {{
              t(
                "Apartado para revisión. Aún no cuenta como entregado.",
                "On hold for review. Not yet delivered.",
              )
            }}
          </p>
          <dl>
            <div>
              <dt>{{ t("Aprobado", "Approved") }}</dt>
              <dd>{{ qty(trace.approved) }}</dd>
            </div>
            <div>
              <dt>{{ t("Aceptado en acopio", "Accepted at hub") }}</dt>
              <dd>{{ qty(trace.accepted) }}</dd>
            </div>
            <div class="delivered">
              <dt>{{ t("Entrega confirmada", "Delivery confirmed") }}</dt>
              <dd>{{ qty(trace.delivered) }}</dd>
            </div>
          </dl>
          <div v-if="trace.accepted > 0">
            <progress
              :max="trace.accepted"
              :value="trace.delivered"
              :aria-label="
                t(
                  'Entregado del total recibido',
                  'Delivered out of total accepted',
                )
              "
            />
            <dl v-if="balances.some(([, q]) => q > 0)">
              <template v-for="[name, q] in balances" :key="name"
                ><div v-if="q > 0">
                  <dt>{{ name }}</dt>
                  <dd>{{ qty(q) }}</dd>
                </div></template
              >
            </dl>
            <template v-if="trace.destinations.length">
              <h4>{{ t("Entregas por localidad", "Deliveries by city") }}</h4>
              <dl>
                <div v-for="dest in trace.destinations" :key="dest.place">
                  <dt>{{ town(dest.place) }}</dt>
                  <dd>{{ qty(dest.qty) }}</dd>
                </div>
              </dl>
            </template>
          </div>
        </template>
      </template>
      <template v-else>
        <h4>
          {{ skillName(record.help.skill, t) }} · {{ record.help.hours }} h
        </h4>
        <p>
          {{ t("Salida", "Starting point") }} · {{ town(record.help.place) }} ·
          {{ record.help.date }}
        </p>
        <p v-if="record.help.mode === 'own'">
          <Truck /> {{ t("Vehículo propio", "Own vehicle") }} ·
          {{ record.help.seats }} {{ t("plazas extra", "extra seats") }} ·
          {{ record.help.kg }} kg
        </p>
        <p v-else>
          {{
            record.help.mode === "ride"
              ? t("Transporte solicitado", "Ride requested")
              : t("Traslado por cuenta propia", "Independent travel")
          }}
        </p>
        <p v-if="record.ride && record.stage !== 'cancelled'">
          <Clock3 />
          {{ t("Hora de salida en Panamá", "Departure, Panama time") }} ·
          {{ record.ride.at.replace("T", " ") }} · {{ record.ride.minutes }}
          {{ t("min por trayecto", "min each way") }}
        </p>
        <small
          v-if="record.stage === 'pending' || record.stage === 'approved'"
          >{{
            t(
              "Espera las instrucciones del equipo antes de viajar.",
              "Wait for the team's instructions before traveling.",
            )
          }}</small
        >
      </template>
      <template v-if="record.help.type === 'volunteer' || !trace">
        <h4>
          {{ t("Historial", "History")
          }}{{ demo ? "" : " · " + t("Hora de Panamá", "Panama time") }}
        </h4>
        <ol>
          <li v-for="(step, i) in record.history" :key="i">
            <Check /> {{ stage(step.stage) }}
            <small v-if="!demo">{{ stamp(step.at) }}</small>
          </li>
        </ol>
      </template>
    </template>
    <div class="buttons" v-if="!demo && (record || code)">
      <button class="secondary" :disabled="busy" @click="lookup()">
        <RefreshCw />{{ t("Actualizar", "Refresh") }}
      </button>
      <button
        v-if="record?.stage === 'pending' && !confirming"
        data-action="withdraw"
        class="text"
        :disabled="busy"
        @click="confirming = true"
      >
        {{ t("Retirar oferta", "Withdraw offer") }}
      </button>
    </div>
    <div class="confirm" v-if="confirming">
      <p>
        {{
          t(
            "Si retiras la oferta se eliminarán tus datos de contacto. Esta acción es definitiva.",
            "Withdrawal removes your contact information. This action is permanent.",
          )
        }}
      </p>
      <div class="buttons">
        <button class="secondary" @click="confirming = false">
          {{ t("Volver", "Go back") }}</button><button
          class="secondary danger"
          data-action="confirm-withdraw"
          @click="lookup(true)"
        >
          {{ t("Confirmar retiro", "Confirm withdrawal") }}
        </button>
      </div>
    </div>
  </div>
</template>
<style scoped>
.tracker {
  padding: 18px 20px 22px;
  overflow-wrap: anywhere;
}
.ticket {
  background: var(--pale);
  padding: 15px;
  color: #174b43;
  border-radius: 10px;
}
.ticket strong {
  display: flex;
  gap: 7px;
  align-items: center;
  font-size: 16px;
}
code {
  display: block;
  user-select: all;
  font-size: 16px;
  margin: 10px 0;
  color: #0a3029;
  letter-spacing: 0.02em;
  word-break: break-all;
}
.ticket small {
  margin-left: 9px;
}
p {
  margin: 6px 0;
}
form {
  padding: 0;
}
form .primary {
  width: 100%;
}
small {
  font-size: 13px;
  color: #48606a;
}
h3 {
  color: var(--dark);
  font:
    800 22px/1.24 Manrope,
    sans-serif;
  margin: 13px 0;
}
h4 {
  font-size: 15px;
  margin: 15px 0 8px;
}
progress {
  width: 100%;
  accent-color: var(--teal);
}
dl,
ol {
  padding: 0;
  margin: 0 0 7px;
}
dl div,
li {
  display: flex;
  gap: 8px;
  align-items: center;
  justify-content: space-between;
  border-top: 1px solid var(--line);
  padding: 8px 0;
}
dd {
  margin: 0;
  font-weight: 700;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.delivered,
li svg {
  color: var(--dark);
  font-weight: 700;
}
li {
  flex-wrap: wrap;
  justify-content: flex-start;
}
li small {
  margin-left: auto;
}
.buttons {
  flex-wrap: wrap;
  margin-top: 15px;
}
.buttons button {
  min-height: 42px;
}
.danger,
[role="alert"] {
  color: #9b351c;
}
.confirm {
  margin-top: 16px;
}
@media (max-width: 400px) {
  .tracker {
    padding: 13px;
  }
  .buttons {
    gap: 7px;
  }
  .buttons button {
    padding: 0 8px;
    font-size: 13px;
  }
}
</style>
