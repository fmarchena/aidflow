<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, nextTick } from "vue";
import {
  ArrowLeft,
  ArrowRight,
  Boxes,
  ChevronRight,
  CircleAlert,
  FlaskConical,
  Globe2,
  HandHeart,
  HeartHandshake,
  LockKeyhole,
  MapPin,
  PackageOpen,
  RefreshCw,
  Search,
  Snowflake,
  TicketCheck,
  UsersRound,
  X,
} from "lucide-vue-next";
import { community, skillName, type Listing, type Help } from "./community";
import { cities, countries } from "./transport";
import type { T } from "./scenario";
import CommunityMap from "./CommunityMap.vue";
import CommunityOffer from "./CommunityOffer.vue";
import CommunityTracker from "./CommunityTracker.vue";
import { panamaToday } from "./field";

const props = defineProps<{ t: T; en: boolean }>();
const { t } = props;
defineEmits<{ language: [] }>();
const fetching = ref(false),
  failed = ref(false),
  updated = ref<Date>();
const requests = ref<Listing[]>([]);
const demo = ref(false);
const sample = computed<Listing[]>(() => {
  const until = new Date(Date.parse(panamaToday()) + 7 * 86400000)
    .toISOString()
    .slice(0, 10);
  const entry = {
    origin: 1159150667,
    until,
    urgent: false,
    goods: null,
    skill: null,
    seats: 0,
  };
  const conditions = {
    dated: false,
    min_days: 0,
    local_only: true,
    cold: false,
  };
  return [
    {
      ...entry,
      id: "water",
      place: 1159146487,
      urgent: true,
      goods: {
        ...conditions,
        name: t("Agua potable", "Drinking water"),
        unit: "L",
        qty: 120,
      },
    },
    { ...entry, id: "drivers", place: 1159136879, skill: "driver", seats: 3 },
    { ...entry, id: "care", place: 1159149505, skill: "first_aid", seats: 2 },
    {
      ...entry,
      id: "food",
      place: 1159150849,
      goods: {
        ...conditions,
        local_only: false,
        dated: true,
        min_days: 30,
        name: t("Alimentos enlatados", "Canned food"),
        unit: t("latas", "cans"),
        qty: 80,
      },
    },
    {
      ...entry,
      id: "packing",
      place: 1159146487,
      skill: "warehouse",
      seats: 4,
    },
  ];
});
const data = computed(() => (demo.value ? sample.value : requests.value));
const dialog = ref<HTMLDialogElement>();
const panel = ref<"offer" | "track">();
const current = ref<Listing>();
const created = ref("");
const example = ref<Help>();
const locked = ref(false);
const search = ref(""),
  kind = ref("all"),
  country = ref("");
const selected = ref<number[]>([]);
const choices = computed(() =>
  [...new Set(data.value.map((r) => cities[r.place].country))].sort((a, b) =>
    countries[a].localeCompare(countries[b]),
  ),
);
const label = (r: Listing) =>
  r.goods?.name || (r.skill ? skillName(r.skill, t) : "");
const fold = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .trim();
const subset = computed(() => {
  const q = fold(search.value);
  return data.value
    .filter((r) => {
      const city = cities[r.place];
      return (
        (!country.value || country.value === city.country) &&
        (kind.value === "all" ||
          (kind.value === "goods" && r.goods) ||
          (kind.value === "people" && r.skill) ||
          (kind.value === "urgent" && r.urgent)) &&
        (!q ||
          fold(
            [
              city.name,
              countries[city.country],
              label(r),
              cities[r.origin].name,
            ].join(" "),
          ).includes(q))
      );
    })
    .sort(
      (a, b) =>
        Number(b.urgent) - Number(a.urgent) || a.until.localeCompare(b.until),
    );
});
const results = computed(() =>
  selected.value.length
    ? subset.value.filter((r) => selected.value.includes(r.place))
    : subset.value,
);
const locale = computed(() => (props.en ? "en-US" : "es-PA"));
const deadline = (s: string) =>
  new Date(s + "T12:00:00Z").toLocaleDateString(locale.value, {
    day: "numeric",
    month: "short",
    year: "numeric",
    timeZone: "America/Panama",
  });
