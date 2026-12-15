<script setup lang="ts">
import ColdIntake from "./ColdIntake.vue";
import { deci } from "./handling";
const reading = ref<{ logger: string; value: number | string }>({
  logger: "",
  value: "",
});
const inspection = () => ({
  logger: reading.value.logger,
  value: deci(reading.value.value),
});
import { computed, ref, watch } from "vue";
import {
  BadgeCheck,
  ClipboardCheck,
  HandHeart,
  Settings2,
  ChevronDown,
  PackageCheck,
  CircleX,
  Snowflake,
  Search,
  FileCheck2,
  Inbox,
} from "lucide-vue-next";
import { useAuth } from "./auth";
import { cities, countries } from "./transport";
import {
  shortage,
  panamaToday,
  type Donation,
  type Detail,
  type DonationReason,
  type DonationPolicy,
} from "./field";
import type { T } from "./scenario";

defineEmits<{ configure: [] }>();
const props = defineProps<{
  detail: Detail;
  t: T;
  busy: boolean;
  change: (action: Record<string, unknown>) => Promise<boolean>;
}>();
const { t } = props;
const { user } = useAuth();
const b = computed(() => props.detail.board);
const p = computed(() => b.value.policy);
const manager = computed(
  () =>
    props.detail.enabled &&
    ["admin", "manager"].includes(user.value?.role ?? ""),
);
const canOffer = computed(
  () =>
    manager.value || (props.detail.enabled && user.value?.role === "warehouse"),
);
const hubs = computed(() => b.value.nodes.filter((n) => n.hub));
const items = computed(() => new Map(b.value.items.map((i) => [i.id, i])));
const locations = computed(() => new Map(hubs.value.map((h) => [h.id, h])));
const today = computed(() => {
  void props.detail;
  return panamaToday();
});
const calendar = computed(() => {
  const d = new Date(today.value + "T12:00:00Z");
  d.setUTCDate(d.getUTCDate() + p.value.min_days);
  return d.toISOString().slice(0, 10);
});
const categories = computed(() => ({
  community: t("Comunidad", "Community"),
  organization: t("Organización", "Organization"),
  government: t("Sector público", "Public sector"),
  company: t("Empresa", "Company"),
}));
const states = computed(() => ({
  offered: t("Por revisar", "Awaiting review"),
  approved: t("Por recibir", "Awaiting receipt"),
  rejected: t("Rechazada", "Declined"),
  received: t("Recibida", "Received"),
}));
const reasons = computed(() => ({
  damage: t("Envase o producto dañado", "Damaged packaging or product"),
  cold: t("Cadena de frío comprometida", "Cold chain compromised"),
  missing: t("Faltante", "Missing units"),
  expiry: t(
    "Vencimiento o vida útil insuficiente",
    "Expired or insufficient shelf life",
  ),
  documents: t("Documentos incompletos", "Missing documents"),
  unneeded: t("Necesidad cubierta o no solicitada", "Covered or unsolicited"),
  withdrawn: t("Oferta retirada", "Offer withdrawn"),
}));
const defaults = (): DonationPolicy => ({
  tracked: false,
  requested: false,
  min_days: 0,
  expiry: false,
  local_only: false,
  independent: false,
});
const policy = ref({ ...p.value });
function preset(kind: "domestic" | "cross" | "dated") {
  policy.value = {
    ...defaults(),
    tracked: true,
    requested: true,
    independent: kind === "cross",
    expiry: kind === "dated",
    min_days: kind === "dated" ? 30 : 0,
    local_only: kind === "domestic",
  };
  notice.value = t(
    "Ajusta estas opciones y guarda para aplicarlas.",
    "Adjust these settings and save to apply.",
  );
}
const pending = computed(() =>
  b.value.donations.filter(
    (d) => d.status === "offered" || d.status === "approved",
  ),
);
const openList = ref(true),
  search = ref(""),
  notice = ref("");
