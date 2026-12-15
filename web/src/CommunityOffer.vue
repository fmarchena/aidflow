<script setup lang="ts">
import { ref, computed, reactive } from "vue";
import { ArrowRight, LockKeyhole, MapPin, Snowflake } from "lucide-vue-next";
import type { T } from "./scenario";
import { ApiError } from "./api";
import { cities, countries, originPA } from "./transport";
import { panamaToday } from "./field";
import {
  community,
  skills,
  skillName,
  type Listing,
  type Application,
  type Gift,
  type Help,
  type Volunteer,
} from "./community";
import CityPicker from "./CityPicker.vue";
const props = defineProps<{ t: T; request?: Listing; demo: boolean }>();
const { t, request } = props;
const emit = defineEmits<{
  sent: [code: string, preview?: Help];
  lock: [busy: boolean];
}>();
const goods = request?.goods;
const center = request ? cities[request.origin] : null;
const today = panamaToday();
const later = (n: number) =>
  new Date(Date.parse(today) + n * 86400000).toISOString().slice(0, 10);
const last = [later(90), request?.until || later(90)].sort()[0];
const gift = reactive<Gift>({
  type: "gift",
  source: "community",
  origin: center?.country || "PAN",
  qty: 1,
  food: false,
  expires: null,
});
const volunteer = reactive<Volunteer>({
  type: "volunteer",
  skill: request?.skill || "logistics",
  place: request?.origin || originPA,
  mode: "self",
  seats: 0,
  kg: 0,
  hours: 8,
  date: today,
});
const dated = computed(() => goods?.cold || goods?.dated || gift.food);
const alias = ref(""),
  email = ref(""),
  consent = ref(false);
const busy = ref(false),
  error = ref("");
