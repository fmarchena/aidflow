<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Warehouse, Snowflake, Save } from "lucide-vue-next";
import { useAuth } from "./auth";
import type { Detail } from "./field";
import type { T } from "./scenario";
import { clock, minute, deci, usage, type Facility } from "./handling";
const props = defineProps<{
  t: T;
  detail: Detail;
  point?: string;
  busy: boolean;
  change: (a: Record<string, unknown>) => Promise<boolean>;
}>();
const { t } = props,
  { user } = useAuth();
const b = computed(() => props.detail.board),
  can = computed(
    () =>
      props.detail.enabled &&
      ["admin", "manager"].includes(user.value?.role ?? ""),
  );
const point = ref(props.point ?? b.value.nodes[0]?.id ?? ""),
  node = computed(() => b.value.nodes.find((n) => n.id === point.value));
const kinds = computed(() =>
  node.value?.hub
    ? [
        ["warehouse", t("Almacén", "Warehouse")],
        ["collection", t("Centro de acopio", "Collection hub")],
        ["crossdock", t("Transbordo", "Cross-dock")],
      ]
    : [
        ["community", t("Comunidad", "Community")],
        ["clinic", t("Centro de salud", "Clinic")],
        ["shelter", t("Albergue", "Shelter")],
        ["distribution", t("Distribución", "Distribution")],
      ],
);
const entry = computed(() =>
    b.value.facilities.find((f) => f.point === point.value),
  ),
  used = computed(() => usage(b.value, point.value));
const draft = (): Facility => ({
  point: point.value,
  kind: kinds.value[0][0],
  directions: "",
  open: 0,
  close: 0,
  kg: 1000,
  cold_kg: 0,
  backup: 0,
  bays: 1,
  unload: 20,
  air: false,
  road: true,
  dock: false,
  enabled: true,
  setpoint: null,
});
const f = ref(draft()),
  start = ref(""),
  end = ref(""),
  target = ref<number | string>(""),
  saved = ref("");
watch(
  [point, entry],
  () => {
    f.value = { ...(entry.value ?? draft()) };
    const v = f.value;
    start.value = clock(v.open);
    end.value = clock(v.close);
    target.value = v.setpoint == null ? "" : v.setpoint / 10;
  },
  { immediate: true },
);
const products = computed(() => b.value.items.filter((p) => p.cold)),
  item = ref(products.value[0]?.id ?? ""),
  profile = computed(() => b.value.specs.find((s) => s.item === item.value));
const lo = ref<number | string>(""),
  hi = ref<number | string>(""),
  interval = ref(30),
  margin = ref(0),
  reference = ref("");
watch(
  [item, profile],
  () => {
    const s = profile.value;
    lo.value = s ? s.low / 10 : "";
    hi.value = s ? s.high / 10 : "";
    reference.value = s?.reference ?? "";
    margin.value = s?.margin ?? 0;
    interval.value = s?.interval ?? 30;
  },
  { immediate: true },
);
const active = computed(() =>
    b.value.deliveries.filter(
      (d) => !["cancelled", "received"].includes(d.status),
    ),
  ),
  locked = computed(() =>
    active.value.some((d) => d.from === point.value || d.to === point.value),
  ),
  frozen = computed(() => active.value.some((d) => d.item === item.value));