const active = ref("");
const current = computed(() =>
  b.value.donations.find((d) => d.id === active.value),
);
const filtered = computed(() =>
  (openList.value ? pending.value : b.value.donations)
    .filter((d) => {
      const ref = d.offer;
      return [
        ref.reference,
        ref.code,
        items.value.get(ref.item)?.name,
        locations.value.get(ref.hub)?.name,
        countries[ref.origin],
      ]
        .join(" ")
        .toLowerCase()
        .includes(search.value.trim().toLowerCase());
    })
    .reverse(),
);
watch(
  filtered,
  (list) => {
    if (!list.some((d) => d.id === active.value))
      active.value = list[0]?.id ?? "";
  },
  { immediate: true },
);
watch(
  () => JSON.stringify(p.value),
  () => (policy.value = { ...p.value }),
);

const code = ref(""),
  reference = ref(""),
  expires = ref(""),
  food = ref(false);
const origin = ref("");
const item = ref(""),
  hub = ref(""),
  qty = ref(1);
const source = ref<Donation["offer"]["source"]>("community");
const product = computed(() => items.value.get(item.value));
const local = (hub: string) =>
  cities[locations.value.get(hub)?.place ?? 0]?.country ?? "";
const needsExpiry = computed(() =>
  Boolean(product.value?.cold || food.value || p.value.expiry),
);
watch(
  hubs,
  (rows) => {
    if (!hub.value) hub.value = rows[0]?.id ?? "";
  },
  { immediate: true },
);
watch(hub, (value) => (origin.value = local(value)), { immediate: true });
watch(
  items,
  (items) => {
    if (!item.value) item.value = items.keys().next().value ?? "";
  },
  { immediate: true },
);
const gap = computed(() => shortage(b.value, item.value, "", today.value));
const blocked = computed(() => p.value.requested && !gap.value);
const duplicate = computed(() =>
  b.value.donations.some(
    (d) =>
      d.offer.reference.toLowerCase() === reference.value.trim().toLowerCase(),
  ),
);
const verified = ref(false),
  temperature = ref(false),
  clearance = ref("");
const approved = ref(0),
  received = ref(0),
  partialReason = ref<DonationReason | "">(""),
  reason = ref<DonationReason | "">("");
const allowed = computed(() => {
  const d = current.value;
  if (!d) return 0;
  const max = d.review?.qty ?? d.offer.qty;
  return p.value.requested
    ? Math.min(max, shortage(b.value, d.offer.item, d.id, today.value))
    : max;
});
const overdue = computed(() =>
  Boolean(
    current.value?.offer.expires &&
    current.value.offer.expires < calendar.value,
  ),
);
const abroad = computed(
  () =>
    current.value &&
    current.value.offer.origin !== local(current.value.offer.hub),
);
const otherReviewer = computed(
  () => p.value.independent && current.value?.author === user.value?.id,
);
const selected = computed(() =>
  items.value.get(current.value?.offer.item ?? ""),
);
const remaining = computed(() => current.value?.review?.qty ?? 0);
const operator = (id: string) =>
  props.detail.crew.find((u) => u.id === id)?.username ??
  (id === user.value?.id
    ? user.value.username
    : t("Consultar Actividad", "See Activity"));
