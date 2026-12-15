<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  ChevronDown,
  Copy,
  UsersRound,
  WifiOff,
  CheckCheck,
  ClipboardCheck,
} from "lucide-vue-next";
import { liveClock, problem } from "./liveClock";
import type { T } from "./scenario";
import type { Command } from "./live";

const props = defineProps<{ controller: ReturnType<typeof liveClock>; t: T }>();
const {
  s,
  time,
  send,
  room,
  sync,
  readOnly,
  busy,
  guest,
  invite,
  revoke,
  join,
  leave,
  queue,
  resolve,
  issue,
  read,
} = props.controller;
const group = ref<HTMLDetailsElement>(),
  codeInput = ref<HTMLInputElement>();
const name = ref("Red de respuesta"),
  region = ref("Panamá"),
  alias = ref(""),
  role = ref<"coordinator" | "observer">("observer"),
  pasted = ref(""),
  issued = ref(""),
  copied = ref(false);
const roleLabel = (key?: string) =>
  key === "observer"
    ? props.t("Observador", "Observer")
    : key === "coordinator"
      ? props.t("Coordinador", "Coordinator")
      : props.t("Anfitrión", "Host");
const pending = computed(() => queue.value[0]);
const counts = ref<Record<number, number>>({});
function record(index: number, e: Event) {
  counts.value[index] = (e.target as HTMLInputElement).valueAsNumber;
}
const deliveries = computed(
  () =>
    s.value?.trips
      .flatMap((trip, index) => {
        if (
          !trip.order.qty ||
          (!trip.done && (sync.value || trip.arrive > time.value))
        )
          return [];
        const target = s.value?.bases[trip.order.to];
        const destination = target?.name;
        const expected = trip.order.qty - trip.lost;
        const hub = target?.kind === "hub";
        const forwarded =
          hub &&
          s.value!.trips.some(
            (other) =>
              other.order.from === trip.order.to &&
              other.order.item === trip.order.item &&
              other.start >= trip.arrive,
          );
        const partial = hub && !forwarded && expected > 0;
        const unit = s.value?.items[trip.order.item]?.unit;
        const stamp = room.value?.receipts.find((x) => x.trip === index);
        const queued = queue.value.find(
          ({ entry: { action } }) =>
            action.type === "receipt" && action.trip === index,
        )?.entry.action;
        const waiting = queued?.type === "receipt";
        const received =
          trip.receipt ??
          (waiting
            ? queued.received
            : partial
              ? (counts.value[index] ?? expected)
              : expected);
        const valid =
          Number.isInteger(received) && received >= 0 && received <= expected;
        return [
          {
            index,
            destination,
            received,
            expected,
            partial,
            valid,
            forwarded,
            difference: valid ? expected - received : 0,
            unit,
            stamp,
            waiting,
            confirmed: trip.receipt != null,
            estimated: !trip.done,
          },
        ];
      })
      .reverse() ?? [],
);
const outstanding = computed(
  () => deliveries.value.filter((x) => !x.confirmed && !x.waiting).length,
);
const moment = (at: number) =>
  new Date(at).toLocaleString(props.t("es", "en-US"), {
    dateStyle: "medium",
    timeStyle: "short",
  });
