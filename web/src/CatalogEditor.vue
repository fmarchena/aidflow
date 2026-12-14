<script setup lang="ts">
import { syncNetwork } from "./transport";
import { reactive, computed, ref, onMounted } from "vue";
import { X, Check, Plus, Trash2 } from "lucide-vue-next";
import {
  display,
  roles,
  service,
  sum,
  type Role,
  type Batch,
  type Config,
  type Catalog,
  type T,
} from "./scenario";
const props = defineProps<{
  t: T;
  draft: Config;
  kind: Catalog;
  index: number;
  title: string;
  remove: boolean;
}>();
const emit = defineEmits<{ close: []; save: [config: Config] }>();
const dialog = ref<HTMLDialogElement>();
const { draft, kind, index, t } = props;
const pos = index < 0 ? draft[kind].length : index;
const communities = kind === "communities";
const matrix = communities ? draft.supplies : draft.communities;
const item = reactive({
  name: "",
  role: "logistics" as Role,
  hours: 4,
  population: 100,
  priority: 2,
  wait_hours: 0,
  accessible: true,
  unit: "",
  stock: 0,
  grams: 1000,
  kg: 500,
  trips: 1,
  people: 5,
  kg_per_person: 100,
  active: true,
  ...(index >= 0 ? draft[kind][index] : {}),
  batches: (kind === "supplies"
    ? (draft.supplies[pos]?.batches ?? [])
    : []
  ).map((x) => ({ ...x })) as Batch[],
  need: matrix.map((_, i) =>
    communities
      ? (draft.supplies[i].need[pos] ?? 0)
      : (draft.supplies[pos]?.need[i] ?? 0),
  ),
  received: matrix.map((_, i) =>
    communities
      ? (draft.supplies[i].received[pos] ?? 0)
      : (draft.supplies[pos]?.received[i] ?? 0),
  ),
});
const personal = computed(() => service(item));
const dated = computed(() => sum(item.batches.map((b) => Number(b.amount))));
const availableRoles = computed(() =>
  Object.entries(roles(t)).filter(
    ([role]) =>
      kind !== "supplies" ||
      role === "logistics" ||
      !draft.supplies.some((x, i) => i !== pos && x.role === role),
  ),
);
const fields = {
  communities: [
    ["population", t("Habitantes", "Population"), 1, 100000],
    ["priority", t("Prioridad (5 máx.)", "Priority (5 max.)"), 1, 5],
    ["wait_hours", t("Espera (h)", "Wait (h)"), 0, 720],
  ],
  supplies: [
    ["grams", t("Peso unitario (g)", "Unit weight (g)"), 1, 100000],
    ["stock", t("Total en almacén", "Total stock"), 0, 10000],
  ],
  hubs: [
    [
      "kg",
      t("Capacidad por envío (kg)", "Capacity per dispatch (kg)"),
      1,
      100000,
    ],
  ],
  vehicles: [
    ["kg", t("Carga por viaje (kg)", "Payload per trip (kg)"), 1, 30000],
    ["trips", t("Viajes por envío", "Trips per dispatch"), 1, 20],
  ],
  teams: [
    ["people", t("Personas", "People"), 1, 500],
    [
      "kg_per_person",
      t("kg por persona y envío", "kg per person per dispatch"),
      1,
      1000,
    ],
  ],
} as const;
const visible = computed(() =>
  fields[kind].filter(
    ([key]) =>
      !personal.value || !["stock", "grams", "kg_per_person"].includes(key),
  ),
);
const err = computed(() => {
  if (props.remove) return "";
  if (kind === "supplies" && !personal.value) {
    if (dated.value > item.stock)
      return t(
        "Los lotes superan el total en almacén.",
        "Batch quantities exceed total stock.",
      );
    if (
      new Set(item.batches.map((x) => x.expires)).size !== item.batches.length
    )
      return t(
        "Agrupa las cantidades que vencen en la misma fecha.",
        "Combine quantities with the same expiry date.",
      );
  }
  if (
    draft[kind].some(
      (v, i) =>
        i !== pos && v.name.toLowerCase() === item.name.trim().toLowerCase(),
    )
  )
    return t(
      "Este nombre ya existe en el catálogo.",
      "This name already exists in this catalog.",
    );
  if (
    item.received.some((n, i) => n > item.need[i]) &&
    (communities || kind === "supplies")
  )
    return t("Lo recibido supera la demanda.", "Receipts exceed demand.");
  return "";
});
const pattern = String.raw`[\p{L}\p{N}][\p{L}\p{N} .\(\)\/\-]*`;
function apply() {
  if (err.value) return;
  const c = JSON.parse(JSON.stringify(draft)) as Config;
  const {
    population,
    priority,
    wait_hours,
    accessible,
    grams,
    stock,
    need,
    received,
    kg,
    trips,
    people,
    kg_per_person,
    active,
  } = item;
  const name = item.name.trim();
  if (props.remove) {
    c[kind].splice(pos, 1);
    if (communities)
      c.supplies.forEach((s) => {
        s.need.splice(pos, 1);
        s.received.splice(pos, 1);
      });
  } else
    switch (kind) {
      case "communities":
        c.communities[pos] = {
          name,
          population,
          priority,
          wait_hours,
          accessible,
        };
        c.supplies.forEach((s, i) => {
          s.need[pos] = need[i];
          s.received[pos] = received[i];
        });
        break;
      case "supplies":
        c.supplies[pos] = {
          name,
          unit: personal.value ? "h" : item.unit.trim(),
          role: item.role,
          grams: personal.value ? 0 : grams,
          stock: personal.value ? 0 : stock,
          batches: personal.value ? [] : item.batches.map((x) => ({ ...x })),
          used_hours:
            personal.value && item.role === draft.supplies[pos]?.role
              ? (draft.supplies[pos].used_hours ?? 0)
              : 0,
          need,
          received,
        };
        break;
      case "hubs":
        c.hubs[pos] = { name, kg, active };
        break;
      case "vehicles":
        c.vehicles[pos] = { name, kg, trips, active };
        break;
      case "teams":
        c.teams[pos] = {
          name,
          people,
          kg_per_person: personal.value ? 0 : kg_per_person,
          active,
          role: item.role,
          hours: personal.value ? item.hours : 0,
        };
        break;
    }
  syncNetwork(c, kind, pos, props.remove);
  emit("save", c);
}
onMounted(() => dialog.value!.showModal());
</script>
<template>
  <dialog
    class="editor"
    ref="dialog"
    aria-labelledby="edit-title"
    @cancel.prevent="emit('close')"
  >
    <form @submit.prevent="apply">
      <div class="panel-title">
        <h2 id="edit-title">
          {{
            remove
              ? t("Eliminar", "Remove")
              : index < 0
                ? t("Agregar", "Add")
                : t("Editar", "Edit")
          }}
          · {{ title }}
        </h2>
        <button
          class="icon"
          type="button"
          :aria-label="t('Cerrar', 'Close')"
          @click="emit('close')"
        >
          <X />
        </button>
      </div>
      <template v-if="remove">
        <p>
          {{ t("Se quitará del borrador", "Remove from draft") }} ·
          <b>{{ display(item.name, t) }}</b>
        </p>
        <p v-if="communities || kind === 'supplies'">
          {{
            t(
              "También se quitarán sus necesidades y cantidades recibidas. La sesión activa se conserva.",
              "Its needs and receipts will also be removed. The live session is preserved.",
            )
          }}
        </p>
      </template>
      <template v-else>
        <label
          >{{ t("Nombre ficticio", "Fictional name")
          }}<input
            name="name"
            v-model.trim="item.name"
            required
            maxlength="32"
            :pattern="pattern"
            :title="
              t(
                'Usa letras, números, espacios, puntos o guiones.',
                'Use letters, numbers, spaces, periods or hyphens.',
              )
            "
            autofocus
        /></label>
        <label v-if="kind === 'supplies' || kind === 'teams'"
          >{{
            kind === "teams"
              ? t("Especialidad", "Specialty")
              : t("Tipo de recurso", "Resource type")
          }}
          <select name="role" v-model="item.role">
            <option
              v-for="[role, title] in availableRoles"
              :key="role"
              :value="role"
            >
              {{
                role === "logistics" && kind === "supplies"
                  ? t("Producto físico", "Physical supplies")
                  : role === "logistics"
                    ? title
                    : t("Apoyo humano · ", "Human support · ") + title
              }}
            </option>
          </select></label
        >
        <p v-if="kind === 'supplies' && personal">
          {{
            t(
              "Registra la demanda en horas por comunidad. La disponibilidad proviene de las brigadas activas de esta especialidad.",
              "Enter hours needed by community. Active teams with this skill provide the hours.",
            )
          }}
        </p>
        <p v-if="kind === 'teams' && personal">
          {{
            t(
              "Para asignar las horas, agrega un recurso de apoyo con esta misma especialidad.",
              "To assign hours, add a support resource with this same skill.",
            )
          }}
        </p>
        <div class="edit-grid">
          <label v-if="kind === 'supplies' && !personal"
            >{{ t("Unidad", "Unit")
            }}<input
              name="unit"
              v-model.trim="item.unit"
              required
              maxlength="12"
              :pattern="pattern"
              :placeholder="t('Ej. kits', 'e.g. kits')"
          /></label>
          <label v-for="[key, label, min, max] in visible" :key="key"
            >{{ label
            }}<input
              type="number"
              inputmode="numeric"
              :name="key"
              required
              :min="min"
              :max="max"
              v-model.number="item[key]"
          /></label>
          <label v-if="kind === 'teams' && personal"
            >{{ t("Horas por persona al día", "Daily hours per person")
            }}<input
              type="number"
              min="1"
              max="12"
              required
              v-model.number="item.hours"
              name="hours"
          /></label>
        </div>
        <div class="lots" v-if="kind === 'supplies' && !personal">
          <div class="line">
            <b>{{ t("Lotes con caducidad", "Dated batches") }}</b><button
              type="button"
              class="text add-batch"
              :disabled="item.batches.length >= 12"
              @click="
                item.batches.push({
                  amount: Math.max(1, item.stock - dated),
                  expires: '',
                })
              "
            >
              <Plus />{{ t("Lote", "Batch") }}
            </button>
          </div>
          <p>
            {{
              t(
                "El total incluye todos los lotes. El resto se considera sin caducidad.",
                "Total stock includes all batches. The balance has no expiry date.",
              )
            }}
          </p>
          <div class="lot-edit" v-for="(b, i) in item.batches" :key="i">
            <label
              >{{ t("Vence", "Expires")
              }}<input
                type="date"
                :name="'expires' + i"
                v-model="b.expires"
                required
                min="1900-01-01"
                max="9999-12-31"
            /></label>
            <label
              >{{ t("Cantidad", "Amount")
              }}<input
                type="number"
                :name="'batch' + i"
                v-model.number="b.amount"
                required
                min="1"
                max="10000"
            /></label>
            <button
              class="icon"
              type="button"
              :aria-label="t('Eliminar lote ', 'Remove batch ') + (i + 1)"
              @click="item.batches.splice(i, 1)"
            >
              <Trash2 />
            </button>
          </div>
          <b v-if="dated <= item.stock"
            >{{ t("Sin caducidad", "No expiry") }} · {{ item.stock - dated }}
            {{ item.unit }}</b
          >
        </div>
        <label v-if="communities" class="toggle"
          ><input type="checkbox" v-model="item.accessible" />{{
            t("Ruta accesible", "Accessible route")
          }}</label
        >
        <label v-else-if="kind !== 'supplies'" class="toggle"
          ><input type="checkbox" v-model="item.active" />{{
            t("Disponible para envíos", "Available for dispatch")
          }}</label
        >
        <template v-if="communities || kind === 'supplies'">
          <p>
            {{
              t(
                "La demanda total incluye lo ya recibido.",
                "Total demand includes previous receipts.",
              )
            }}
          </p>
          <div class="matrix heading">
            <span>{{
              communities
                ? t("Recurso", "Resource")
                : t("Comunidad", "Community")
            }}</span><span>{{ t("Demanda", "Demand") }}</span
            ><span>{{ t("Recibido", "Received") }}</span>
          </div>
          <div v-for="(x, i) in matrix" :key="i" class="matrix">
            <span
              >{{ display(x.name, t) }}
              <small v-if="'unit' in x">({{ display(x.unit, t) }})</small></span
            >
            <input
              type="number"
              required
              inputmode="numeric"
              :name="'need' + i"
              :aria-label="x.name + ' ' + t('demanda', 'demand')"
              min="0"
              max="10000"
              v-model.number="item.need[i]"
            />
            <input
              type="number"
              required
              inputmode="numeric"
              :name="'received' + i"
              :aria-label="x.name + ' ' + t('recibido', 'received')"
              min="0"
              :max="item.need[i]"
              v-model.number="item.received[i]"
            />
          </div>
        </template>
        <p v-if="err" role="alert" class="warning">{{ err }}</p>
      </template>
      <div class="actions">
        <button type="button" class="secondary" @click="emit('close')">
          {{ t("Cancelar", "Cancel") }}
        </button>
        <button :class="['primary', { danger: remove }]" :disabled="!!err">
          <Check v-if="!remove" />{{
            remove ? t("Eliminar", "Remove") : t("Guardar", "Save")
          }}
        </button>
      </div>
    </form>
  </dialog>