async function send() {
  if (busy.value) return;
  const help: Help = goods
    ? { ...gift, expires: gift.expires || null }
    : {
        ...volunteer,
        ...(volunteer.mode === "own" ? {} : { kg: 0, seats: 0 }),
      };
  if (props.demo) {
    emit("sent", "", help);
    return;
  }
  if (!consent.value) return;
  if (
    !/^[\p{L}\p{N} ._-]{2,48}$/u.test(alias.value) ||
    !/[\p{L}\p{N}]/u.test(alias.value)
  ) {
    error.value = t(
      "Usa de 2 a 48 letras, números, puntos, espacios o guiones en el alias.",
      "Use 2 to 48 letters, numbers, spaces, periods, hyphens or underscores for the alias.",
    );
    return;
  }
  const body: Application = {
    call: request?.id || null,
    alias: alias.value,
    email: email.value,
    consent: true,
    help,
  };
  error.value = "";
  busy.value = true;
  emit("lock", true);
  try {
    const { code } = await community<{ code: string }>("apply", body);
    emit("sent", code);
  } catch (e) {
    const status = e instanceof ApiError ? e.status : 0;
    error.value =
      status === 409
        ? t(
            "La solicitud cambió o se cerró. Actualiza el mapa para ver las disponibles.",
            "The request changed or closed. Refresh the map to see open requests.",
          )
        : status === 429
          ? t(
              "Hay muchas solicitudes. Espera unos minutos antes de reintentar.",
              "Too many requests. Wait a few minutes and try again.",
            )
          : status === 422
            ? t(
                "Revisa el correo, los límites y las fechas. Si continúa, actualiza la solicitud.",
                "Check your email address, limits and dates. If this continues, refresh the request.",
              )
            : t(
                "No pudimos confirmar el registro. Comprueba tu conexión antes de volver a intentarlo.",
                "We could not confirm registration. Check your connection before trying again.",
              );
  } finally {
    busy.value = false;
    emit("lock", false);
  }
}
</script>
<template>
  <form class="offer" @submit.prevent="send" autocomplete="off">
    <div v-if="request" class="context">
      <strong
        ><MapPin />{{ cities[request.place].name }} ·
        {{ countries[cities[request.place].country] }}</strong
      >
      <span v-if="goods"
        >{{ goods.name }} · {{ t("Se necesitan", "Needed") }} {{ goods.qty }}
        {{ goods.unit }}</span
      >
      <span v-else-if="request.skill"
        >{{ skillName(request.skill, t) }} ·
        {{ t("Plazas disponibles", "Openings") }} {{ request.seats }}</span
      >
      <span v-if="center"
        >{{ t("Centro de acopio", "Supply hub") }} · {{ center.name }},
        {{ countries[center.country] }}</span
      >
    </div>
    <p v-else>
      {{
        t(
          "Registra tu disponibilidad. El equipo podrá proponerte una solicitud compatible y coordinar tu traslado.",
          "Share your availability. Coordinators can match you with an open request and plan your travel.",
        )
      }}
    </p>
    <fieldset :disabled="busy">
      <template v-if="goods">
        <div class="pair">
          <label
            >{{ t("Quién dona", "Donor type") }}
            <select name="donor" v-model="gift.source">
              <option value="community">
                {{ t("Persona", "Individual") }}
              </option>
              <option value="company">{{ t("Empresa", "Company") }}</option>
            </select>
          </label>
          <label
            >{{ t("Cantidad", "Quantity") }} ({{ goods.unit }})<input
              v-model.number="gift.qty"
              name="qty"
              type="number"
              min="1"
              :max="goods.qty"
              inputmode="numeric"
              required
          /></label>
        </div>
        <label
          >{{ t("País de origen de los bienes", "Country of origin of goods") }}
          <select
            v-model="gift.origin"
            name="origin"
            :disabled="goods.local_only"
          >
            <option v-for="(name, iso) in countries" :key="iso" :value="iso">
              {{ name }}
            </option>
          </select>
        </label>
        <small v-if="goods.local_only">{{
          t(
            "Solo se admiten bienes del país del centro.",
            "Only goods from the hub’s country are accepted.",
          )
        }}</small>
        <label class="check"
          ><input type="checkbox" name="food" v-model="gift.food" />{{
            t("Es un alimento", "This is food")
          }}</label
        >
        <label
          >{{
            dated
              ? t("Fecha de caducidad", "Expiry date")
              : t("Caducidad, si corresponde", "Expiry, if applicable")
          }}
          <input
            type="date"
            name="expires"
            :required="!!dated"
            :min="later(goods.min_days)"
            max="9999-12-31"
            v-model="gift.expires"
        /></label>
        <small v-if="goods.min_days"
          >{{
            t(
              "Días mínimos de vigencia al recibir el lote",
              "Minimum remaining shelf life in days on arrival",
            )
          }}
          · {{ goods.min_days }}</small
        >
        <small v-if="goods.cold"
          ><Snowflake />
          {{ t("Se requiere cadena de frío.", "Cold chain required.") }}</small
        >
      </template>
      <template v-else>
        <label v-if="!request?.skill"
          >{{ t("Servicio que ofreces", "Service you offer") }}
          <select name="skill" v-model="volunteer.skill">
            <option v-for="s in skills" :key="s" :value="s">
              {{ skillName(s, t) }}
            </option>
          </select></label
        >
        <div class="pair">
          <CityPicker
            :t="t"
            :label="t('Ciudad de salida', 'Departure city')"
            v-model="volunteer.place"
          />
        </div>
        <div class="pair">
          <label
            >{{ t("Fecha disponible", "Available on")
            }}<input
              name="date"
              v-model="volunteer.date"
              type="date"
              :min="today"
              :max="last"
              required
          /></label>
          <label
            >{{ t("Horas disponibles", "Available hours")
            }}<input
              name="hours"
              v-model.number="volunteer.hours"
              type="number"
              inputmode="numeric"
              min="1"
              max="16"
              required
          /></label>
        </div>
        <small>{{
          t(
            "Incluye la ida y el regreso. Fecha de referencia en Panamá.",
            "Include both travel legs. Dates use Panama time.",
          )
        }}</small>
        <label
          >{{ t("Cómo te movilizas", "Travel plan") }}
          <select name="mode" v-model="volunteer.mode">
            <option value="self">
              {{ t("Llego por mi cuenta", "I have my own arrangements") }}
            </option>
            <option value="ride">
              {{ t("Necesito transporte", "I need a ride") }}
            </option>
            <option value="own">
              {{ t("Aporto un vehículo", "I can provide a vehicle") }}
            </option>
          </select>
        </label>
        <div v-if="volunteer.mode === 'own'" class="pair">
          <label
            >{{ t("Plazas extra", "Extra seats")
            }}<input
              name="seats"
              v-model.number="volunteer.seats"
              type="number"
              inputmode="numeric"
              min="0"
              max="8"
              required
          /></label>
          <label
            >{{ t("Carga disponible (kg)", "Free capacity (kg)")
            }}<input
              name="kg"
              v-model.number="volunteer.kg"
              type="number"
              inputmode="numeric"
              min="0"
              max="3500"
              required
          /></label>
        </div>
      </template>
      <template v-if="!demo">
        <h3><LockKeyhole />{{ t("Contacto privado", "Private contact") }}</h3>
        <label
          >{{
            goods && gift.source === "company"
              ? t("Nombre corto de la empresa", "Company short name")
              : t("Nombre o alias", "Name or alias")
          }}<input
            type="text"
            name="alias"
            v-model.trim="alias"
            minlength="2"
            maxlength="48"
            required
        /></label>
        <label
          >{{ t("Correo electrónico", "Email address")
          }}<input
            type="email"
            name="email"
            v-model.trim="email"
            :spellcheck="false"
            minlength="5"
            maxlength="120"
            required
        /></label>
        <small>{{
          t(
            "Administración y la dirección asignada usarán tu correo y alias solo para coordinar esta ayuda. Se cifran y se borran de la base activa al retirar la oferta pendiente o en la limpieza tras 90 días como máximo. El seguimiento dura 180 días. Evita documentos y datos médicos.",
            "Administrators and assigned managers use your email and alias only to coordinate this offer. Both are encrypted and removed from the live database when you withdraw a pending offer or at cleanup after at most 90 days. Tracking lasts 180 days. Leave out documents and medical details.",
          )
        }}</small>
        <label class="check"
          ><input name="consent" v-model="consent" type="checkbox" required />{{
            t(
              "Soy mayor de edad y autorizo el uso de mis datos para coordinar esta ayuda.",
              "I am an adult and consent to the use of my information to coordinate this assistance.",
            )
          }}</label
        >
        <small>{{
          goods
            ? t(
                "Espera la confirmación del equipo antes de entregar los bienes.",
                "Wait for confirmation before dropping off goods.",
              )
            : t(
                "Espera la asignación del equipo antes de desplazarte. El registro queda pendiente de revisión.",
                "Wait for an assignment before traveling. Registration is subject to review.",
              )
        }}</small>
      </template>
    </fieldset>
    <p v-if="error" role="alert">{{ error }}</p>
    <button type="submit" class="primary" :disabled="busy">
      {{
        busy
          ? t("Enviando…", "Submitting…")
          : demo
            ? t("Ver seguimiento de ejemplo", "Preview tracking")
            : goods
              ? t("Enviar oferta", "Submit offer")
              : t("Registrar disponibilidad", "Submit availability")
      }}<ArrowRight />
    </button>
  </form>
