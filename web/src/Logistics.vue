<script setup lang="ts">
import { computed, ref } from "vue";
import {
  Wallet,
  Download,
  Truck,
  ShoppingCart,
  PackageCheck,
  ArrowRight,
  Route,
  Clock3,
  Check,
  X,
  Boxes,
} from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import type { T } from "./scenario";
import { display, dayLabel, sum } from "./scenario";
import {
  downloadManifest,
  usd,
  duration,
  totalCost,
  openRun,
  cities,
  modes,
  inbound,
  type Leg,
} from "./transport";
import type { Action, Snapshot } from "./api";
import GeoMap from "./Terrain.vue";
import RouteTable from "./RouteTable.vue";
const props = defineProps<{
  state: Snapshot;
  t: T;
  busy: boolean;
  index: number;
  problem: string;
  change: (i: number, action: Action) => Promise<boolean>;
}>();
const emit = defineEmits<{ go: [tab: number, index?: number]; clear: [] }>();
const net = computed(() => props.state.config.network!);
const ledger = computed(() => props.state.chain);
const run = computed(() => openRun(props.state));
const balance = computed(() => net.value.budget_usd * 100 - ledger.value.spent);
const allLegs = computed(() => ledger.value.runs.flatMap((r) => r.legs));
const item = (i: number) =>
  display(props.state.config.supplies[i].name, props.t);
const qty = (v: number, i: number) =>
  v + " " + display(props.state.config.supplies[i].unit, props.t);
const vehicle = (site: number) => net.value.routes[site].vehicle!;
const shipment = (site: number) =>
  display(props.state.config.vehicles[vehicle(site)].name, props.t);
const destination = (site: number) => cities[net.value.routes[site].place].name;
const choice = ref(0),
  amount = ref(1),
  minutes = ref(30),
  lost = ref(0),
  order = ref(0),
  site = ref(0),
  expiry = ref("");
const box = ref<HTMLDialogElement>();
const modal = ref(""),
  review = ref(0);
