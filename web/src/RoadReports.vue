<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from "vue";
import {
  Construction,
  CircleCheck,
  Send,
  RotateCw,
  ChevronDown,
  CircleX,
} from "lucide-vue-next";
import { useAuth } from "./auth";
import { cities } from "./transport";
import type { T } from "./scenario";
import { ApiError } from "./api";
const props = defineProps<{ op: string; places: number[]; t: T }>();
const { t } = props;
const { request, user } = useAuth();
const locations = computed(() => [...new Set(props.places)]);
const canReview = computed(() =>
  ["admin", "dispatcher", "manager"].includes(user.value?.role ?? ""),
);
const place = ref(0),
  closed = ref(false),
  duration = ref(30),
  minutes = ref(15),
  open = ref(false);
watch(
  locations,
  (l) => {
    if (!l.includes(place.value)) place.value = l[0] ?? 0;
  },
  { immediate: true },
);
type Report = {
  id: string;
  place: number;
  minutes: number;
  closed: boolean;
  approved: boolean;
  mine: boolean;
  created: number;
  expires: number;
};
const records = ref<Report[]>([]),
  busy = ref(false),
  error = ref(""),
  notice = ref("");
const now = ref(Date.now() / 1000);
const rows = computed(() => records.value.filter((r) => r.expires > now.value));
const waiting = computed(() => rows.value.filter((r) => !r.approved).length);
const own = computed(() =>
  rows.value.some((r) => r.mine && r.place === place.value),
);
let timer: number,
  version = 0;