watch(
  [() => room.value?.name, () => room.value?.region],
  ([n, r]) => {
    if (n) name.value = n;
    if (r) region.value = r;
  },
  { immediate: true },
);
watch(
  () => queue.value.length && (!sync.value || !!queue.value[0].problem),
  (needsReview) => {
    if (needsReview && group.value) group.value.open = true;
  },
);
watch([guest, () => room.value?.role], () => {
  counts.value = {};
  issued.value = "";
  pasted.value = "";
  copied.value = false;
});
function describe(action: Command) {
  const t = props.t;
  const title: Record<string, string> = {
    monitor: t("Monitoreo regional", "Regional monitoring"),
    bay: t("Andenes", "Loading bays"),
    inspect: t("Inspección del lote", "Batch inspection"),
    director: t("Simulacro automático", "Automated exercise"),
    receipt: t("Comprobante", "Receipt"),
    donate: t("Donación", "Donation"),
    need: t("Necesidad", "Need"),
    dispatch: t("Salida", "Dispatch"),
    delay: t("Demora", "Delay"),
    speed: t("Ritmo del reloj", "Clock rate"),
    next: t("Siguiente evento", "Next event"),
    access: t("Accesos", "Access"),
    join: t("Voluntariado", "Volunteer"),
    fleet: t("Vehículo", "Vehicle"),
    add_base: t("Nuevo punto", "New point"),
    duty: t("Turno", "Shift"),
    care: t("Atención", "Care"),
    hazard: t("Incidente", "Incident"),
    advance: t("Avance", "Advance"),
    relay: t("Relevo", "Relay"),
    relief: t("Sustitución", "Relief"),
    service: t("Servicio", "Service"),
    exercise: t("Ejercicio", "Exercise"),
  };
  let label = title[action.type] || action.type;
  if ("trip" in action) label += " #" + (action.trip + 1);
  if ("base" in action)
    label += " · " + (s.value?.bases[action.base]?.name ?? action.base);
  if (action.type === "receipt") label += " · " + action.received;
  if (action.type === "dispatch")
    label +=
      " · " + action.order.qty + " → " + s.value?.bases[action.order.to]?.name;
  if (action.type === "donate")
    label +=
      " · " + action.lot.qty + " " + s.value?.items[action.lot.item]?.unit;
  return label;
}
async function create() {
  issued.value = "";
  copied.value = false;
  const code = await invite({
    name: name.value,
    region: region.value,
    alias: alias.value,
    role: role.value,
  });
  if (code) {
    issued.value = code;
    alias.value = "";
  }
}
async function copy() {
  try {
    await navigator.clipboard.writeText(issued.value);
    copied.value = true;
  } catch {
    codeInput.value?.focus();
    codeInput.value?.select();
  }
}
async function enter() {
  if (await join(pasted.value)) pasted.value = "";
}
async function remove(id: string) {
  if (await revoke(id)) issued.value = "";
}
</script>

