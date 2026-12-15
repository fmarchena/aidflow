<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted, shallowRef } from "vue";
import {
  SlidersHorizontal,
  MapPin,
  Boxes,
  Warehouse,
  Truck,
  UsersRound,
  Play,
  Plus,
  Pencil,
  Trash2,
  Download,
  Upload,
  Check,
  LoaderCircle,
  ArrowDown,
  ChevronRight,
  Copy,
} from "lucide-vue-next";
import { vehicleIcon } from "./fleetIcons";
import { ApiError, request, templates, type Snapshot } from "./api";
import {
  display,
  roles,
  service,
  policyNames,
  policyNotes,
  fromCurrent,
  sum,
  type T,
  type Catalog,
  type Config,
} from "./scenario";
import NetworkEditor from "./NetworkEditor.vue";
import GeoMap from "./Terrain.vue";
import CatalogEditor from "./CatalogEditor.vue";
import Forecast from "./Forecast.vue";
const props = defineProps<{ t: T; current: Snapshot; busy: boolean }>();
const emit = defineEmits<{ start: [config: Config] }>();
const { t } = props;
const categories = computed(() => ({
  communities: {
    title: t("Comunidades", "Communities"),
    icon: MapPin,
    max: 8,
    tip: t(
      "La prioridad y la espera afectan el método de urgencia. Una ruta cerrada mantiene la demanda pendiente.",
      "Priority and wait affect the urgency method. Closed routes keep their unmet demand.",
    ),
  },
  supplies: {
    title: t("Recursos", "Supplies"),
    icon: Boxes,
    max: 10,
    tip: t(
      "Agrega productos por lote o apoyo humano en horas. Cada especialidad tiene una sola demanda por comunidad.",
      "Add goods by batch or support in hours. Each specialty has one request per community.",
    ),
  },
  hubs: {
    title: t("Centros de acopio", "Relief hubs"),
    icon: Warehouse,
    max: 12,
    tip: t(
      "Los centros activos suman los kilos que pueden preparar en cada envío.",
      "Active hubs pool the weight they can prepare per dispatch.",
    ),
  },
  vehicles: {
    title: t("Vehículos", "Vehicles"),
    icon: Truck,
    max: 12,
    tip: t(
      "Cada viaje transporta unidades completas. La flota queda ocupada hasta confirmar las entregas.",
      "Each trip carries whole items. The fleet is busy until deliveries are confirmed.",
    ),
  },
  teams: {
    title: t("Brigadas", "Teams"),
    icon: UsersRound,
    max: 12,
    tip: t(
      "Asigna una especialidad a cada brigada. Logística prepara productos y las demás aportan horas de atención por día.",
      "Give each team one specialty. Logistics handles goods. Other teams provide daily support hours.",
    ),
  },
}));
const keys: Catalog[] = [
  "communities",
  "supplies",
  "hubs",
  "vehicles",
  "teams",
];
const copy = (c: Config): Config => JSON.parse(JSON.stringify(c));
const key = "aidflow.catalogs.v1";
const draft = ref(copy(props.current.config));
const kind = ref<Catalog>();
const routing = ref(false);
const category = computed(() => kind.value && categories.value[kind.value]);
const editor = ref<{ index: number; remove: boolean }>();
const presets = shallowRef<Config[]>([]);
const preview = shallowRef<Snapshot>();
const file = ref<HTMLInputElement>();
const waiting = ref(true),
  fail = ref(""),
  note = ref(""),
  saved = ref(false),
  loading = ref(true);
const inTransit = computed(
  () =>
    props.current.chain.orders.some((x) => !x.canceled && !x.received) ||
    props.current.resources.some((r) => sum(r.transit) > 0),
);
const validName = (s: string) =>
  /^[\p{L}\p{N}][\p{L}\p{N} .()\/-]*$/u.test(s) && s.length <= 40;
let ticket = 0,
  timer: number;