const vendor = computed(() => net.value.vendors[choice.value]);
const leg = computed(() => run.value!.legs.find((l) => l.site === site.value)!);
const cost = computed(() => amount.value * vendor.value.cents);
const maximum = computed(() => {
  const v = vendor.value,
    r = props.state.resources[v.resource];
  return Math.min(
    10000 - r.stock - sum(r.transit) - inbound(props.state, v.resource),
    v.limit,
    v.cents ? Math.floor(balance.value / v.cents) : 10000,
  );
});
function open(kind: string, i = 0, l?: Leg) {
  emit("clear");
  review.value = props.state.history.length;
  if (kind === "order") {
    choice.value = net.value.vendors.findIndex((v) => v.active);
    amount.value = Math.max(1, Math.min(50, maximum.value));
  }
  if (l) {
    site.value = l.site;
    lost.value = l.spoiled;
    amount.value = l.amount - l.spoiled;
    minutes.value = Math.min(30, 10080 - l.delayed);
  }
  order.value = i;
  expiry.value = "";
  modal.value = kind;
  box.value?.showModal();
}
function close() {
  modal.value = "";
  box.value?.close();
  emit("clear");
}
async function apply() {
  if (props.busy || review.value !== props.state.history.length) return;
  let i = run.value?.resource ?? 0;
  let action: Action;
  switch (modal.value) {
    case "order":
      i = vendor.value.resource;
      action = { type: "order", vendor: choice.value, amount: amount.value };
      break;
    case "cancel_order":
    case "restock":
      i = net.value.vendors[ledger.value.orders[order.value].vendor].resource;
      action =
        modal.value === "restock"
          ? {
              type: "restock",
              order: order.value,
              expires: expiry.value || null,
            }
          : { type: "cancel_order", order: order.value };
      break;
    case "delay":
      action = { type: "delay", site: site.value, minutes: minutes.value };
      break;
    case "settle":
      action = {
        type: "settle",
        site: site.value,
        delivered: amount.value,
        lost: lost.value,
      };
      break;
    default:
      action = { type: "depart" };
  }
  if (await props.change(i, action)) close();
}
const titles = computed<Record<string, string>>(() => ({
  order: props.t("Nuevo pedido", "New order"),
  cancel_order: props.t("Cancelar pedido", "Cancel order"),
  restock: props.t("Recibir pedido", "Receive order"),
  depart: props.t("Confirmar salida", "Confirm departure"),
  delay: props.t("Registrar demora", "Add delay"),
  settle: props.t("Cerrar entrega", "Close delivery"),
}));
</script>
<template>
  <section v-if="!net" class="panel empty">
    <Route />
    <h2>{{ t("Activa la red de suministro", "Enable the supply network") }}</h2>
    <p>
      {{
        t(
          "En Catálogos entra en Logística para configurar esta operación o carga Red de Panamá.",
          "Open Logistics in Catalogs to configure this scenario or load Panama network.",
        )
      }}
    </p>
    <button class="primary" @click="emit('go', 2)">
      {{ t("Ir a Catálogos", "Go to Catalogs") }}
    </button>
  </section>
  <div v-else class="logistics">
    <section class="panel ledger">
      <div>
        <small
          ><Wallet /> {{ t("Presupuesto libre", "Available budget") }} ·
          USD</small
        ><strong>{{ usd(balance) }}</strong>
      </div>
      <div>
        <small><ShoppingCart /> {{ t("Compras", "Orders") }}</small
        ><strong>{{
          usd(sum(ledger.orders.map((o) => (o.canceled ? 0 : o.cents))))
        }}</strong>
      </div>
      <div>
        <small><Truck /> {{ t("Transporte", "Freight") }}</small
        ><strong>{{ usd(totalCost(allLegs)) }}</strong>
      </div>
      <div>
        <small
          ><PackageCheck />
          {{ t("Entregas cerradas", "Closed deliveries") }}</small
        ><strong
          >{{ allLegs.filter((l) => l.done).length }} /
          {{ allLegs.length }}</strong
        >
      </div>
    </section>
    <p v-if="net.opening_cents">
      {{ t("Gasto previo", "Prior spending") }} · {{ usd(net.opening_cents) }}
    </p>
    <div class="flow">
      <section class="panel logistics-main">
        <div class="line">
          <h2>
            <Truck />{{
              run
                ? t("Distribución en curso", "Active distribution")
                : t("Plan de transporte", "Transport plan")
            }}
          </h2>
          <button class="text" @click="emit('go', 0, run?.resource ?? index)">
            {{ t("Operaciones", "Operations") }} <ArrowRight />
          </button>
        </div>
        <GeoMap
          :state="state"
          :index="run?.resource ?? index"
          :t="t"
          compact
          @site="(i) => emit('go', 0, run?.resource ?? index)"
          @hub="emit('go', 2)"
        />
        <template v-if="run">
          <div class="line heading">
            <b
              >#{{ ledger.runs.length }} · {{ item(run.resource) }} ·
              {{ usd(totalCost(run.legs)) }}</b
            ><span class="status">{{
              run.departed ? t("En ruta", "En route") : t("Preparado", "Packed")
            }}</span>
          </div>
          <button
            v-if="!run.departed"
            class="primary full depart"
            @click="open('depart')"
          >
            <Truck />{{ t("Dar salida a los vehículos", "Dispatch vehicles") }}
          </button>
          <div v-for="l in run.legs" :key="l.site" class="leg">
            <div class="line">
              <b>{{ l.site + 1 }} · {{ destination(l.site) }}</b
              ><b>{{ qty(l.amount, run.resource) }}</b>
            </div>
            <p>
              <template
                v-if="
                  state.config.communities[l.site].name !== destination(l.site)
                "
                >{{ state.config.communities[l.site].name }} · </template
              >{{ shipment(l.site) }} ·
              <component :is="vehicleIcon(net.fleet[vehicle(l.site)].mode)" />
              {{ modes(t)[net.fleet[vehicle(l.site)].mode] }}
            </p>
            <p>
              {{ l.km }} km · {{ l.trips }} {{ t("viaje(s)", "trip(s)") }} ·
              {{ usd(l.cents) }} ·
              {{ t("Llegada estimada", "Estimated arrival") }} +{{
                duration(l.minutes + l.delayed)
              }}
            </p>
            <p v-if="l.delayed">
              {{ t("Demora acumulada", "Total delay") }} ·
              {{ duration(l.delayed) }}
            </p>
            <p v-if="l.spoiled" class="warning">
              {{ t("Caducado en tránsito", "Expired in transit") }} ·
              {{ qty(l.spoiled, run.resource) }}
            </p>
            <div class="actions" v-if="run.departed && !l.done">
              <button
                class="secondary delay"
                :disabled="busy || l.delayed >= 10080"
                @click="open('delay', 0, l)"
              >
                <Clock3 />{{ t("Demora", "Delay") }}
              </button>
              <button
                class="primary settle"
                :disabled="busy"
                @click="open('settle', 0, l)"
              >
                <PackageCheck />{{ t("Registrar entrega", "Record delivery") }}
              </button>
            </div>
            <p v-if="l.done" class="success">
              {{ t("Recibido", "Received") }} {{ l.delivered }} ·
              {{ t("Devuelto", "Returned") }} {{ l.returned }} ·
              {{ t("Pérdida", "Loss") }} {{ l.lost }}
            </p>
          </div>
        </template>
        <template v-else
          ><h3>{{ item(index) }}</h3>
          <RouteTable :state="state" :index="index" :t="t" /><button
            class="secondary full"
            @click="emit('go', 0, index)"
          >
            {{ t("Revisar distribución", "Review allocation")
            }}<ArrowRight /></button
        ></template>
      </section>
      <div>
        <section class="panel orders">
          <div class="line">
            <h2><ShoppingCart />{{ t("Abastecimiento", "Procurement") }}</h2>
            <button
              class="primary purchase"
              :disabled="busy || !net.vendors.some((v) => v.active)"
              @click="open('order')"
            >
              {{ t("Pedir", "Order") }}
            </button>
          </div>
          <p>
            {{
              t(
                "El pedido reserva presupuesto y espacio. Registra la recepción cuando llegue al acopio.",
                "Orders reserve funds and space. Record receipt at the hub when goods arrive.",
              )
            }}
          </p>
          <button
            v-if="!net.vendors.length"
            class="text"
            @click="emit('go', 2)"
          >
            {{ t("Configurar proveedores", "Set up suppliers") }}
          </button>
          <div v-for="(o, j) in ledger.orders" :key="j" class="order">
            <div class="line">
              <b>#{{ j + 1 }} · {{ net.vendors[o.vendor].name }}</b
              ><b>{{ usd(o.cents) }}</b>
            </div>
            <p>
              {{ item(net.vendors[o.vendor].resource) }} ·
              {{ qty(o.amount, net.vendors[o.vendor].resource) }}
            </p>
            <p>
              {{ t("Recepción prevista", "Due") }} · {{ dayLabel(o.due, t) }}
            </p>
            <p v-if="o.canceled || o.received" class="success">
              {{
                o.canceled
                  ? t("Cancelado", "Canceled")
                  : t("Recibido", "Received")
              }}
            </p>
            <div v-else class="actions">
              <button class="text" @click="open('cancel_order', j)">
                {{ t("Cancelar", "Cancel") }}
              </button>
              <button
                class="secondary restock"
                :disabled="
                  busy ||
                  state.day < o.due ||
                  run?.resource === net.vendors[o.vendor].resource
                "
                @click="open('restock', j)"
              >
                {{ t("Recibir", "Receive") }}
              </button>
            </div>
            <p
              v-if="
                !o.canceled &&
                !o.received &&
                run?.resource === net.vendors[o.vendor].resource
              "
            >
              {{
                t(
                  "Cierra el envío de este producto antes de recibir el pedido.",
                  "Close the current shipment for this item before receipt.",
                )
              }}
            </p>
          </div>
          <div class="day">
            <span>{{ dayLabel(state.day, t) }}</span><button
              class="text"
              @click="emit('go', 0)"
            >
              {{ t("Ver calendario", "View calendar") }}<ArrowRight />
            </button>
          </div>
        </section>
        <section class="panel past">
          <h2><Boxes />{{ t("Historial de envíos", "Shipment history") }}</h2>
          <p v-if="!ledger.runs.length">
            {{
              t(
                "Al preparar el primer envío aparecerá aquí.",
                "Prepared shipments will appear here.",
              )
            }}
          </p>
          <details v-for="(r, i) in ledger.runs" :key="i">
            <summary>
              #{{ i + 1 }} · {{ item(r.resource) }} ·
              {{ dayLabel(r.date, t) }} · {{ usd(totalCost(r.legs)) }}
            </summary>
            <p v-for="l in r.legs" :key="l.site">
              <b>{{ destination(l.site) }}</b> ·
              {{
                l.done
                  ? t("Entregado", "Delivered") +
                    " " +
                    qty(l.delivered, r.resource) +
                    " · " +
                    t("Retorno", "Returned") +
                    " " +
                    l.returned +
                    " · " +
                    t("Pérdida", "Loss") +
                    " " +
                    l.lost
                  : t("Pendiente", "Pending")
              }}
              · {{ shipment(l.site) }} · {{ l.km }} km · {{ usd(l.cents) }}
            </p>
          </details>
          <div class="actions">
            <button
              class="secondary manifest"
              :disabled="!ledger.runs.length"
              @click="downloadManifest(state, t)"
            >
              <Download />{{ t("Manifiesto CSV", "Manifest CSV") }}</button
            ><button class="text" @click="emit('go', 1)">
              {{ t("Actividad y CSV", "Activity & CSV") }}<ArrowRight />
            </button>
          </div>
        </section>
      </div>
    </div>
    <dialog ref="box" aria-labelledby="cargo-title" @cancel.prevent="close">
      <form v-if="modal" @submit.prevent="apply">
        <div class="panel-title">
          <h2 id="cargo-title">{{ titles[modal] }}</h2>
          <button
            type="button"
            class="icon"
            :aria-label="t('Cerrar', 'Close')"
            @click="close"
          >
            <X />
          </button>
        </div>
        <template v-if="review !== state.history.length"
          ><p>
            {{
              t(
                "La operación cambió. Vuelve a abrir el formulario.",
                "Operation changed. Reopen this form.",
              )
            }}
          </p></template
        >
        <template v-else>
          <template v-if="modal === 'order'">
            <label
              >{{ t("Proveedor y producto", "Supplier and product")
              }}<select v-model="choice" name="vendor">
                <option
                  v-for="(v, j) in net.vendors"
                  :value="j"
                  :key="j"
                  :disabled="!v.active"
                >
                  {{ v.name }} · {{ item(v.resource) }}
                </option>
              </select></label
            >
            <p>
              {{ usd(vendor.cents) }} /
              {{ state.config.supplies[vendor.resource].unit }} ·
              {{ vendor.lead }} {{ t("día(s) de espera", "day(s) lead time") }}
            </p>
            <label
              >{{ t("Cantidad", "Amount") }} ·
              {{ t("Máximo disponible", "Maximum available") }} {{ maximum
              }}<input
                name="order-amount"
                v-model.number="amount"
                type="number"
                min="1"
                :max="maximum"
                required
            /></label>
            <p>{{ t("Costo", "Cost") }} · {{ usd(cost) }} USD</p>
          </template>
          <template v-else-if="modal === 'restock' || modal === 'cancel_order'">
            <p>
              #{{ order + 1 }} ·
              {{ item(net.vendors[ledger.orders[order].vendor].resource) }} ·
              {{ ledger.orders[order].amount }} ·
              {{ usd(ledger.orders[order].cents) }}
            </p>
            <label v-if="modal === 'restock'"
              >{{ t("Caducidad si corresponde", "Expiry if applicable")
              }}<input
                type="date"
                name="expires"
                v-model="expiry"
                :min="state.day"
                max="9999-12-31"
            /></label>
          </template>
          <p v-else-if="modal === 'depart'">
            {{
              t(
                "La carga preparada saldrá hacia los destinos asignados. Confirma después cada entrega.",
                "Packed goods will leave for their assigned destinations. Confirm each delivery afterwards.",
              )
            }}
          </p>
          <template v-else-if="modal === 'delay'">
            <label
              >{{ destination(site) }} ·
              {{
                t("Demora adicional en minutos", "Additional delay in minutes")
              }}<input
                name="minutes"
                type="number"
                v-model.number="minutes"
                min="1"
                :max="Math.min(1440, 10080 - leg.delayed)"
                required
            /></label>
          </template>
          <template v-else-if="modal === 'settle'">
            <p>
              {{ destination(site) }} · {{ qty(leg.amount, run!.resource) }}
            </p>
            <label
              >{{ t("Entregado", "Delivered")
              }}<input
                name="delivered"
                type="number"
                min="0"
                :max="leg.amount - leg.spoiled"
                v-model.number="amount"
                required
            /></label>
            <label
              >{{ t("Pérdidas o daños", "Lost or damaged")
              }}<input
                name="lost"
                type="number"
                :min="leg.spoiled"
                :max="leg.amount - amount"
                v-model.number="lost"
                required
            /></label>
            <p>
              {{ t("Regresa al inventario", "Returned to stock") }} ·
              {{ qty(leg.amount - amount - lost, run!.resource) }}
            </p>
          </template>
          <p v-if="problem" class="warning">{{ problem }}</p>
          <button class="primary full" :disabled="busy">
            <Check />{{ titles[modal] }}
          </button>
        </template>
      </form>
    </dialog>
  </div>
