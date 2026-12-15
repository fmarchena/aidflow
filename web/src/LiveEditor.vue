<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from "vue";
import {
  Car,
  Check,
  ClipboardPlus,
  MapPin,
  PackagePlus,
  Route,
  Snowflake,
  UserPlus,
  X,
} from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import CityPicker from "./CityPicker.vue";
import { dayLabel, display, type T } from "./scenario";
import { cities, cityIds, originPA } from "./transport";
import type {
  Base,
  Command,
  Editor,
  Kind,
  Live,
  Lot,
  Skill,
  Vehicle,
} from "./live";

const props = defineProps<{
  state: Live;
  t: T;
  mode: Editor;
  selected: number;
  busy: boolean;
  problem: string;
  today: string;
}>();
const emit = defineEmits<{ close: []; save: [command: Command] }>();
const { mode, t } = props;
const titles = {
  add_base: t("Nuevo centro o comunidad", "New hub or community"),
  access: t("Accesos al punto", "Location access"),
  donate: t("Donar un lote", "Donate a batch"),
  need: t("Registrar necesidad", "Add a need"),
  fleet: t("Agregar vehículo", "Add vehicle"),
  join: t("Registrar voluntario", "Register volunteer"),
};
const icons = {
  add_base: MapPin,
  access: Route,
  donate: PackagePlus,
  need: ClipboardPlus,
  get fleet() {
    return vehicleIcon(kind.value);
  },
  join: UserPlus,
};
const dialog = ref<HTMLDialogElement>();
onMounted(() => dialog.value!.showModal());

const initial = props.state.bases[props.selected];
const eligible = computed(() =>
  props.state.bases
    .map((node, index) => ({ node, index }))
    .filter(({ node }) => node.kind === (mode === "need" ? "site" : "hub")),
);
const base = ref(
  mode === "access" || eligible.value.some((o) => o.index === props.selected)
    ? props.selected
    : (eligible.value[0]?.index ?? -1),
);
const current = computed(() => props.state.bases[base.value]);
const occupied = (place: number) =>
  props.state.bases.some((b) => b.place === place);
const home = cities[initial?.place]?.country ?? "PAN";
const place = ref(
  cityIds(home).find((id) => !occupied(id)) ?? initial?.place ?? originPA,
);
const nodeKind = ref<Base["kind"]>("hub");
const name = ref(mode === "add_base" ? cities[place.value].name : "");
const capacity = ref(10000);
const road = ref(!initial?.blocked);
const strip = ref(mode === "access" && !!initial?.strip);
const dock = ref(mode === "access" && !!initial?.dock);
watch(place, (next, prev) => {
  if (!name.value.trim() || name.value === cities[prev].name)
    name.value = cities[next].name;
});
const pattern = String.raw`[\p{L}\p{N}][\p{L}\p{N} .\(\)\/\-]*`;
const nameHint = t(
  "Usa letras, números, espacios, puntos o guiones.",
  "Use letters, numbers, spaces, periods or hyphens.",
);
function duplicate(value: string, list: { name: string }[]) {
  return list.some(
    (row) => row.name.toLowerCase() === value.trim().toLowerCase(),
  );
}

const skill = ref<Skill>("driver");
const hours = ref(8);
const own = ref(false);
const gift = ref(false);
const withCar = computed(
  () => mode === "join" && skill.value === "driver" && own.value,
);
const hasVehicle = computed(() => mode === "fleet" || withCar.value);
const hasLot = computed(
  () => mode === "donate" || (withCar.value && gift.value),
);
const skills: Record<Skill, string> = {
  driver: t("Chofer", "Driver"),
  pilot: t("Piloto", "Pilot"),
  captain: t("Capitán", "Captain"),
  responder: t("Socorrista", "First responder"),
};
const vehicles: Record<
  Kind,
  { label: string; kg: number; speed: number; cents: number; cold: boolean }
> = {
  truck: {
    label: t("Camión", "Truck"),
    kg: 900,
    speed: 65,
    cents: 65,
    cold: true,
  },
  car: { label: t("Auto", "Car"), kg: 180, speed: 70, cents: 25, cold: false },
  ambulance: {
    label: t("Ambulancia", "Ambulance"),
    kg: 200,
    speed: 65,
    cents: 90,
    cold: false,
  },
  boat: {
    label: t("Lancha", "Boat"),
    kg: 400,
    speed: 42,
    cents: 100,
    cold: false,
  },
  small_plane: {
    label: t("Avioneta", "Small plane"),
    kg: 420,
    speed: 240,
    cents: 320,
    cold: false,
  },
  plane: {
    label: t("Avión de carga", "Cargo plane"),
    kg: 3200,
    speed: 500,
    cents: 700,
    cold: true,
  },
  helicopter: {
    label: t("Helicóptero", "Helicopter"),
    kg: 450,
    speed: 210,
    cents: 550,
    cold: false,
  },
};
const kind = ref<Kind>(mode === "join" ? "car" : "truck");
const vehicleName = ref("");
function defaultVehicle(k: Kind) {
  const { kg, speed, cents, cold } = vehicles[k];
  return { kg, speed, cents, cold };
}
const vehicle = reactive(defaultVehicle(kind.value));
watch(kind, (k) => Object.assign(vehicle, defaultVehicle(k)));

