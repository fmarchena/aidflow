<script setup lang="ts">
import { computed, ref } from "vue";
import { vehicleIcon } from "./fleetIcons";
import {
  Plus,
  Trash2,
  Route as RouteIcon,
  Truck,
  Warehouse,
  Snowflake,
} from "lucide-vue-next";
import {
  cities,
  countries,
  cityIds,
  setup,
  reference,
  modes,
  originPA,
} from "./transport";
import { display, service, type Config, type T } from "./scenario";
import CityPicker from "./CityPicker.vue";
const props = defineProps<{ t: T }>();
const c = defineModel<Config>({ required: true });
const net = computed(() => c.value.network);
const section = ref(0);
const goods = computed(() =>
  c.value.supplies.flatMap((s, i) => (service(s) ? [] : [i])),
);
function territory(e: Event) {
  const code = (e.target as HTMLSelectElement).value;
  const list = cityIds(code);
  if (!code || !net.value) return;
  if (
    !confirm(
      props.t(
        "¿Cambiar el origen y los destinos de este borrador? Se conservarán cantidades, vehículos y necesidades.",
        "Change this draft’s origin and destinations? Quantities, vehicles and needs will be preserved.",
      ),
    )
  ) {
    (e.target as HTMLSelectElement).value = cities[net.value.origin].country;
    return;
  }
  const n = net.value;
  n.origin = code === "PAN" ? originPA : list[0];
  n.routes.forEach((r, i) => {
    r.place = code === "PAN" ? reference[i] : list[1 + (i % (list.length - 1))];
    const town = cities[r.place].name;
    c.value.communities[i].name =
      i >= list.length - 1 ? town.slice(0, 26) + " " + (i + 1) : town;
    r.km = 0;
  });
  if (c.value.hubs.length === 1) c.value.hubs[0].name = cities[n.origin].name;
  c.value.name = props.t("Red de ", "Network in ") + countries[code];
}
function addVendor() {
  if (!net.value || !goods.value.length) return;
  net.value.vendors.push({
    name: props.t("Proveedor ", "Supplier ") + (net.value.vendors.length + 1),
    limit: 500,
    cents: 100,
    resource: goods.value[0],
    lead: 1,
    active: true,
  });
}
</script>
<template>
  <section class="network">
    <h2><RouteIcon />{{ t("Red de suministro", "Supply network") }}</h2>
    <p v-if="!net">
      {{
        t(
          "Activa compras, presupuesto, transporte y seguimiento de entregas para este escenario.",
          "Enable procurement, budget, transport and delivery tracking for this scenario.",
        )
      }}
    </p>
    <button v-if="!net" class="secondary enable" @click="c.network = setup(c)">
      {{ t("Activar logística", "Enable logistics") }}
    </button>
    <template v-else>
      <div
        class="segments"
        role="group"
        :aria-label="t('Red de suministro', 'Supply network')"
      >
        <button
          v-for="(title, i) in [
            t('Rutas', 'Routes'),
            t('Flota', 'Fleet'),
            t('Proveedores', 'Suppliers'),
          ]"
          :key="i"
          :aria-pressed="section === i"
          @click="section = i"
        >
          <component :is="[RouteIcon, Truck, Warehouse][i]" />{{ title }}
        </button>
      </div>
      <template v-if="section === 0">
        <label
          >{{ t("Adaptar toda la red a", "Adapt the whole network to")
          }}<select
            class="region"
            :value="cities[net.origin].country"
            @change="territory"
          >
            <option v-for="(name, code) in countries" :value="code" :key="code">
              {{ name }}
            </option>
          </select></label
        >
        <p>
          {{
            t(
              "Elige un país para cambiar toda la red o edita cada punto para simular una operación internacional. El inventario se comparte en un solo origen de salida.",
              "Choose a country to change the network or edit stops individually for international operations. Inventory is pooled at a single origin.",
            )
          }}
        </p>
        <div class="fields">
          <CityPicker
            v-model="net.origin"
            :t="t"
            :label="t('Origen de salida', 'Dispatch origin')"
          />
          <label
            >{{ t("Presupuesto USD", "Budget USD")
            }}<input
              type="number"
              min="0"
              max="10000000"
              v-model.number="net.budget_usd"
              name="budget"
          /></label>
          <label
            >{{ t("Preparación por viaje (min)", "Handling per trip (min)")
            }}<input
              type="number"
              min="0"
              max="720"
              v-model.number="net.handling"
          /></label>
        </div>
        <p v-if="net.opening_cents">
          {{ t("Gasto acumulado en la copia", "Carried spending") }} · USD
          {{ net.opening_cents / 100 }}
        </p>
        <p>
          {{
            t(
              "Usa 0 km para estimar la distancia por modo. Las líneas unen localidades de referencia. Comprueba la ruta real por separado.",
              "Set 0 km for a mode-based estimate. Lines connect reference towns. Check actual routes separately.",
            )
          }}
        </p>
        <div class="block route" v-for="(r, i) in net.routes" :key="i">
          <b>{{ i + 1 }} · {{ c.communities[i].name }}</b>
          <div class="fields">
            <CityPicker
              v-model="r.place"
              :t="t"
              :label="t('Destino', 'Destination')"
            />
            <label
              >{{ t("Vehículo", "Vehicle")
              }}<select v-model="r.vehicle" class="assignment">
                <option :value="null">
                  {{ t("Sin asignar", "Unassigned") }}
                </option>
                <option v-for="(v, j) in c.vehicles" :value="j" :key="j">
                  {{ display(v.name, t) }} · {{ modes(t)[net.fleet[j].mode] }}
                </option>
              </select></label
            >
            <label
              >{{ t("Distancia de ida (km)", "One-way distance (km)")
              }}<input type="number" min="0" max="30000" v-model.number="r.km"
            /></label>
            <label
              >{{ t("Espera en ruta (min)", "Route delay (min)")
              }}<input
                type="number"
                min="0"
                max="1440"
                v-model.number="r.extra"
            /></label>
            <label class="toggle"
              ><input type="checkbox" v-model="c.communities[i].accessible" />{{
                t("Ruta abierta", "Open route")
              }}</label
            >
          </div>
        </div>
      </template>
      <template v-else-if="section === 1">
        <p>
          {{
            t(
              "En Vehículos gestionas carga, viajes y disponibilidad. El costo por viaje suma la tarifa fija y los kilómetros de ida y vuelta.",
              "Vehicles controls payload, trips and availability. Each trip costs a flat fee plus round-trip mileage.",
            )
          }}
        </p>
        <div class="block" v-for="(f, i) in net.fleet" :key="i">
          <b
            ><component :is="vehicleIcon(f.mode)" />
            {{ display(c.vehicles[i].name, t) }} · {{ c.vehicles[i].kg }} kg ×
            {{ c.vehicles[i].trips }}</b
          >
          <div class="fields">
            <label
              >{{ t("Modo", "Mode")
              }}<select v-model="f.mode" class="mode">
                <option
                  v-for="(name, code) in modes(t)"
                  :value="code"
                  :key="code"
                >
                  {{ name }}
                </option>
              </select></label
            >
            <label
              >{{ t("Velocidad (km/h)", "Speed (km/h)")
              }}<input
                type="number"
                min="1"
                max="1000"
                v-model.number="f.speed"
            /></label>
            <label
              >{{ t("Centavos USD/km", "US cents/km")
              }}<input
                type="number"
                min="0"
                max="100000"
                v-model.number="f.cents_km"
            /></label>
            <label
              >{{ t("Fijo por viaje (USD)", "Flat fee per trip (USD)")
              }}<input
                type="number"
                min="0"
                max="100000"
                v-model.number="f.fixed_usd"
            /></label>
          </div>
          <label class="toggle"
            ><input type="checkbox" v-model="f.cold" /><Snowflake />{{
              t("Vehículo refrigerado", "Refrigerated vehicle")
            }}</label
          >
        </div>
        <h3>
          <Snowflake />
          {{
            t(
              "Productos que requieren refrigeración",
              "Goods requiring refrigeration",
            )
          }}
        </h3>
        <label v-for="i in goods" :key="i" class="toggle"
          ><input type="checkbox" v-model="net.cold[i]" />{{
            display(c.supplies[i].name, t)
          }}</label
        >
      </template>
      <template v-else>
        <p>
          {{
            t(
              "Configura el costo en centavos por unidad, el máximo por pedido y los días hasta la recepción. El precio cero permite aportes sin costo.",
              "Set unit price in cents, the order limit and days to receipt. Zero supports free contributions.",
            )
          }}
        </p>
        <button
          class="secondary add-vendor"
          :disabled="!goods.length || net.vendors.length >= 12"
          @click="addVendor"
        >
          <Plus />{{ t("Proveedor", "Supplier") }}
        </button>
        <div v-for="(v, i) in net.vendors" :key="i" class="block vendor">
          <div class="line">
            <b>{{ i + 1 }} · {{ v.name }}</b
            ><button
              class="icon"
              :aria-label="t('Quitar proveedor', 'Remove supplier')"
              @click="net.vendors.splice(i, 1)"
            >
              <Trash2 />
            </button>
          </div>
          <div class="fields">
            <label
              >{{ t("Nombre", "Name")
              }}<input v-model.trim="v.name" maxlength="32" required
            /></label>
            <label
              >{{ t("Producto", "Item")
              }}<select v-model="v.resource">
                <option v-for="j in goods" :key="j" :value="j">
                  {{ display(c.supplies[j].name, t) }}
                </option>
              </select></label
            >
            <label
              >{{ t("Precio (centavos)", "Price (cents)")
              }}<input
                type="number"
                min="0"
                max="10000000"
                v-model.number="v.cents"
            /></label>
            <label
              >{{ t("Máximo por pedido", "Order limit")
              }}<input
                type="number"
                min="1"
                max="10000"
                v-model.number="v.limit"
            /></label>
            <label
              >{{ t("Plazo (días)", "Lead time (days)")
              }}<input type="number" min="0" max="90" v-model.number="v.lead"
            /></label>
            <label class="toggle"
              ><input type="checkbox" v-model="v.active" />{{
                t("Disponible", "Available")
              }}</label
            >
          </div>
        </div>
      </template>
    </template>
  </section>
