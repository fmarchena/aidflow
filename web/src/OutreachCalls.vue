<script setup lang="ts">
import { ref, computed, watch } from "vue";
import {
  Megaphone,
  ChevronDown,
  MapPinned,
  CircleOff,
  Globe2,
  UsersRound,
  PackageOpen,
  Plus,
  ExternalLink,
} from "lucide-vue-next";
import type { T } from "./scenario";
import { cities, countries } from "./transport";
import { demandIndex, shortage, type Detail } from "./field";
import { skills, skillName, type Skill, type Call } from "./community";

const props = defineProps<{
  t: T;
  detail: Detail;
  today: string;
  busy: boolean;
  free: (call: Call) => number;
  apply: (action: Record<string, unknown>, success: string) => Promise<boolean>;
}>();
const { t } = props;
const board = computed(() => props.detail.board);
const nodes = computed(() => new Map(board.value.nodes.map((x) => [x.id, x])));
const items = computed(() => new Map(board.value.items.map((x) => [x.id, x])));
const sites = computed(() => board.value.nodes.filter((x) => !x.hub));
const hubs = computed(() => board.value.nodes.filter((x) => x.hub));
const bySite = computed(() => demandIndex(board.value));
const site = ref("");
const hub = ref("");
const item = ref("");
const skill = ref<Skill | "">("");
const seats = ref(1);
const open = computed(() =>
  board.value.calls.filter((c) => c.open && c.until >= props.today),
);
const onMap = (c: Call) => c.site === site.value;
const offset = (days: number) =>
  new Date(Date.parse(props.today) + days * 86400000)
    .toISOString()
    .slice(0, 10);