</template>
<style scoped>
.logistics {
  overflow-wrap: anywhere;
}
.ledger,
.flow {
  display: grid;
  gap: 18px;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  margin-bottom: 18px;
}
.ledger {
  padding: 21px 24px;
}
.ledger strong {
  display: block;
  font:
    800 23px Manrope,
    sans-serif;
  letter-spacing: -0.04em;
  margin-top: 5px;
}
.ledger > div {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
}
.ledger small svg {
  color: var(--teal);
  height: 16px;
  width: 16px;
  margin-right: 3px;
}
.ledger small {
  color: var(--muted);
  font-size: 13px;
}
.flow {
  grid-template-columns: minmax(0, 1.42fr) minmax(0, 1fr);
  align-items: start;
}
.flow .panel {
  padding: 20px 23px;
}
.line {
  gap: 10px;
  flex-wrap: wrap;
}
.flow p,
.logistics > p {
  font-size: 13px;
  color: var(--muted);
  margin: 8px 0;
  line-height: 1.5;
}
.flow .geo {
  margin: 18px 0;
}
.heading {
  margin: 15px 0;
}
.status {
  background: var(--pale);
  color: var(--dark);
  border-radius: 7px;
  padding: 6px 9px;
  font-size: 12px;
}
.leg,
.order,
details {
  border-top: 1px solid var(--line);
  padding: 15px 0;
}
.actions,
.day {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 12px;
  flex-wrap: wrap;
}
.day {
  justify-content: space-between;
  padding-top: 15px;
  border-top: 1px solid var(--line);
  font-size: 13px;
}
.actions button,
.purchase {
  min-height: 38px;
  padding: 0 12px;
  font-size: 13px;
}
.past {
  margin-top: 17px;
}
.past h2 {
  margin-bottom: 15px;
}
summary {
  cursor: pointer;
  font-weight: 600;
  font-size: 13px;
}
.flow p.success {
  color: var(--teal);
}
@media (max-width: 820px) {
  .flow {
    grid-template-columns: 100%;
  }
  .ledger {
    grid-template-columns: repeat(2, minmax(0, 1fr));
    padding: 16px;
    gap: 13px;
  }
  .flow .panel {
    padding: 16px;
  }
  .ledger strong {
    font-size: 19px;
  }
  .ledger small {
    font-size: 11px;
  }
}
</style>
