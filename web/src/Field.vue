<script setup lang="ts">
import { view } from "./lazy";
import { ref, computed, onMounted, onUnmounted, watch } from "vue";
import {
  MapPin,
  Boxes,
  Truck,
  LocateFixed,
  Check,
  House,
  MapPinPlus,
  MapPinned,
  Snowflake,
  UserRound,
  UserRoundPlus,
  UserRoundMinus,
  Warehouse,
  UsersRound,
  History,
  Archive,
  HandHeart,
  Megaphone,
  RefreshCw,
  Plus,
  LockKeyhole,
} from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import { useAuth, roleName } from "./auth";
import { ApiError } from "./api";
import type { T } from "./scenario";
import { demandIndex } from "./field";
import type { Detail, Operation } from "./field";
import { RadioTower } from "lucide-vue-next";
import { useSensors } from "./telemetry";
const Telemetry = view(() => import("./Telemetry.vue"));
const Tracking = view(() => import("./Tracking.vue"));
const RoadReports = view(() => import("./RoadReports.vue"));
import Signals from "./Signals.vue";
const Shipments = view(() => import("./Shipments.vue"));
const Facilities = view(() => import("./Facilities.vue"));
const Donations = view(() => import("./Donations.vue"));
const Outreach = view(() => import("./Outreach.vue"));
const PointDemand = view(() => import("./PointDemand.vue"));
const Supplies = view(() => import("./Supplies.vue"));
const LiveMap = view(() => import("./LiveMap.vue"));
import CityPicker from "./CityPicker.vue";
import { originPA, cities, countries } from "./transport";
const { t } = defineProps<{ t: T }>();
const { user, request } = useAuth();
const role = computed(() => user.value?.role ?? "observer");
const manages = computed(() => ["admin", "manager"].includes(role.value));
const driver = computed(() => ["driver", "volunteer"].includes(role.value));
const ops = ref<Operation[]>([]);
const detail = ref<Detail>();
const {
  sensors,
  warnings,
  now: sensorTime,
  refresh: fetchSensors,
  failed: sensorsFailed,
} = useSensors(detail, t);
const board = computed(() => detail.value?.board);
const title = ref(""),
  busy = ref(false),
  waiting = ref(true),
  message = ref(""),
  offline = ref(false);
const page = ref("points");
const newForm = ref(false);
const selected = ref(0);
const pointName = ref(""),
  place = ref(originPA),
  hub = ref(true);