async function refresh() {
  if (document.hidden || !locations.value.length) return;
  const v = ++version;
  try {
    const result = await request<Report[]>("/road/list", { op: props.op });
    if (v === version) {
      records.value = result;
      now.value = Date.now() / 1000;
    }
  } catch {
    if (v === version)
      error.value = t(
        "No se pudo actualizar. Vuelve a consultar antes de decidir.",
        "Update failed. Check again before making a decision.",
      );
  }
}
async function write(path: string, data: Record<string, unknown>, ok: string) {
  if (busy.value) return;
  busy.value = true;
  notice.value = "";
  error.value = "";
  try {
    await request("/road/" + path, { op: props.op, ...data });
    notice.value = ok;
  } catch (e) {
    error.value =
      e instanceof ApiError && e.status === 409
        ? t(
            "Cambió el estado o ya existe un aviso tuyo para esa localidad.",
            "Status changed or you already have an active report here.",
          )
        : t(
            "No se pudo guardar. Comprueba tu conexión y permisos.",
            "Could not save. Check your connection and permissions.",
          );
  } finally {
    await refresh();
    busy.value = false;
  }
}
function submit() {
  return write(
    "report",
    {
      id: crypto.randomUUID(),
      place: place.value,
      minutes: minutes.value,
      closed: closed.value,
      duration: duration.value,
    },
    t(
      "Reporte pendiente de validación por otra persona.",
      "Report awaiting confirmation from another person.",
    ),
  );
}
function review(r: Report, publish: boolean) {
  if (
    publish &&
    !window.confirm(
      t(
        "¿Confirmas el reporte y autorizas mostrar la localidad, la demora y la hora en el simulador público?",
        "Confirm this report and show locality, delay and time in the public simulator?",
      ),
    )
  )
    return;
  return write(
    "moderate",
    { id: r.id, publish },
    publish
      ? t(
          "Reporte publicado para los ejercicios vinculados.",
          "Report published for linked exercises.",
        )
      : t("Reporte retirado.", "Report withdrawn."),
  );
}
watch(
  () => locations.value.length,
  () => void refresh(),
);
onMounted(() => {
  void refresh();
  timer = window.setInterval(() => {
    if (!busy.value) {
      now.value = Date.now() / 1000;
      void refresh();
    }
  }, 60000);
});
onUnmounted(() => {
  version++;
  clearInterval(timer);
});
</script>
<template>
  <details
    class="panel reports"
    v-if="locations.length"
    @toggle="open = ($event.target as HTMLDetailsElement).open"
  >
    <summary>
      <Construction /><span>{{ t("Reportes viales", "Road reports") }}</span
      ><b v-if="waiting">{{ waiting }} {{ t("por validar", "pending") }}</b
      ><ChevronDown />
    </summary>
    <div v-if="open" class="block">
      <p>
        {{
          t(
            "Informa condiciones que acabas de observar. Otra persona de dirección o despacho valida antes de publicar solo localidad, hora, demora y cierre. No se comparten datos GPS.",
            "Report conditions you just observed. A separate manager or dispatcher verifies each report. Only the city, time, delay and closure are shared. GPS remains private.",
          )
        }}
      </p>
      <form class="pick" @submit.prevent="submit">
        <label
          >{{ t("Localidad", "Location")
          }}<select v-model="place" name="road-place">
            <option v-for="p of locations" :key="p" :value="p">
              {{ cities[p].name }}
            </option>
          </select></label
        >
        <label
          >{{ t("Demora (min)", "Delay (min)")
          }}<input
            type="number"
            v-model.number="minutes"
            :min="closed ? 0 : 1"
            max="180"
            name="road-delay"
            required
        /></label>
        <label
          >{{ t("Vigencia", "Validity")
          }}<select v-model="duration">
            <option v-for="n of [15, 30, 60]" :value="n" :key="n">
              {{ n }} min
            </option>
          </select></label
        >
        <label class="ice"
          ><input type="checkbox" v-model="closed" />{{
            t("Vía cerrada", "Road closed")
          }}</label
        >
        <button class="primary" :disabled="busy || own">
          <Send />{{ t("Reportar", "Report") }}
        </button>
      </form>
      <p v-if="own">
        {{
          t(
            "Retira el aviso anterior para informar un cambio en esta localidad.",
            "Withdraw your existing report to update conditions here.",
          )
        }}
      </p>
      <p v-if="closed">
        {{
          t(
            "En el simulador, un cierre añade al menos 30 minutos de espera en carretera.",
            "In exercises a closure adds at least 30 minutes of road delay.",
          )
        }}
      </p>
      <p class="err" v-if="error" role="alert">{{ error }}</p>
      <p v-else-if="notice" role="status">{{ notice }}</p>
      <div class="listhead">
        <h2>{{ t("Avisos vigentes", "Current reports") }}</h2>
        <button
          class="text"
          :disabled="busy"
          @click="
            error = '';
            refresh();
          "
        >
          <RotateCw />{{ t("Actualizar", "Refresh") }}
        </button>
      </div>
      <p v-if="!rows.length">
        {{
          t(
            "Sin reportes vigentes. Las condiciones de la vía son desconocidas.",
            "No current reports. Road conditions are unknown.",
          )
        }}
      </p>
      <div class="entry7" v-for="r of rows" :key="r.id">
        <span
          ><b
            >{{ cities[r.place].name }} · {{ r.minutes }} min
            {{ r.closed ? t("· Cierre", "· Closed") : "" }}</b
          >
          <small
            >{{
              r.approved
                ? t("Confirmado", "Verified")
                : t("Pendiente", "Pending")
            }}
            · {{ t("Vence en", "Expires in") }}
            {{ Math.ceil((r.expires - now) / 60) }} min
            {{ r.mine ? t("· Mi aviso", "· My report") : "" }}</small
          ></span
        >
        <div class="pick">
          <button
            v-if="canReview && !r.mine && !r.approved"
            class="primary publish"
            :disabled="busy"
            @click="review(r, true)"
          >
            <CircleCheck />{{ t("Validar y publicar", "Verify and publish") }}
          </button>
          <button
            v-if="r.mine || canReview"
            class="secondary withdraw"
            :disabled="busy"
            @click="review(r, false)"
          >
            <CircleX />{{ t("Retirar", "Withdraw") }}
          </button>
        </div>
      </div>
    </div>
  </details>
</template>
<style scoped>
.reports summary,
.listhead {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
}
.reports summary {
  padding: 16px 20px;
  font-weight: 700;
  cursor: pointer;
  list-style: none;
}
.reports summary::-webkit-details-marker {
  display: none;
}
.reports summary span {
  flex: 1;
  min-width: 100px;
}
.reports summary b {
  color: #864610;
  font-size: 12px;
}
.reports summary svg,
.listhead svg {
  color: var(--teal);
  width: 18px;
  height: 18px;
}
.reports[open] summary svg:last-child {
  transform: rotate(180deg);
}
.reports .block p.err {
  color: #972d27;
}
</style>
