<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Flag, MapPinCheck, X, ClipboardList } from "lucide-vue-next";
import { useAuth } from "./auth";
import { demandIndex, type Detail, type Point } from "./field";
import type { T } from "./scenario";
const props = defineProps<{
  point: Point;
  detail: Detail;
  t: T;
  busy: boolean;
  change: (action: Record<string, unknown>) => Promise<boolean>;
}>();
defineEmits<{ close: [] }>();
const { user } = useAuth();
const { t } = props;
const box = ref<HTMLElement>();
const board = computed(() => props.detail.board);
const canEdit = computed(
  () =>
    props.detail.enabled &&
    ["admin", "manager", "warehouse", "dispatcher", "responder"].includes(
      user.value?.role ?? "",
    ),
);
const index = computed(() => demandIndex(board.value).get(props.point.id));
const rows = computed(() =>
  board.value.items
    .flatMap((item) => {
      const row = index.value?.get(item.id);
      return row && row.need.qty ? [{ ...row, item }] : [];
    })
    .sort(
      (a, b) =>
        Number(b.need.urgent) - Number(a.need.urgent) ||
        Number(b.open > 0) - Number(a.open > 0),
    ),
);
const active = ref("");
const selected = computed(() => index.value?.get(active.value));
const target = ref<number | string>("");
const floor = computed(() =>
  selected.value ? selected.value.incoming + selected.value.need.served : 1,
);
const urgent = ref(false),
  saved = ref(false);
const unit = computed(
  () => board.value.items.find((i) => i.id === active.value)?.unit,
);
watch(
  () => board.value.items,
  (items) => {
    if (!active.value)
      active.value = rows.value[0]?.item.id ?? items[0]?.id ?? "";
  },
  { immediate: true },
);
watch(
  [active, () => selected.value?.need.qty, () => selected.value?.need.urgent],
  () => {
    target.value = selected.value?.need.qty ?? "";
    urgent.value = selected.value?.need.urgent ?? false;
    saved.value = false;
  },
  { immediate: true },
);
async function save() {
  const item = active.value;
  if (
    (await props.change({
      type: "need",
      site: props.point.id,
      item,
      qty: target.value,
      urgent: urgent.value,
    })) &&
    active.value === item
  )
    saved.value = true;
}
onMounted(() => {
  const el = box.value;
  if (el && el.getBoundingClientRect().bottom > window.innerHeight)
    el.scrollIntoView({
      block: "nearest",
      behavior: matchMedia("(prefers-reduced-motion: reduce)").matches
        ? "instant"
        : "smooth",
    });
});
</script>
<template>
  <div class="point-demand" ref="box">
    <header>
      <h2><ClipboardList />{{ t("Demanda", "Demand") }} · {{ point.name }}</h2>
      <button
        type="button"
        class="text"
        :aria-label="t('Cerrar', 'Close')"
        @click="$emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="!rows.length">
      {{ t("Sin necesidades registradas.", "No demand recorded.") }}
    </p>
    <div class="demands" v-else>
      <button
        v-for="r of rows"
        :key="r.item.id"
        class="entry7"
        :aria-pressed="active === r.item.id"
        @click="active = r.item.id"
      >
        <span
          ><b
            ><em v-if="r.need.urgent"
              ><Flag /> {{ t("Urgente", "Urgent") }} · </em
            >{{ r.item.name }} · {{ r.need.qty }} {{ r.item.unit }}</b
          >
          <small
            >{{ r.need.served }} {{ t("recibido", "received") }} ·
            {{ r.incoming }} {{ t("asignado", "allocated") }}</small
          ></span
        >
        <strong
          >{{ r.open }} {{ r.item.unit }}
          {{ t("sin asignar", "unallocated") }}</strong
        >
      </button>
    </div>
    <p v-if="!board.items.length">
      {{
        t(
          "Añade primero el insumo en Suministros.",
          "Add a product in Supplies first.",
        )
      }}
    </p>
    <form
      class="demand-edit"
      v-else-if="canEdit"
      @submit.prevent="save"
      @input="saved = false"
    >
      <div class="pick">
        <label
          >{{ t("Insumo", "Supply")
          }}<select name="map-item" v-model="active" required>
            <option v-for="item in board.items" :key="item.id" :value="item.id">
              {{ item.name }}
            </option>
          </select></label
        >
        <label
          >{{ t("Meta total", "Total demand") }} · {{ unit
          }}<input
            name="map-demand"
            type="number"
            v-model.number="target"
            required
            :min="floor"
            max="1000000"
        /></label>
      </div>
      <p>
        {{
          t(
            "Incluye lo recibido y reservado. Mínimo",
            "Include received and allocated units. Minimum",
          )
        }}
        {{ floor }} {{ unit }}.
      </p>
      <div class="pick">
        <label class="ice"
          ><input
            type="checkbox"
            name="map-urgent"
            v-model="urgent"
          /><Flag />{{ t("Urgente", "Urgent") }}</label
        >
        <button class="primary" :disabled="busy">
          <MapPinCheck />{{ t("Guardar demanda", "Save demand") }}
        </button>
      </div>
      <p role="status" v-if="saved">
        {{ t("Demanda actualizada.", "Demand updated.") }}
      </p>
    </form>
  </div>
</template>
<style scoped>
.point-demand {
  background: #eff8f5;
  border: 1px solid #b6d7ca;
  border-radius: 14px;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 12px;
  padding: 14px;
  scroll-margin: 14px;
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
header button {
  min-height: 40px;
  min-width: 40px;
}
.demands,
.demand-edit {
  display: grid;
  gap: 8px;
  grid-template-columns: minmax(0, 1fr);
}
.demands {
  max-height: 220px;
  overflow: auto;
}
.entry7 {
  background: white;
}
em {
  font-style: normal;
  color: #9d3418;
}
strong {
  color: #065b4f;
}
.demand-edit .ice {
  align-self: center;
}
</style>