const teamId = ref("");
const openTrips = computed(
  () =>
    board.value?.deliveries.filter(
      (d) => !["received", "cancelled"].includes(d.status),
    ).length ?? 0,
);
const managesOpen = computed(() => manages.value && detail.value?.enabled);
const tabs = computed(() =>
  [
    { id: "points", name: t("Red", "Network"), icon: MapPin },
    {
      id: "facilities",
      name: t("Puntos y frío", "Sites & cold chain"),
      icon: Snowflake,
      hide: driver.value,
    },
    {
      id: "community",
      name: t("Convocatorias", "Public calls"),
      icon: Megaphone,
      hide: !managesOpen.value,
    },
    {
      id: "store",
      name: t("Suministros", "Supplies"),
      icon: Boxes,
      hide: driver.value,
    },
    {
      id: "donations",
      name: t("Donaciones", "Donations"),
      icon: HandHeart,
      hide: driver.value,
    },
    {
      id: "fleet",
      name: t("Equipo y flota", "Team & fleet"),
      icon: UsersRound,
      hide: driver.value,
    },
    { id: "trips", name: t("Entregas", "Deliveries"), icon: Truck },
    {
      id: "sensors",
      name: t("Sensores", "Sensors"),
      icon: RadioTower,
      hide: !detail.value?.enabled || role.value === "observer",
    },
    {
      id: "gps",
      name: "GPS",
      icon: LocateFixed,
      hide:
        !detail.value?.enabled ||
        ["warehouse", "observer", "auditor"].includes(role.value),
    },
    {
      id: "changes",
      name: t("Actividad", "Activity"),
      icon: History,
      hide: driver.value,
    },
  ].filter((x) => !x.hide),
);
const demands = computed(() =>
  board.value ? demandIndex(board.value) : undefined,
);
const productNames = computed(
  () => new Map(board.value?.items.map((i) => [i.id, i]) ?? []),
);
function summary(site: string) {
  if (driver.value) return;
  const rows = [...(demands.value?.get(site)?.values() ?? [])].filter(
    ({ need }) => need.qty > 0,
  );
  return {
    open: rows.filter((r) => r.open > 0).length,
    incoming: rows.filter((r) => r.incoming > 0 && r.open === 0).length,
    covered: rows.filter((r) => r.need.served >= r.need.qty).length,
    urgent: rows.some((r) => r.need.urgent && r.need.served < r.need.qty),
    label: rows
      .filter((r) => r.need.qty > r.need.served)
      .map(({ need, open, incoming }) => {
        const i = productNames.value.get(need.item);
        return [
          i?.name,
          open,
          i?.unit,
          t("sin asignar", "unassigned"),
          incoming,
          t("en camino", "allocated"),
        ].join(" ");
      })
      .join(". "),
  };
}
const showDemand = ref(false);
function inspectPoint(i: number) {
  selected.value = i;
  showDemand.value = !driver.value && !board.value?.nodes[i]?.hub;
}
const bases = computed(
  () =>
    board.value?.nodes.map((n) => ({
      name: n.name,
      demand: n.hub ? undefined : summary(n.id),
      place: n.place,
      kind: n.hub ? ("hub" as const) : ("site" as const),
    })) ?? [],
);
const points = computed(() => bases.value.map((b) => b.place));
const fleet = computed<Record<string, string>>(() => ({
  truck: t("Camión", "Truck"),
  car: t("Automóvil", "Car"),
  bike: t("Moto", "Motorbike"),
  boat: t("Lancha", "Boat"),
  plane: t("Avión", "Plane"),
  small_plane: t("Avioneta", "Light plane"),
  helicopter: t("Helicóptero", "Helicopter"),
  ambulance: t("Ambulancia", "Ambulance"),
}));
const vehicleName = ref(""),
  kind = ref("truck"),
  capacity = ref(1000),
  cold = ref(false);
const verbs = computed<Record<string, string>>(() => ({
  create: t("Creación", "Created"),
  publish: t("Convocatoria publicada", "Call published"),
  unpublish: t("Convocatoria cerrada", "Call closed"),
  community: t("Gestión de apoyo público", "Community coordination"),
  member: t("Cambio de equipo", "Membership"),
  facility: t("Punto configurado", "Site configured"),
  spec: t("Ficha térmica", "Temperature profile"),
  sample: t("Control en ruta", "Transit reading"),
  disposition: t("Dictamen de calidad", "Quality decision"),
  point: t("Punto registrado", "New location"),
  vehicle: t("Vehículo registrado", "Vehicle"),
  product: t("Nuevo insumo", "Product"),
  offer: t("Oferta recibida", "Offer submitted"),
  policy: t("Política de donaciones", "Donation policy"),
  approve: t("Donación aprobada", "Donation approved"),
  intake: t("Ingreso de donación", "Donation received"),
  reject: t("Donación rechazada", "Donation declined"),
  stock: t("Entrada de lote", "Stock intake"),
  need: t("Necesidad", "Need"),
  dispatch: t("Reserva", "Reservation"),
  move: t("Movimiento", "Movement"),
  receive: t("Recepción", "Receipt"),
  archive: t("Archivo", "Archived"),
}));
const timestamp = (v: string) =>
  new Date(v).toLocaleString(t("es-PA", "en-US"));
let generation = 0,
  refreshing = false,
  interval: ReturnType<typeof setInterval>;
