<script setup lang="ts">
import { computed, ref, watch, onMounted, onUnmounted } from "vue";
import {
  HandHeart,
  UsersRound,
  Inbox,
  RefreshCw,
  ChevronRight,
  LockKeyhole,
  Check,
  Search,
  ClipboardCheck,
  ArrowRight,
  XCircle,
  UserCheck,
  Mail,
  ClipboardList,
  Clock3,
} from "lucide-vue-next";
import { useAuth } from "./auth";
import { cities, countries } from "./transport";
import { panamaToday, shortage, demandIndex, type Detail } from "./field";
import type { T } from "./scenario";
import { skillName, type Call, type Entry, type Stage } from "./community";
import OutreachCalls from "./OutreachCalls.vue";
import OutreachRide from "./OutreachRide.vue";

const props = defineProps<{
  detail: Detail;
  t: T;
  busy: boolean;
  change: (action: Record<string, unknown>) => Promise<boolean>;
}>();
const emit = defineEmits<{ donations: [] }>();
const { t } = props;
const { request, user } = useAuth();
const board = computed(() => props.detail.board);
const enabled = computed(
  () =>
    props.detail.enabled &&
    ["admin", "manager"].includes(user.value?.role ?? ""),
);
const nodes = computed(() => new Map(board.value.nodes.map((x) => [x.id, x])));
const items = computed(() => new Map(board.value.items.map((x) => [x.id, x])));
const calls = computed(() => new Map(board.value.calls.map((x) => [x.id, x])));
const today = ref(panamaToday());
const inbox = ref<Entry[]>([]);
const sending = ref(false);
const loading = ref(false);
const ready = ref(false);
const error = ref(false);
const notice = ref("");
const locked = computed(() => sending.value || props.busy);
const stages = computed<Record<Stage, string>>(() => ({
  pending: t("Por revisar", "Needs review"),
  declined: t("Rechazada", "Declined"),
  withdrawn: t("Retirada", "Withdrawn"),
  adopted: t("En Donaciones", "In Donations"),
  approved: t("Por movilizar", "Needs a travel plan"),
  planned: t("Salida programada", "Scheduled departure"),
  outbound: t("En camino", "Outbound"),
  serving: t("En servicio", "On duty"),
  returning: t("De regreso", "Returning"),
  completed: t("Finalizada", "Completed"),
  cancelled: t("Cancelada", "Cancelled"),
}));
const modes = computed(() => ({
  own: t("Ofrece vehículo", "Offers a vehicle"),
  ride: t("Necesita transporte", "Needs a ride"),
  self: t("Llega por su cuenta", "Travels independently"),
}));
const dateTime = computed(
  () =>
    new Intl.DateTimeFormat(t("es-419", "en-US"), {
      dateStyle: "medium",
      timeStyle: "short",
    }),
);
const timestamp = (time: string) => dateTime.value.format(new Date(time));
let serial = 0;
let timer = 0;
let disposed = false;
async function refresh(quiet = false) {
  if (disposed || (quiet && (document.hidden || locked.value || loading.value)))
    return;
  const n = ++serial;
  if (!quiet) loading.value = true;
  try {
    const list = await request<Entry[]>("/community/inbox", {
      op: props.detail.id,
    });
    if (n !== serial) return;
    inbox.value = list;
    ready.value = true;
    error.value = false;
    today.value = panamaToday();
  } catch {
    if (n !== serial) return;
    inbox.value = [];
    error.value = true;
    ready.value = false;
  } finally {
    if (n === serial) loading.value = false;
  }
}
function poll() {
  void refresh(true);
}
onMounted(() => {
  void refresh();
  timer = window.setInterval(poll, 30000);
  document.addEventListener("visibilitychange", poll);
});
onUnmounted(() => {
  disposed = true;
  serial++;
  window.clearInterval(timer);
  document.removeEventListener("visibilitychange", poll);
});
watch(() => props.detail.revision, poll);
async function apply(action: Record<string, unknown>, success: string) {
  if (!enabled.value || locked.value) return false;
  sending.value = true;
  notice.value = "";
  try {
    const ok = await props.change(action);
    if (ok) notice.value = success;
    await refresh();
    return ok;
  } finally {
    sending.value = false;
  }
}
async function decide(decision: Record<string, unknown>, success: string) {
  return apply({ type: "community", decision }, success);
}
function free(c: Call) {
  return Math.max(0, c.seats - c.assigned);
}
const requested = ref("");
const filter = ref("all");
const query = ref("");
function siteName(e: Entry) {
  const c = e.call && calls.value.get(e.call);
  return c
    ? nodes.value.get(c.site)?.name
    : t("Bolsa general", "Volunteer pool");
}
function summary(e: Entry) {
  if (e.help.type === "volunteer")
    return skillName(e.help.skill, t) + " · " + cities[e.help.place].name;
  const c = e.call && calls.value.get(e.call);
  const product = c && c.item ? items.value.get(c.item) : null;
  return [product?.name, e.help.qty, product?.unit].join(" ");
}
const pending = computed(
  () => inbox.value.filter((e) => e.stage === "pending").length,
);
const inProgress = (e: Entry) =>
  ["approved", "planned", "outbound", "serving", "returning"].includes(e.stage);