watch(
  [active, () => current.value?.status],
  () => {
    verified.value = false;
    temperature.value = false;
    reading.value = { logger: "", value: "" };
    clearance.value = "";
    approved.value = allowed.value;
    received.value = allowed.value;
    reason.value = "";
    partialReason.value = "";
  },
  { immediate: true },
);
async function updatePolicy() {
  const next = policy.value.tracked ? { ...policy.value } : defaults();
  if (
    p.value.tracked &&
    !next.tracked &&
    !window.confirm(
      t(
        "¿Permitir entradas directas y quitar las reglas opcionales?",
        "Allow direct intake and clear optional rules?",
      ),
    )
  )
    return;
  notice.value = "";
  if (await props.change({ type: "policy", policy: next }))
    notice.value = t(
      "Política guardada para esta operación.",
      "Policy saved for this operation.",
    );
}
async function send() {
  const ref = reference.value.trim();
  notice.value = "";
  if (
    await props.change({
      type: "offer",
      offer: {
        reference: ref,
        source: source.value,
        hub: hub.value,
        item: item.value,
        origin: origin.value,
        code: code.value.trim(),
        expires: expires.value || null,
        food: food.value,
        qty: qty.value,
      },
    })
  ) {
    active.value =
      b.value.donations.find((d) => d.offer.reference === ref)?.id ?? "";
    openList.value = true;
    search.value = "";
    reference.value = "";
    code.value = "";
    qty.value = 1;
    expires.value = "";
    food.value = false;
    notice.value = t(
      "Oferta registrada. Falta revisión y recepción.",
      "Offer submitted. Review and receipt are pending.",
    );
  }
}
async function decide(action: "approve" | "intake" | "reject") {
  const id = active.value;
  if (!id) return;
  if (
    action === "reject" &&
    !window.confirm(
      t(
        "¿Cerrar esta oferta sin añadir existencias?",
        "Close this offer without adding stock?",
      ),
    )
  )
    return;
  notice.value = "";
  const data =
    action === "approve"
      ? {
          review: {
            id,
            qty: approved.value,
            clearance: clearance.value.trim(),
          },
        }
      : action === "reject"
        ? { id, reason: reason.value }
        : {
            receipt: {
              id,
              qty: received.value,
              inspected: verified.value,
              temperature_ok: temperature.value,
              ...(selected.value?.cold ? { inspection: inspection() } : {}),
              reason:
                received.value < remaining.value ? partialReason.value : null,
            },
          };
  if (await props.change({ type: action, ...data })) {
    notice.value =
      action === "approve"
        ? t(
            "Oferta aprobada. Inspecciona al recibir.",
            "Approved. Inspect on arrival.",
          )
        : action === "intake"
          ? t(
              "Recepción cerrada. El lote se sumó al inventario.",
              "Receipt closed. The lot was added to stock.",
            )
          : t(
              "Oferta cerrada sin modificar existencias.",
              "Offer closed. Stock unchanged.",
            );
  }
}
</script>
<template>
  <div class="stack donations">
    <details class="panel rules">
      <summary>
        <Settings2 /><span
          >{{ t("Política de donaciones", "Donation policy") }} ·
          {{
            p.tracked
              ? t("Supervisada", "Supervised")
              : t("Flexible", "Flexible")
          }}</span
        ><ChevronDown />
      </summary>
      <form class="block" @submit.prevent="updatePolicy">
        <p>
          {{
            t(
              "Cada oferta requiere revisión e inspección. El modo supervisado bloquea el ingreso directo en Suministros. Cambia las reglas cuando no haya ofertas abiertas.",
              "Each offer requires review and inspection. Supervision blocks direct stock entry under Supplies. Edit rules when all offers are closed.",
            )
          }}
        </p>
        <fieldset :disabled="!manager || busy || pending.length > 0">
          <div class="presets">
            <b>{{ t("Usar una plantilla", "Start from a template") }}</b>
            <button
              type="button"
              class="secondary"
              data-profile="domestic"
              @click="preset('domestic')"
            >
              {{ t("Red nacional", "Domestic network") }}
            </button>
            <button
              type="button"
              class="secondary"
              data-profile="cross"
              @click="preset('cross')"
            >
              {{ t("Ayuda internacional", "International relief") }}
            </button>
            <button
              type="button"
              class="secondary"
              data-profile="dated"
              @click="preset('dated')"
            >
              {{ t("Lotes con fecha · 30 días", "Dated lots · 30 days") }}
            </button>
          </div>
          <small
            >{{
              t(
                "Valores editables. El plazo es un ejemplo de logística. Las condiciones legales y sanitarias varían según el país y el producto.",
                "Editable defaults. The shelf life is a planning example. Legal and health requirements vary by country and product.",
              )
            }}
            <a
              href="https://github.com/fmarchena/aidflow/blob/main/docs/marco-donaciones.md"
              target="_blank"
              rel="noopener noreferrer"
              >{{
                t("Consultar guía por país", "See country guide in Spanish")
              }}
              ↗</a
            ></small
          >
          <label class="ice"
            ><input type="checkbox" v-model="policy.tracked" name="tracked" />{{
              t("Exigir ingreso supervisado", "Require supervised intake")
            }}</label
          >
          <template v-if="policy.tracked">
            <label class="ice"
              ><input
                type="checkbox"
                v-model="policy.requested"
                name="requested"
              />{{
                t(
                  "Limitar a la demanda neta de la red",
                  "Limit to net network demand",
                )
              }}</label
            >
            <label class="ice"
              ><input
                type="checkbox"
                v-model="policy.independent"
                name="independent"
              />{{
                t(
                  "Aprobación por otra persona de dirección o administración",
                  "Approval by another manager or administrator",
                )
              }}</label
            >
            <label class="ice"
              ><input
                type="checkbox"
                v-model="policy.local_only"
                name="local-only"
              />{{
                t(
                  "Solo donaciones del país del centro",
                  "Domestic donations only",
                )
              }}</label
            >
            <label class="ice"
              ><input
                type="checkbox"
                v-model="policy.expiry"
                name="all-dated"
              />{{
                t(
                  "Exigir fecha de caducidad en todos los lotes",
                  "Require expiry on every lot",
                )
              }}</label
            >
            <label
              >{{
                t(
                  "Días de vigencia mínimos al recibir lotes con fecha",
                  "Minimum remaining days on dated lots at receipt",
                )
              }}<input
                name="min-days"
                type="number"
                min="0"
                max="3650"
                v-model.number="policy.min_days"
                required
            /></label>
          </template>
          <p>
            {{
              t(
                "Estas reglas son internas. Valida las condiciones sanitarias y aduaneras con las autoridades del destino.",
                "Internal controls only. Confirm health and customs requirements with the receiving authorities.",
              )
            }}
          </p>
          <button v-if="manager" class="primary">
            <BadgeCheck />{{ t("Guardar política", "Save policy") }}
          </button>
        </fieldset>
      </form>
    </details>
    <p v-if="notice" class="success" role="status">{{ notice }}</p>
    <div class="field-columns equal">
      <article class="panel block" v-if="canOffer">
        <h2>
          <HandHeart />{{ t("Nueva oferta en especie", "New in-kind offer") }}
        </h2>
        <p v-if="!product || !hubs.length">
          {{
            t(
              "Registra un centro en Red y un insumo en Suministros para empezar.",
              "Start with a hub in Network and a product under Supplies.",
            )
          }}
        </p>
        <form v-else class="stack offer-form" @submit.prevent="send">
          <p>
            {{
              t(
                "Una oferta corresponde a un lote. Usa una referencia interna única sin nombres, teléfonos ni información personal.",
                "Record each lot separately. Use unique internal references without names, phone numbers or personal information.",
              )
            }}
          </p>
          <div class="pick">
            <label
              >{{ t("Referencia", "Reference")
              }}<input
                v-model.trim="reference"
                name="gift-reference"
                maxlength="36"
                placeholder="DON-001"
                required
            /></label>
            <label
              >{{ t("Procedencia", "Donor group")
              }}<select v-model="source" name="gift-source">
                <option v-for="(name, id) in categories" :value="id" :key="id">
                  {{ name }}
                </option>
              </select></label
            >
          </div>
          <p v-if="duplicate" class="error">
            {{ t("Referencia ya utilizada.", "Reference already used.") }}
          </p>
          <label
            >{{ t("Centro receptor", "Receiving hub")
            }}<select name="gift-hub" required v-model="hub">
              <option v-for="h in hubs" :key="h.id" :value="h.id">
                {{ h.name }} · {{ countries[local(h.id)] }}
              </option>
            </select></label
          >
          <label
            >{{
              t(
                "País o territorio de origen",
                "Country or territory of origin",
              )
            }}<select name="gift-origin" required v-model="origin">
              <option v-for="(name, key) in countries" :key="key" :value="key">
                {{ name }}
              </option>
            </select></label
          >
          <p v-if="origin !== local(hub)" :class="{ error: p.local_only }">
            {{
              p.local_only
                ? t(
                    "Solo se aceptan aportes locales.",
                    "Domestic donations only.",
                  )
                : t(
                    "Para aprobar la importación se necesita una referencia de control documental.",
                    "An import clearance reference is required for approval.",
                  )
            }}
          </p>
          <label
            >{{ t("Insumo", "Supply")
            }}<select v-model="item" name="gift-item" required>
              <option v-for="i in b.items" :value="i.id" :key="i.id">
                {{ i.name }} · {{ i.unit }}
              </option>
            </select></label
          >
          <div class="net">
            <strong
              >{{ gap }} {{ product.unit }} ·
              {{ t("Por conseguir", "Still needed") }}</strong
            >
            <p>
              {{
                t(
                  "Descuenta lo recibido, lo disponible en todos los centros, los viajes abiertos y las ofertas aprobadas.",
                  "Accounts for items received, available stock at every hub, open shipments and approved offers.",
                )
              }}
            </p>
            <p v-if="blocked" class="error">
              {{
                t(
                  "La política exige una necesidad sin cubrir.",
                  "Policy requires unmet demand.",
                )
              }}
            </p>
          </div>
          <div class="pick">
            <label
              >{{ t("Lote", "Lot")
              }}<input
                v-model.trim="code"
                name="gift-lot"
                maxlength="36"
                required
            /></label>
            <label
              >{{ t("Cantidad", "Quantity") }} · {{ product.unit
              }}<input
                type="number"
                name="gift-qty"
                v-model.number="qty"
                required
                min="1"
                max="1000000"
            /></label>
          </div>
          <label class="ice"
            ><input type="checkbox" v-model="food" name="gift-food" />{{
              t("Es un alimento", "Food product")
            }}</label
          >
          <label
            >{{ t("Caducidad", "Expiration") }} ·
            {{
              needsExpiry
                ? t("Obligatoria", "Required")
                : t("Si aplica", "If applicable")
            }}
            <input
              type="date"
              name="gift-expires"
              :min="calendar"
              :required="needsExpiry"
              v-model="expires"
          /></label>
          <p v-if="product.cold">
            <Snowflake />{{
              t(
                "Se verificará la cadena de frío al recibir.",
                "Cold chain verification required at receipt.",
              )
            }}
          </p>
          <button
            class="primary"
            :disabled="
              busy ||
              duplicate ||
              blocked ||
              (p.local_only && origin !== local(hub))
            "
          >
            <HandHeart />{{ t("Registrar oferta", "Submit offer") }}
          </button>
        </form>
      </article>
      <article class="panel block queue" :class="{ full: !canOffer }">
        <h2>
          <Inbox />{{ t("Por gestionar", "Open offers") }} ·
          {{ pending.length }}
        </h2>
        <div class="pick">
          <label
            ><Search />{{ t("Buscar", "Search")
            }}<input
              type="search"
              v-model="search"
              :placeholder="
                t('Lote, referencia, centro…', 'Lot, reference, hub…')
              "
          /></label>
          <label
            >{{ t("Mostrar", "Show")
            }}<select v-model="openList" name="gift-filter">
              <option :value="true">{{ t("Abiertas", "Open") }}</option>
              <option :value="false">
                {{ t("Todas", "All") }} ({{ b.donations.length }})
              </option>
            </select></label
          >
        </div>
        <div v-if="filtered.length" class="choices">
          <button
            class="entry7"
            v-for="d in filtered"
            :key="d.id"
            :aria-pressed="active === d.id"
            @click="active = d.id"
          >
            <span
              ><b
                >{{ d.offer.reference }} ·
                {{ items.get(d.offer.item)?.name }}</b
              ><small
                >{{ locations.get(d.offer.hub)?.name }} · {{ d.offer.qty }}
                {{ items.get(d.offer.item)?.unit }}</small
              ></span
            >
            <strong>{{ states[d.status] }}</strong>
          </button>
        </div>
        <p v-else>
          {{ t("Sin ofertas en esta vista.", "No matching offers.") }}
        </p>
        <template v-if="current && selected">
          <div class="record">
            <h3>
              {{ current.offer.reference }} ·
              {{ countries[current.offer.origin] }}
            </h3>
            <p>
              {{ categories[current.offer.source] }} ·
              {{ current.offered_on }} · {{ operator(current.author) }}
            </p>
            <p>
              {{ locations.get(current.offer.hub)?.name }} ·
              {{ current.offer.qty }} {{ selected.unit }} · {{ selected.name }}
            </p>
            <p>
              {{ t("Lote", "Lot") }} {{ current.offer.code }} ·
              {{ current.offer.expires ?? t("Sin caducidad", "No expiration") }}
              {{ current.offer.food ? t("· Alimento", "· Food") : "" }}
              {{ selected.cold ? t("· Frío", "· Cold") : "" }}
            </p>
            <p v-if="current.review">
              {{ t("Aprobado", "Approved") }} · {{ current.review.qty }}
              {{ selected.unit }} · {{ operator(current.approved_by!) }}
            </p>
            <p v-if="current.review?.clearance">
              <FileCheck2 /> {{ current.review.clearance }}
            </p>
            <p v-if="current.closed_on">
              {{ current.closed_on }} · {{ operator(current.resolved_by!) }}
            </p>
            <p v-if="current.rejection">{{ reasons[current.rejection] }}</p>
            <p v-if="current.receipt">
              {{ t("Ingresado", "Received") }} · {{ current.receipt.qty }}
              {{ selected.unit }}
              <template v-if="current.receipt.reason">
                · {{ remaining - current.receipt.qty }}
                {{ t("sin ingresar", "not booked") }} ·
                {{ reasons[current.receipt.reason] }}</template
              >
            </p>
          </div>
          <template
            v-if="canOffer && ['offered', 'approved'].includes(current.status)"
          >
            <p v-if="overdue || !allowed" class="error">
              {{
                overdue
                  ? t(
                      "Vigencia insuficiente. Verifica la oferta o recházala.",
                      "Insufficient shelf life. Review or decline this offer.",
                    )
                  : t(
                      "Ya no hay demanda por cubrir.",
                      "No unmet demand remains.",
                    )
              }}
            </p>
            <template v-else-if="current.status === 'offered'">
              <p v-if="!manager || otherReviewer">
                {{
                  t(
                    "Se necesita la aprobación de otra persona de dirección o administración.",
                    "Approval from another manager or administrator required.",
                  )
                }}
              </p>
              <form
                v-else
                class="stack review-form"
                @submit.prevent="decide('approve')"
              >
                <label
                  >{{ t("Cantidad a aprobar", "Quantity to approve") }} ·
                  {{ t("Máx.", "Max.") }} {{ allowed }} {{ selected.unit
                  }}<input
                    name="gift-approved"
                    type="number"
                    v-model.number="approved"
                    required
                    min="1"
                    :max="allowed"
                /></label>
                <label v-if="abroad"
                  ><FileCheck2 />
                  {{
                    t(
                      "Referencia del expediente verificado",
                      "Verified case reference",
                    )
                  }}<input
                    name="gift-clearance"
                    required
                    v-model.trim="clearance"
                    maxlength="48"
                /></label>
                <p v-if="abroad">
                  {{
                    t(
                      "Verifica la aceptación del destinatario y los permisos aplicables antes de aprobar. Usa solo el código interno del expediente.",
                      "Confirm recipient acceptance and applicable permits before approval. Enter the internal case code only.",
                    )
                  }}
                </p>
                <button class="primary" :disabled="busy">
                  <ClipboardCheck />{{ t("Aprobar oferta", "Approve offer") }}
                </button>
              </form>
            </template>
            <form
              class="stack receipt-form"
              v-else
              @submit.prevent="decide('intake')"
            >
              <label
                >{{ t("Cantidad aceptada", "Accepted quantity") }} ·
                {{ t("Máx.", "Max.") }} {{ allowed }} {{ selected.unit
                }}<input
                  name="gift-received"
                  type="number"
                  v-model.number="received"
                  required
                  min="1"
                  :max="allowed"
              /></label>
              <label class="ice"
                ><input
                  name="gift-inspected"
                  type="checkbox"
                  required
                  v-model="verified"
                />{{
                  t(
                    "Verifiqué lote, etiqueta, integridad y vigencia.",
                    "I checked lot, label, condition and shelf life.",
                  )
                }}</label
              >
              <ColdIntake
                v-if="selected.cold"
                :t
                :b
                :hub="current.offer.hub"
                :item="current.offer.item"
                v-model="reading"
                @configure="$emit('configure')"
              /><label class="ice" v-if="selected.cold"
                ><input
                  name="gift-cold"
                  :disabled="reading.value === ''"
                  type="checkbox"
                  required
                  v-model="temperature"
                /><Snowflake />{{
                  t(
                    "Verifiqué la cadena de frío.",
                    "I verified the cold chain.",
                  )
                }}</label
              >
              <template v-if="received < remaining"
                ><label
                  >{{ t("Motivo de la diferencia", "Reason for discrepancy") }}
                  <select name="gift-reason" required v-model="partialReason">
                    <option value="" disabled>
                      {{ t("Elige el motivo", "Select reason") }}
                    </option>
                    <option v-for="(name, id) in reasons" :value="id" :key="id">
                      {{ name }}
                    </option>
                  </select></label
                >
                <p>
                  {{
                    t(
                      "Esta recepción cierra el lote. Solo se suman las unidades aceptadas.",
                      "This receipt closes the lot. Only accepted units are booked.",
                    )
                  }}
                </p></template
              >
              <button class="primary" :disabled="busy">
                <PackageCheck />{{
                  t("Recibir en inventario", "Add to inventory")
                }}
              </button>
            </form>
            <details>
              <summary>
                <CircleX />{{ t("Rechazar oferta", "Decline offer")
                }}<ChevronDown />
              </summary>
              <form class="stack decline" @submit.prevent="decide('reject')">
                <label
                  >{{ t("Motivo", "Reason") }}
                  <select required v-model="reason" name="gift-reject">
                    <option value="" disabled>
                      {{ t("Elige el motivo", "Select reason") }}
                    </option>
                    <option v-for="(name, id) in reasons" :value="id" :key="id">
                      {{ name }}
                    </option>
                  </select></label
                >
                <button class="secondary" :disabled="busy">
                  {{ t("Confirmar rechazo", "Confirm rejection") }}
                </button>
              </form>
            </details>
          </template>
        </template>
      </article>
    </div>
  </div>