function report(e: unknown) {
  const code = e instanceof ApiError ? e.status : 0;
  message.value =
    code === 409
      ? t(
          "La operación cambió. Revisa los datos actualizados antes de confirmar.",
          "Operation changed. Review updated data before confirming.",
        )
      : code === 403 || code === 404
        ? t(
            "No tienes acceso a esta acción u operación.",
            "You do not have access to this action or operation.",
          )
        : code === 422
          ? t(
              "Revisa nombres únicos, fechas, cantidades, asignaciones y entregas pendientes. Usa letras, números, espacios o . ( ) - / en los nombres.",
              "Check unique names, dates, amounts, assignments and pending deliveries. Use letters, numbers, spaces or . ( ) - / in names.",
            )
          : t(
              "No se pudo verificar el cambio. Actualiza y revisa la actividad antes de repetirlo.",
              "Could not verify the change. Refresh and review activity before retrying.",
            );
}
function accept(d: Detail) {
  if (d.id !== detail.value?.id) {
    page.value = driver.value ? "trips" : "points";
    selected.value = 0;
    showDemand.value = false;
    place.value = originPA;
    pointName.value = "";
    teamId.value = "";
    vehicleName.value = "";
    hub.value = true;
    kind.value = "truck";
    capacity.value = 1000;
    cold.value = false;
  }
  detail.value = d;
  const item = {
    id: d.id,
    enabled: d.enabled,
    title: d.board.title,
    revision: d.revision,
  };
  const index = ops.value.findIndex((x) => x.id === d.id);
  if (index !== -1) ops.value[index] = item;
  else ops.value.unshift(item);
  offline.value = false;
}
async function sync(id?: string, quiet = false) {
  if (busy.value || (quiet && (refreshing || document.hidden))) return;
  const n = ++generation;
  refreshing = true;
  if (!quiet) {
    waiting.value = true;
    message.value = "";
  }
  try {
    const list = await request<Operation[]>("/field/list");
    if (n !== generation) return;
    ops.value = list;
    const target = id ?? detail.value?.id;
    const op = list.find((x) => x.id === target) ?? list[0];
    if (!op) {
      detail.value = undefined;
      offline.value = false;
      return;
    }
    if (target && !list.some((x) => x.id === target)) detail.value = undefined;
    const d = await request<Detail>("/field/show", { op: op.id });
    if (n === generation) accept(d);
  } catch (e) {
    if (n !== generation) return;
    if (e instanceof ApiError && [401, 403, 404].includes(e.status))
      detail.value = undefined;
    offline.value = true;
    if (!quiet) report(e);
  } finally {
    if (n === generation) {
      waiting.value = false;
      refreshing = false;
    }
  }
}
async function write(path: string, data: Record<string, unknown>) {
  if (busy.value || waiting.value) return false;
  generation++;
  refreshing = false;
  busy.value = true;
  message.value = "";
  try {
    accept(await request<Detail>(path, data));
    if (page.value === "trips") void fetchSensors();
    return true;
  } catch (e) {
    report(e);
    return false;
  } finally {
    busy.value = false;
    if (message.value) void sync(undefined, true);
  }
}
async function create() {
  if (
    await write("/field/create", {
      op: crypto.randomUUID(),
      title: title.value.trim(),
    })
  ) {
    title.value = "";
    newForm.value = false;
  }
}
async function change(action: Record<string, unknown>) {
  const op = detail.value;
  if (!op?.enabled) return false;
  return write("/field/change", {
    op: op.id,
    revision: op.revision,
    nonce: crypto.randomUUID(),
    action,
  });
}
async function point() {
  if (
    await change({
      type: "point",
      node: {
        id: crypto.randomUUID(),
        name: pointName.value.trim(),
        place: place.value,
        hub: hub.value,
      },
    })
  ) {
    pointName.value = "";
    selected.value = bases.value.length - 1;
    showDemand.value = false;
  }
}
async function vehicle() {
  if (
    await change({
      type: "vehicle",
      vehicle: {
        id: crypto.randomUUID(),
        name: vehicleName.value.trim(),
        kind: kind.value,
        capacity: capacity.value,
        cold: cold.value,
      },
    })
  )
    vehicleName.value = "";
}
function archive() {
  if (board.value?.rides.length) {
    message.value = t(
      "Cierra las movilizaciones de voluntarios antes de archivar.",
      "Finish volunteer trips before archiving.",
    );
    return;
  }
  if (
    board.value?.donations.some((d) =>
      ["offered", "approved"].includes(d.status),
    )
  ) {
    message.value = t(
      "Resuelve las donaciones abiertas antes de archivar.",
      "Resolve open donations before archiving.",
    );
    return;
  }
  if (
    window.confirm(
      t(
        "Resuelve antes las solicitudes pendientes en Convocatorias. ¿Archivar definitivamente esta operación? Se conservará el historial y se detendrá el GPS.",
        "Resolve outstanding requests in Public calls first. Permanently archive this operation? History will be kept and GPS will stop.",
      ),
    )
  )
    void change({ type: "archive" });
}
watch(tabs, (items) => {
  if (!items.some((x) => x.id === page.value)) page.value = items[0].id;
});
function visible() {
  if (!document.hidden) void sync(undefined, true);
}
onMounted(() => {
  void sync();
  interval = setInterval(visible, 20000);
  document.addEventListener("visibilitychange", visible);
});
onUnmounted(() => {
  generation++;
  clearInterval(interval);
  document.removeEventListener("visibilitychange", visible);
});
</script>
<template>
  <div class="field">
    <div class="opbar">
      <div>
        <h1>{{ t("Operaciones", "Operations") }}</h1>
        <p>
          {{
            t(
              "Registro privado · Los cambios se guardan en el servidor.",
              "Private records · Changes are saved on the server.",
            )
          }}
        </p>
      </div>
      <div class="pick">
        <select
          v-if="detail"
          :value="detail.id"
          :aria-label="t('Operación', 'Operation')"
          @change="sync(($event.target as HTMLSelectElement).value)"
          :disabled="busy || waiting"
        >
          <option v-for="o in ops" :key="o.id" :value="o.id">
            {{ o.title }}{{ o.enabled ? "" : t(" · Archivada", " · Archived") }}
          </option>
        </select>
        <button
          class="secondary"
          :disabled="waiting || busy"
          :aria-label="t('Actualizar operaciones', 'Refresh operations')"
          @click="sync()"
        >
          <RefreshCw :class="{ spin: waiting }" />
        </button>
        <button
          class="primary"
          v-if="manages && ops.length"
          :aria-expanded="newForm"
          @click="newForm = !newForm"
        >
          <Plus />{{ t("Nueva", "New") }}
        </button>
      </div>
    </div>
    <div v-if="message || offline" class="notice" role="alert">
      {{
        message ||
        t(
          "Sin sincronizar. Revisa tu conexión.",
          "Out of sync. Check your connection.",
        )
      }}
      <button @click="sync()">{{ t("Actualizar", "Refresh") }}</button>
    </div>
    <form
      v-if="manages && (newForm || (!waiting && !ops.length && !offline))"
      class="panel block create"
      @submit.prevent="create"
    >
      <h2><MapPinned />{{ t("Crear operación", "Create operation") }}</h2>
      <p>
        {{
          t(
            "Comienza con una red vacía. Registra centros, puntos de entrega y recursos verificados. Usa alias y evita datos personales o clínicos.",
            "Begin with an empty network. Register hubs, delivery points and verified resources. Use aliases and avoid personal or clinical data.",
          )
        }}
      </p>
      <div class="pick">
        <label
          >{{ t("Nombre de operación", "Operation name")
          }}<input
            name="operation"
            required
            maxlength="64"
            :placeholder="t('Ej. Apoyo Chiriquí', 'e.g. Chiriquí support')"
            v-model.trim="title" /></label
        ><button class="primary" :disabled="!title || busy || waiting">
          {{ t("Crear operación", "Create operation") }}
        </button>
      </div>
    </form>
    <div
      v-if="!detail && !ops.length && !waiting && !manages"
      class="panel block"
    >
      <h2><LockKeyhole />{{ t("Sin asignaciones", "No assignments") }}</h2>
      <p>
        {{
          t(
            "Un gestor puede incorporarte a su operación con tu nombre de usuario.",
            "A manager can add you to an operation with your username.",
          )
        }}
      </p>
    </div>
    <p v-if="waiting && !detail">
      {{ t("Consultando tus operaciones…", "Loading your operations…") }}
    </p>
    <section v-if="detail && board" :key="detail.id" class="workspace">
      <div class="ribbon">
        <div>
          <span>{{
            detail.enabled
              ? t("Activa", "Active")
              : t("Archivada · Solo lectura", "Archived · Read only")
          }}</span>
          · {{ t("Versión", "Version") }} {{ detail.revision }}
        </div>
        <strong>{{ board.title }}</strong>
        <div>
          {{ board.nodes.length }}
          {{
            board.nodes.length === 1
              ? t("punto", "location")
              : t("puntos", "locations")
          }}
          · {{ board.vehicles.length }}
          {{
            board.vehicles.length === 1
              ? t("vehículo", "vehicle")
              : t("vehículos", "vehicles")
          }}
          · {{ openTrips }}
          {{
            openTrips === 1
              ? t("entrega abierta", "open delivery")
              : t("entregas abiertas", "open deliveries")
          }}
        </div>
      </div>
      <button
        v-if="(warnings.length || sensorsFailed) && page !== 'sensors'"
        class="sensor-banner"
        role="status"
        @click="page = 'sensors'"
      >
        <RadioTower />{{
          sensorsFailed
            ? t(
                "Sensores sin conexión · revisar",
                "Sensor feed offline · review",
              )
            : warnings.length +
              " · " +
              warnings[0].serial +
              " · " +
              warnings[0].description +
              " · " +
              warnings[0].text
        }}
      </button>
      <div
        class="sectionlist"
        role="navigation"
        :aria-label="t('Operación de campo', 'Field operation')"
      >
        <button
          v-for="tab of tabs"
          :key="tab.id"
          :data-section="tab.id"
          :aria-pressed="tab.id === page"
          @click="
            page = tab.id;
            message = '';
          "
        >
          <component :is="tab.icon" />{{ tab.name }}
        </button>
      </div>
      <template v-if="page === 'points'">
        <Signals :t="t" :places="points" />
        <RoadReports
          v-if="
            detail.enabled &&
            points.length &&
            !['warehouse', 'observer', 'auditor'].includes(role)
          "
          :op="detail.id"
          :places="points"
          :t="t"
        />
        <button
          class="secondary"
          v-if="!driver && board.nodes.length"
          @click="page = 'facilities'"
        >
          <Snowflake />{{
            t(
              "Configurar punto y cadena de frío",
              "Configure site and cold chain",
            )
          }}
        </button>
        <div class="field-columns">
          <article class="panel block">
            <h2>
              <MapPinned />{{
                t("Red de distribución", "Distribution network")
              }}
            </h2>
            <p v-if="!bases.length">
              {{
                t(
                  "Agrega un centro de acopio y un destino. Después registra los suministros, la tripulación y el vehículo.",
                  "Add a hub and a destination. Next register supplies, crew and vehicle.",
                )
              }}
            </p>
            <template v-else>
              <p>
                {{
                  t(
                    "Ubicación aproximada por localidad. El seguimiento consentido se consulta en GPS.",
                    "Locations are city-level estimates. Consented tracking appears under GPS.",
                  )
                }}
              </p>
              <LiveMap
                :t="t"
                :bases="bases"
                :selected="selected"
                :routes="[]"
                :focus="-1"
                @select="inspectPoint"
              />
              <PointDemand
                v-if="
                  showDemand &&
                  !driver &&
                  board.nodes[selected] &&
                  !board.nodes[selected].hub
                "
                :key="board.nodes[selected].id"
                :point="board.nodes[selected]"
                :detail="detail"
                :t="t"
                :busy="busy"
                :change="change"
                @close="showDemand = false"
              />
              <div class="point-list">
                <button
                  v-for="(n, i) of board.nodes"
                  :data-point="n.hub ? 'hub' : 'site'"
                  :key="n.id"
                  class="entry7"
                  :aria-pressed="selected === i"
                  @click="inspectPoint(i)"
                >
                  <component
                    :is="n.hub ? Warehouse : House"
                    class="entry-symbol"
                  />
                  <span
                    ><b>{{ n.name }}</b
                    ><small
                      >{{ cities[n.place].name }} ·
                      {{ countries[cities[n.place].country] }}</small
                    ></span
                  ><strong
                    v-if="!n.hub && !driver && bases[i]?.demand?.open"
                    :class="{ critical: bases[i].demand?.urgent }"
                    >{{
                      bases[i].demand?.urgent
                        ? t("Urgente · ", "Urgent · ")
                        : ""
                    }}{{ bases[i].demand?.open }}
                    {{ t("por asignar", "unassigned") }}</strong
                  >
                  <b v-else>{{
                    n.hub ? t("Centro", "Hub") : t("Destino", "Destination")
                  }}</b>
                </button>
              </div>
            </template>
          </article>
          <form class="panel block" v-if="managesOpen" @submit.prevent="point">
            <h2><MapPinPlus />{{ t("Añadir punto", "Add location") }}</h2>
            <label
              >{{ t("Tipo de punto", "Location type")
              }}<select name="hub" v-model="hub">
                <option :value="true">
                  {{ t("Centro de acopio", "Supply hub") }}
                </option>
                <option :value="false">
                  {{ t("Punto de entrega", "Delivery site") }}
                </option>
              </select></label
            >
            <label
              >{{ t("Nombre", "Name")
              }}<input
                name="point"
                required
                maxlength="60"
                v-model.trim="pointName"
            /></label>
            <CityPicker
              v-model="place"
              :t="t"
              :label="t('Localidad', 'Locality')"
            />
            <button class="primary" :disabled="!pointName || busy">
              <Check />{{ t("Guardar punto", "Save location") }}
            </button>
          </form>
        </div>
      </template>
      <Outreach
        v-if="page === 'community' && managesOpen"
        :key="detail.id"
        :detail="detail"
        :busy="busy"
        :t="t"
        :change="change"
        @donations="page = 'donations'"
      />
      <Facilities
        v-if="page === 'facilities' && !driver"
        :key="detail.id"
        :point="board.nodes[selected]?.id"
        :detail
        :busy
        :change
        :t
      />
      <Donations
        @configure="page = 'facilities'"
        v-if="page === 'donations' && !driver"
        :detail="detail"
        :t="t"
        :change="change"
        :busy="busy"
      />
      <Supplies
        @configure="page = 'facilities'"
        @donate="page = 'donations'"
        v-if="page === 'store'"
        :t="t"
        :detail="detail"
        :change="change"
        :busy="busy"
      />
      <div v-if="page === 'fleet'" class="field-columns equal">
        <article class="panel block">
          <h2><UsersRound />{{ t("Equipo asignado", "Assigned team") }}</h2>
          <p v-if="managesOpen">
            {{
              t(
                "Crea cuentas en Usuarios. Cada conductor debe cambiar su contraseña temporal antes de salir.",
                "Create accounts in Users. Drivers must change their temporary passwords before dispatch.",
              )
            }}
          </p>
          <form
            class="pick"
            v-if="managesOpen && detail.directory.length"
            @submit.prevent="
              change({ type: 'member', id: teamId, add: true }).then((ok) => {
                if (ok) teamId = '';
              })
            "
          >
            <label
              >{{ t("Cuenta", "Account")
              }}<select v-model="teamId" name="member" required>
                <option value="" disabled>
                  {{ t("Selecciona", "Select") }}
                </option>
                <option v-for="u of detail.directory" :key="u.id" :value="u.id">
                  {{ u.username }} · {{ roleName(u.role, t) }}
                </option>
              </select></label
            ><button class="primary" :disabled="busy || !teamId">
              <UserRoundPlus />{{ t("Asignar", "Assign") }}
            </button>
          </form>
          <div class="entry7" v-for="u of detail.crew" :key="u.id">
            <UserRound class="entry-symbol" />
            <span
              ><b>{{ u.username }}</b
              ><small
                >{{ roleName(u.role, t) }}
                {{
                  !u.active
                    ? t("· Inactiva", "· Inactive")
                    : u.approved === false
                      ? t("· Activación pendiente", "· Pending approval")
                      : u.ready === false
                        ? t(
                            "· Debe cambiar la contraseña",
                            "· Password change required",
                          )
                        : ""
                }}</small
              ></span
            >
            <button
              class="text"
              v-if="managesOpen && u.id !== user?.id && u.role !== 'admin'"
              :aria-label="t('Quitar a ', 'Remove ') + u.username"
              @click="change({ type: 'member', id: u.id, add: false })"
              :disabled="busy"
            >
              <UserRoundMinus />{{ t("Quitar", "Remove") }}
            </button>
          </div>
        </article>
        <article class="panel block">
          <h2><Truck />{{ t("Flota", "Fleet") }}</h2>
          <form
            v-if="detail.enabled && (manages || role === 'dispatcher')"
            @submit.prevent="vehicle"
            class="stack"
          >
            <label
              >{{ t("Alias del vehículo", "Vehicle alias")
              }}<input
                name="vehicleName"
                v-model.trim="vehicleName"
                required
                maxlength="42"
            /></label>
            <label
              >{{ t("Tipo", "Type")
              }}<select name="kind" v-model="kind">
                <option v-for="(label, key) of fleet" :value="key" :key="key">
                  {{ label }}
                </option>
              </select></label
            >
            <label
              >{{ t("Capacidad de carga (kg)", "Payload (kg)")
              }}<input
                type="number"
                min="1"
                max="1000000"
                required
                v-model.number="capacity"
                name="capacity"
            /></label>
            <label class="ice"
              ><input type="checkbox" v-model="cold" /><Snowflake />{{
                t("Refrigeración", "Refrigerated")
              }}</label
            >
            <button class="primary" :disabled="busy || !vehicleName">
              <component :is="vehicleIcon(kind)" />{{
                t("Añadir vehículo", "Add vehicle")
              }}
            </button>
          </form>
          <div class="entry7" v-for="v of board.vehicles" :key="v.id">
            <component :is="vehicleIcon(v.kind)" class="entry-symbol" />
            <span
              ><b>{{ v.name }}</b
              ><small
                >{{ fleet[v.kind] }}
                <span v-if="v.cold" class="cold-chain"
                  ><Snowflake />{{ t("Refrigeración", "Refrigerated") }}</span
                ></small
              ></span
            >{{ v.capacity }} kg
          </div>
        </article>
      </div>
      <Telemetry
        v-if="page === 'sensors' && detail.enabled"
        :detail
        :t
        :sensors
        :now="sensorTime"
        :failed="sensorsFailed"
        :refresh="fetchSensors"
      />
      <Shipments
        :sensors
        v-if="page === 'trips'"
        :t="t"
        :detail="detail"
        :busy="busy"
        :change="change"
      />
      <div v-if="page === 'gps' && tabs.some((x) => x.id === 'gps')">
        <Tracking
          :sensors
          :op="detail.id"
          :t="t"
          :vehicles="board.vehicles"
          :crew="detail.crew"
        />
      </div>
      <article class="panel block" v-if="page === 'changes'">
        <div class="pick">
          <h2><History />{{ t("Últimos 100 cambios", "Last 100 changes") }}</h2>
          <button
            class="secondary"
            v-if="managesOpen"
            :disabled="busy"
            @click="archive"
          >
            <Archive />{{ t("Archivar", "Archive") }}
          </button>
        </div>
        <div class="entry7" v-for="e of detail.history" :key="e.revision">
          <span
            ><b>#{{ e.revision }} · {{ verbs[e.action.type] }}</b> ·
            {{ e.username }}<small>{{ timestamp(e.at) }}</small></span
          >
          <span
            >{{ e.action.name || e.action.code || e.action.status || "" }}
            {{ e.action.qty ?? e.action.received ?? "" }}</span
          >
        </div>
      </article>
    </section>
  </div>