</template>
<style scoped>
.lots {
  padding: 13px;
  border: 1px solid var(--line);
  border-radius: 10px;
  font-size: 13px;
  margin-bottom: 16px;
}
.lots p {
  margin: 8px 0 10px;
  font-size: 12px;
}
.lots b {
  color: var(--dark);
}
.lot-edit {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(0, 1fr) 30px;
  gap: 8px;
  align-items: center;
}
.lot-edit input {
  min-width: 0;
  max-width: 100%;
  padding: 5px;
  font-size: 14px;
}
.lot-edit button {
  margin-top: 7px;
}
.lot-edit button:hover {
  color: #ab3f2e;
}
@media (max-width: 380px) {
  .lot-edit {
    grid-template-columns: 1fr 32px;
  }
  .lot-edit label:first-child {
    grid-column: 1/-1;
  }
}

.editor {
  width: min(550px, 95vw);
  overflow-wrap: anywhere;
}
.edit-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(130px, 1fr));
  gap: 0 12px;
}
.toggle {
  display: flex;
  align-items: center;
  gap: 9px;
  margin: 5px 0 18px;
}
.toggle input {
  width: 18px;
  min-height: 18px;
  accent-color: var(--teal);
  margin: 0;
}
.matrix {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 25% 25%;
  align-items: center;
  gap: 10px;
  font-size: 13px;
  margin-bottom: 6px;
}
.matrix input {
  margin: 0;
  padding: 6px;
  min-height: 40px;
}
.heading {
  color: var(--muted);
  font-weight: 600;
  font-size: 12px;
}
.actions {
  margin-top: 20px;
  display: flex;
  justify-content: flex-end;
  gap: 10px;
}
.actions .danger {
  background: #ac3429;
}
@media (max-width: 500px) {
  form {
    padding: 5px 14px 16px;
  }
  .matrix {
    gap: 6px;
  }
  .actions button {
    padding: 0 10px;
  }
  .edit-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .heading {
    font-size: 11px;
  }
}
</style>