const rank = (e: Entry) => (e.stage === "pending" ? 0 : inProgress(e) ? 1 : 2);
const visible = computed(() =>
  inbox.value
    .filter((e) => {
      if (filter.value === "pending" && e.stage !== "pending") return false;
      if (filter.value === "rides" && !inProgress(e)) return false;
      if (
        (filter.value === "gift" || filter.value === "volunteer") &&
        e.help.type !== filter.value
      )
        return false;
      const q = query.value.toLowerCase().trim();
      return (
        !q ||
        [e.alias, summary(e), siteName(e), e.id.slice(0, 8)]
          .join(" ")
          .toLowerCase()
          .includes(q)
      );
    })
    .sort((a, b) => rank(a) - rank(b) || b.created.localeCompare(a.created)),
);
const selected = computed(() =>
  inbox.value.find((e) => e.id === requested.value),
);
const selectedCall = computed(() =>
  selected.value?.call ? calls.value.get(selected.value.call) : undefined,
);
const selectedGift = computed(() =>
  board.value.donations.find((d) => d.id === selected.value?.donation),
);
const panel = ref<HTMLElement>();
function open(e: Entry) {
  notice.value = "";
  requested.value = e.id;
  if (matchMedia("(max-width:800px)").matches)
    panel.value?.scrollIntoView({ block: "start" });
}
watch([query, filter], () => {
  requested.value = "";
  notice.value = "";
});
const giftProblem = computed(() => {
  const gift = selected.value?.help,
    c = selectedCall.value,
    b = board.value;
  if (gift?.type !== "gift") return "";
  if (!c?.open || !c.item || c.until < today.value)
    return t(
      "La convocatoria ya no está vigente.",
      "This call is no longer active.",
    );
  const deficit = Math.min(
    demandIndex(b).get(c.site)?.get(c.item)?.open ?? 0,
    shortage(b, c.item, "", today.value),
  );
  if (gift.qty > deficit)
    return t(
      "La oferta supera el faltante actual. Coordina una nueva cantidad con el donante antes de cerrar esta solicitud.",
      "This offer exceeds the current gap. Coordinate a new amount with the donor before closing the request.",
    );
  if (
    (gift.expires &&
      (Date.parse(gift.expires) - Date.parse(today.value)) / 86400000 <
        b.policy.min_days) ||
    (!gift.expires && b.policy.expiry)
  )
    return t(
      "El lote no cumple la política actual de vencimiento.",
      "The lot no longer meets the expiry policy.",
    );
  const hub = nodes.value.get(c.hub);
  if (b.policy.local_only && hub && cities[hub.place].country !== gift.origin)
    return t(
      "La política vigente acepta solo aportes nacionales.",
      "The current policy only allows domestic donations.",
    );
  return "";
});
const verified = ref(false);
const code = ref("");
const assignment = ref("");
const matching = computed(() => {
  const e = selected.value;
  if (!e || e.help.type !== "volunteer") return [];
  const h = e.help;
  return board.value.calls.filter(
    (c) =>
      (!e.call || e.call === c.id) &&
      c.skill === h.skill &&
      c.open &&
      c.until >= h.date &&
      c.until >= today.value &&
      free(c) > 0,
  );
});
watch(
  () => [selected.value?.id, selected.value?.stage].join("/"),
  () => {
    verified.value = false;
    code.value = "";
    assignment.value = selected.value?.call ?? "";
  },
);
watch(
  () => assignment.value,
  () => {
    verified.value = false;
  },
);
const validAssignment = computed(() =>
  matching.value.some((c) => c.id === assignment.value),
);
async function decline(e: Entry) {
  if (
    window.confirm(
      t(
        "¿Rechazar esta solicitud? La persona verá la decisión en su seguimiento.",
        "Decline this request? The applicant will see this decision in tracking.",
      ),
    )
  )
    await decide(
      { type: "decline", id: e.id },
      t("Solicitud rechazada.", "Request declined."),
    );
}
</script>
<template>
  <div class="stack outreach">
    <OutreachCalls
      :detail="detail"
      :t="t"
      :busy="locked"
      :today="today"
      :free="free"
      :apply="apply"
    />
    <div v-if="notice" class="result" role="status"><Check />{{ notice }}</div>
    <div class="field-columns inbox-grid">
      <article class="panel block">
        <div class="inbox-title">
          <h2>
            <Inbox />{{ t("Solicitudes", "Requests") }}
            <span v-if="pending"
              >{{ pending }} {{ t("por revisar", "for review") }}</span
            >
          </h2>
          <button
            type="button"
            class="reload secondary"
            :aria-label="t('Actualizar solicitudes', 'Refresh requests')"
            @click="refresh()"
            :disabled="locked || loading"
          >
            <RefreshCw />
          </button>
        </div>
        <p v-if="error" role="alert" class="warning10">
          {{
            t(
              "No se pudieron actualizar las solicitudes. Intenta de nuevo.",
              "Could not refresh the inbox. Try again.",
            )
          }}
        </p>
        <p v-else-if="!ready">
          {{ t("Consultando solicitudes…", "Loading requests…") }}
        </p>
        <p v-else-if="!inbox.length">
          {{
            t(
              "Aún no hay solicitudes. Tras publicar, comparte el mapa con personas, organizaciones y empresas.",
              "No requests yet. Once a call is live, share the map with people, organizations and businesses.",
            )
          }}
        </p>
        <template v-else>
          <div class="pick">
            <label
              ><Search /> {{ t("Buscar", "Search")
              }}<input
                type="search"
                name="outreach-search"
                autocomplete="off"
                :placeholder="
                  t('Alias, lugar o insumo', 'Alias, place or item')
                "
                v-model="query"
            /></label>
            <label
              >{{ t("Mostrar", "Show")
              }}<select name="outreach-filter" v-model="filter">
                <option value="all">{{ t("Todas", "All") }}</option>
                <option value="pending">
                  {{ t("Por revisar", "Needs review") }}
                </option>
                <option value="rides">
                  {{ t("Movilizaciones activas", "Active journeys") }}
                </option>
                <option value="gift">{{ t("Donaciones", "Donations") }}</option>
                <option value="volunteer">
                  {{ t("Voluntariado", "Volunteering") }}
                </option>
              </select></label
            >
          </div>
          <div class="requests">
            <button
              v-for="e in visible"
              :key="e.id"
              type="button"
              class="entry7 outreach-row"
              :data-kind="e.help.type"
              :data-stage="e.stage"
              :aria-pressed="requested === e.id"
              @click="open(e)"
            >
              <component
                :is="e.help.type === 'gift' ? HandHeart : UsersRound"
                class="entry-symbol"
              />
              <span
                ><b>{{ e.alias || e.id.slice(0, 8) }}</b> · {{ summary(e)
                }}<small>{{ siteName(e) }} · {{ timestamp(e.created) }}</small
                ><strong>{{ stages[e.stage] }}</strong></span
              ><ChevronRight />
            </button>
            <p v-if="!visible.length">
              {{ t("No hay coincidencias.", "No matching requests.") }}
            </p>
          </div>
        </template>
      </article>
      <article class="panel block chosen" ref="panel">
        <template v-if="selected">
          <div class="identity">
            <h2>
              <component
                :is="selected.help.type === 'gift' ? HandHeart : UsersRound"
              />{{ selected.alias || t("Solicitud", "Request") }}
            </h2>
            <b>{{ stages[selected.stage] }}</b>
          </div>
          <div class="record">
            <b>{{ summary(selected) }}</b>
            <p>
              {{ siteName(selected)
              }}<template v-if="selectedCall">
                · {{ t("Acopio", "Hub") }}
                {{ nodes.get(selectedCall.hub)?.name }}</template
              >
            </p>
            <template v-if="selected.help.type === 'gift'">
              <p>
                {{
                  selected.help.source === "company"
                    ? t("Empresa", "Company")
                    : t("Persona", "Individual")
                }}
                · {{ countries[selected.help.origin] }}
                <template v-if="selected.help.food"
                  >· {{ t("Alimento", "Food") }}</template
                >
              </p>
              <p v-if="selected.help.expires">
                {{ t("Caducidad", "Expiry") }} {{ selected.help.expires }}
              </p>
            </template>
            <template v-else>
              <p>
                {{ selected.help.date }} · {{ selected.help.hours }} h ·
                {{ modes[selected.help.mode] }}
              </p>
              <p v-if="selected.help.mode === 'own'">
                {{ selected.help.seats }}
                {{ t("plazas ofrecidas", "seats offered") }} ·
                {{ selected.help.kg }} kg
              </p>
            </template>
          </div>
          <p class="email" v-if="selected.email">
            <Mail /> {{ selected.email }}
          </p>
          <p v-else>
            {{ t("Sin contacto disponible.", "Contact unavailable.") }}
          </p>
          <template v-if="enabled && selected.stage === 'pending'">
            <p v-if="giftProblem" class="warning10">{{ giftProblem }}</p>
            <form
              v-else-if="selected.help.type === 'gift'"
              class="stack"
              @submit.prevent="
                decide(
                  { type: 'adopt', id: selected.id, code: code.trim() },
                  t(
                    'Oferta enviada a Donaciones. Queda pendiente de aprobación e inspección.',
                    'Offer sent to Donations for review and inspection.',
                  ),
                )
              "
            >
              <label
                >{{ t("Código físico del lote", "Physical lot code")
                }}<input
                  v-model="code"
                  name="public-lot"
                  required
                  maxlength="36"
                  autocomplete="off"
              /></label>
              <p>
                {{
                  t(
                    "Confirma con el donante el lote y las condiciones de entrega. El inventario se actualizará tras la recepción.",
                    "Confirm the lot and delivery arrangements with the donor. Inventory changes on receipt.",
                  )
                }}
              </p>
              <button
                class="primary adopt-entry"
                :disabled="locked || !code.trim()"
              >
                <ClipboardCheck />{{
                  t("Pasar a Donaciones", "Send to Donations")
                }}
              </button>
            </form>
            <form
              v-else-if="matching.length && selected.help.date >= today"
              class="stack"
              @submit.prevent="
                decide(
                  {
                    type: 'approve',
                    id: selected.id,
                    call: assignment,
                    verified,
                  },
                  t(
                    'Voluntariado aprobado. Coordina el viaje de ida y regreso.',
                    'Volunteer approved. Arrange the round trip.',
                  ),
                )
              "
            >
              <label v-if="!selected.call"
                >{{ t("Asignar a convocatoria", "Assign to call")
                }}<select v-model="assignment" name="assign-call" required>
                  <option value="" disabled>
                    {{ t("Elige un destino", "Choose a destination") }}
                  </option>
                  <option v-for="c in matching" :key="c.id" :value="c.id">
                    {{ nodes.get(c.site)?.name }} · {{ free(c) }}
                    {{ t("cupos libres", "open spots") }}
                  </option>
                </select></label
              >
              <label class="ice confirm"
                ><input
                  type="checkbox"
                  name="volunteer-verified"
                  v-model="verified"
                  required
                />{{
                  t(
                    "Verifiqué identidad, disponibilidad y competencias para el servicio.",
                    "I checked identity, availability and qualifications for the service.",
                  )
                }}</label
              >
              <p>
                {{
                  t(
                    "Aprobar esta solicitud no crea una cuenta de Campo.",
                    "Approving this request does not create a Field account.",
                  )
                }}
              </p>
              <button
                class="primary approve-entry"
                :disabled="locked || !verified || !validAssignment"
              >
                <UserCheck />{{
                  t("Aprobar voluntariado", "Approve volunteer")
                }}
              </button>
            </form>
            <p v-else class="warning10">
              {{
                selected.help.date < today
                  ? t(
                      "La fecha ofrecida ya pasó.",
                      "The offered date has passed.",
                    )
                  : t(
                      "No hay cupo activo para este servicio y fecha. Revisa las convocatorias.",
                      "No open spot for this service and date. Check the calls.",
                    )
              }}
            </p>
            <button
              type="button"
              class="decline-entry"
              :disabled="locked"
              @click="decline(selected)"
            >
              <XCircle />{{ t("Rechazar solicitud", "Decline request") }}
            </button>
          </template>
          <template v-else-if="selected.stage === 'adopted'">
            <p v-if="selectedGift">
              {{ t("Referencia", "Reference") }}
              <b>{{ selectedGift.offer.reference }}</b> · {{ t("Lote", "Lot") }}
              {{ selectedGift.offer.code }}
            </p>
            <button class="secondary" @click="emit('donations')">
              {{ t("Ver Donaciones", "Open Donations") }}<ArrowRight />
            </button>
          </template>
          <OutreachRide
            v-if="
              selected.help.type === 'volunteer' &&
              selectedCall &&
              (inProgress(selected) || selected.ride)
            "
            :key="selected.id"
            :t="t"
            :detail="detail"
            :entry="selected"
            :inbox="inbox"
            :volunteer="selected.help"
            :today="today"
            :site="nodes.get(selectedCall.site)!"
            :busy="locked"
            :enabled="enabled"
            :decide="decide"
            @open="open"
          />
          <details class="trail">
            <summary>
              <Clock3 /> {{ t("Historial de la solicitud", "Request history") }}
            </summary>
            <p v-for="(step, i) in selected.history" :key="i">
              {{ timestamp(step.at) }} · {{ stages[step.stage] }}
            </p>
          </details>
        </template>
        <template v-else>
          <h2>
            <ClipboardList />{{ t("Revisión privada", "Private review") }}
          </h2>
          <p>
            {{
              t(
                "Selecciona una solicitud para coordinar la recepción de bienes o la movilización de una persona.",
                "Select a request to arrange a donation receipt or volunteer travel.",
              )
            }}
          </p>
          <p class="privacy">
            <LockKeyhole />
            {{
              t(
                "Reserva los datos de contacto para esta coordinación.",
                "Use contact details only to coordinate this request.",
              )
            }}
          </p>
        </template>
      </article>
    </div>
  </div>