const until = ref(offset(7));
function selectValid(id: typeof site, list: { id: string }[]) {
  if (!list.some((x) => x.id === id.value)) id.value = list[0]?.id ?? "";
}
watch(sites, (options) => selectValid(site, options), { immediate: true });
watch(hubs, (options) => selectValid(hub, options), { immediate: true });
watch(site, () => {
  item.value = "";
  skill.value = "";
  seats.value = 1;
});
// A local request can be covered by usable stock or assignments elsewhere in the network.
const remaining = computed(
  () =>
    new Map(
      board.value.items.map((p) => [
        p.id,
        shortage(board.value, p.id, "", props.today),
      ]),
    ),
);
function deficit(siteId: string, itemId: string) {
  return Math.min(
    bySite.value.get(siteId)?.get(itemId)?.open ?? 0,
    remaining.value.get(itemId) ?? 0,
  );
}
const available = computed(() =>
  board.value.items.filter(
    (p) =>
      deficit(site.value, p.id) > 0 &&
      !open.value.some((c) => onMap(c) && p.id === c.item),
  ),
);
const services = computed(() =>
  skills.filter((s) => !open.value.some((c) => onMap(c) && s === c.skill)),
);
const valid = computed(
  () =>
    (item.value || skill.value) &&
    (!item.value || available.value.some((x) => x.id === item.value)) &&
    (!skill.value || services.value.includes(skill.value)),
);
const city = (id: string) => {
  const p = nodes.value.get(id);
  if (!p) return "";
  const c = cities[p.place];
  return c.name + " · " + countries[c.country];
};
const show = ref(!open.value.length);
async function publish() {
  if (!valid.value) return;
  if (
    await props.apply(
      {
        type: "publish",
        hub: hub.value,
        site: site.value,
        item: item.value || null,
        skill: skill.value || null,
        seats: skill.value ? seats.value : 0,
        until: until.value,
      },
      t(
        "Convocatoria publicada en el mapa de ayuda.",
        "Call published on the help map.",
      ),
    )
  ) {
    item.value = "";
    skill.value = "";
    seats.value = 1;
  }
}
async function close(id: string) {
  if (
    window.confirm(
      t(
        "¿Retirar la convocatoria del mapa? Las solicitudes que sigan pendientes solo se podrán rechazar.",
        "Remove this call from the map? Pending requests can only be declined after removal.",
      ),
    )
  )
    await props.apply(
      { type: "unpublish", id },
      t("Convocatoria retirada del mapa.", "Call removed from the map."),
    );
}
</script>
<template>
  <details
    class="panel calls"
    :open="show"
    @toggle="show = ($event.target as HTMLDetailsElement).open"
  >
    <summary>
      <Megaphone />{{ t("Convocatorias públicas", "Public calls") }} ·
      {{ open.length }} <ChevronDown />
    </summary>
    <div class="field-columns equal">
      <article v-if="detail.enabled" class="block">
        <h2><Plus />{{ t("Nueva convocatoria", "New call") }}</h2>
        <p v-if="!hubs.length || !sites.length">
          {{
            t(
              "Crea un centro de acopio y un destino en Red antes de convocar ayuda.",
              "Add a hub and destination under Network before publishing a call.",
            )
          }}
        </p>
        <form class="stack" v-else @submit.prevent="publish">
          <div class="pick">
            <label
              >{{ t("Destino", "Destination")
              }}<select v-model="site" name="call-site" required>
                <option v-for="s in sites" :value="s.id" :key="s.id">
                  {{ s.name }} · {{ cities[s.place].name }}
                </option>
              </select></label
            >
            <label
              >{{ t("Centro de acopio", "Receiving hub")
              }}<select v-model="hub" name="call-hub" required>
                <option v-for="h in hubs" :value="h.id" :key="h.id">
                  {{ h.name }} · {{ cities[h.place].name }}
                </option>
              </select></label
            >
          </div>
          <label
            >{{ t("Insumo solicitado", "Requested item")
            }}<select name="call-item" v-model="item">
              <option value="">
                {{ t("Sin solicitud de bienes", "No goods requested") }}
              </option>
              <option v-for="p in available" :key="p.id" :value="p.id">
                {{ p.name }} · {{ deficit(site, p.id) }} {{ p.unit }}
              </option>
            </select></label
          >
          <p v-if="!available.length">
            {{
              t(
                "No hay insumos pendientes de publicar. Puedes registrar necesidades en Red o pedir solo voluntariado.",
                "No outstanding items to publish. Add needs in Network or ask for volunteers only.",
              )
            }}
          </p>
          <div class="pick">
            <label
              >{{ t("Servicio voluntario", "Volunteer service")
              }}<select name="call-skill" v-model="skill">
                <option value="">
                  {{ t("Sin voluntariado", "No volunteers") }}
                </option>
                <option v-for="s in services" :key="s" :value="s">
                  {{ skillName(s, t) }}
                </option>
              </select></label
            >
            <label v-if="skill" class="spots"
              >{{ t("Cupos", "Spots")
              }}<input
                type="number"
                name="call-seats"
                v-model.number="seats"
                required
                min="1"
                max="100"
            /></label>
          </div>
          <label
            >{{
              t(
                "Recibir ofertas hasta (fecha de Panamá)",
                "Accept offers through (Panama date)",
              )
            }}<input
              name="call-until"
              type="date"
              :min="today"
              :max="offset(90)"
              v-model="until"
              required
          /></label>
          <div class="preview">
            <strong
              ><Globe2 />
              {{ t("Información pública", "Public information") }}</strong
            >
            <p>
              {{ city(site) }} · {{ t("Acopio en", "Hub in") }} {{ city(hub) }}
            </p>
            <p v-if="item">
              {{ items.get(item)?.name }} · {{ deficit(site, item) }}
              {{ items.get(item)?.unit }}
              {{ t("por conseguir", "still needed") }}
            </p>
            <p v-if="skill">
              {{ skillName(skill, t) }} · {{ seats }} {{ t("cupos", "spots") }}
            </p>
            <p v-if="!skill && !item">
              {{
                t(
                  "Elige un insumo, un servicio o ambos.",
                  "Choose an item, a service or both.",
                )
              }}
            </p>
            <p v-else-if="!valid" class="stale">
              {{
                t(
                  "La necesidad cambió. Revisa la selección antes de publicar.",
                  "Demand changed. Review the selection before publishing.",
                )
              }}
            </p>
          </div>
          <button class="primary publish-call" :disabled="busy || !valid">
            <Megaphone />{{ t("Publicar en el mapa", "Publish on map") }}
          </button>
        </form>
      </article>
      <article class="block">
        <h2><MapPinned />{{ t("Convocatorias vigentes", "Current calls") }}</h2>
        <p v-if="!open.length">
          {{
            t(
              "Aún no hay convocatorias vigentes para esta operación.",
              "There are no current calls for this operation.",
            )
          }}
        </p>
        <div class="call-list" v-else>
          <div v-for="c in open" :key="c.id" class="call">
            <strong>{{ nodes.get(c.site)?.name }}</strong>
            <p>
              {{ t("Centro", "Hub") }} · {{ nodes.get(c.hub)?.name }} ·
              {{ t("Hasta", "Through") }} {{ c.until }}
            </p>
            <p v-if="c.item">
              <PackageOpen /> {{ items.get(c.item)?.name }} ·
              {{ deficit(c.site, c.item) }} {{ items.get(c.item)?.unit }}
              {{ t("por conseguir", "still needed") }}
            </p>
            <p v-if="c.skill">
              <UsersRound /> {{ skillName(c.skill, t) }} · {{ free(c) }} /
              {{ c.seats }} {{ t("cupos libres", "spots left") }}
            </p>
            <p v-if="!free(c) && (!c.item || !deficit(c.site, c.item))">
              {{
                t(
                  "Sin faltantes. El mapa oculta esta convocatoria hasta que haya nuevas necesidades o cupos.",
                  "Fully covered. This call stays hidden until demand or spots reopen.",
                )
              }}
            </p>
            <button
              type="button"
              class="text unpublish-call"
              v-if="detail.enabled"
              @click="close(c.id)"
              :disabled="busy"
            >
              <CircleOff />{{ t("Retirar del mapa", "Remove from map") }}
            </button>
          </div>
        </div>
        <a
          href="#ayudar"
          target="_blank"
          rel="noopener noreferrer"
          class="secondary"
          >{{ t("Abrir mapa público", "Open public map") }}<ExternalLink
        /></a>
        <p>
          {{
            t(
              "El mapa muestra localidades y necesidades pendientes. Evita incluir datos personales en los nombres de los insumos.",
              "The map shows localities and unmet needs. Keep personal data out of item names.",
            )
          }}
        </p>
      </article>
    </div>
  </details>
