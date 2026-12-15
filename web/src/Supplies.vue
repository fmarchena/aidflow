<script setup lang="ts">
import ColdIntake from "./ColdIntake.vue";
import { deci } from "./handling";
const reading = ref<{ logger: string; value: number | string }>({
  logger: "",
  value: "",
});
const inspection = () => ({
  logger: reading.value.logger,
  value: deci(reading.value.value),
});
import { computed, ref, watch } from "vue";
import {
  Boxes,
  PackagePlus,
  HandHeart,
  Warehouse,
  PackageOpen,
  ListPlus,
  MapPin,
  MapPinCheck,
  Snowflake,
  CalendarClock,
  CalendarX2,
  Plus,
  ChevronDown,
} from "lucide-vue-next";
import { useAuth } from "./auth";
import type { Detail } from "./field";
import { panamaToday } from "./field";
import type { T } from "./scenario";
defineEmits<{ donate: []; configure: [] }>();
const props = defineProps<{
  detail: Detail;
  t: T;
  busy: boolean;
  change: (action: Record<string, unknown>) => Promise<boolean>;
}>();
const { user } = useAuth();
const board = computed(() => props.detail.board);
const canStock = computed(
  () =>
    props.detail.enabled &&
    ["admin", "manager", "warehouse"].includes(user.value?.role ?? ""),
);
const canRequest = computed(
  () =>
    props.detail.enabled &&
    (canStock.value ||
      ["dispatcher", "responder"].includes(user.value?.role ?? "")),
);
const hubs = computed(() => board.value.nodes.filter((n) => n.hub));
const destinations = computed(() => board.value.nodes.filter((n) => !n.hub));
const name = ref(""),
  unit = ref(""),
  grams = ref(1000),
  cold = ref(false);
const hub = ref(""),
  site = ref(""),
  item = ref(""),
  code = ref(""),
  expires = ref(""),
  quantity = ref(1),
  demand = ref<number | string>("");
const product = computed(() =>
  board.value.items.find((i) => i.id === item.value),
);
const needs = computed(() =>
  board.value.needs.filter((n) => n.item === item.value),
);
const current = computed(() => needs.value.find((n) => n.site === site.value));
const allocated = (to: string) =>
  board.value.deliveries
    .filter(
      (d) =>
        d.item === item.value &&
        d.to === to &&
        ["reserved", "en_route", "arrived"].includes(d.status),
    )
    .reduce((a, b) => a + b.qty, 0);
const today = computed(() => {
  void props.detail;
  return panamaToday();
});
const lots = computed(() =>
  board.value.lots
    .filter((l) => l.item === item.value && l.hub === hub.value)
    .sort((a, b) => (a.expires ?? "z").localeCompare(b.expires ?? "z")),
);
const amount = (id: string) =>
  board.value.lots
    .filter(
      (l) =>
        l.item === item.value &&
        l.hub === id &&
        (!l.expires || l.expires >= today.value),
    )
    .reduce((a, l) => a + l.qty, 0);
