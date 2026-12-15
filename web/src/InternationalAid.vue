<script setup lang="ts">
import { computed, ref } from "vue";
import { Globe2, ChevronDown, MapPin } from "lucide-vue-next";
import { cities } from "./transport";
import { view } from "./lazy";
import type { Live, Command, Mission } from "./live";
import type { T } from "./scenario";
const props = defineProps<{
  s: Live;
  t: T;
  send: (cmd: Command) => Promise<boolean>;
  busy: boolean;
  isBusy: (id: number, person?: boolean) => boolean;
}>();
const emit = defineEmits<{ select: [site: number]; apply: [m: Mission] }>();
const { t } = props;
const active = computed(() => props.s.corridor);
const site = computed(() => active.value && props.s.bases[active.value.site]);
const panama = computed(() =>
  props.s.bases.some(
    (b) => b.kind === "hub" && cities[b.place].country === "PAN",
  ),
);
const desk = ref<HTMLDetailsElement>();
const shown = ref(false);
const Desk = view(() => import("./ReliefDesk.vue"));
function locate(i: number) {
  if (desk.value) desk.value.open = false;
  emit("select", i);
}
function use(m: Mission) {
  if (desk.value) desk.value.open = false;
  emit("apply", m);
}
</script>
<template>
  <details ref="desk" class="panel corridor" @toggle="shown = !!desk?.open">
    <summary>
      <Globe2 /><span>{{
        t("Panamá → Costa Rica", "Panama → Costa Rica")
      }}</span>
      <small v-if="active && site"
        ><MapPin /> {{ site.name }} · {{ site.served[active.item] }} /
        {{ site.need[active.item] }} {{ s.items[active.item].unit }} ·
        {{ site.treated }} / {{ site.aid }}
        {{ t("atenciones", "responses") }}</small
      >
      <small v-else>{{
        t("Simular ayuda internacional", "Simulate international aid")
      }}</small>
      <ChevronDown class="flecha" />
    </summary>
    <template v-if="shown">
      <p class="story">
        {{
          t(
            "En octubre de 2017, tras la tormenta Nate, Panamá coordinó con Costa Rica un equipo y un helicóptero para distribuir alimentos, medicamentos y otros artículos en zonas aisladas.",
            "After Tropical Storm Nate in October 2017, Panama coordinated a team and a helicopter with Costa Rica to distribute food, medicines and other supplies in isolated areas.",
          )
        }}
        <a
          target="_blank"
          rel="noopener noreferrer"
          href="https://mire.gob.pa/images/transparencia_ordenado/articulo104/Viceministerio_de_Asuntos_Multilaterales_y_Cooperacion_y_Plan_Nacional_de_Cooperacion_Internacional.pdf#page=7"
          >{{ t("Cancillería de Panamá", "Panama Foreign Ministry") }} ↗</a
        >
      </p>
      <p class="note">
        {{
          t(
            "Ejercicio ficticio. Destinos, cantidades, controles, tiempos y costos son supuestos. No generan permisos, pagos ni solicitudes reales.",
            "Fictional drill. Destinations, quantities, checks, timing and costs are assumptions. No actual permits, payments or requests are issued.",
          )
        }}
      </p>
      <Desk
        v-if="panama"
        :is-busy="isBusy"
        :s="s"
        :t="t"
        :busy="busy"
        :send="send"
        @select="locate"
        @apply="use"
      />
      <p class="story" v-else>
        {{
          t(
            "Selecciona la red de Panamá o agrega un centro de acopio panameño para iniciar el ejercicio.",
            "Choose the Panama network or add a hub in Panama to start this exercise.",
          )
        }}
      </p>
    </template>
  </details>
</template>
<style scoped>
.corridor {
  margin-bottom: 14px;
  overflow: hidden;
  padding: 0;
  color: var(--ink);
}
summary {
  display: grid;
  grid-template-columns: auto 1fr auto auto;
  align-items: center;
  gap: 10px;
  padding: 15px 20px;
  cursor: pointer;
  font:
    800 15px Manrope,
    sans-serif;
}
summary::-webkit-details-marker {
  display: none;
}
summary svg,
.story a {
  color: var(--teal);
}
small {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--dark);
  font:
    650 12px Inter,
    sans-serif;
}
[open] .flecha {
  transform: rotate(180deg);
}
[open] summary {
  background: var(--pale);
}
.story,
.note {
  margin: 12px 20px;
  line-height: 1.55;
  font-size: 13px;
}
.story a {
  display: inline;
  text-decoration: underline;
}
.note {
  color: var(--muted);
}
@media (max-width: 620px) {
  summary {
    grid-template-columns: auto 1fr auto;
    padding: 14px;
    gap: 6px;
  }
  .flecha {
    grid-column: 3;
    grid-row: 1;
  }
  small {
    grid-column: 2 / -1;
    flex-wrap: wrap;
  }
  .story,
  .note {
    margin: 10px 14px;
  }
}
</style>