</template>
<style scoped>
summary {
  display: flex;
  align-items: center;
  gap: 10px;
  color: var(--teal);
  font-weight: 700;
  list-style: none;
  cursor: pointer;
  min-height: 48px;
  padding: 16px;
}
summary::-webkit-details-marker {
  display: none;
}
summary svg:last-child {
  margin-left: auto;
}
details[open] summary svg:last-child {
  transform: rotate(180deg);
}
.field .calls .spots {
  flex: 0 1 96px;
}
.preview {
  border-radius: 12px;
  padding: 14px;
  background: #edf7f3;
  color: var(--dark);
}
.preview p,
.call p {
  margin-top: 5px;
}
.preview svg,
.call p svg {
  width: 16px;
  height: 16px;
  margin-right: 3px;
}
.field .preview .stale {
  color: #98341a;
}
.call-list {
  display: grid;
  grid-auto-rows: max-content;
  align-content: start;
  grid-template-columns: minmax(0, 1fr);
  gap: 10px;
  max-height: 460px;
  overflow: auto;
}
.call {
  border-top: 1px solid var(--line);
  padding: 12px 4px 0;
}
.call button {
  margin-top: 3px;
  min-height: 44px;
  color: #99331c;
}
.field .calls input[type="date"] {
  display: block;
  -webkit-appearance: none;
  appearance: none;
}
@media (max-width: 800px) {
  .field .calls .field-columns {
    gap: 0;
  }
}
</style>