async function save(site: boolean) {
  saved.value = "";
  if (
    await props.change(
      site
        ? {
            type: "facility",
            facility: {
              ...f.value,
              open: minute(start.value),
              close: minute(end.value),
              setpoint: f.value.cold_kg > 0 ? deci(target.value) : null,
            },
          }
        : {
            type: "spec",
            spec: {
              item: item.value,
              reference: reference.value,
              low: deci(lo.value),
              high: deci(hi.value),
              interval: interval.value,
              margin: margin.value,
            },
          },
    )
  )
    saved.value = site
      ? t("Punto actualizado", "Site saved")
      : t("Ficha guardada", "Profile saved");
}
</script>
<template>
  <div class="field-columns equal">
    <article class="panel block">
      <h2><Warehouse />{{ t("Operación del punto", "Site operations") }}</h2>
      <p v-if="!node">
        {{
          t(
            "Crea un centro o destino en Red.",
            "Create a hub or destination in Network.",
          )
        }}
      </p>
      <form v-else class="stack" @submit.prevent="save(true)">
        <label
          >{{ t("Punto", "Site")
          }}<select v-model="point" name="facility">
            <option v-for="p in b.nodes" :value="p.id" :key="p.id">
              {{ p.name }}
            </option>
          </select></label
        >
        <p v-if="!entry">
          {{
            t(
              "Sin configurar. Revisa los valores de ejemplo antes de guardar.",
              "Not configured. Review example values before saving.",
            )
          }}
        </p>
        <div class="usage">
          {{ t("Ocupado y reservado", "Used and reserved") }} · {{ used.kg }} /
          {{ f.kg }} kg <progress :value="used.kg" :max="f.kg || 1" /><span
            ><Snowflake /> {{ used.cold }} / {{ f.cold_kg }} kg</span
          ><progress :value="used.cold" :max="f.cold_kg || 1" />
        </div>
        <p v-if="locked">
          {{
            t(
              "Hay un despacho activo. Termínalo antes de editar.",
              "Finish the active shipment before editing.",
            )
          }}
        </p>
        <fieldset :disabled="!can || busy || locked">
          <label
            >{{ t("Función", "Function")
            }}<select v-model="f.kind" name="facility-kind">
              <option v-for="k in kinds" :key="k[0]" :value="k[0]">
                {{ k[1] }}
              </option>
            </select></label
          >
          <label class="ice"
            ><input type="checkbox" v-model="f.enabled" />{{
              t("Operativo", "In service")
            }}</label
          >
          <label class="wide"
            >{{
              t(
                "Instrucciones internas de acceso y descarga",
                "Internal access and unloading instructions",
              )
            }}<input
              maxlength="160"
              v-model.trim="f.directions"
              name="directions"
          /></label>
          <div class="wide modes">
            <label class="ice"
              ><input type="checkbox" v-model="f.road" />{{
                t("Carretera", "Road")
              }}</label
            ><label class="ice"
              ><input type="checkbox" v-model="f.dock" />{{
                t("Muelle", "Dock")
              }}</label
            ><label class="ice"
              ><input type="checkbox" v-model="f.air" />{{
                t("Aéreo", "Air")
              }}</label
            >
          </div>
          <label
            >{{ t("Abre", "Opens")
            }}<input type="time" required v-model="start" /></label
          ><label
            >{{ t("Cierra", "Closes")
            }}<input type="time" required v-model="end"
          /></label>
          <small class="wide">{{
            t(
              "Hora de Panamá · Horas iguales indican servicio 24 h.",
              "Panama time · Equal times mean 24 h service.",
            )
          }}</small>
          <label
            >{{ t("Puestos de descarga", "Unloading bays")
            }}<input
              name="bays"
              type="number"
              min="1"
              max="100"
              required
              v-model.number="f.bays" /></label
          ><label
            >{{ t("Descarga (min)", "Unloading (min)")
            }}<input
              type="number"
              name="unload"
              min="1"
              max="480"
              required
              v-model.number="f.unload"
          /></label>
          <label
            >{{ t("Capacidad (kg)", "Capacity (kg)")
            }}<input
              name="site-kg"
              type="number"
              :min="Math.max(1, Math.ceil(used.kg))"
              max="1000000"
              required
              v-model.number="f.kg"
          /></label>
          <label
            >{{ t("De ellos, en frío (kg)", "Of which cold (kg)")
            }}<input
              type="number"
              name="cold-kg"
              :min="Math.ceil(used.cold)"
              :max="f.kg"
              required
              v-model.number="f.cold_kg"
          /></label>
          <template v-if="f.cold_kg > 0"
            ><label
              >{{ t("Consigna (°C)", "Set point (°C)")
              }}<input
                type="number"
                name="setpoint"
                step="0.1"
                min="-100"
                max="80"
                required
                v-model.number="target"
            /></label>
            <label
              >{{ t("Respaldo eléctrico (min)", "Backup power (min)")
              }}<input
                type="number"
                name="backup"
                min="0"
                max="10080"
                required
                v-model.number="f.backup"
            /></label>
            <small v-if="!f.backup">{{
              t("Sin respaldo declarado", "No backup declared")
            }}</small></template
          >
          <button
            class="primary wide"
            v-if="can"
            :disabled="!f.air && !f.road && !f.dock"
          >
            <Save />{{ t("Guardar punto", "Save site") }}
          </button>
        </fieldset>
      </form>
    </article>
    <article class="panel block">
      <h2>
        <Snowflake />{{
          t("Ficha térmica del producto", "Product temperature profile")
        }}
      </h2>
      <p v-if="!products.length">
        {{
          t(
            "En Suministros registra un producto que requiera frío.",
            "In Supplies register an item requiring refrigeration.",
          )
        }}
      </p>
      <form v-else class="stack" @submit.prevent="save(false)">
        <label
          >{{ t("Producto", "Product")
          }}<select v-model="item" name="spec">
            <option v-for="p in products" :value="p.id" :key="p.id">
              {{ p.name }}
            </option>
          </select></label
        >
        <p>
          {{
            t(
              "Usa la ficha vigente del fabricante y el protocolo de tu organización. Cada producto tiene sus propios límites.",
              "Use the current manufacturer's data sheet and your organization’s protocol. Each product has its own limits.",
            )
          }}
        </p>
        <p v-if="frozen">
          {{
            t("Producto con despachos activos.", "Item has active shipments.")
          }}
        </p>
        <fieldset :disabled="busy || !can || frozen">
          <label class="wide"
            >{{ t("Documento y versión", "Document and version")
            }}<input
              name="spec-reference"
              maxlength="48"
              v-model.trim="reference"
              required
          /></label>
          <label
            >{{ t("Mínima (°C)", "Minimum (°C)")
            }}<input
              name="spec-low"
              type="number"
              min="-100"
              max="80"
              step=".1"
              v-model.number="lo"
              required
          /></label>
          <label
            >{{ t("Máxima (°C)", "Maximum (°C)")
            }}<input
              name="spec-high"
              type="number"
              min="-100"
              max="80"
              step=".1"
              v-model.number="hi"
              required
          /></label>
          <label
            >{{
              t(
                "Intervalo máximo de lectura (min)",
                "Max reading interval (min)",
              )
            }}<input
              name="interval"
              type="number"
              min="1"
              max="1440"
              v-model.number="interval"
              required
          /></label>
          <label
            >{{
              t("Vida útil al recibir (días)", "Shelf life at receipt (days)")
            }}<input
              name="margin"
              type="number"
              min="0"
              max="3650"
              v-model.number="margin"
              required
          /></label>
          <button
            v-if="can"
            class="primary wide"
            :disabled="Number(lo) >= Number(hi)"
          >
            <Save />{{ t("Guardar ficha", "Save profile") }}
          </button>
        </fieldset>
      </form>
      <p v-if="!can">
        {{
          t(
            "Edición reservada a administración y gestión.",
            "Managers and administrators can edit.",
          )
        }}
      </p>
      <p role="status">{{ saved }}</p>
    </article>
  </div>
</template>
<style scoped>
fieldset,
.usage {
  min-width: 0;
  margin: 0;
  border: 0;
  padding: 0;
  display: grid;
  gap: 0.85rem;
  grid-template-columns: repeat(auto-fit, minmax(min(140px, 100%), 1fr));
}
fieldset {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.wide,
.usage {
  grid-column: 1/-1;
}
.usage {
  grid-template-columns: 1fr;
  padding: 14px;
  background: #ebf6f5;
  color: #104856;
  border-radius: 14px;
  gap: 5px;
  font-weight: 650;
}
.usage span,
.modes {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
progress {
  width: 100%;
  height: 0.6rem;
  accent-color: #008177;
}
.usage progress:last-child {
  accent-color: #1970ba;
}
label {
  min-width: 0;
}
small {
  align-self: center;
}
@media (max-width: 400px) {
  fieldset {
    grid-template-columns: 1fr;
  }
}
</style>