const item = ref(0);
const qty = ref(mode === "need" ? 0 : 1);
const aid = ref(0);
const expires = ref("");
const product = computed(() => props.state.items[item.value]);
const weight = computed(() => product.value.grams * qty.value);
const kgText = (grams: number) =>
  (grams / 1000).toLocaleString(t("es-PA", "en-US"), {
    maximumFractionDigits: 3,
  }) + " kg";
const unit = computed(() => display(product.value.unit, t));
const stock = computed(() => {
  const b = current.value;
  if (!b || !hasLot.value) return { free: 0, units: 0 };
  let free = b.kg * 1000,
    units = 0;
  function count(lot: Pick<Lot, "item" | "qty">) {
    free -= props.state.items[lot.item].grams * lot.qty;
    if (lot.item === item.value) units += lot.qty;
  }
  b.lots.forEach(count);
  for (const trip of props.state.trips) {
    if (!trip.done && trip.order.to === base.value) count(trip.order);
  }
  return { free, units };
});
const error = computed(() => {
  if (mode === "add_base") {
    if (props.state.bases.length >= 24)
      return t(
        "El mapa ya tiene 24 puntos.",
        "The map already has 24 locations.",
      );
    if (occupied(place.value))
      return t(
        "Esta localidad ya tiene un punto en el mapa. Elige otra.",
        "This town already has a point on the map. Choose another town.",
      );
    if (duplicate(name.value, props.state.bases))
      return t(
        "Ya existe un punto con ese nombre.",
        "A location already uses this name.",
      );
    return "";
  }
  if (!current.value)
    return mode === "need"
      ? t("Agrega primero una comunidad.", "Add a community first.")
      : t("Agrega primero un centro de acopio.", "Add a hub first.");
  if (mode === "join" && props.state.people.length >= 80)
    return t(
      "Ya hay 80 voluntarios en la red.",
      "The network already has 80 volunteers.",
    );
  if (mode === "join" && duplicate(name.value, props.state.people))
    return t("Elige un alias que esté libre.", "Choose an unused alias.");
  if (hasVehicle.value && props.state.fleet.length >= 48)
    return t(
      "Ya hay 48 vehículos en la flota.",
      "The fleet already has 48 vehicles.",
    );
  if (hasVehicle.value && duplicate(vehicleName.value, props.state.fleet))
    return t(
      "Ese vehículo ya está registrado.",
      "A vehicle already uses this name.",
    );
  if (mode === "need" && !(qty.value > 0 || aid.value > 0))
    return t(
      "Indica cuántas unidades o atenciones se necesitan.",
      "Enter the number of items or first aid visits needed.",
    );
  if (mode === "need" && current.value.need[item.value] + qty.value > 100000)
    return t(
      "La demanda acumulada supera las 100 000 unidades.",
      "Total demand exceeds 100,000 units.",
    );
  if (hasLot.value) {
    if (expires.value && expires.value < props.today)
      return t(
        "Ese lote ya venció en la simulación.",
        "This batch has already expired in the simulation.",
      );
    if (withCar.value && weight.value > vehicle.kg * 1000)
      return t(
        "El aporte supera la carga del auto.",
        "The donation exceeds the car’s payload.",
      );
    if (withCar.value && product.value.cold && !vehicle.cold)
      return t(
        "Este aporte requiere un auto refrigerado.",
        "This donation requires a refrigerated car.",
      );
    if (
      weight.value > stock.value.free ||
      stock.value.units + qty.value > 100000
    )
      return t(
        "El centro no tiene espacio para este lote. Revisa la cantidad o cambia de centro.",
        "The hub has insufficient space for this batch. Reduce the quantity or choose another hub.",
      );
  }
  return "";
});
function apply() {
  if (props.busy || error.value) return;
  const label = name.value.trim();
  const index = base.value;
  const lot: Lot = {
    item: item.value,
    qty: qty.value,
    expires: expires.value || null,
  };
  const ride: Vehicle = {
    base: index,
    name: vehicleName.value.trim(),
    kind: kind.value,
    ...vehicle,
  };
  let command: Command;
  switch (mode) {
    case "add_base":
      command = {
        type: mode,
        name: label,
        place: place.value,
        kind: nodeKind.value,
        kg: nodeKind.value === "hub" ? capacity.value : 10000,
        strip: strip.value,
        dock: dock.value,
      };
      break;
    case "access":
      command = {
        type: mode,
        base: index,
        blocked: !road.value,
        strip: strip.value,
        dock: dock.value,
      };
      break;
    case "donate":
      command = { type: mode, base: index, lot };
      break;
    case "need":
      command = {
        type: mode,
        base: index,
        item: item.value,
        qty: qty.value,
        aid: aid.value,
      };
      break;
    case "fleet":
      command = { type: mode, vehicle: ride };
      break;
    case "join":
      command = {
        type: mode,
        person: {
          base: index,
          name: label,
          skill: skill.value,
          hours: hours.value,
        },
        vehicle: withCar.value ? ride : null,
        cargo: hasLot.value ? lot : null,
      };
  }
  emit("save", command);
}
</script>