<template>
  <details
    ref="group"
    class="panel coop"
    @toggle="!group?.open && (issued = '')"
  >
    <summary>
      <UsersRound /><strong>{{
        room?.name || t("Coordinación y entregas", "Team and deliveries")
      }}</strong>
      <span v-if="room" class="quiet"
        >{{ room.region }} {{ room.region ? "·" : "" }}
        {{ guest ? room.alias : roleLabel(room.role)
        }}{{ guest ? " · " + roleLabel(room.role) : "" }}</span
      >
      <span class="push"></span>
      <span v-if="outstanding" class="tag"
        ><ClipboardCheck />{{ outstanding }}
        {{ t("por confirmar", "to confirm") }}</span
      >
      <span v-if="queue.length" class="coop-queued tag amber" aria-live="polite"
        >{{ queue.length }} {{ t("en cola", "queued") }}</span
      >
      <span v-else-if="!sync" class="tag amber"
        ><WifiOff />{{ t("Sin conexión", "Offline") }}</span
      >
      <span v-else class="tag"><CheckCheck />{{ t("Al día", "Synced") }}</span>
      <ChevronDown class="chevron" />
    </summary>
    <div class="inside">
      <div v-if="pending" class="outbox">
        <strong>{{
          t("Cambios en este dispositivo", "Changes on this device")
        }}</strong>
        <p v-if="pending.problem">{{ problem(pending.problem, t) }}</p>
        <p v-else>
          {{
            t(
              "Se enviarán en orden al recuperar la conexión. El inventario refleja la última confirmación del servidor.",
              "Changes will be sent in order on reconnection. Stock reflects the last server confirmation.",
            )
          }}
        </p>
        <ol>
          <li v-for="{ entry } in queue" :key="entry.id">
            {{ describe(entry.action) }} · {{ moment(entry.at) }}
          </li>
        </ol>
        <p v-if="pending.problem === 'conflict'">
          {{
            t(
              "Revisa el primer cambio y la sala actual. Puedes volver a proponerlo sobre la versión más reciente o descartarlo.",
              "Check the first change against the current room. Submit it against the latest version or discard it.",
            )
          }}
        </p>
        <div class="coop-row">
          <button
            v-if="pending.problem === 'conflict'"
            class="secondary coop-rebase"
            :disabled="busy || !sync"
            @click="resolve('rebase')"
          >
            {{ t("Aplicar a la versión actual", "Apply to latest") }}
          </button>
          <button
            v-else
            class="secondary coop-retry"
            :disabled="busy"
            @click="resolve('retry')"
          >
            {{ t("Reintentar envío", "Retry sync") }}
          </button>
          <button
            class="text coop-drop"
            :disabled="busy"
            @click="resolve('drop')"
          >
            {{ t("Descartar primer cambio", "Discard first change") }}
          </button>
        </div>
      </div>
      <p v-if="!sync && s" class="caution">
        {{
          t(
            "Vista guardada. El reloj estima el avance mientras estás sin conexión. La sala validará los movimientos al volver.",
            "Saved view. The clock estimates progress offline. The room will validate changes on reconnection.",
          )
        }}
      </p>
      <p v-if="issue === 'session'" class="caution">
        {{
          t(
            "El acceso venció o fue revocado. Vuelve a tu ejercicio para continuar.",
            "Access expired or was revoked. Return to your exercise to continue.",
          )
        }}
      </p>
      <div class="columns">
        <section>
          <h3>{{ t("Sala de estrategia", "Strategy room") }}</h3>
          <p v-if="room">
            {{ roleLabel(room.role) }} · {{ t("Acceso hasta", "Access until") }}
            {{ moment(room.expires) }}
          </p>
          <p v-if="readOnly && guest">
            {{
              t(
                "Puedes seguir el mapa y consultar las entregas.",
                "Follow the map and inspect deliveries.",
              )
            }}
          </p>
          <button
            v-if="guest"
            class="secondary coop-leave"
            :disabled="busy || queue.length > 0"
            @click="leave"
          >
            {{ t("Volver a mi ejercicio", "Back to my exercise") }}
          </button>
          <template v-else>
            <p>
              {{
                t(
                  "Comparte solo este tablero. Elige alias ficticios. Cada código concede acceso mientras esté vigente.",
                  "Share this board only. Use fictional aliases. Anyone with a valid code has access.",
                )
              }}
            </p>
            <form class="fields" @submit.prevent="create">
              <label
                >{{ t("Sala", "Room")
                }}<input
                  name="room-name"
                  v-model.trim="name"
                  maxlength="36"
                  :readonly="!!room?.members.length"
                  required
              /></label>
              <label
                >{{ t("Región", "Region")
                }}<input
                  name="room-region"
                  v-model.trim="region"
                  maxlength="32"
                  :readonly="!!room?.members.length"
                  required
              /></label>
              <label
                >{{ t("Alias de invitado", "Guest alias")
                }}<input
                  name="room-alias"
                  v-model.trim="alias"
                  autocomplete="off"
                  :placeholder="t('Equipo Norte', 'North Team')"
                  maxlength="24"
                  required
              /></label>
              <label
                >{{ t("Permiso", "Permission")
                }}<select name="room-role" v-model="role">
                  <option value="observer">{{ roleLabel("observer") }}</option>
                  <option value="coordinator">
                    {{ roleLabel("coordinator") }}
                  </option>
                </select></label
              >
              <button
                class="primary coop-invite"
                :disabled="
                  busy || !sync || !room || !alias || room.members.length >= 12
                "
              >
                {{ t("Crear invitación", "Create invite") }}
              </button>
            </form>
            <div v-if="issued" class="grant">
              <label
                >{{ t("Código temporal", "Temporary code")
                }}<input
                  class="coop-code"
                  :value="issued"
                  readonly
                  @focus="codeInput?.select()"
                  ref="codeInput"
              /></label>
              <div class="coop-row">
                <button class="secondary" @click="copy">
                  <Copy />{{
                    copied
                      ? t("Copiado", "Copied")
                      : t("Copiar código", "Copy code")
                  }}</button
                ><button class="text" @click="issued = ''">
                  {{ t("Ocultar", "Hide") }}
                </button>
              </div>
            </div>
            <div v-for="m in room?.members" :key="m.id" class="coop-row rule">
              <span>{{ m.alias }} · {{ roleLabel(m.role) }}</span>
              <button
                class="text coop-revoke"
                :disabled="busy || !sync"
                @click="remove(m.id)"
              >
                {{ t("Revocar", "Revoke") }}
              </button>
            </div>
            <form class="join-room" @submit.prevent="enter">
              <label
                >{{ t("Entrar en otra sala", "Join another room")
                }}<input
                  type="password"
                  autocomplete="off"
                  name="room-code"
                  v-model.trim="pasted"
                  maxlength="101"
                  :placeholder="t('Pega tu código', 'Paste your code')"
                  required
              /></label>
              <button
                class="secondary coop-join"
                :disabled="busy || !pasted || !!queue.length"
              >
                {{ t("Entrar", "Join") }}
              </button>
            </form>
          </template>
        </section>
        <section>
          <div class="coop-row">
            <h3>{{ t("Comprobantes de recepción", "Delivery receipts") }}</h3>
            <button class="text" :disabled="busy" @click="read">
              {{ t("Actualizar", "Refresh") }}
            </button>
          </div>
          <p>
            {{
              t(
                "Registra que el destino recibió la carga. El inventario ya se actualiza al llegar.",
                "Acknowledge the load at destination. The arrival already updates inventory.",
              )
            }}
          </p>
          <p v-if="!deliveries.length">
            {{
              t(
                "Aquí aparecerán las cargas al llegar.",
                "Loads will appear here at arrival.",
              )
            }}
          </p>
          <div v-else class="list">
            <div v-for="d in deliveries" :key="d.index" class="rule coop-row">
              <div class="receipt-info">
                <strong>#{{ d.index + 1 }} · {{ d.destination }}</strong>
                <p>
                  {{ d.confirmed || d.waiting ? d.received : d.expected }}
                  {{ d.unit
                  }}<span v-if="d.estimated">
                    · {{ t("Llegada estimada", "Expected arrival") }}</span
                  >
                </p>
                <label
                  v-if="d.partial && !d.confirmed && !d.waiting && !readOnly"
                  class="check"
                >
                  {{ t("Cantidad verificada", "Verified quantity") }}
                  <input
                    class="coop-count"
                    name="receipt-count"
                    :value="d.received"
                    @input="record(d.index, $event)"
                    type="number"
                    inputmode="numeric"
                    min="0"
                    step="1"
                    :max="d.expected"
                    required
                    :disabled="busy"
                  />
                </label>
                <p v-if="d.difference" class="review">
                  {{ d.difference }} {{ d.unit }} ·
                  {{
                    d.confirmed
                      ? t(
                          "Apartados para revisión al confirmar",
                          "Set aside for review on confirmation",
                        )
                      : t(
                          "Se apartarán para revisión en destino",
                          "Will be held for review at destination",
                        )
                  }}
                </p>
                <p v-else-if="!d.valid">
                  {{
                    t(
                      "Ingresa un entero de 0 a",
                      "Enter a whole number from 0 to",
                    )
                  }}
                  {{ d.expected }}.
                </p>
                <p v-else-if="d.forwarded && !d.confirmed && !d.waiting">
                  {{
                    t(
                      "Solo recepción completa. Ya hubo una salida de este producto.",
                      "Full receipt only. This item has since been dispatched.",
                    )
                  }}
                </p>
                <p v-if="d.stamp">
                  {{ d.stamp.alias }} · {{ moment(d.stamp.confirmed) }}
                </p>
              </div>
              <small v-if="d.confirmed" class="tag">{{
                t("Confirmado", "Confirmed")
              }}</small>
              <small v-else-if="d.waiting" class="tag amber">{{
                t("En cola", "Queued")
              }}</small>
              <button
                v-else-if="!readOnly"
                class="secondary coop-receipt"
                :disabled="busy || !d.valid"
                @click="
                  send({ type: 'receipt', trip: d.index, received: d.received })
                "
              >
                {{ t("Confirmar recepción", "Confirm receipt") }}
              </button>
              <small v-else>{{ t("Pendiente", "Pending") }}</small>
            </div>
          </div>
        </section>
      </div>
    </div>
  </details>