</template>
<style scoped>
.presets {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.presets button {
  min-height: 42px;
  font-size: 13px;
}
.rules fieldset small {
  line-height: 1.5;
  font-size: 13px;
}
.rules fieldset a {
  display: inline;
  color: var(--dark);
  text-decoration: underline;
}
summary {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--teal);
  font-weight: 700;
  list-style: none;
  cursor: pointer;
  min-height: 42px;
}
summary::-webkit-details-marker {
  display: none;
}
.rules summary {
  padding: 16px;
}
summary svg:last-child {
  margin-left: auto;
}
details[open] summary svg:last-child {
  transform: rotate(180deg);
}
fieldset {
  min-width: 0;
  border: 0;
  padding: 0;
  margin: 0;
  display: grid;
  gap: 14px;
  justify-items: start;
}
fieldset:disabled {
  opacity: 0.75;
}
.ice {
  display: grid;
  grid-template-columns: auto 1fr;
  gap: 10px;
  align-items: center;
  line-height: 1.5;
}
.field .donations .ice {
  flex-wrap: nowrap;
}
.choices {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 4px;
  max-height: 240px;
  overflow: auto;
}
.full {
  grid-column: 1/-1;
}
.choices strong {
  color: var(--dark);
  font-size: 12px;
}
.record,
.net,
.success {
  padding: 12px;
  border-radius: 12px;
  background: #edf7f3;
  color: var(--dark);
  font-size: 14px;
}
.record {
  display: grid;
  gap: 5px;
}
.record h3 {
  font-size: 15px;
}
.net p {
  margin-top: 4px;
}
.field .block .error,
.queue summary {
  color: #923814;
}
</style>
