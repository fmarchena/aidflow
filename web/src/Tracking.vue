<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from "vue";
import {
  Eye,
  EyeOff,
  KeyRound,
  Radio,
  RefreshCw,
  ShieldCheck,
  Square,
  Truck,
} from "lucide-vue-next";
import { useAuth } from "./auth";
import { api, ApiError } from "./api";
import {
  lastPoint,
  locationFix,
  recent,
  revokePhone,
  sourceLabel,
  trackLabel,
  type Feed,
  type Issued,
  type Source,
  type Track,
} from "./gps";
import type { T } from "./scenario";
import { vehicleIcon } from "./fleetIcons";
import GpsMap from "./GpsMap.vue";

import type { Binding, SensorStatus } from "./telemetry";
const props = defineProps<{
  sensors?: (Binding & SensorStatus)[];
  t: T;
  op: string;
  vehicles: { id: string; name: string; kind?: string }[];
  crew: {
    id: string;
    username: string;
    role: string;
    active?: boolean;
    ready?: boolean;
  }[];
}>();
const { t } = props;
const auth = useAuth();
const isField = (r: string) => ["driver", "volunteer", "responder"].includes(r);
const team = computed(() =>
  ["admin", "manager", "dispatcher"].includes(auth.user.value?.role ?? ""),
);
const allowed = computed(
  () => !!props.op && (team.value || isField(auth.user.value?.role ?? "")),
);
const current = ref(Date.now());
let offset = 0;
const data = shallowRef<Track[]>([]);
const tracks = computed(() =>
  data.value.filter((g) => g.expires > current.value),
);
const mapped = computed(() =>
  tracks.value.map((g) => ({
    ...g,
    telemetry: props.sensors?.find(
      (b) =>
        b.kind === "vehicle" && b.target === g.vehicle && b.status !== "closed",
    ),
  })),
);
const freeCrew = computed(() =>
  props.crew.filter(
    (c) =>
      c.active !== false &&
      c.ready !== false &&
      isField(c.role) &&
      !tracks.value.some((g) => g.actor === c.id),
  ),
);
const freeVehicles = computed(() =>
  props.vehicles.filter((v) => !tracks.value.some((g) => g.vehicle === v.id)),
);
const username = (id: string) =>
  props.crew.find((c) => c.id === id)?.username ??
  t("Personal de campo", "Field staff");
const kind = (id: string) => props.vehicles.find((v) => v.id === id)?.kind;
const name = (id: string) =>
  props.vehicles.find((v) => v.id === id)?.name ?? t("Vehículo", "Vehicle");
const selected = ref("");
const chosen = computed(
  () => tracks.value.find((g) => g.id === selected.value) ?? tracks.value[0],
);
const last = computed(() => chosen.value && lastPoint(chosen.value));
const assignVehicle = ref(""),
  actor = ref(""),
  source = ref<Source>("phone"),
  device = ref<number>(),
  hours = ref(4);
watch(
  freeCrew,
  (a) => {
    if (!a.some((c) => c.id === actor.value)) actor.value = a[0]?.id ?? "";
  },
  { immediate: true },
);
watch(
  freeVehicles,
  (a) => {
    if (!a.some((v) => v.id === assignVehicle.value))
      assignVehicle.value = a[0]?.id ?? "";
  },
  { immediate: true },
);
const busy = ref(false),
  loading = ref(false),
  issue = ref(""),
  notice = ref("");
const accepted = ref(false),
  reveal = ref(false),
  issued = ref<Issued>();