const ready = computed(
  () =>
    !!preview.value &&
    !waiting.value &&
    !fail.value &&
    !loading.value &&
    !props.busy,
);
const reason = (error: unknown) =>
  error instanceof ApiError && error.status === 422
    ? t(
        "Revisa nombres, cantidades y límites.",
        "Check names, amounts and limits.",
      )
    : error instanceof ApiError && error.status === 429
      ? t(
          "Espera unos segundos y vuelve a calcular.",
          "Wait a few seconds, then recalculate.",
        )
      : t(
          "No se pudo calcular la vista previa.",
          "Could not calculate the preview.",
        );
function recalculate() {
  clearTimeout(timer);
  const my = ++ticket;
  saved.value = false;
  fail.value = "";
  waiting.value = true;
  if (
    !draft.value.date ||
    !Number.isInteger(draft.value.shelf_days) ||
    draft.value.shelf_days < 0 ||
    draft.value.shelf_days > 30 ||
    !validName(draft.value.name) ||
    !Number.isInteger(draft.value.reserve) ||
    draft.value.reserve < 0 ||
    draft.value.reserve > 100
  ) {
    fail.value = t(
      "Revisa el nombre, la fecha, el margen de 0 a 30 días y la reserva de 0 a 100 %.",
      "Check name, date, margin (0–30 days) and reserve (0–100%).",
    );
    waiting.value = false;
    return;
  }
  timer = window.setTimeout(async () => {
    try {
      const result = await request("preview", draft.value);
      if (my !== ticket) return;
      preview.value = result;
      try {
        localStorage.setItem(key, JSON.stringify(result.config));
        saved.value = true;
      } catch {
        note.value = t(
          "Exporta el borrador para conservarlo.",
          "Export your draft to keep it.",
        );
      }
    } catch (e) {
      if (my === ticket) fail.value = reason(e);
    } finally {
      if (my === ticket) waiting.value = false;
    }
  }, 280);
}
watch(
  draft,
  () => {
    if (!loading.value) recalculate();
  },
  { deep: true, flush: "sync" },
);
onUnmounted(() => {
  clearTimeout(timer);
  ticket++;
});
async function loadPresets() {
  try {
    presets.value = await templates();
  } catch {
    note.value = t(
      "No se pudieron cargar las plantillas.",
      "Could not load templates.",
    );
  }
}
onMounted(async () => {
  loadPresets();
  try {
    const raw = localStorage.getItem(key);
    if (raw) {
      const result = await request("preview", JSON.parse(raw));
      draft.value = copy(result.config);
      preview.value = result;
      saved.value = true;
      waiting.value = false;
    } else recalculate();
  } catch (e) {
    fail.value = reason(e);
    waiting.value = false;
  } finally {
    loading.value = false;
  }
});
function replace(c: Config) {
  if (
    !window.confirm(
      t(
        "¿Reemplazar el borrador actual? La sesión en curso se conserva.",
        "Replace this draft? The active session is preserved.",
      ),
    )
  )
    return;
  draft.value = copy(c);
  kind.value = undefined;
  routing.value = false;
  note.value = "";
}
function useTemplate(e: Event) {
  const el = e.target as HTMLSelectElement;
  const value = el.value;
  el.value = "";
  if (value === "original") replace(props.current.config);
  else if (value === "progress" && !inTransit.value)
    replace(fromCurrent(props.current));
  else if (value !== "") replace(presets.value[Number(value)]);
}
async function upload(e: Event) {
  const input = e.target as HTMLInputElement,
    f = input.files?.[0];
  input.value = "";
  if (!f) return;
  loading.value = true;
  note.value = "";
  try {
    if (f.size > 32768) throw Error();
    const c = JSON.parse(await f.text());
    if (!c || !Array.isArray(c.supplies) || !Array.isArray(c.communities))
      throw Error();
    const result = await request("preview", c);
    loading.value = false;
    replace(result.config);
  } catch (e) {
    note.value =
      e instanceof ApiError && e.status !== 422
        ? reason(e)
        : t(
            "Archivo inválido. Elige una configuración JSON de AidFlow de hasta 32 KB.",
            "Invalid file. Choose an AidFlow JSON configuration up to 32 KB.",
          );
  } finally {
    loading.value = false;
  }
}
function download() {
  if (!ready.value) return;
  const url = URL.createObjectURL(
    new Blob([JSON.stringify(preview.value!.config)], {
      type: "application/json",
    }),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download =
    "aidflow-" + draft.value.name.replace(/[^a-zA-Z0-9]+/g, "-") + ".json";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1500);
}
function describe(k: Catalog, i: number) {
  const c = draft.value;
  switch (k) {
    case "communities": {
      const s = c.communities[i];
      return [
        s.population + " " + t("hab.", "people"),
        t("Prioridad ", "Priority ") + s.priority,
        s.wait_hours + " h",
        s.accessible ? t("Accesible", "Open") : t("Sin acceso", "Blocked"),
      ].join(" · ");
    }
    case "supplies": {
      const s = c.supplies[i];
      if (service(s))
        return (
          roles(t)[s.role!] +
          " · " +
          t("Demanda ", "Demand ") +
          sum(s.need) +
          " h"
        );

      return [
        s.stock + " " + display(s.unit, t) + " " + t("en almacén", "in stock"),
        s.grams + " g",
        ...(s.batches?.length
          ? [s.batches.length + t(" lotes", " batches")]
          : []),
        t("Demanda ", "Demand ") + sum(s.need),
      ].join(" · ");
    }
    case "hubs":
      return c.hubs[i].kg + " kg " + t("por envío", "per dispatch");
    case "vehicles": {
      const s = c.vehicles[i];
      return (
        s.kg +
        " kg × " +
        s.trips +
        " " +
        t("viaje(s)", "trip(s)") +
        " · " +
        s.kg * s.trips +
        " kg"
      );
    }
    case "teams": {
      const s = c.teams[i];
      if (service(s))
        return (
          roles(t)[s.role!] +
          " · " +
          s.people +
          " × " +
          s.hours +
          " h · " +
          s.people * s.hours! +
          t(" h/día", " h/day")
        );

      return (
        s.people +
        " " +
        t("personas", "people") +
        " × " +
        s.kg_per_person +
        " kg · " +
        s.people * s.kg_per_person +
        " kg"
      );
    }
  }
}
function save(c: Config) {
  editor.value = undefined;
  draft.value = copy(c);
}
function jump() {
  document.getElementById("forecast")?.scrollIntoView({ block: "start" });
}
</script>
<template>
  <div class="workspace">
    <section class="catalog panel">
      <div class="toolbar">
        <div class="source">
          <Copy /><select
            :disabled="loading || busy"
            @change="useTemplate"
            :aria-label="t('Cargar escenario', 'Load scenario')"
          >
            <option value="" disabled selected>
              {{ t("Cargar escenario", "Load scenario") }}
            </option>
            <optgroup :label="t('Sesión actual', 'Active session')">
              <option value="original">
                {{ t("Configuración inicial", "Initial settings") }}
              </option>
              <option value="progress" :disabled="inTransit">
                {{
                  inTransit
                    ? t("Operaciones pendientes", "Pending operations")
                    : t("Con progreso actual", "With current progress")
                }}
              </option>
            </optgroup>
            <optgroup :label="t('Plantillas', 'Templates')">
              <option v-for="(c, i) in presets" :key="i" :value="i">
                {{ display(c.name, t) }}
              </option>
            </optgroup>
          </select>
        </div>
        <div class="filetools">
          <input
            ref="file"
            type="file"
            hidden
            accept=".json,application/json"
            @change="upload"
          />
          <button
            class="text"
            :disabled="loading || busy"
            @click="file?.click()"
          >
            <Upload />{{ t("Importar", "Import") }}
          </button>
          <button class="text" :disabled="!ready" @click="download">
            <Download />{{ t("Exportar", "Export") }}
          </button>
        </div>
      </div>
      <p v-if="note" role="alert" class="warning">{{ note }}</p>
      <fieldset :disabled="loading || busy">
        <div v-if="kind" class="draft-title">
          {{ t("Borrador", "Draft") }} · <b>{{ display(draft.name, t) }}</b>
        </div>
        <div
          class="groups"
          role="group"
          :aria-label="t('Catálogos', 'Catalogs')"
        >
          <button
            :aria-pressed="!kind && !routing"
            @click="
              kind = undefined;
              routing = false;
            "
          >
            <SlidersHorizontal />{{ t("Parámetros", "Parameters") }}
          </button>
          <button
            v-for="k in keys"
            :key="k"
            :data-kind="k"
            :aria-pressed="kind === k"
            @click="
              kind = k;
              routing = false;
            "
          >
            <component :is="categories[k].icon" />{{ categories[k].title
            }}<small>{{ draft[k].length }}</small>
          </button>
          <button
            class="routing"
            :aria-pressed="routing"
            @click="
              kind = undefined;
              routing = true;
            "
          >
            <Truck />{{ t("Logística", "Logistics") }}
          </button>
        </div>
        <NetworkEditor v-if="routing" v-model="draft" :t="t" />
        <div v-else-if="!kind" class="params">
          <div class="line rules">
            <h2>{{ t("Reglas de distribución", "Allocation rules") }}</h2>
            <button
              class="text panama"
              v-if="presets[4]"
              @click="replace(presets[4])"
            >
              <Truck />{{ t("Red de Panamá", "Panama network") }}
            </button>
            <button
              v-if="presets[3]"
              class="text example"
              @click="replace(presets[3])"
            >
              <UsersRound />{{ t("Probar refugio", "Try shelter") }}
            </button>
          </div>
          <label
            >{{ t("Nombre del escenario", "Scenario name")
            }}<input
              name="scenario"
              maxlength="40"
              v-model.trim="draft.name"
              required
          /></label>
          <div class="calendar">
            <label
              >{{ t("Fecha simulada", "Simulation date")
              }}<input
                type="date"
                name="date"
                min="1900-01-01"
                max="9999-12-31"
                v-model="draft.date"
                required
            /></label>
            <label
              >{{ t("Vigencia mínima en días", "Minimum remaining days")
              }}<input
                type="number"
                name="shelf_days"
                min="0"
                max="30"
                v-model.number="draft.shelf_days"
                required
            /></label>
          </div>
          <p class="datehint">
            {{
              t(
                "Con 0 días puedes entregar un lote en su fecha de caducidad. Con 2, debe conservar al menos dos días de vigencia.",
                "With 0 days, goods can ship on their expiry date. With 2, at least two days must remain.",
              )
            }}
          </p>
          <label
            >{{ t("Método de reparto", "Allocation method")
            }}<select name="policy" v-model="draft.policy">
              <option
                v-for="(name, value) in policyNames(t)"
                :key="value"
                :value="value"
              >
                {{ name }}
              </option>
            </select></label
          >
          <p>{{ policyNotes(t)[draft.policy] }}</p>
          <label class="reserve"
            ><span>{{ t("Reserva de inventario", "Stock reserve") }}</span>
            <input
              type="range"
              min="0"
              max="100"
              step="1"
              :value="draft.reserve"
              @input="
                draft.reserve = Number(
                  ($event.target as HTMLInputElement).value,
                )
              "
            />
            <input
              type="number"
              name="reserve"
              min="0"
              max="100"
              required
              v-model.number="draft.reserve"
              :aria-label="t('Reserva porcentual', 'Reserve percentage')"
            />
            %</label
          >
          <p>
            {{
              t(
                "Se retiene este porcentaje del inventario disponible al calcular cada envío. Se despachan unidades completas.",
                "This percentage of available stock is held back on each dispatch. Only whole units ship.",
              )
            }}
          </p>
          <button class="text next" @click="kind = 'communities'">
            {{ t("Configurar comunidades", "Configure communities")
            }}<ChevronRight />
          </button>
        </div>
        <div v-else-if="category" class="records">
          <div class="line">
            <h2>{{ category.title }}</h2>
            <button
              class="secondary create"
              :disabled="draft[kind].length >= category.max"
              @click="editor = { index: -1, remove: false }"
            >
              <Plus />{{ t("Agregar", "Add") }}
            </button>
          </div>
          <p>
            {{ category.tip }} {{ t("Máximo", "Limit") }} {{ category.max }}.
          </p>
          <div v-for="(row, i) in draft[kind]" :key="i" class="record">
            <span class="tile"
              ><component
                :is="
                  kind === 'vehicles'
                    ? vehicleIcon(draft.network?.fleet[i]?.mode)
                    : category.icon
                "
            /></span>
            <div>
              <b>{{ display(row.name, t) }}</b>
              <p>{{ describe(kind, i) }}</p>
            </div>
            <button
              v-if="'active' in row"
              class="availability"
              :aria-pressed="row.active"
              :aria-label="
                t('Disponibilidad de ', 'Availability of ') + row.name
              "
              @click="row.active = !row.active"
            >
              {{
                row.active ? t("Activo", "Active") : t("Inactivo", "Inactive")
              }}
            </button>
            <button
              class="icon edit"
              :aria-label="t('Editar ', 'Edit ') + row.name"
              @click="editor = { index: i, remove: false }"
            >
              <Pencil />
            </button>
            <button
              class="icon remove"
              :disabled="
                (kind === 'communities' || kind === 'supplies') &&
                draft[kind].length === 1
              "
              :aria-label="t('Eliminar ', 'Remove ') + row.name"
              @click="editor = { index: i, remove: true }"
            >
              <Trash2 />
            </button>
          </div>
          <p v-if="!draft[kind].length">
            {{
              t(
                "Sin registros. Agrega uno para habilitar los envíos.",
                "No entries. Add one to enable dispatch.",
              )
            }}
          </p>
        </div>
      </fieldset>
      <div class="save-state">
        <span v-if="saved"
          ><Check />{{
            t(
              "Borrador guardado en este navegador",
              "Draft saved in this browser",
            )
          }}</span
        ><span v-else>{{ t("Borrador local", "Local draft") }}</span
        ><button class="text jump" @click="jump">
          {{ t("Ver envío", "View dispatch") }}<ArrowDown />
        </button>
      </div>
    </section>
    <aside id="forecast" class="panel">
      <div v-if="fail" role="alert" class="warning">
        {{ fail }}
        <button @click="recalculate">{{ t("Recalcular", "Retry") }}</button>
      </div>
      <GeoMap
        v-if="routing && preview && !fail"
        :state="preview"
        :index="0"
        :t="t"
        compact
        @site="
          (i) => {
            routing = false;
            kind = 'communities';
            editor = { index: i, remove: false };
          }
        "
      />
      <Forecast
        v-if="preview && !fail"
        :preview="preview"
        :t="t"
        :class="{ updating: waiting }"
      />
      <p v-if="waiting && !preview" role="status">
        <LoaderCircle class="spin" />{{ t("Calculando…", "Calculating…") }}
      </p>
      <button
        class="primary full launch"
        :disabled="!ready"
        @click="ready && preview && emit('start', copy(preview.config))"
      >
        <LoaderCircle v-if="busy || waiting" class="spin" /><Play v-else />{{
          t("Iniciar simulación", "Start simulation")
        }}
      </button>
      <p>
        {{
          t(
            "Se abre una sesión de 24 h con estos datos ficticios. Puedes retomar la anterior desde el selector de escenarios.",
            "Start a 24h session with this fictional data. Resume the previous one from the scenario selector.",
          )
        }}
      </p>
    </aside>
    <CatalogEditor
      v-if="kind && category && editor"
      v-bind="editor"
      :kind="kind"
      :title="category.title"
      :draft="draft"
      :t="t"
      @save="save"
      @close="editor = undefined"
    />
  </div>