<template>
  <dialog
    ref="dialog"
    class="live-editor"
    aria-labelledby="live-edit-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <form @submit.prevent="apply" autocomplete="off" :aria-busy="busy">
      <div class="panel-title">
        <h2 id="live-edit-title">
          <component :is="icons[mode]" />{{ titles[mode] }}
        </h2>
        <button
          type="button"
          class="icon"
          :disabled="busy"
          @click="emit('close')"
          :aria-label="t('Cerrar', 'Close')"
        >
          <X />
        </button>
      </div>
      <p
        v-if="mode === 'join' || mode === 'add_base' || mode === 'fleet'"
        class="privacy"
      >
        {{
          t(
            "Usa nombres y alias ficticios. Omite datos personales y matrículas reales.",
            "Use fictional names and aliases. Leave out personal details and real license plates.",
          )
        }}
      </p>
      <fieldset :disabled="busy" class="fields">
        <template v-if="mode === 'add_base'">
          <label
            >{{ t("Tipo de punto", "Location type") }}
            <select name="kind" v-model="nodeKind">
              <option value="hub">
                {{ t("Centro de acopio", "Supply hub") }}
              </option>
              <option value="site">{{ t("Comunidad", "Community") }}</option>
            </select>
          </label>
          <div class="grid">
            <CityPicker
              v-model="place"
              :label="t('Localidad', 'Town')"
              :t="t"
            />
          </div>
        </template>
        <div v-else-if="mode === 'access'" class="summary">
          <MapPin /><strong>{{ current?.name }}</strong>
        </div>
        <label v-else
          >{{
            mode === "need"
              ? t("Comunidad", "Community")
              : t("Centro de acopio", "Supply hub")
          }}
          <select v-model="base" name="base" required>
            <option v-for="o in eligible" :value="o.index" :key="o.index">
              {{ o.node.name }}
            </option>
          </select>
        </label>

        <label v-if="mode === 'add_base' || mode === 'join'">
          {{
            mode === "join"
              ? t("Alias ficticio", "Fictional alias")
              : t("Nombre del punto", "Location name")
          }}
          <input
            name="name"
            v-model.trim="name"
            required
            maxlength="32"
            :pattern="pattern"
            :title="nameHint"
            :placeholder="mode === 'join' ? t('Ej. Sol 08', 'e.g. Sun 08') : ''"
          />
        </label>
        <label v-if="mode === 'add_base' && nodeKind === 'hub'">
          {{ t("Capacidad de almacenamiento (kg)", "Storage capacity (kg)") }}
          <input
            type="number"
            name="capacity"
            required
            min="1"
            max="1000000"
            inputmode="numeric"
            v-model.number="capacity"
          />
        </label>
        <fieldset
          class="options"
          v-if="mode === 'add_base' || mode === 'access'"
        >
          <legend>{{ t("Accesos habilitados", "Available access") }}</legend>
          <label class="check" v-if="mode === 'access'"
            ><input name="road" type="checkbox" v-model="road" />{{
              t("Acceso terrestre", "Road access")
            }}</label
          >
          <label class="check"
            ><input name="strip" type="checkbox" v-model="strip" />{{
              t("Pista de aterrizaje", "Airstrip")
            }}</label
          >
          <label class="check"
            ><input name="dock" type="checkbox" v-model="dock" />{{
              t("Muelle", "Dock")
            }}</label
          >
          <small v-if="mode === 'add_base'">{{
            t(
              "El acceso terrestre empieza abierto. Puedes cambiarlo desde el mapa.",
              "Road access starts open. You can change it from the map.",
            )
          }}</small>
        </fieldset>

        <template v-if="mode === 'join'">
          <div class="grid">
            <label
              >{{ t("Especialidad", "Skill") }}
              <select name="skill" v-model="skill">
                <option v-for="(title, key) in skills" :value="key" :key="key">
                  {{ title }}
                </option>
              </select>
            </label>
            <label
              >{{ t("Horas por día", "Hours per day") }}
              <input
                type="number"
                name="hours"
                v-model.number="hours"
                required
                min="1"
                max="24"
                inputmode="numeric"
              />
            </label>
          </div>
          <template v-if="skill === 'driver'">
            <label class="check"
              ><input name="own" type="checkbox" v-model="own" />{{
                t("Ofrece su propio auto", "Offers a personal car")
              }}</label
            >
            <p>
              {{
                own
                  ? t(
                      "El auto queda asignado a este chofer.",
                      "This car stays assigned to its driver.",
                    )
                  : t(
                      "Podrá conducir un vehículo disponible del centro.",
                      "Can drive an available vehicle at the hub.",
                    )
              }}
            </p>
          </template>
          <p v-else-if="skill === 'responder'">
            {{
              t(
                "Podrá acompañar misiones con solicitudes de primeros auxilios.",
                "Can join missions with first aid requests.",
              )
            }}
          </p>
        </template>
        <template v-if="hasVehicle">
          <h3 v-if="withCar">
            <Car />{{ t("Auto del voluntario", "Volunteer’s car") }}
          </h3>
          <label v-else
            >{{ t("Tipo de vehículo", "Vehicle type") }}
            <select v-model="kind" name="kind">
              <option v-for="(v, key) in vehicles" :key="key" :value="key">
                {{ v.label }}
              </option>
            </select>
          </label>
          <label
            >{{ t("Nombre del vehículo", "Vehicle name") }}
            <input
              v-model.trim="vehicleName"
              :name="mode === 'fleet' ? 'name' : 'vehicle_name'"
              required
              maxlength="32"
              :pattern="pattern"
              :title="nameHint"
              :placeholder="t('Ej. Unidad 12', 'e.g. Unit 12')"
            />
          </label>
          <div class="grid specs">
            <label
              >{{ t("Carga útil (kg)", "Payload (kg)") }}
              <input
                name="kg"
                type="number"
                inputmode="numeric"
                v-model.number="vehicle.kg"
                required
                min="1"
                max="50000"
              />
            </label>
            <label
              >{{ t("Velocidad (km/h)", "Speed (km/h)") }}
              <input
                name="speed"
                type="number"
                inputmode="numeric"
                v-model.number="vehicle.speed"
                required
                min="1"
                max="1000"
              />
            </label>
            <label
              >{{ t("Centavos USD/km", "US cents/km") }}
              <input
                name="cents"
                type="number"
                inputmode="numeric"
                v-model.number="vehicle.cents"
                required
                min="0"
                max="100000"
              />
            </label>
          </div>
          <label class="check"
            ><input
              type="checkbox"
              name="cold"
              v-model="vehicle.cold"
            /><Snowflake />{{
              t("Vehículo refrigerado", "Refrigerated vehicle")
            }}</label
          >
          <label class="check" v-if="withCar"
            ><input type="checkbox" name="gift" v-model="gift" />{{
              t(
                "Trae suministros para donar al centro",
                "Brings supplies to donate to this hub",
              )
            }}</label
          >
        </template>
        <template v-if="mode === 'need' || hasLot">
          <h3 v-if="withCar">
            <PackagePlus />{{ t("Aporte al inventario", "Inventory donation") }}
          </h3>
          <label
            >{{ t("Suministro", "Supply") }}
            <select name="item" v-model="item">
              <option v-for="(resource, i) in state.items" :key="i" :value="i">
                {{
                  resource.name === "Botiquines"
                    ? t("Botiquines", "First aid kits")
                    : display(resource.name, t)
                }}
                · {{ display(resource.unit, t) }}
              </option>
            </select>
          </label>
          <div class="grid">
            <label
              >{{
                mode === "need"
                  ? t("Demanda adicional", "Additional demand")
                  : t("Cantidad", "Quantity")
              }}
              ({{ unit }})
              <input
                type="number"
                name="qty"
                v-model.number="qty"
                required
                inputmode="numeric"
                :min="mode === 'need' ? 0 : 1"
                max="10000"
              />
            </label>
            <label v-if="mode === 'need'"
              >{{ t("Atenciones de primeros auxilios", "First aid visits") }}
              <input
                type="number"
                name="aid"
                v-model.number="aid"
                required
                min="0"
                max="100"
                inputmode="numeric"
              />
            </label>
            <label v-else
              >{{ t("Caducidad opcional", "Optional expiry date") }}
              <input
                type="date"
                name="expires"
                :min="today"
                max="9999-12-31"
                v-model="expires"
              />
            </label>
          </div>
          <p v-if="mode === 'need'">
            {{
              t(
                "Se suma a lo ya solicitado. Para pedir solo primeros auxilios, deja la cantidad de suministros en cero.",
                "Adds to existing requests. For first aid alone, leave the supply quantity at zero.",
              )
            }}
          </p>
          <template v-else>
            <p>
              {{ t("Hoy en la simulación", "Simulation date") }} ·
              {{ dayLabel(today, t) }}.
              {{
                t(
                  "Sin fecha, el lote se registra sin caducidad.",
                  "Leave the date blank for a batch with no expiry.",
                )
              }}
            </p>
            <div class="summary" aria-live="polite">
              <span
                >{{ t("Peso del lote", "Batch weight") }}
                <strong>{{ kgText(weight) }}</strong></span
              >
              <span
                >{{ t("Espacio libre", "Free space") }}
                <strong>{{ kgText(stock.free) }}</strong></span
              >
            </div>
          </template>
        </template>
      </fieldset>
      <p v-if="error || problem" class="warning" role="alert">
        {{ error || problem }}
      </p>
      <div class="actions">
        <button
          type="button"
          class="secondary"
          :disabled="busy"
          @click="emit('close')"
        >
          {{ t("Cancelar", "Cancel") }}
        </button>
        <button class="primary" type="submit" :disabled="busy || !!error">
          <Check />{{ busy ? t("Guardando", "Saving") : t("Guardar", "Save") }}
        </button>
      </div>
    </form>
  </dialog>
