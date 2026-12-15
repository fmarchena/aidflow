<script setup lang="ts">
import { computed, ref, reactive, watch } from "vue";
import {
  ClipboardCheck,
  PackagePlus,
  ArrowRight,
  MapPin,
  Helicopter,
  Clock3,
  HandCoins,
  PackageCheck,
  Check,
  CircleAlert,
} from "lucide-vue-next";
import type { Live, Command, Mission, AidAction, EntryChecks } from "./live";
import { cities, usd } from "./transport";
import { duration, iso, clock } from "./liveClock";
import { display, type T } from "./scenario";
const props = defineProps<{
  s: Live;
  t: T;
  send: (cmd: Command) => Promise<boolean>;
  busy: boolean;
  isBusy: (id: number, person?: boolean) => boolean;
}>();
const emit = defineEmits<{ select: [site: number]; apply: [m: Mission] }>();
const { t } = props;
const c = computed(() => props.s.corridor);
const site = computed(() => c.value && props.s.bases[c.value.site]);
const places = [1159150849, 1159129869, 1159140037, 1159140045];
const available = (id: number) => !props.s.bases.some((b) => b.place === id);
const hubs = computed(() =>
  props.s.bases.flatMap((b, i) =>
    b.kind === "hub" && cities[b.place].country === "PAN" ? [i] : [],
  ),
);
const name = (i: number) =>
  props.s.items[i].name === "Botiquines"
    ? t("Botiquines", "First aid kits")
    : display(props.s.items[i].name, t);
const unit = (i: number) => display(props.s.items[i].unit, t);
const date = (sec: number) =>
  iso(props.s.date, sec) + " · " + clock(sec).slice(0, 5);
const simulated = reactive({
  place: places.find(available) ?? 0,
  item: 0,
  qty: 120,
  kits: 4,
  aid: 2,
  extra: 40,
  after: 6,
  hours: 24,
});
const checks = reactive<EntryChecks>({
  accepted: false,
  manifest: false,
  entry: false,
  health: false,
  minutes: 45,
  fee: 50,
});
const tab = ref<"checks" | "offers">("checks");
const pledged = reactive({
  base: hubs.value[0],
  item: c.value?.item ?? 0,
  qty: 30,
  after: 2,
  dated: "",
  purchase: false,
  price: 1,
});
const receiving = reactive<
  Record<number, { qty: number; inspected: boolean; cold: boolean }>
