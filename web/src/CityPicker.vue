<script setup lang="ts">
import { computed } from "vue";
import { cities, countries, cityIds } from "./transport";
import type { T } from "./scenario";
const props = defineProps<{ t: T; label: string }>();
const id = defineModel<number>({ required: true });
const country = computed(() => cities[id.value]?.country ?? "PAN");
</script>
<template>
  <label
    >{{ t("País o territorio", "Country or territory")
    }}<select
      class="country"
      :aria-label="props.label + ' · ' + t('País', 'Country')"
      :value="country"
      @change="id = cityIds(($event.target as HTMLSelectElement).value)[0]"
    >
      <option v-for="(name, code) in countries" :key="code" :value="code">
        {{ name }}
      </option>
    </select></label
  >
  <label
    >{{ label
    }}<select class="town" v-model="id">
      <option v-for="c in cityIds(country)" :key="c" :value="c">
        {{ cities[c].name }}
      </option>
    </select></label
  >
</template>
