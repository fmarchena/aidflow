<script setup lang="ts">
import { computed } from "vue";
import { deci, range } from "./handling";
import type { Board } from "./field";
import type { T } from "./scenario";
const props = defineProps<{ t: T; b: Board; item: string; hub: string }>();
defineEmits<{ configure: [] }>();
const record = defineModel<{ logger: string; value: number | string }>({
  required: true,
});
const spec = computed(() => props.b.specs.find((s) => s.item === props.item)),
  f = computed(() => props.b.facilities.find((s) => s.point === props.hub));
const ready = computed(() => {
  const v = f.value?.setpoint,
    s = spec.value;
  return !!f.value?.enabled && !!s && v != null && s.low <= v && s.high >= v;
});
</script>
<template>
  <div class="cold-intake">
    <strong
      >{{ t("Control de ingreso", "Intake log") }} ·
      {{ spec ? range(spec) : t("Sin ficha", "No profile") }}</strong
    >
    <template v-if="ready && spec"
      ><small
        >{{ spec.reference }} · {{ spec.margin }}
        {{ t("días mínimos de vida útil", "days minimum shelf life") }}</small
      >
      <label
        >{{ t("Registrador o termómetro", "Logger or thermometer")
        }}<input
          name="intake-logger"
          v-model.trim="record.logger"
          required
          maxlength="36"
      /></label>
      <label
        >{{ t("Temperatura medida (°C)", "Measured temperature (°C)")
        }}<input
          type="number"
          required
          step=".1"
          name="intake-temp"
          v-model.number="record.value"
          :min="spec.low / 10"
          :max="spec.high / 10"
      /></label>
      <p
        v-if="
          record.value !== '' &&
          (deci(record.value) < spec.low || deci(record.value) > spec.high)
        "
      >
        {{
          t(
            "Fuera de rango. Aísla el lote para revisión.",
            "Out of range. Hold for review.",
          )
        }}
      </p></template
    >
    <template v-else
      ><p>
        {{
          t(
            "Para ingresar este lote hace falta una ficha y una cámara compatible en el origen.",
            "Intake requires a profile and compatible cold storage at the hub.",
          )
        }}
      </p>
      <button type="button" class="secondary" @click="$emit('configure')">
        {{ t("Puntos y frío", "Sites & cold chain") }}
      </button></template
    >
  </div>
</template>
<style scoped>
.cold-intake {
  display: grid;
  gap: 10px;
  padding: 14px;
  background: #e5f3fa;
  color: #124460;
  border-radius: 12px;
}
</style>