>({});
const notice = ref("");
const ready = computed(
  () =>
    c.value?.checks.accepted && c.value.checks.manifest && c.value.checks.entry,
);
const modified = computed(
  () =>
    c.value &&
    Object.keys(checks).some(
      (k) =>
        checks[k as keyof EntryChecks] !==
        c.value!.checks[k as keyof EntryChecks],
    ),
);
watch(
  () => JSON.stringify(c.value?.checks),
  () => {
    if (c.value) Object.assign(checks, c.value.checks);
  },
  { immediate: true },
);
watch(
  () => c.value?.offers.length,
  () => {
    c.value?.offers.forEach((o, i) => {
      if (!receiving[i])
        receiving[i] = { qty: o.lot.qty, inspected: false, cold: false };
    });
  },
  { immediate: true },
);
function outstanding(i: number) {
  const b = site.value;
  if (!b || !c.value) return 0;
  const transit = props.s.trips.reduce(
    (n, j) =>
      n +
      (!j.done && j.order.to === c.value?.site && j.order.item === i
        ? j.order.qty
        : 0),
    0,
  );
  return Math.max(0, b.need[i] - b.served[i] - transit);
}
function receiptLimit(i: number, countPending = false) {
  if (!site.value || !c.value) return 0;
  let received = 0,
    pending = 0;
  for (const o of c.value.offers) {
    if (o.lot.item !== i) continue;
    if (o.received === null) pending += o.lot.qty;
    else received += o.received;
  }
  return Math.max(
    0,
    Math.min(outstanding(i), site.value.need[i] - received) -
      (countPending ? pending : 0),
  );
}
const gap = computed(() => receiptLimit(pledged.item, true));
const funded = computed(
  () =>
    c.value?.offers.reduce((n, o) => n + (o.received ?? 0) * o.unit_cents, 0) ??
    0,
);
async function run(action: AidAction, msg: string) {
  notice.value = "";
  if (!(await props.send({ type: "international", action }))) return;
  notice.value = msg;
  if (action.type === "open") {
    pledged.item = action.item;
    pledged.qty = Math.min(30, action.qty);
  }
}
const flight = computed<Mission | undefined>(() => {
  const x = c.value;
  if (!x || !site.value || !ready.value) return;
  const state = props.s;
  const vehicle = state.fleet.findIndex(
    (v, id) =>
      v.kind === "helicopter" &&
      state.bases[v.base]?.place === 1159150667 &&
      !props.isBusy(id) &&
      (!state.items[x.item].cold || v.cold),
  );
  if (vehicle < 0) return;
  const from = state.fleet[vehicle].base;
  const owner = state.fleet[vehicle].owner;
  const free = (id: number) =>
    !props.isBusy(id, true) &&
    !state.fleet.some((v, index) => index !== vehicle && v.owner === id);
  const driver = state.people.findIndex(
    (p, id) =>
      p.skill === "pilot" &&
      p.base === from &&
      free(id) &&
      (owner == null || owner === id),
  );
  const i = x.item;
  const qty = Math.min(
    60,
    outstanding(i),
    Math.floor((state.fleet[vehicle].kg * 1000) / state.items[i].grams),
  );
  if (
    driver < 0 ||
    qty <= 0 ||
    (state.items[i].cold && !state.fleet[vehicle].cold)
  )
    return;
  const needMedic =
    site.value.aid >
    site.value.treated +
      state.trips.filter(
        (j) => !j.done && j.order.to === x.site && j.order.medic !== null,
      ).length;
  const medic = state.people.findIndex(
    (p, id) => p.skill === "responder" && p.base === from && free(id),
  );
  return {
    from,
    to: x.site,
    vehicle,
    driver,
    medic: needMedic && medic >= 0 ? medic : null,
    item: i,
    qty,
  };
});
function offer() {
  return run(
    {
      type: "offer",
      base: pledged.base,
      after: pledged.after,
      unit_cents: pledged.purchase ? Math.round(pledged.price * 100) : 0,
      lot: {
        item: pledged.item,
        qty: pledged.qty,
        expires: pledged.dated || null,
      },
    },
    t(
      "Oferta registrada. El inventario se actualizará al recibirla.",
      "Pledge recorded. Stock changes only upon receipt.",
    ),
  );
}
function receive(id: number, reject = false) {
  if (
    reject &&
    !confirm(t("¿Descartar la oferta completa?", "Decline the entire offer?"))
  )
    return;
  const r = receiving[id];
  return run(
    {
      type: "receive",
      id,
      qty: reject ? 0 : r.qty,
      inspected: r.inspected,
      cold: r.cold,
    },
    reject
      ? t("Oferta descartada.", "Offer declined.")
      : t(
          "Ingreso registrado. El saldo restante de la oferta quedó cerrado.",
          "Stock received. Any remainder of this offer is closed.",
        ),
  );
}
</script>
<template>
  <section class="desk">
    <form
      class="newcase"
      v-if="!c"
      @submit.prevent="
        run(
          { type: 'open', ...simulated },
          t(
            'Solicitud agregada al mapa. Revisa las condiciones de salida.',
            'Request added to the map. Review dispatch requirements.',
          ),
        )
      "
    >
      <div class="inputs">
        <label
          >{{ t("Destino en Costa Rica", "Costa Rican destination")
          }}<select
            name="relief-destination"
            required
            v-model="simulated.place"
          >
            <option
              v-for="p in places"
              :key="p"
              :value="p"
              :disabled="!available(p)"
            >
              {{ cities[p].name }}
            </option>
          </select></label
        >
        <label
          >{{ t("Solicitud principal", "Primary request")
          }}<select v-model="simulated.item" name="relief-item">
            <option
              v-for="(_, i) in s.items"
              :disabled="s.items[i].name === 'Botiquines'"
              :key="i"
              :value="i"
            >
              {{ name(i) }}
            </option>
          </select></label
        >
        <label
          >{{ t("Cantidad", "Quantity") }} ({{ unit(simulated.item) }})<input
            type="number"
            min="1"
            max="10000"
            name="relief-qty"
            v-model.number="simulated.qty"
            required
        /></label>
        <label
          >{{ t("Botiquines", "First aid kits")
          }}<input
            type="number"
            min="0"
            max="1000"
            v-model.number="simulated.kits"
            required
        /></label>
        <label
          >{{ t("Atenciones", "First aid calls")
          }}<input
            type="number"
            min="0"
            max="100"
            v-model.number="simulated.aid"
            required
        /></label>
      </div>
      <div class="inputs inputs3">
        <label
          >{{ t("Meta de entrega (h)", "Delivery target (h)")
          }}<input
            type="number"
            min="2"
            max="168"
            required
            v-model.number="simulated.hours"
        /></label>
        <label
          >{{ t("Nuevo censo a las (h)", "Reassess after (h)")
          }}<input
            type="number"
            min="1"
            :max="simulated.hours - 1"
            required
            v-model.number="simulated.after"
        /></label>
        <label
          >{{ t("Demanda adicional", "Additional demand") }} ({{
            unit(simulated.item)
          }})<input
            type="number"
            min="0"
            max="10000"
            required
            v-model.number="simulated.extra"
        /></label>
      </div>
      <div class="actions">
        <button :disabled="busy || !simulated.place" class="primary open-case">
          <MapPin />{{
            t("Agregar solicitud al mapa", "Add request to map")
          }}</button
        ><small>{{
          t(
            "Conserva tu red. Se admite una misión internacional por ejercicio.",
            "Keeps your network. One international mission per exercise.",
          )
        }}</small>
      </div>
    </form>
    <template v-else-if="site">
      <div class="overview">
        <div>
          <strong>{{ site.name }} · {{ name(c.item) }}</strong>
          <p>
            {{ t("Entregado", "Delivered") }} {{ site.served[c.item] }} /
            {{ site.need[c.item] }} {{ unit(c.item) }} ·
            {{ t("Sin asignar", "Unassigned") }} {{ outstanding(c.item) }}
            {{ unit(c.item) }}
          </p>
          <progress
            :value="site.served[c.item]"
            :max="site.need[c.item] || 1"
            :aria-label="name(c.item)"
          />
        </div>
        <div>
          <strong
            ><Clock3 /> {{ t("Meta", "Deadline") }} ·
            {{ date(c.deadline) }}</strong
          >
          <p v-if="c.result">
            {{ t("Al cierre", "At deadline") }} · {{ c.result[0] }} /
            {{ c.result[1] }} {{ unit(c.item) }} · {{ c.result[2] }} /
            {{ c.result[3] }} {{ t("atenciones", "first aid calls") }}
          </p>
          <p v-else-if="c.extra">
            {{
              c.updated
                ? t("Censo actualizado", "Reassessment applied")
                : t("Próximo censo", "Reassessment")
            }}
            · {{ date(c.update_at) }} · +{{ c.extra }} {{ unit(c.item) }}
          </p>
          <p v-else>
            {{ t("Sin incremento programado", "No scheduled increase") }}
          </p>
        </div>
        <div class="actions">
          <button
            type="button"
            class="secondary locate-case"
            @click="emit('select', c.site)"
          >
            <MapPin />{{ t("Ver demanda", "View demand") }}
          </button>
          <button
            v-if="flight"
            class="primary plan-case"
            :disabled="busy || !!modified"
            @click="emit('apply', flight)"
          >
            <Helicopter />{{ t("Preparar vuelo", "Plan flight") }}<ArrowRight />
          </button>
        </div>
      </div>
      <div class="actions modes">
        <button
          :aria-pressed="tab === 'checks'"
          @click="
            tab = 'checks';
            notice = '';
          "
        >
          <ClipboardCheck />{{ t("Coordinación de salida", "Dispatch checks") }}
        </button>
        <button
          :aria-pressed="tab === 'offers'"
          @click="
            tab = 'offers';
            notice = '';
          "
        >
          <PackagePlus />{{ t("Aportes", "Contributions") }} ·
          {{ c.offers.length }}
        </button>
      </div>
      <form
        v-if="tab === 'checks'"
        class="clearance"
        @submit.prevent="
          run(
            { type: 'clearance', checks: { ...checks } },
            t(
              'Condiciones actualizadas para los próximos viajes.',
              'Conditions updated for future trips.',
            ),
          )
        "
      >
        <p class="hint">
          {{
            t(
              "Confirma los acuerdos del ejercicio. El tiempo de control se suma antes de salir y el costo se carga a cada viaje. Las entregas ya despachadas conservan sus condiciones.",
              "Confirm exercise agreements. Processing time precedes departure and each mission carries a fee. Existing dispatches retain their conditions.",
            )
          }}
        </p>
        <div class="checks">
          <label
            ><input
              type="checkbox"
              name="accepted"
              v-model="checks.accepted"
            />{{
              t("Ayuda aceptada por el receptor", "Recipient has accepted aid")
            }}</label
          >
          <label
            ><input
              type="checkbox"
              name="manifest"
              v-model="checks.manifest"
            />{{
              t(
                "Lista de carga y equipo verificada",
                "Cargo and team manifest checked",
              )
            }}</label
          >
          <label
            ><input type="checkbox" name="entry" v-model="checks.entry" />{{
              t(
                "Entrada y transporte coordinados",
                "Entry and transport arranged",
              )
            }}</label
          >
          <label
            ><input type="checkbox" name="health" v-model="checks.health" />{{
              t(
                "Revisión sanitaria de botiquines y frío",
                "Health review for kits and cold cargo",
              )
            }}</label
          >
        </div>
        <div class="inputs inputs3">
          <label
            >{{ t("Tiempo de control (min)", "Processing time (min)")
            }}<input
              type="number"
              name="processing"
              min="0"
              max="720"
              required
              v-model.number="checks.minutes"
          /></label>
          <label
            >{{ t("Gestión por viaje (USD)", "Handling per trip (USD)")
            }}<input
              type="number"
              min="0"
              max="10000"
              required
              v-model.number="checks.fee"
          /></label>
          <button :disabled="busy || !modified" class="primary save-checks">
            <Check />{{ t("Guardar controles", "Save checks") }}
          </button>
        </div>
        <p class="hint status" :class="{ pending: !ready || modified }">
          <component :is="!ready || modified ? CircleAlert : Check" />{{
            modified
              ? t(
                  "Guarda los cambios para aplicarlos.",
                  "Save changes to apply.",
                )
              : ready
                ? t(
                    "Salida habilitada. La cotización comprueba la carga, la ruta y el personal disponible.",
                    "Dispatch enabled. The quote checks cargo, route and available crew.",
                  )
                : t(
                    "Faltan controles. Las tres primeras casillas habilitan la salida general.",
                    "Checks pending. The first three enable general dispatch.",
                  )
          }}
        </p>
      </form>
      <template v-else>
        <form class="pledge" @submit.prevent="offer">
          <p class="hint">
            {{
              t(
                "Promete bienes o financia una compra en origen. Ambos llegan al centro panameño para inspección. Solo se acredita lo recibido. El patrocinio se calcula aparte del transporte.",
                "Pledge goods or fund a purchase at origin. Both arrive for inspection at the Panamanian hub. Only receipts are credited. Sponsorship is separate from freight.",
              )
            }}
          </p>
          <div class="inputs">
            <label
              >{{ t("Modalidad", "Channel")
              }}<select name="aid-channel" v-model="pledged.purchase">
                <option :value="false">{{ t("En especie", "In kind") }}</option>
                <option :value="true">
                  {{ t("Compra financiada", "Funded purchase") }}
                </option>
              </select></label
            >
            <label
              >{{ t("Centro receptor", "Receiving hub")
              }}<select v-model="pledged.base">
                <option v-for="h in hubs" :key="h" :value="h">
                  {{ s.bases[h].name }}
                </option>
              </select></label
            >
            <label
              >{{ t("Insumo", "Supply")
              }}<select v-model="pledged.item">
                <option v-for="(_, i) in s.items" :key="i" :value="i">
                  {{ name(i) }}
                </option>
              </select></label
            >
            <label
              >{{ t("Cantidad", "Quantity") }} · {{ unit(pledged.item)
              }}<input
                type="number"
                name="pledge-qty"
                min="1"
                :max="gap"
                v-model.number="pledged.qty"
                required
            /></label>
            <label
              >{{ t("Llegada en (h)", "Arrives in (h)")
              }}<input
                type="number"
                name="pledge-delay"
                min="0"
                max="72"
                v-model.number="pledged.after"
                required
            /></label>
            <label v-if="pledged.purchase"
              >{{ t("USD por unidad", "USD per unit")
              }}<input
                type="number"
                min="0.01"
                step=".01"
                max="10000"
                v-model.number="pledged.price"
                required
            /></label>
            <label
              >{{ t("Caducidad opcional", "Optional expiry")
              }}<input
                type="date"
                :min="
                  iso(
                    s.date,
                    s.elapsed +
                      Math.min(72, Math.max(0, Number(pledged.after) || 0)) *
                        3600 +
                      s.margin * 86400,
                  )
                "
                max="9999-12-31"
                v-model="pledged.dated"
            /></label>
          </div>
          <div class="actions">
            <button
              class="primary"
              :disabled="busy || !gap || c.offers.length >= 50"
            >
              <PackagePlus />{{ t("Registrar oferta", "Record offer") }}</button
            ><small
              >{{ t("Por ofrecer", "Unpledged") }} · {{ gap }}
              {{ unit(pledged.item) }} ·
              {{ t("Compras recibidas", "Funded receipts") }}
              {{ usd(funded) }}</small
            >
          </div>
        </form>
        <template v-for="(o, i) in c.offers" :key="i">
          <form
            class="receipt"
            v-if="receiving[i]"
            @submit.prevent="receive(i)"
          >
            <strong
              ><component :is="o.unit_cents ? HandCoins : PackagePlus" />
              {{ name(o.lot.item) }} · {{ o.lot.qty }} {{ unit(o.lot.item) }} ·
              {{ s.bases[o.base].name }}
              {{
                o.unit_cents ? "· " + usd(o.unit_cents * o.lot.qty) : ""
              }}</strong
            >
            <small
              >{{ t("Llegada", "Arrival") }} · {{ date(o.ready) }}
              {{
                o.lot.expires
                  ? " · " + t("Vence", "Expires") + " " + o.lot.expires
                  : ""
              }}</small
            >
            <p v-if="o.received !== null">
              {{
                o.received
                  ? t("Recibido", "Received")
                  : t("Descartado", "Declined")
              }}
              · {{ o.received }} / {{ o.lot.qty }} {{ unit(o.lot.item) }} ·
              {{ t("Sin ingresar", "Uncredited") }} {{ o.lot.qty - o.received }}
            </p>
            <template v-else>
              <p class="hint" v-if="o.ready > s.elapsed">
                {{
                  t(
                    "En camino. Avanza el reloj del ejercicio.",
                    "In transit. Advance the simulation clock.",
                  )
                }}
                · {{ duration(o.ready - s.elapsed) }}
              </p>
              <div class="checks" v-else>
                <label
                  >{{ t("Unidades aceptadas", "Accepted units")
                  }}<input
                    type="number"
                    min="1"
                    :max="Math.min(o.lot.qty, receiptLimit(o.lot.item))"
                    name="accepted-qty"
                    v-model.number="receiving[i].qty"
                    required
                /></label>
                <label
                  ><input
                    type="checkbox"
                    v-model="receiving[i].inspected"
                    required
                  />{{
                    t("Inspección satisfactoria", "Inspection passed")
                  }}</label
                >
                <label v-if="s.items[o.lot.item].cold"
                  ><input
                    type="checkbox"
                    v-model="receiving[i].cold"
                    required
                  />{{
                    t("Cadena de frío verificada", "Cold chain verified")
                  }}</label
                >
              </div>
              <div class="actions">
                <button
                  v-if="o.ready <= s.elapsed"
                  class="primary"
                  :disabled="busy || !receiptLimit(o.lot.item)"
                >
                  <PackageCheck />{{
                    t("Ingresar al inventario", "Add to stock")
                  }}</button
                ><button
                  type="button"
                  class="text"
                  :disabled="busy"
                  @click="receive(i, true)"
                >
                  {{ t("Descartar oferta", "Decline offer") }}
                </button>
              </div>
            </template>
          </form>
        </template>
      </template>
    </template>
    <p class="hint" v-if="notice" role="status">{{ notice }}</p>
  </section>