</template>
<style scoped>
.offer {
  padding: 19px 22px 22px;
  overflow-wrap: anywhere;
}
.context {
  background: var(--pale);
  color: #174b43;
  padding: 12px 14px;
  display: grid;
  gap: 5px;
  margin-bottom: 18px;
  border-radius: 10px;
}
.context strong,
h3 {
  display: flex;
  align-items: center;
  gap: 7px;
}
.context strong {
  font-size: 16px;
}
fieldset {
  border: 0;
  margin: 0;
  padding: 0;
  min-inline-size: 0;
}
.pair {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}
label,
.pair :deep(label) {
  margin-bottom: 14px;
}
.check {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  line-height: 1.5;
  cursor: pointer;
}
.check input {
  width: 18px;
  height: 18px;
  margin: 1px 0 0;
  min-height: 0;
  padding: 0;
  flex-shrink: 0;
  accent-color: var(--teal);
}
h3 {
  font-size: 15px;
  border-top: 1px solid var(--line);
  padding-top: 15px;
  color: var(--dark);
}
small {
  display: block;
  color: #4c656c;
  font-size: 13px;
  line-height: 1.5;
  margin: -5px 0 15px;
}
.primary {
  width: 100%;
  min-height: 46px;
}
[role="alert"] {
  color: #922c1e;
}
@media (max-width: 475px) {
  .pair {
    grid-template-columns: minmax(0, 1fr);
    gap: 0;
  }
  .offer {
    padding: 16px;
  }
  input,
  select {
    min-width: 0;
  }
}
</style>