const location = (id: number) =>
  cities[id].name + " · " + countries[cities[id].country];
const board = ref<HTMLElement>();
const list = ref<HTMLElement>();
watch([search, country, kind], () => (selected.value = []));
watch([search, country, kind, selected], () => {
  if (list.value) list.value.scrollTop = 0;
});
function reset() {
  search.value = "";
  kind.value = "all";
  country.value = "";
  selected.value = [];
}
async function load() {
  if (fetching.value || demo.value) return;
  fetching.value = true;
  try {
    const rows = await community<Listing[]>("map");
    // A single call can publish both a supply and a service. Show each as a separate action.
    requests.value = rows.flatMap<Listing>((r) =>
      !cities[r.place] || !cities[r.origin]
        ? []
        : [
            ...(r.goods && r.goods.qty > 0
              ? [{ ...r, skill: null, seats: 0 }]
              : []),
            ...(r.skill && r.seats > 0 ? [{ ...r, goods: null }] : []),
          ],
    );
    updated.value = new Date();
    failed.value = false;
    if (!requests.value.length) reset();
    else {
      if (country.value && !choices.value.includes(country.value))
        country.value = "";
      if (selected.value.length && !results.value.length) selected.value = [];
    }
  } catch {
    failed.value = true;
    requests.value = [];
    updated.value = undefined;
    reset();
  } finally {
    fetching.value = false;
  }
}
function toggle() {
  reset();
  demo.value = !demo.value;
  if (!demo.value) void load();
}
function refresh() {
  if (!document.hidden && !panel.value && !demo.value) void load();
}
let timer: number;
onMounted(() => {
  void load();
  timer = window.setInterval(refresh, 90000);
  document.addEventListener("visibilitychange", refresh);
});
onUnmounted(() => {
  window.clearInterval(timer);
  document.removeEventListener("visibilitychange", refresh);
});
function open(next: "offer" | "track", request?: Listing) {
  current.value = request;
  panel.value = next;
  nextTick(() => dialog.value?.showModal());
}
function close() {
  const refreshMap = !demo.value && panel.value === "track";
  panel.value = undefined;
  current.value = undefined;
  created.value = "";
  example.value = undefined;
  if (refreshMap) void load();
}
function receipt(code: string, preview?: Help) {
  created.value = code;
  example.value = preview;
  panel.value = "track";
  nextTick(() => {
    if (dialog.value) {
      dialog.value.scrollTop = 0;
      dialog.value.querySelector("h2")?.focus();
    }
  });
}
function pick(ids: number[]) {
  selected.value = ids;
  if (results.value.length === 1) {
    open("offer", results.value[0]);
    return;
  }
  nextTick(() => {
    board.value?.focus({ preventScroll: true });
    board.value?.scrollIntoView({
      block: matchMedia("(max-width:800px)").matches ? "start" : "nearest",
    });
  });
}
</script>
<template>
  <div class="community">
    <header>
      <div class="wrap toolbar">
        <a
          href="#"
          class="brand"
          :title="t('Volver al simulador', 'Back to simulator')"
          ><img src="/mark.svg" alt="" />AidFlow</a
        >
        <a href="#" class="home"
          ><ArrowLeft />{{ t("Simulador", "Simulator") }}</a
        >
        <a href="#campo"><LockKeyhole />{{ t("Campo", "Field") }}</a>
        <button
          type="button"
          @click="$emit('language')"
          :aria-label="t('Cambiar a inglés', 'Switch to Spanish')"
        >
          <Globe2 />{{ t("EN", "ES") }}
        </button>
      </div>
    </header>
    <main class="wrap">
      <div class="headline">
        <div>
          <h1>{{ t("Mapa de ayuda", "Community aid map") }}</h1>
          <p>
            {{
              t(
                "Encuentra dónde donar suministros o aportar tu tiempo.",
                "Find where to donate supplies or volunteer your time.",
              )
            }}
          </p>
        </div>
        <div class="actions">
          <button
            class="secondary"
            data-action="tracking"
            @click="open('track')"
          >
            <TicketCheck />{{ t("Seguimiento", "Track my offer") }}
          </button>
          <button
            class="primary"
            data-action="volunteer"
            @click="open('offer')"
          >
            <HandHeart />{{ t("Ofrecer mis servicios", "Volunteer") }}
          </button>
        </div>
      </div>
      <div v-if="demo" class="ribbon" role="status">
        <FlaskConical /><span>{{
          t(
            "Ejemplo con datos ficticios. No se enviarán ofertas.",
            "Example with fictional data. No offers will be sent.",
          )
        }}</span
        ><button data-action="leave-demo" @click="toggle">
          <X />{{ t("Salir del ejemplo", "Exit example") }}
        </button>
      </div>
      <section
        class="panel public-board"
        :aria-label="t('Solicitudes públicas', 'Public requests')"
      >
        <div v-if="data.length" class="filters">
          <label class="query"
            ><Search /><input
              type="search"
              name="call-search"
              :aria-label="
                t(
                  'Buscar ciudad, insumo o servicio',
                  'Search for a city, supply or service',
                )
              "
              :placeholder="
                t('Ciudad, insumo o servicio', 'City, item or service')
              "
              v-model="search"
          /></label>
          <select
            v-model="country"
            name="call-country"
            :aria-label="t('País del destino', 'Destination country')"
          >
            <option value="">
              {{ t("Todos los países", "All countries") }}
            </option>
            <option v-for="iso in choices" :key="iso" :value="iso">
              {{ countries[iso] }}
            </option>
          </select>
          <select
            v-model="kind"
            name="call-kind"
            :aria-label="t('Tipo de solicitud', 'Request type')"
          >
            <option value="all">
              {{ t("Todas las solicitudes", "All requests") }}
            </option>
            <option value="goods">{{ t("Donaciones", "Donations") }}</option>
            <option value="people">
              {{ t("Voluntariado", "Volunteering") }}
            </option>
            <option value="urgent">{{ t("Urgentes", "Urgent") }}</option>
          </select>
        </div>
        <div class="split">
          <CommunityMap
            :requests="subset"
            :selected="selected"
            :t="t"
            @pick="pick"
          />
          <section
            class="right"
            ref="board"
            tabindex="-1"
            :aria-label="t('Lista de solicitudes', 'List of requests')"
          >
            <template v-if="data.length">
              <div class="results-head">
                <h2 aria-live="polite">
                  {{ t("Solicitudes", "Requests") }} · {{ results.length }}
                </h2>
                <button
                  class="text"
                  v-if="selected.length"
                  @click="selected = []"
                >
                  {{ t("Ver todas", "Show all") }}<X />
                </button>
              </div>
              <div v-if="results.length" class="results" ref="list">
                <button
                  v-for="r in results"
                  :key="r.id + (r.goods ? 'gift' : 'volunteer')"
                  :class="['call-row', r.goods ? 'gift' : 'volunteer']"
                  @click="open('offer', r)"
                >
                  <span class="place"
                    ><MapPin />{{ location(r.place)
                    }}<b v-if="r.urgent">{{ t("Urgente", "Urgent") }}</b></span
                  >
                  <span class="item"
                    ><Boxes v-if="r.goods" /><UsersRound v-else />{{ label(r)
                    }}<Snowflake
                      v-if="r.goods?.cold"
                      :aria-label="t('Requiere frío', 'Refrigerated')"
                  /></span>
                  <span class="remaining"
                    >{{
                      r.goods
                        ? r.goods.qty.toLocaleString(locale) +
                          " " +
                          r.goods.unit
                        : r.seats +
                          " " +
                          (r.seats === 1
                            ? t("plaza", "opening")
                            : t("plazas", "openings"))
                    }}
                    · {{ t("Hasta el", "Until") }} {{ deadline(r.until) }}</span
                  >
                  <span class="cta"
                    >{{
                      r.goods
                        ? t("Ofrecer donación", "Offer a donation")
                        : t("Ofrecer servicio", "Volunteer")
                    }}<ChevronRight
                  /></span>
                </button>
              </div>
              <div v-else class="blank">
                <Search />
                <h2>{{ t("Sin coincidencias", "No matches") }}</h2>
                <p>
                  {{
                    t(
                      "Prueba otra ciudad o cambia el tipo de solicitud.",
                      "Try another city or request type.",
                    )
                  }}
                </p>
                <button class="secondary" @click="reset">
                  {{ t("Quitar filtros", "Clear filters") }}
                </button>
              </div>
            </template>
            <div v-else-if="fetching" class="blank" role="status">
              <RefreshCw class="spin" />{{
                t("Consultando solicitudes…", "Checking requests…")
              }}
            </div>
            <div v-else class="blank" aria-live="polite">
              <CircleAlert v-if="failed" /><HeartHandshake v-else />
              <h2>
                {{
                  failed
                    ? t(
                        "No se pudo actualizar el mapa",
                        "Could not update the map",
                      )
                    : t(
                        "Aún no hay solicitudes publicadas",
                        "No requests published yet",
                      )
                }}
              </h2>
              <p>
                {{
                  failed
                    ? t(
                        "Comprueba tu conexión y vuelve a intentarlo.",
                        "Check your connection and try again.",
                      )
                    : t(
                        "Puedes registrarte como voluntario desde ahora. El equipo revisará tu disponibilidad para las próximas solicitudes.",
                        "Volunteer now. The team will review your availability for upcoming requests.",
                      )
                }}
              </p>
              <button v-if="failed" class="primary" @click="load">
                <RefreshCw />{{ t("Reintentar", "Try again") }}
              </button>
              <button class="secondary" data-action="demo" @click="toggle">
                <FlaskConical />{{ t("Explorar ejemplo", "Explore example")
                }}<ArrowRight />
              </button>
            </div>
          </section>
        </div>
        <div class="foot" v-if="!demo">
          <span v-if="updated"
            >{{ t("Actualizado a las", "Updated at") }}
            {{
              updated.toLocaleTimeString(locale, {
                hour: "2-digit",
                minute: "2-digit",
              })
            }}</span
          >
          <span v-else>{{ t("Solicitudes públicas", "Public requests") }}</span>
          <button class="text" :disabled="fetching" @click="load">
            <RefreshCw :class="{ spin: fetching }" />{{
              t("Actualizar", "Refresh")
            }}
          </button>
        </div>
      </section>
      <p class="privacy">
        <LockKeyhole />{{
          t(
            "Guarda el código privado que recibirás al enviar tu oferta. Lo necesitarás para consultar su estado.",
            "Save your private code after submitting an offer. You will need it to check your status.",
          )
        }}
      </p>
    </main>
    <dialog
      ref="dialog"
      @cancel="locked && $event.preventDefault()"
      @close="close"
      aria-labelledby="public-title"
    >
      <div v-if="panel" class="dialog-head">
        <h2 id="public-title" tabindex="-1">
          <TicketCheck v-if="panel === 'track'" /><PackageOpen
            v-else-if="current?.goods"
          /><UsersRound v-else />
          {{
            panel === "track"
              ? t("Seguimiento", "Track my offer")
              : current?.goods
                ? t("Ofrecer donación", "Offer a donation")
                : t("Registro de voluntariado", "Volunteer registration")
          }}
        </h2>
        <button
          type="button"
          class="icon"
          :disabled="locked"
          :aria-label="t('Cerrar', 'Close')"
          @click="dialog?.close()"
        >
          <X />
        </button>
      </div>
      <p class="example-warning" v-if="demo">
        {{
          t(
            "Ejemplo ficticio. No se enviarán datos.",
            "Fictional example. No data will be sent.",
          )
        }}
      </p>
      <CommunityOffer
        v-if="panel === 'offer'"
        :t="t"
        :demo="demo"
        :request="current"
        @lock="locked = $event"
        @sent="receipt"
      />
      <CommunityTracker
        v-else-if="panel === 'track'"
        :t="t"
        :en="en"
        :code="created"
        :demo="demo"
        :preview="example"
        :request="current"
        @lock="locked = $event"
      />
    </dialog>
  </div>