</template>
<style scoped>
.desk {
  display: grid;
  gap: 16px;
  padding: 5px 20px 20px;
  font-size: 13px;
}
form,
.overview,
.inputs,
.checks {
  display: grid;
  gap: 14px;
}
.desk label {
  display: grid;
  gap: 6px;
  font-weight: 650;
  min-width: 0;
  color: #344f58;
}
.inputs {
  grid-template-columns: repeat(auto-fit, minmax(min(150px, 100%), 1fr));
  align-items: end;
}
.inputs3 {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
input,
select {
  width: 100%;
  min-width: 0;
  border-radius: 8px;
  border: 1px solid #b7cbcc;
  background: white;
  min-height: 42px;
  padding: 9px;
}
.overview {
  background: #edf6f5;
  padding: 16px;
  border-radius: 12px;
  grid-template-columns: 1fr 1fr auto;
  align-items: center;
}
strong {
  font-size: 14px;
}
p,
.desk small {
  line-height: 1.55;
  font-size: 13px;
}
progress {
  width: 100%;
  height: 9px;
  accent-color: var(--teal);
}
.actions,
.checks,
.checks label,
.desk button,
.status {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 9px;
}
.desk button {
  min-height: 42px;
  padding: 9px 13px;
}
.checks {
  gap: 12px 24px;
}
.checks label {
  cursor: pointer;
  min-height: 40px;
}
.checks input[type="checkbox"] {
  width: 19px;
  min-height: 19px;
  accent-color: var(--teal);
  margin: 0;
}
.modes {
  border-bottom: 1px solid var(--line);
  padding-bottom: 8px;
}
.modes [aria-pressed="true"] {
  background: var(--pale);
  color: var(--dark);
  border-radius: 9px;
}
.hint,
small {
  color: #50656f;
}
.status {
  color: var(--dark);
}
.pending {
  color: #924718;
}
.receipt {
  padding: 14px;
  border: 1px solid var(--line);
  border-radius: 12px;
  gap: 8px;
}
@media (max-width: 980px) {
  .overview {
    grid-template-columns: 1fr 1fr;
  }
  .overview .actions {
    grid-column: 1/-1;
  }
}
@media (max-width: 640px) {
  .desk {
    padding: 0 14px 14px;
  }
  .overview,
  .inputs3 {
    grid-template-columns: 1fr;
  }
  .actions button {
    flex: auto;
  }
}
@media (prefers-reduced-motion: no-preference) {
  .overview,
  .receipt {
    animation: reveal 160ms cubic-bezier(0.23, 1, 0.32, 1);
  }
}
@keyframes reveal {
  from {
    opacity: 0;
    transform: translateY(4px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>