</template>
<style scoped>
.groups button.routing {
  grid-column: 1/-1;
  flex-direction: row;
  justify-content: center;
  align-items: center;
  min-height: 38px;
}
aside .geo {
  margin-bottom: 18px;
}

.calendar {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(165px, 1fr));
  gap: 0 14px;
}
.calendar input {
  min-width: 0;
}
.params p.datehint {
  margin-bottom: 18px;
}
.params .rules h2 {
  margin: 0;
}
.rules {
  margin-bottom: 17px;
  flex-wrap: wrap;
  gap: 8px;
}
.example {
  min-height: 33px;
}

.draft-title {
  font-size: 13px;
  line-height: 1.45;
  color: var(--muted);
  margin-bottom: 13px;
}
.draft-title b {
  color: var(--ink);
}
.workspace {
  display: grid;
  grid-template-columns: minmax(0, 1.74fr) minmax(335px, 1fr);
  gap: 21px;
  align-items: start;
  overflow-wrap: anywhere;
}
.toolbar,
.source,
.filetools,
.record,
.save-state,
.save-state span,
.reserve {
  display: flex;
  align-items: center;
  gap: 10px;
}
.toolbar,
.save-state {
  justify-content: space-between;
  padding: 14px 24px;
}
.toolbar {
  border-bottom: 1px solid var(--line);
  min-height: 64px;
}
.source {
  gap: 6px;
  color: var(--teal);
  min-width: 0;
}
.source select {
  border: none;
  max-width: 180px;
  min-height: 34px;
  margin: 0;
  font-size: 14px;
  font-weight: 650;
  color: var(--ink);
  padding: 0 3px;
}
.filetools {
  gap: 18px;
}
.filetools input {
  display: none;
}
.filetools button {
  min-height: 34px;
}
fieldset {
  margin: 0;
  padding: 22px 24px 0;
  min-width: 0;
  border: none;
}
.groups {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  margin-bottom: 25px;
}
.groups button {
  justify-content: flex-start;
  color: #425b61;
  font-size: 13px;
  border: 1px solid var(--line);
  border-radius: 10px;
  min-height: 45px;
  padding: 7px 11px;
  text-align: left;
}
.groups button:hover,
.groups [aria-pressed="true"] {
  border-color: #8bcdb9;
  background: var(--pale);
  color: var(--dark);
}
.groups small {
  margin-left: auto;
  font-weight: 600;
  font-size: 12px;
  color: var(--muted);
}
.params h2 {
  margin-bottom: 18px;
}
.workspace p {
  font-size: 13px;
  line-height: 1.55;
  color: var(--muted);
}
.params label {
  margin: 0 0 15px;
}
.params select,
.params input {
  font-size: 15px;
}
.params p {
  margin-top: -7px;
}
.params .reserve {
  margin-top: 22px;
  flex-wrap: wrap;
  gap: 8px;
}
.reserve input {
  margin: 0;
  padding-inline: 6px;
}
.reserve input[type="number"] {
  width: 74px;
  min-height: 38px;
}
.reserve input[type="range"] {
  flex: 1;
  min-width: 90px;
  accent-color: var(--teal);
  padding: 0;
  cursor: pointer;
}
.next {
  margin-top: 16px;
  min-height: 36px;
}
.records .line {
  gap: 10px;
  margin-bottom: 9px;
}
.create {
  color: var(--teal);
  min-height: 38px;
  padding-inline: 12px;
  font-size: 13px;
}
.create svg {
  color: var(--teal);
}
.records > p {
  margin-bottom: 17px;
}
.record {
  padding: 15px 0;
  border-top: 1px solid var(--line);
  gap: 8px;
}
.record .tile {
  width: 38px;
  height: 38px;
  background: #f0f6f5;
  color: var(--teal);
  margin-right: 4px;
}
.record p {
  margin-top: 4px;
}
.record div {
  flex: 1;
}
.record .icon {
  flex-shrink: 0;
}
.remove:hover:enabled {
  color: #ab3f2e;
  background: #fff0ed;
}
.availability {
  padding: 7px 9px;
  border-radius: 8px;
  background: #f0f2f2;
  font-size: 12px;
  color: var(--muted);
}
.availability[aria-pressed="true"] {
  background: var(--pale);
  color: var(--dark);
}
.save-state {
  font-size: 12px;
  color: var(--muted);
  margin-top: 18px;
  min-height: 51px;
  background: #fafcfc;
  border-top: 1px solid var(--line);
}
.save-state span {
  gap: 5px;
}
.save-state svg {
  color: var(--teal);
  width: 16px;
}
.jump {
  display: none;
}
aside {
  padding: 23px;
}
aside p:last-child {
  font-size: 12px;
  margin-top: 12px;
}
.updating {
  opacity: 0.6;
}
.launch {
  margin-top: 19px;
}
@media (max-width: 1150px) {
  .groups {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .workspace {
    gap: 15px;
  }
  aside {
    padding: 18px;
  }
  .record .tile {
    width: 22px;
    height: 22px;
    background: transparent;
    margin: 0;
  }
}
@media (max-width: 930px) {
  .record {
    flex-wrap: wrap;
  }
  .record div {
    min-width: 55%;
  }
  .groups button {
    font-size: 12px;
    gap: 5px;
    padding: 6px;
  }
  .source select {
    width: 145px;
    font-size: 13px;
  }
  .filetools {
    gap: 9px;
  }
  .toolbar,
  .save-state {
    padding: 11px 16px;
  }
  fieldset {
    padding: 16px 16px 0;
  }
  .reserve span {
    width: 100%;
  }
}
@media (max-width: 820px) {
  .workspace {
    grid-template-columns: 100%;
  }
  .jump {
    display: flex;
    flex-shrink: 0;
  }

  .record div {
    min-width: 0;
  }
}
@media (max-width: 510px) {
  .toolbar {
    flex-wrap: wrap;
    gap: 5px;
  }
  .source {
    width: 100%;
  }
  .source select {
    width: 100%;
    max-width: none;
  }
  .filetools {
    width: 100%;
    justify-content: space-between;
  }
  .groups button {
    flex-direction: column;
    align-items: flex-start;
    position: relative;
  }
  .groups small {
    position: absolute;
    right: 8px;
    top: 8px;
  }
  .groups {
    gap: 6px;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    margin-bottom: 15px;
  }
  .groups button {
    font-size: 11px;
    letter-spacing: -0.025em;
  }
  .save-state {
    font-size: 11px;
  }
  fieldset {
    padding: 13px 12px 0;
  }
  .record {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto auto;
    gap: 6px;
    font-size: 13px;
  }
  .record div {
    grid-column: 2/-1;
  }
  .record .availability {
    grid-column: 2;
    justify-self: start;
  }
  .record .edit {
    grid-column: 3;
  }
  .record .remove {
    grid-column: 4;
  }
  .record p {
    font-size: 12px;
  }
  .availability {
    font-size: 11px;
    padding: 7px;
  }
  .record .icon {
    width: 32px;
  }

  .create {
    padding: 0 8px;
  }
  .workspace h2 {
    font-size: 17px;
  }
  .params input,
  .params select {
    font-size: 16px;
  }
  aside {
    padding: 17px 14px;
  }
}
@media (max-width: 365px) {
  .groups {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .groups button {
    flex-direction: row;
    align-items: center;
  }
  .groups small {
    position: static;
  }
}
</style>