</template>
<style scoped>
.community {
  padding-bottom: 28px;
  line-height: 1.45;
}
.toolbar,
.headline,
.actions,
.results-head,
.filters,
.ribbon,
.foot,
.dialog-head,
.privacy {
  display: flex;
  align-items: center;
  gap: 12px;
}
.toolbar {
  min-height: 69px;
  color: #41555f;
  gap: 22px;
}
.toolbar > a,
.toolbar > button {
  min-height: 42px;
}
.toolbar .home {
  margin-left: auto;
}
.toolbar a:not(.brand):hover,
.toolbar button:hover,
.foot .text:hover {
  color: var(--teal);
  text-decoration: underline;
  text-underline-offset: 4px;
}
.headline {
  justify-content: space-between;
  flex-wrap: wrap;
  margin: 30px 0 22px;
}
.headline p {
  color: #516870;
  font-size: 15px;
  margin-top: 6px;
}
.actions {
  flex-wrap: wrap;
}
.ribbon {
  background: #fff0ce;
  color: #714506;
  border-radius: 11px;
  flex-wrap: wrap;
  padding: 8px 18px;
  margin-bottom: 12px;
  font-weight: 600;
}
.ribbon span {
  flex: 1 1 180px;
}
.ribbon button {
  min-height: 38px;
  font-weight: 700;
  text-decoration: underline;
  text-underline-offset: 3px;
}
.filters {
  padding: 16px;
  display: grid;
  grid-template-columns: 1fr minmax(160px, 22%) minmax(190px, 24%);
  border-bottom: 1px solid var(--line);
}
.filters > * {
  margin: 0;
  min-width: 0;
}
.query {
  position: relative;
}
.query input {
  padding-left: 41px;
  margin: 0;
}
.query svg {
  position: absolute;
  left: 13px;
  top: 50%;
  transform: translateY(-50%);
  color: var(--muted);
}
.split {
  display: grid;
  grid-template-columns: minmax(0, 1.55fr) minmax(350px, 1fr);
}
.right {
  min-width: 0;
  display: flex;
  flex-direction: column;
  border-left: 1px solid var(--line);
}
.right:focus-visible {
  outline: 3px solid #145db3;
  outline-offset: -3px;
}
.results-head,
.foot,
.dialog-head {
  justify-content: space-between;
  padding: 8px 20px;
}
.results-head {
  border-bottom: 1px solid var(--line);
  min-height: 56px;
}
.results {
  max-height: clamp(345px, 34vw, 515px);
  overflow-y: auto;
  overscroll-behavior: contain;
  scrollbar-color: #749d96 white;
  scrollbar-width: thin;
}
.call-row {
  width: 100%;
  display: grid;
  grid-template-columns: 1fr;
  justify-items: start;
  gap: 6px;
  text-align: left;
  padding: 16px 20px;
  line-height: 1.4;
  overflow-wrap: anywhere;
}
.call-row + .call-row {
  border-top: 1px solid var(--line);
}
.call-row:hover,
.call-row:focus-visible {
  background: #edf8f4;
}
.place,
.item,
.cta {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}
.place,
.remaining {
  font-size: 13px;
  color: #465f69;
}
.place b {
  color: #9e321b;
  background: #ffebe2;
  padding: 2px 8px;
  border-radius: 6px;
}
.item {
  font:
    800 18px/1.35 Manrope,
    sans-serif;
  letter-spacing: -0.025em;
}
.item svg,
.cta {
  color: var(--teal);
}
.cta {
  font-weight: 700;
  margin-top: 3px;
}
.blank {
  display: flex;
  flex: 1;
  align-items: flex-start;
  justify-content: center;
  flex-direction: column;
  padding: clamp(18px, 3vw, 48px);
  gap: 15px;
}
.blank h2 {
  font-size: clamp(22px, 2.1vw, 30px);
  line-height: 1.2;
  text-wrap: balance;
}
.blank p {
  line-height: 1.55;
  color: #4d626c;
  font-size: 15px;
}
.blank > svg {
  color: var(--teal);
  width: 34px;
  height: 34px;
}
.foot {
  border-top: 1px solid var(--line);
  color: #536970;
  font-size: 13px;
}
.text {
  min-height: 38px;
}
.privacy {
  color: #52686f;
  margin: 18px 0 0;
  font-size: 13px;
  align-items: flex-start;
  gap: 7px;
}
dialog {
  width: min(555px, 94vw);
  max-height: 90dvh;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
.dialog-head {
  position: sticky;
  top: 0;
  z-index: 2;
  background: white;
  padding: 13px 20px;
  border-bottom: 1px solid var(--line);
}
.dialog-head .icon {
  width: 42px;
  height: 42px;
  flex-shrink: 0;
}
.example-warning {
  color: #754908;
  background: #fff0ce;
  padding: 10px 20px;
  font-weight: 650;
}
@media (prefers-reduced-motion: no-preference) {
  .spin {
    animation: rotate 1.2s linear infinite;
  }
  @keyframes rotate {
    to {
      transform: rotate(360deg);
    }
  }
}
@media (max-width: 800px) {
  .split {
    grid-template-columns: 1fr;
  }
  .right {
    border-left: 0;
    border-top: 1px solid var(--line);
  }
  .results {
    max-height: none;
    overflow: visible;
  }
  .filters {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .query {
    grid-column: 1/-1;
  }
  .blank > svg {
    display: none;
  }
  .blank {
    padding: 20px;
  }
  .headline {
    gap: 18px;
  }
}
@media (max-width: 570px) {
  .toolbar {
    gap: 12px;
    font-size: 13px;
    min-height: 60px;
  }
  .toolbar .home {
    display: none;
  }
  .toolbar a[href="#campo"] {
    margin-left: auto;
  }
  .toolbar .brand {
    font-size: 21px;
    gap: 5px;
  }
  .toolbar .brand img {
    width: 29px;
  }
  .headline {
    margin: 20px 0 16px;
    gap: 14px;
  }
  .headline p {
    font-size: 14px;
  }
  .actions {
    width: 100%;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 8px;
  }
  .actions button,
  .blank button {
    font-size: 13px;
    gap: 5px;
    padding: 0 9px;
  }
  .ribbon {
    padding: 10px 12px;
    gap: 6px;
    font-size: 13px;
  }
  .filters {
    padding: 12px;
    gap: 8px;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
  }
  .filters select {
    padding-inline: 5px;
    font-size: 14px;
  }
  .results-head,
  .call-row,
  .foot,
  .dialog-head {
    padding-inline: 14px;
  }
  .blank {
    gap: 12px;
    padding: 17px;
  }
  .blank p {
    font-size: 14px;
  }
}
@media (max-width: 380px) {
  .toolbar a[href="#campo"] svg {
    display: none;
  }
  .actions .secondary svg {
    display: none;
  }
}
</style>