</template>

<style scoped>
.coop {
  margin-bottom: 14px;
  overflow-wrap: anywhere;
}
summary,
.coop-row,
.tag {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
summary {
  list-style: none;
  position: relative;
  padding: 11px 44px 11px 16px;
  cursor: pointer;
  font-size: 13px;
}
summary::-webkit-details-marker {
  display: none;
}
summary > svg {
  color: var(--teal);
}
summary:focus-visible {
  outline: 2px solid var(--teal);
  outline-offset: 2px;
}
.push {
  flex: 1;
}
.quiet,
p {
  color: var(--muted);
}
.chevron {
  position: absolute;
  right: 14px;
}
.coop[open] .chevron {
  transform: rotate(180deg);
}
.inside {
  border-top: 1px solid var(--line);
  padding: 16px;
}
.columns,
.fields {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 20px;
}
.columns > section,
.fields > *,
input,
select {
  min-width: 0;
}
.fields {
  padding: 0;
  gap: 10px;
  margin: 14px 0;
}
.coop h3 {
  margin: 0;
  font:
    750 15px Manrope,
    sans-serif;
}
p,
li {
  font-size: 12px;
  line-height: 1.55;
  margin: 6px 0;
}
.coop button {
  min-height: 36px;
  font-size: 12px;
  padding: 7px 10px;
}
.coop label {
  font-size: 12px;
}
.fields button {
  grid-column: 1/-1;
  justify-self: start;
}
.coop input,
.coop select {
  height: 38px;
  font-size: 13px;
  width: 100%;
  margin-top: 4px;
}
.coop-row {
  justify-content: space-between;
  font-size: 13px;
}
.rule {
  padding: 9px 0;
  border-top: 1px solid var(--line);
}
.tag {
  padding: 4px 8px;
  background: var(--pale);
  border-radius: 7px;
  color: var(--dark);
  font-weight: 650;
  font-size: 12px;
}
.tag svg {
  width: 15px;
  height: 15px;
}
.amber,
.caution,
.outbox {
  background: #fff3dc;
  color: #7d4500;
}
.caution,
.outbox,
.grant {
  padding: 12px;
  border-radius: 10px;
  margin: 0 0 14px;
}
.outbox p {
  color: inherit;
}
.outbox .coop-row,
.grant .coop-row {
  justify-content: start;
}
.grant {
  background: #f1f7f6;
}
.join-room {
  padding: 12px 0 0;
  display: flex;
  align-items: end;
  gap: 10px;
  border-top: 1px solid var(--line);
  margin-top: 12px;
  padding-top: 12px;
}
.join-room label {
  min-width: 0;
  flex: 1;
}
.receipt-info {
  flex: 1 1 172px;
  min-width: 0;
}
.check {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 8px;
}
.coop .check input {
  max-width: 96px;
}
.review {
  color: #8c4b00;
  font-weight: 600;
}
.list,
.outbox ol {
  overflow: auto;
  max-height: 320px;
}
.outbox ol {
  max-height: 140px;
}
@media (max-width: 850px) {
  .columns {
    grid-template-columns: minmax(0, 1fr);
  }
}
@media (max-width: 560px) {
  summary {
    padding: 10px 36px 10px 10px;
    gap: 6px;
  }
  .chevron {
    right: 10px;
    top: 10px;
  }
  .quiet {
    order: 4;
    width: 100%;
  }
  .inside {
    padding: 12px;
  }
  .fields {
    grid-template-columns: minmax(0, 1fr);
  }
  .push {
    display: none;
  }
  .tag {
    font-size: 11px;
  }
  .coop button {
    min-height: 40px;
  }
}
</style>