watch(
  board,
  (b) => {
    if (!item.value) item.value = b.items[0]?.id ?? "";
    if (!hub.value) hub.value = hubs.value[0]?.id ?? "";
    if (!site.value) site.value = destinations.value[0]?.id ?? "";
  },
  { immediate: true },
);
watch([hub, item], () => {
  code.value = "";
  expires.value = "";
  quantity.value = 1;
});
watch([site, item], () => {
  demand.value = "";
});
async function add() {
  const key = name.value.trim();
  if (
    await props.change({
      type: "product",
      name: key,
      unit: unit.value.trim(),
      cold: cold.value,
      grams: grams.value,
    })
  ) {
    item.value =
      board.value.items.find((i) => i.name === key)?.id ?? item.value;
    name.value = "";
    unit.value = "";
    cold.value = false;
  }
}
watch([item, hub], () => {
  reading.value = { logger: "", value: "" };
});
async function stock() {
  if (
    await props.change({
      type: "stock",
      ...(product.value?.cold ? { inspection: inspection() } : {}),
      hub: hub.value,
      item: item.value,
      code: code.value.trim(),
      qty: quantity.value,
      expires: expires.value || null,
    })
  ) {
    code.value = "";
    reading.value = { logger: "", value: "" };
    quantity.value = 1;
    expires.value = "";
  }
}
async function need() {
  if (
    await props.change({
      type: "need",
      site: site.value,
      item: item.value,
      qty: demand.value,
    })
  )
    demand.value = "";
}
</script>
<template>
  <div class="stack">
    <details class="panel" v-if="canStock" :open="!board.items.length">
      <summary>
        <ListPlus /><span>{{
          t("Añadir insumo al catálogo", "Add a supply to the catalog")
        }}</span
        ><ChevronDown />
      </summary>
      <form class="block pick" @submit.prevent="add">
        <label
          >{{ t("Nombre", "Name")
          }}<input v-model.trim="name" name="product" maxlength="46" required
        /></label>
        <label
          >{{ t("Unidad", "Unit")
          }}<input
            name="unit"
            :placeholder="t('Ej. caja, litro', 'e.g. box, liter')"
            maxlength="16"
            required
            v-model.trim="unit"
        /></label>
        <label
          >{{ t("Gramos por unidad", "Grams per unit")
          }}<input
            name="grams"
            type="number"
            required
            min="1"
            max="1000000"
            v-model.number="grams"
        /></label>
        <label class="ice"
          ><input type="checkbox" v-model="cold" /><Snowflake />{{
            t("Cadena de frío", "Cold chain")
          }}</label
        >
        <button class="primary" :disabled="busy">
          <Plus />{{ t("Registrar insumo", "Save supply") }}
        </button>
      </form>
    </details>
    <div class="panel block" v-if="product">
      <label
        >{{ t("Insumo activo", "Selected supply")
        }}<select v-model="item" name="supply">
          <option v-for="i of board.items" :key="i.id" :value="i.id">
            {{ i.name }} · {{ i.grams }} g / {{ i.unit }}
            {{ i.cold ? t("· Frío", "· Cold") : "" }}
          </option>
        </select></label
      >
      <p>
        {{
          t(
            "Saldos disponibles por centro. Se excluyen reservas y lotes vencidos. Las fechas usan el día de Panamá.",
            "Available stock by hub excludes reserved and expired lots. Dates use Panama time.",
          )
        }}
      </p>
      <div class="balances">
        <button
          class="entry7"
          v-for="h of hubs"
          :key="h.id"
          :aria-pressed="hub === h.id"
          @click="hub = h.id"
        >
          <Warehouse class="entry-symbol" /><span>{{ h.name }}</span>
          <b>{{ amount(h.id) }} {{ product.unit }}</b>
        </button>
      </div>
    </div>
    <p v-else>
      {{
        t(
          "Aún no hay insumos en esta operación.",
          "No supplies registered yet.",
        )
      }}
    </p>
    <div class="field-columns equal" v-if="product">
      <article class="panel block">
        <h2><Boxes />{{ t("Inventario por lote", "Stock by lot") }}</h2>
        <p v-if="!hubs.length">
          {{
            t(
              "Primero registra un centro en Red.",
              "Add a hub under Network first.",
            )
          }}
        </p>
        <template v-else>
          <label
            >{{ t("Centro de acopio", "Supply hub")
            }}<select v-model="hub" name="warehouse">
              <option v-for="h of hubs" :key="h.id" :value="h.id">
                {{ h.name }}
              </option>
            </select></label
          >
          <div
            class="entry7"
            v-for="l of lots"
            :key="l.code"
            :class="{ expired: l.expires && l.expires < today }"
          >
            <component
              class="entry-symbol"
              :is="
                l.expires
                  ? l.expires < today
                    ? CalendarX2
                    : CalendarClock
                  : PackageOpen
              "
            /><span
              ><b>{{ l.code }}</b
              ><small>{{
                l.expires
                  ? (l.expires < today
                      ? t("Vencido", "Expired")
                      : t("Caduca", "Expires")) +
                    " " +
                    l.expires
                  : t("Sin caducidad", "No expiration")
              }}</small></span
            >{{ l.qty }} {{ product.unit }}
          </div>
          <p v-if="!lots.length">
            {{ t("Sin existencias en este centro.", "No stock at this hub.") }}
          </p>
          <template v-if="canStock && board.policy.tracked">
            <p>
              {{
                t(
                  "La operación exige inspeccionar cada entrada de donación.",
                  "Every donated lot in this operation needs inspection.",
                )
              }}
            </p>
            <button class="secondary" @click="$emit('donate')">
              <HandHeart />{{ t("Ir a Donaciones", "Go to Donations") }}
            </button>
          </template>
          <form class="stack" v-else-if="canStock" @submit.prevent="stock">
            <label
              >{{ t("Código de lote", "Lot code")
              }}<input v-model.trim="code" name="lot" maxlength="36" required
            /></label>
            <label
              >{{ t("Entrada en", "Add stock in") }} {{ product.unit
              }}<input
                name="qty"
                type="number"
                v-model.number="quantity"
                min="1"
                max="1000000"
                required
            /></label>
            <label
              >{{ t("Caducidad si aplica", "Expiration if applicable")
              }}<input
                type="date"
                name="expires"
                :required="product.cold"
                :min="today"
                v-model="expires"
            /></label>
            <ColdIntake
              v-if="product.cold"
              :t
              :b="board"
              :hub
              :item
              v-model="reading"
              @configure="$emit('configure')"
            />
            <button
              class="primary"
              :disabled="busy || (product.cold && reading.value === '')"
            >
              <PackagePlus />{{ t("Registrar entrada", "Record intake") }}
            </button>
          </form>
        </template>
      </article>
      <article class="panel block">
        <h2><MapPin />{{ t("Necesidades por destino", "Demand by site") }}</h2>
        <p v-if="!destinations.length">
          {{
            t(
              "Registra un punto de entrega en Red para indicar su necesidad.",
              "Add a delivery site under Network to register demand.",
            )
          }}
        </p>
        <button
          v-for="n of needs"
          :key="n.site"
          class="entry7"
          @click="site = n.site"
          :aria-pressed="site === n.site"
        >
          <MapPin class="entry-symbol" /><span
            ><b>{{ destinations.find((x) => x.id === n.site)?.name }}</b
            ><small
              >{{ n.urgent ? t("Urgente · ", "Urgent · ") : ""
              }}{{ n.served }} / {{ n.qty }} {{ product.unit }} ·
              {{ allocated(n.site) }} {{ t("asignados", "allocated") }}</small
            ></span
          >
          {{ n.qty - n.served - allocated(n.site) }}
          {{ t("sin cubrir", "unallocated") }}
        </button>
        <form
          class="stack"
          v-if="destinations.length && canRequest"
          @submit.prevent="need"
        >
          <label
            >{{ t("Destino", "Destination")
            }}<select v-model="site" name="site">
              <option v-for="s of destinations" :key="s.id" :value="s.id">
                {{ s.name }}
              </option>
            </select></label
          >
          <label
            >{{ t("Necesidad total en", "Total demand in") }} {{ product.unit
            }}<input
              type="number"
              v-model.number="demand"
              name="demand"
              :placeholder="String(current?.qty ?? '')"
              :min="current ? current.served + allocated(site) : 1"
              max="1000000"
              required
          /></label>
          <p>
            {{
              t(
                "Reemplaza la meta total e incluye lo ya recibido y reservado.",
                "This replaces the total target and includes received and reserved units.",
              )
            }}
          </p>
          <button class="primary" :disabled="busy">
            <MapPinCheck />{{ t("Guardar necesidad", "Save demand") }}
          </button>
        </form>
      </article>
    </div>
  </div>
</template>
<style scoped>
summary::-webkit-details-marker {
  display: none;
}
summary > span {
  flex: 1;
}
details[open] summary svg:last-child {
  transform: rotate(180deg);
}
summary {
  display: flex;
  align-items: center;
  gap: 8px;
  list-style: none;
  padding: 16px;
  color: var(--teal);
  cursor: pointer;
  font-weight: 700;
}
.balances {
  display: grid;
  gap: 8px;
  grid-template-columns: repeat(auto-fill, minmax(min(215px, 100%), 1fr));
}
.field .expired .entry-symbol,
.field .expired,
.field .expired small {
  color: #99372d;
  background: #fff0ec;
}
</style>