const sending = ref("");
const unavailable = computed(
  () => !window.isSecureContext || !navigator.geolocation,
);
const clock = (at: number) =>
  new Date(at).toLocaleString(t("es-PA", "en-US"), {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
let epoch = 0,
  version = 0,
  poll = 0,
  tick = 0,
  forget = 0,
  alive = true;
type Share = {
  op: string;
  id: string;
  key: string;
  token: string;
  timer: number;
};
let share: Share | undefined;
function hideKey() {
  clearTimeout(forget);
  issued.value = undefined;
  reveal.value = false;
}
watch(
  () => chosen.value?.id,
  () => {
    accepted.value = false;
    hideKey();
  },
);
function explain(e: unknown) {
  const status = e instanceof ApiError ? e.status : 0;
  if (status === 401 || status === 403)
    return t(
      "Sesión o permiso de ubicación vencido. Revisa tu acceso.",
      "Location access or session expired. Check your permissions.",
    );
  if (status === 409)
    return t(
      "La asignación cambió o ya está en uso. Actualiza la lista.",
      "The assignment changed or is already in use. Refresh the list.",
    );
  if (status === 422)
    return t(
      "Revisa el vehículo, la persona, la vigencia y el origen de la señal.",
      "Check the vehicle, user, duration and location source.",
    );
  return t(
    "No se pudo contactar al servicio GPS. Vuelve a intentarlo.",
    "Could not reach the GPS service. Try again.",
  );
}
async function refresh() {
  if (!allowed.value || document.hidden || !alive) return;
  const seq = ++version;
  loading.value = true;
  try {
    const feed = await auth.request<Feed>("/gps/list", { op: props.op });
    if (seq !== version || !alive) return;
    offset = feed.now - Date.now();
    current.value = feed.now;
    data.value = feed.tracks;
    if (share && !tracks.value.some((g) => g.id === share?.id && g.enabled))
      clearShare();
    if (
      issued.value &&
      !tracks.value.some((g) => g.id === issued.value?.id && g.enabled)
    )
      hideKey();
  } catch (e) {
    if (seq === version && alive) {
      data.value = [];
      hideKey();
      issue.value = explain(e);
      if (e instanceof ApiError && [401, 403].includes(e.status)) clearShare();
    }
  } finally {
    if (seq === version) loading.value = false;
  }
}
function clearShare() {
  const previous = share;
  share = undefined;
  sending.value = "";
  if (previous) clearTimeout(previous.timer);
  return previous;
}
function endPhone() {
  const a = clearShare();
  if (!a) return;
  const view = epoch;
  notice.value = t(
    "Ubicación detenida en este teléfono.",
    "Location stopped on this phone.",
  );
  void revokePhone(a.op, a.id, a.token).then((ok) => {
    if (!alive || view !== epoch) return;
    if (!ok)
      issue.value = t(
        "El teléfono dejó de enviar. Sin confirmación del servidor, vuelve a cancelar al reconectar.",
        "Phone sharing stopped. Server confirmation failed. Cancel again after reconnecting.",
      );
    void refresh();
  });
}
async function transmit(a: Share) {
  if (share !== a || document.hidden || !alive) return;
  try {
    const point = await locationFix();
    if (share !== a || document.hidden || !alive) return;
    const result = await auth.request<{ stored: boolean }>("/gps/phone", {
      point,
      key: a.key,
    });
    if (share !== a) return;
    if (result.stored) void refresh();
    a.timer = window.setTimeout(() => transmit(a), 15000);
  } catch (e) {
    if (share !== a) return;
    endPhone();
    issue.value =
      e instanceof ApiError
        ? explain(e)
        : t(
            "No se pudo compartir la ubicación. Comprueba el permiso, la señal y la conexión.",
            "Location could not be shared. Check permission, signal and connection.",
          );
  }
}
async function act(
  path: "assign" | "start" | "rotate" | "stop",
  track?: Track,
) {
  if (busy.value || !allowed.value) return;
  if (path === "start" && !accepted.value) return;
  if (
    path === "rotate" &&
    track?.enabled &&
    !window.confirm(
      t(
        "La clave anterior dejará de funcionar. ¿Generar otra?",
        "The old key will stop working. Generate a new one?",
      ),
    )
  )
    return;
  const session = epoch,
    op = props.op,
    token = auth.token.value;
  busy.value = true;
  hideKey();
  issue.value = "";
  notice.value = "";
  try {
    const body = track
      ? { op, id: track.id }
      : {
          op,
          actor: actor.value,
          vehicle: assignVehicle.value,
          source: source.value,
          hours: hours.value,
          device: source.value === "traccar" ? device.value : null,
        };
    const result = await auth.request<Issued>("/gps/" + path, body);
    if (epoch !== session || !alive || document.hidden) {
      if (path === "start" && track?.source === "phone")
        void revokePhone(op, track.id, token);
      return;
    }
    if (path === "assign") selected.value = result.id;
    if (path === "rotate") {
      issued.value = result;
      forget = window.setTimeout(hideKey, 60000);
    }
    if (path === "start" && track?.source === "phone" && result.key) {
      share = { op, id: track.id, key: result.key, token, timer: 0 };
      sending.value = track.id;
      void transmit(share);
    }
    if (path === "stop")
      notice.value = t(
        "Asignación cerrada y recorrido borrado.",
        "Assignment closed and trace deleted.",
      );
    await refresh();
  } catch (e) {
    if (session === epoch) issue.value = explain(e);
  } finally {
    if (session === epoch) busy.value = false;
  }
}
function suspend() {
  epoch++;
  version++;
  hideKey();
  endPhone();
  accepted.value = false;
  data.value = [];
  busy.value = false;
  loading.value = false;
}
function visibility() {
  if (document.hidden) suspend();
  else void refresh();
}
watch([() => props.op, () => auth.token.value], () => {
  suspend();
  selected.value = "";
  notice.value = "";
  issue.value = "";
  void refresh();
});
onMounted(() => {
  void refresh();
  tick = window.setInterval(() => {
    current.value = Date.now() + offset;
    if (
      share &&
      !data.value.some((g) => g.id === share?.id && g.expires > current.value)
    )
      endPhone();
    if (issued.value && !tracks.value.some((g) => g.id === issued.value?.id))
      hideKey();
  }, 1000);
  poll = window.setInterval(() => {
    if (!busy.value && !loading.value) void refresh();
  }, 15000);
  document.addEventListener("visibilitychange", visibility);
  window.addEventListener("pagehide", suspend);
});
onUnmounted(() => {
  alive = false;
  suspend();
  clearInterval(tick);
  clearInterval(poll);
  document.removeEventListener("visibilitychange", visibility);
  window.removeEventListener("pagehide", suspend);
});
</script>

<template>
  <section class="panel tracking" aria-labelledby="gps-title">
    <div class="gps-title">
      <h2 id="gps-title">
        <Radio />{{ t("Ubicación compartida", "Location sharing") }}
      </h2>
      <button
        type="button"
        class="text gps-refresh"
        v-if="allowed"
        :disabled="loading || busy"
        @click="
          issue = '';
          refresh();
        "
      >
        <RefreshCw />{{ t("Actualizar", "Refresh") }}
      </button>
    </div>
    <p v-if="!allowed">
      {{
        t(
          "Tu rol no tiene acceso a ubicaciones de vehículos.",
          "Your role cannot access vehicle locations.",
        )
      }}
    </p>
    <template v-else>
      <div v-if="sending" class="live-now" role="status">
        <strong
          ><Radio />{{
            t("Compartiendo desde este teléfono", "Sharing from this phone")
          }}</strong
        >
        <button type="button" class="gps-stop" @click="endPhone">
          <Square />{{ t("Detener ahora", "Stop now") }}
        </button>
      </div>
      <p class="gps-notice" v-if="notice" role="status">{{ notice }}</p>
      <p v-if="issue" class="gps-issue" role="alert">{{ issue }}</p>
      <template v-if="team">
        <form
          class="gps-assignment"
          v-if="freeVehicles.length && freeCrew.length"
          @submit.prevent="act('assign')"
        >
          <label
            >{{ t("Vehículo", "Vehicle")
            }}<select name="gps-vehicle" v-model="assignVehicle" required>
              <option v-for="v in freeVehicles" :key="v.id" :value="v.id">
                {{ v.name }}
              </option>
            </select></label
          >
          <label
            >{{ t("Responsable", "Assigned to")
            }}<select name="gps-actor" v-model="actor" required>
              <option v-for="p in freeCrew" :key="p.id" :value="p.id">
                {{ p.username }}
              </option>
            </select></label
          >
          <label
            >{{ t("Fuente", "Source")
            }}<select name="gps-source" v-model="source">
              <option
                v-for="v in ['phone', 'traccar', 'external'] as const"
                :key="v"
                :value="v"
              >
                {{ sourceLabel(v, t) }}
              </option>
            </select></label
          >
          <label v-if="source === 'traccar'"
            >{{ t("ID interno de Traccar", "Traccar device ID")
            }}<input
              type="number"
              name="gps-device"
              min="1"
              max="9007199254740991"
              step="1"
              required
              v-model.number="device"
          /></label>
          <label
            >{{ t("Horas", "Hours")
            }}<input
              type="number"
              min="1"
              max="12"
              name="gps-hours"
              required
              v-model.number="hours"
          /></label>
          <button class="primary gps-assign" :disabled="busy || loading">
            <Truck />{{ t("Solicitar", "Request") }}
          </button>
        </form>
        <p v-else-if="!tracks.length">
          {{
            t(
              "Agrega un vehículo y asigna a la operación una persona de conducción, voluntariado o primera respuesta.",
              "Add a vehicle and assign a driver, volunteer or first responder to the operation.",
            )
          }}
        </p>
        <p class="gps-help">
          {{
            t(
              "Cada persona decide si comparte. Para un equipo externo, espera su aceptación y emite la clave. La vigencia comienza al solicitar.",
              "Each person chooses whether to share. For an external tracker, wait for consent before issuing its key. The duration starts at request time.",
            )
          }}
        </p>
      </template>
      <p v-else-if="!tracks.length && !loading">
        {{
          t(
            "No tienes vehículos asignados para compartir ubicación.",
            "You have no vehicles assigned for location sharing.",
          )
        }}
      </p>
      <div v-if="tracks.length" class="gps-grid">
        <div class="devices">
          <div class="picker" v-if="tracks.length > 1">
            <button
              v-for="g in tracks"
              :key="g.id"
              type="button"
              :aria-pressed="g.id === chosen?.id"
              @click="selected = g.id"
            >
              <span
                ><component :is="vehicleIcon(kind(g.vehicle))" />
                {{ name(g.vehicle) }}</span
              ><small>{{ trackLabel(g, current, t) }}</small>
            </button>
          </div>
          <template v-if="chosen">
            <div class="gps-detail">
              <h3>
                <component :is="vehicleIcon(kind(chosen.vehicle))" />{{
                  name(chosen.vehicle)
                }}
              </h3>
              <p>
                {{ username(chosen.actor) }} · {{ sourceLabel(chosen.source, t)
                }}<template v-if="chosen.device">
                  #{{ chosen.device }}</template
                >
              </p>
              <strong
                class="gps-sign"
                :class="{ fresh: recent(chosen, current) }"
                >{{ trackLabel(chosen, current, t) }}</strong
              >
              <p>
                {{ t("Vence el", "Until") }} {{ clock(chosen.expires) }} ·
                {{ chosen.points.length }}
                {{
                  chosen.points.length === 1
                    ? t("lectura", "fix")
                    : t("lecturas", "fixes")
                }}
              </p>
              <p v-if="last" class="gps-coords">
                {{ last.lat.toFixed(5) }}, {{ last.lon.toFixed(5) }} ·
                {{
                  last.accuracy
                    ? "± " + Math.round(last.accuracy) + " m"
                    : t("Precisión desconocida", "Unknown accuracy")
                }}
              </p>
            </div>
            <div v-if="!team && !chosen.accepted" class="gps-consent">
              <p v-if="chosen.source === 'phone'">
                {{
                  t(
                    "Mantén esta vista abierta. Si la ocultas o sales, el teléfono deja de compartir. Se solicitará tu permiso.",
                    "Keep this view open. Hiding or leaving it stops phone sharing. Your browser will ask for permission.",
                  )
                }}
              </p>
              <p v-else>
                {{
                  t(
                    "Una vez conectado, el equipo seguirá enviando aunque cierres esta vista. Puedes detener la recepción en AidFlow en cualquier momento.",
                    "Once connected, the tracker can keep sending after you leave. Stop reception in AidFlow at any time.",
                  )
                }}
              </p>
              <label
                ><input type="checkbox" name="gps-consent" v-model="accepted" />
                {{
                  t(
                    "Acepto compartir mi ubicación con la coordinación de esta operación hasta el plazo indicado.",
                    "I agree to share my location with this operation's coordinators until the time shown.",
                  )
                }}</label
              >
              <p
                v-if="chosen.source === 'phone' && unavailable"
                class="gps-issue"
              >
                {{
                  t(
                    "Abre la aplicación mediante HTTPS en un navegador con geolocalización.",
                    "Open the app over HTTPS in a browser with geolocation support.",
                  )
                }}
              </p>
              <button
                type="button"
                class="primary gps-start"
                :disabled="
                  !accepted ||
                  busy ||
                  (chosen.source === 'phone' && unavailable)
                "
                @click="act('start', chosen)"
              >
                {{
                  chosen.source === "phone"
                    ? t("Compartir ubicación", "Share location")
                    : t("Autorizar equipo", "Authorize tracker")
                }}
              </button>
            </div>
            <button
              v-if="team && chosen.source !== 'phone' && chosen.accepted"
              type="button"
              class="primary gps-rotate"
              :disabled="busy"
              @click="act('rotate', chosen)"
            >
              <KeyRound />{{
                chosen.enabled
                  ? t("Rotar clave", "Rotate key")
                  : t("Emitir clave", "Issue key")
              }}
            </button>
            <div class="gps-key" v-if="issued?.key && issued.id === chosen.id">
              <strong>{{
                t(
                  "Clave de envío · visible hasta 60 s",
                  "Write key · available for 60 s",
                )
              }}</strong>
              <p>
                {{
                  t(
                    "Configúrala como Bearer en tu pasarela. No la pongas en la URL.",
                    "Use as a Bearer token on your gateway. Keep it out of the URL.",
                  )
                }}
              </p>
              <code
                >{{ api }}/gps/{{
                  chosen.source === "traccar" ? "traccar" : "fix"
                }}</code
              >
              <input
                :aria-label="t('Clave de envío', 'Write key')"
                :type="reveal ? 'text' : 'password'"
                readonly
                :value="issued.key"
                autocomplete="off"
              />
              <button type="button" class="text" @click="reveal = !reveal">
                <EyeOff v-if="reveal" /><Eye v-else />{{
                  reveal ? t("Ocultar", "Hide") : t("Mostrar", "Show")
                }}
              </button>
              <button type="button" class="text" @click="hideKey">
                {{ t("Descartar", "Dismiss") }}
              </button>
            </div>
            <button
              v-if="!sending"
              type="button"
              class="gps-stop"
              :disabled="busy"
              @click="act('stop', chosen)"
            >
              <Square />{{
                chosen.accepted
                  ? t("Detener y borrar", "Stop and erase")
                  : t("Cancelar solicitud", "Cancel request")
              }}
            </button>
          </template>
        </div>
        <GpsMap
          :tracks="mapped"
          :t="t"
          :now="current"
          :selected="chosen?.id ?? ''"
          :vehicle="name"
          :kind="kind"
          @select="selected = $event"
        />
      </div>
      <p class="privacy">
        <ShieldCheck />{{
          t(
            "Se muestran las últimas 2 h. Al detener se borran las posiciones en AidFlow. El equipo externo y su proveedor se gestionan por separado.",
            "Only the last 2 hours are visible. Stopping erases positions in AidFlow. Manage the external device and provider separately.",
          )
        }}
      </p>
    </template>
  </section>
</template>

<style scoped>
.tracking {
  margin: 16px 0;
  padding: 18px;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
  overflow-wrap: anywhere;
}
.gps-title,
.live-now,
.privacy,
h3,
.live-now strong,
.gps-consent label {
  display: flex;
  align-items: center;
  gap: 9px;
}
.gps-title,
.live-now {
  flex-wrap: wrap;
  justify-content: space-between;
}
h3 {
  font-size: 16px;
  margin: 0;
}
h3 svg,
.privacy svg {
  color: var(--teal);
}
p {
  font-size: 12px;
  color: var(--muted);
  line-height: 1.5;
  margin: 0;
}
.gps-title,
.gps-help {
  margin-bottom: 12px;
}
.gps-assignment {
  padding: 0;
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: 9px;
  margin: 14px 0 8px;
}
label {
  flex: 1 1 145px;
  min-width: 0;
  margin: 0;
  color: #385560;
  font-size: 12px;
}
.gps-assignment label:last-of-type {
  flex: 0 1 76px;
}
select,
input,
.primary,
.gps-stop {
  height: auto;
  min-height: 40px;
  font-size: 13px;
  padding: 7px 10px;
  text-overflow: ellipsis;
  min-width: 0;
}
.gps-issue,
.gps-notice,
.live-now {
  padding: 10px 12px;
  background: #fff2e1;
  color: #8e3d14;
  border-radius: 10px;
  margin: 10px 0;
}
.gps-notice,
.live-now {
  background: var(--pale);
  color: var(--dark);
}
.gps-grid {
  display: grid;
  grid-template-columns: minmax(245px, 1fr) minmax(0, 2.5fr);
  gap: 16px;
  align-items: start;
}
.devices,
.gps-detail,
.gps-consent,
.gps-key {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  min-width: 0;
}
.picker {
  max-height: 155px;
  overflow: auto;
}
.picker button {
  padding: 10px;
  width: 100%;
  justify-content: space-between;
  text-align: left;
  border-left: 3px solid transparent;
}
.picker button[aria-pressed="true"] {
  background: var(--pale);
  border-left-color: var(--teal);
  color: var(--dark);
}
.picker button svg {
  vertical-align: middle;
  color: var(--dark);
  margin-right: 4px;
}
.picker button:focus-visible {
  outline-offset: -3px;
}
.picker small {
  font-size: 11px;
  flex-shrink: 0;
}
.gps-detail,
.gps-key {
  padding: 12px;
  background: #f2f7f6;
  border-radius: 10px;
  gap: 5px;
}
.gps-sign {
  color: #975011;
}
.gps-sign.fresh {
  color: var(--teal);
}
.gps-coords {
  color: var(--ink);
}
.gps-consent label {
  align-items: flex-start;
  line-height: 1.5;
}
.gps-consent input {
  width: 18px;
  min-height: 18px;
  flex: none;
  accent-color: var(--teal);
  margin: 1px 0;
}
.gps-key input,
.gps-key code {
  width: 100%;
  padding: 6px;
  font-size: 12px;
  color: var(--ink);
  overflow-wrap: anywhere;
  user-select: all;
}
.gps-key button {
  min-height: 32px;
}
.gps-stop {
  border: 1px solid #e5b8aa;
  border-radius: 9px;
  color: #a33422;
  background: white;
}
.gps-stop:hover {
  background: #fff1eb;
}
.privacy {
  margin-top: 12px;
}
@media (max-width: 865px) {
  .gps-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .gps-assignment label {
    flex-basis: 35%;
  }
}
@media (max-width: 555px) {
  .tracking {
    padding: 13px;
  }
  .gps-assignment label {
    flex-basis: 100%;
  }
  .gps-assignment button {
    flex: 1;
  }
  .gps-assignment label:last-of-type {
    flex-basis: 90px;
  }
  select,
  input {
    font-size: 16px;
  }
  .live-now button {
    width: 100%;
  }
  .gps-title button {
    min-height: 32px;
  }
}
</style>