</template>

<style scoped>
.live-editor {
  width: min(540px, 95vw);
  max-height: 92dvh;
  overflow-wrap: anywhere;
  overscroll-behavior: contain;
}
form {
  padding-bottom: 0;
}
.fields,
.options {
  padding: 0;
  margin: 0;
  border: 0;
  min-inline-size: 0;
}
.icon {
  flex: none;
}
.privacy {
  margin: -2px 0 16px;
}
.grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 12px;
  align-items: end;
}
.specs {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
label,
input,
select,
.grid :deep(label) {
  min-width: 0;
  max-width: 100%;
}
input[type="date"] {
  min-height: 45px;
}
.summary,
h3,
.check,
.actions {
  display: flex;
  align-items: center;
  gap: 9px;
}
h3 {
  font-size: 14px;
  margin: 12px 0 14px;
  padding-top: 16px;
  border-top: 1px solid var(--line);
}
h3 svg {
  color: var(--teal);
}
.options {
  border: 1px solid var(--line);
  padding: 6px 14px 9px;
  margin-bottom: 12px;
  border-radius: 10px;
}
legend {
  font-size: 13px;
  font-weight: 650;
  padding: 0 4px;
}
small {
  display: block;
  font-size: 12px;
  line-height: 1.5;
  color: var(--muted);
  margin: 4px 0;
}
.check {
  min-height: 36px;
  cursor: pointer;
  margin: 0 0 5px;
}
.check input {
  width: 19px;
  height: 19px;
  min-height: 19px;
  accent-color: var(--teal);
  margin: 0;
  flex-shrink: 0;
  cursor: pointer;
}
.summary {
  margin-bottom: 14px;
  border-radius: 9px;
  background: var(--pale);
  font-size: 13px;
  padding: 12px;
  color: var(--dark);
  flex-wrap: wrap;
}
.summary span:last-child {
  margin-left: auto;
}
.summary strong {
  font-weight: 700;
}
.actions {
  position: sticky;
  bottom: 0;
  background: white;
  justify-content: flex-end;
  padding: 14px 0 18px;
  border-top: 1px solid var(--line);
}
form :deep(input),
form :deep(select) {
  scroll-margin-bottom: 90px;
}
@media (max-width: 505px) {
  form {
    padding: 6px 15px 0;
  }
  .specs {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .specs label:last-child {
    grid-column: 1/-1;
  }
  .actions button {
    padding: 0 11px;
  }
}
@media (max-width: 410px) {
  .grid:not(.specs) {
    grid-template-columns: minmax(0, 1fr);
  }
  .summary span:last-child {
    margin-left: 0;
  }
  .actions {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .actions button {
    padding: 0 4px;
  }
}
</style>