</template>
<style scoped>
.field .outreach .inbox-grid {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr);
}
.inbox-title,
.identity,
.result,
.email,
.privacy {
  display: flex;
  gap: 10px;
  align-items: center;
}
.inbox-title,
.identity {
  justify-content: space-between;
  flex-wrap: wrap;
}
.identity b,
.inbox-title span,
.outreach-row strong {
  font:
    650 12px Inter,
    sans-serif;
  color: var(--teal);
}
.inbox-title h2 {
  flex-wrap: wrap;
}
.reload {
  min-width: 44px;
  padding: 0;
}
.reload svg:last-child {
  margin: 0;
}
.requests {
  display: grid;
  grid-auto-rows: max-content;
  align-content: start;
  gap: 4px;
  max-height: 500px;
  overflow: auto;
  grid-template-columns: minmax(0, 1fr);
}
.outreach-row {
  min-height: 64px;
}
.outreach-row strong {
  display: block;
  margin-top: 4px;
}
.outreach-row:hover {
  background: #edf7f3;
}
.chosen {
  scroll-margin-top: 12px;
}
.record,
.result {
  padding: 14px;
  border-radius: 12px;
  color: var(--dark);
  background: #edf7f3;
}
.field .record p {
  margin-top: 4px;
}
.field .confirm {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  line-height: 1.5;
}
.field .confirm input {
  min-height: 17px;
}
.decline-entry,
.field .warning10 {
  color: #99321c;
}
.decline-entry {
  min-height: 44px;
}
.trail {
  border-top: 1px solid var(--line);
}
summary {
  padding: 14px 0;
  cursor: pointer;
  font-size: 13px;
  color: var(--teal);
  font-weight: 650;
}
@media (max-width: 800px) {
  .field .outreach .inbox-grid {
    grid-template-columns: minmax(0, 1fr);
  }
  .requests {
    max-height: 320px;
  }
}
</style>