</template>
<style scoped>
.network {
  overflow-wrap: anywhere;
}
.segments {
  display: flex;
  gap: 5px;
  padding: 4px;
  background: #f1f5f5;
  margin: 14px 0 17px;
  border-radius: 10px;
}
.segments button {
  flex: 1;
  min-width: 0;
  font-size: 13px;
  color: #52666d;
  min-height: 36px;
  border-radius: 7px;
}
.segments button[aria-pressed="true"] {
  background: white;
  color: var(--teal);
  box-shadow: 0 2px 4px #16353a12;
}
.fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 195px), 1fr));
  gap: 4px 14px;
  margin: 12px 0;
}
.fields :deep(label) {
  min-width: 0;
  margin-bottom: 7px;
}
.network :deep(input),
.network :deep(select) {
  font-size: 14px;
  min-width: 0;
  max-width: 100%;
}
.block {
  border-top: 1px solid var(--line);
  padding: 17px 0 6px;
}
.block b {
  color: var(--dark);
}
.network p {
  margin: 12px 0;
  color: var(--muted);
  font-size: 13px;
  line-height: 1.5;
}
.toggle {
  display: flex;
  gap: 7px;
  align-items: center;
}
.toggle input {
  width: 17px;
  min-height: 18px;
  margin: 0;
  accent-color: var(--teal);
}
.secondary {
  margin-bottom: 12px;
}
@media (max-width: 530px) {
  .network :deep(input),
  .network :deep(select) {
    font-size: 16px;
  }
  .segments button {
    flex-direction: column;
    gap: 4px;
    min-height: 52px;
    font-size: clamp(11px, 3.2vw, 12px);
  }
}
</style>