</template>
<style>
.sensor-banner {
  display: flex;
  align-items: center;
  gap: 10px;
  text-align: left;
  background: #fff1df;
  color: #8e3c12;
  border: 1px solid #ecc8a2;
  border-radius: 12px;
  padding: 12px 16px;
  width: 100%;
  font-weight: 650;
  margin-top: 10px;
  overflow-wrap: anywhere;
}
.field,
.field .workspace,
.field .block,
.field .stack {
  display: grid;
  gap: 16px;
  min-width: 0;
  grid-template-columns: minmax(0, 1fr);
  align-content: start;
}
.field {
  padding: 24px 0 64px;
  overflow-wrap: anywhere;
}
.field h1 {
  font:
    800 clamp(22px, 3vw, 30px)/1.2 Manrope,
    sans-serif;
  letter-spacing: -0.8px;
}
.field h2 {
  font:
    800 17px/1.3 Manrope,
    sans-serif;
}
.field .opbar p,
.field .block p,
.field .entry7 small {
  font-size: 13px;
  line-height: 1.55;
  color: var(--muted);
  font-weight: 450;
  display: block;
}
.field .opbar,
.field .pick,
.field .sectionlist,
.field .entry7,
.field .ice,
.field .notice {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
  min-width: 0;
}
.field .pick {
  align-items: end;
  padding: 0;
}
.field .stack {
  padding: 0;
}
.field .opbar,
.field .entry7,
.field .notice {
  justify-content: space-between;
}
.field .pick > label,
.field .pick > select {
  width: auto;
  flex: 1 1 165px;
  max-width: 100%;
}
.field .pick > select {
  max-width: min(100%, 350px);
}
.field .block {
  padding: clamp(14px, 2vw, 22px);
  gap: 13px;
}
.field .block label,
.field .pick label {
  min-width: 0;
  margin: 0;
}
.field .block input,
.field .block select,
.field .pick input,
.field .pick select {
  min-width: 0;
  width: 100%;
  max-width: 100%;
  font-size: 14px;
}
.field .block .ice input {
  width: 17px;
  height: 17px;
  margin: 0;
  accent-color: var(--teal);
}
.field .notice {
  background: #fff2da;
  color: #713e10;
  border: 1px solid #edd4b4;
  position: sticky;
  z-index: 9;
  top: 5px;
  padding: 12px 16px;
  border-radius: 12px;
}
.field .ribbon {
  background: #084e47;
  color: #d9f1e9;
  padding: 19px 23px;
  font-size: 13px;
  border-radius: 16px;
}
.field .ribbon span {
  color: #abf4d3;
  font-weight: 700;
}
.field .ribbon strong {
  display: block;
  font:
    750 22px Manrope,
    sans-serif;
  letter-spacing: -0.4px;
  color: white;
  margin: 5px 0;
}
.field .point-list {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  max-height: 370px;
  overflow: auto;
}
.field .point-list strong {
  max-width: 42%;
  text-align: right;
  color: #8b5012;
}
.field .point-list .critical {
  color: #a72c1c;
}
.field .field-columns {
  display: grid;
  grid-template-columns: minmax(0, 1.7fr) minmax(280px, 1fr);
  align-items: start;
  gap: 16px;
}
.field .field-columns.equal {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.field .sectionlist {
  gap: 4px;
  border-bottom: 1px solid var(--line);
  padding-bottom: 10px;
}
.field .sectionlist button {
  min-height: 44px;
  padding: 10px 13px;
  border-radius: 10px;
  color: var(--muted);
  font-size: 13px;
}
.field .sectionlist button:hover,
.field [aria-pressed="true"].entry7,
.field .sectionlist button[aria-pressed="true"] {
  background: #d9efe8;
  color: var(--dark);
}
.field .sectionlist svg,
.field .pick svg {
  width: 17px;
  height: 17px;
  margin: 0;
}
.field .entry7 {
  font-size: 13px;
  font-weight: 500;
  text-align: left;
  padding: 10px 8px;
  border-top: 1px solid var(--line);
  border-radius: 6px;
}
.field .entry7 span {
  min-width: 0;
}
.field .entry7:has(> .entry-symbol) {
  flex-wrap: nowrap;
}
.field .entry-symbol {
  color: var(--dark);
  width: 21px;
  height: 21px;
}
.field .entry-symbol + span {
  flex: 1;
}
.field .entry7 .text {
  min-height: 36px;
}
.field .sectionlist button[aria-pressed="true"] {
  font-weight: 750;
}
@media (max-width: 800px) {
  .field .field-columns,
  .field .field-columns.equal {
    grid-template-columns: minmax(0, 1fr);
  }
  .field .opbar > .pick {
    width: 100%;
  }
  .field .sectionlist button {
    padding: 8px 5px;
    font-size: 12px;
    flex: 1 0 23%;
    flex-direction: column;
    gap: 4px;
  }
  .field .sectionlist svg {
    height: 19px;
    width: 19px;
  }
  .field .ribbon {
    padding: 14px;
  }
  .field .block {
    padding: 14px;
  }
}
@media (max-width: 410px) {
  .field .sectionlist button {
    padding-inline: 2px;
    font-size: 11px;
  }
  .field .opbar .pick > select {
    flex-basis: 125px;
  }
  .field .pick .primary,
  .field .pick .secondary {
    padding-inline: 10px;
    gap: 5px;
  }
}
</style>
