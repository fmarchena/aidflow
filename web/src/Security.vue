<script setup lang="ts">
import { ref, onMounted, onUnmounted } from "vue";
import { Eye, EyeOff, ShieldCheck, KeyRound, RefreshCw } from "lucide-vue-next";
import { useAuth } from "./auth";
import { ApiError } from "./api";
import type { T } from "./scenario";

type Status = { enabled: boolean; remaining: number; available: boolean };
type Action = "start" | "confirm" | "renew" | "disable";
const { t } = defineProps<{ t: T }>();
const { request, factor, user } = useAuth();
const state = ref<Status>();
const action = ref<Action>();
const busy = ref(false);
const issue = ref("");
const message = ref("");
const seed = ref("");
const show = ref(false);
const password = ref("");
const code = ref("");
const codes = ref<string[]>([]);
let timer: ReturnType<typeof setTimeout> | undefined;
let mounted = true;

function clear() {
  clearTimeout(timer);
  password.value = code.value = seed.value = issue.value = message.value = "";
  codes.value = [];
  show.value = false;
  action.value = undefined;
}
function hide() {
  if (document.hidden) show.value = false;
}
function resetAfter(ms: number) {
  clearTimeout(timer);
  timer = setTimeout(
    () => {
      clear();
      message.value = t(
        "La información temporal se retiró de esta pantalla.",
        "Temporary information was cleared from this screen.",
      );
    },
    Math.max(ms, 0),
  );
}
function fail(e: unknown) {
  const status = e instanceof ApiError ? e.status : 0;
  if (status === 409) {
    clear();
    issue.value = t(
      "La configuración venció o cambió. Actualiza para comenzar de nuevo.",
      "Setup expired or changed. Refresh to start again.",
    );
  } else if (status === 403 || status === 428)
    issue.value = t(
      "Verifica tus datos y usa un código nuevo. Tras cinco intentos, espera 15 minutos.",
      "Check your details and use a fresh code. After five attempts, wait 15 minutes.",
    );
  else if (status === 429)
    issue.value = t(
      "Servicio ocupado. Vuelve a intentarlo en un momento.",
      "Service busy. Try again shortly.",
    );
  else
    issue.value = t(
      "No pudimos confirmar el cambio. Actualiza el estado antes de continuar.",
      "Could not confirm the change. Refresh the status before continuing.",
    );
}
async function refresh() {
  if (busy.value) return;
  clear();
  busy.value = true;
  try {
    state.value = await request<Status>("/auth/mfa");
  } catch (e) {
    fail(e);
  } finally {
    busy.value = false;
  }
}
function choose(next: Action) {
  clear();
  action.value = next;
}
async function submit() {
  const op = action.value;
  if (!op || busy.value) return;
  busy.value = true;
  show.value = false;
  issue.value = "";
  try {
    if (op === "start") {
      const result = await request<{ seed: string; expires: number }>(
        "/auth/mfa/start",
        { current_password: password.value },
      );
      if (!mounted) return;
      seed.value = result.seed;
      action.value = "confirm";
      resetAfter(result.expires - Date.now());
    } else {
      const result = await factor(op, code.value, password.value);
      if (!mounted) return;
      clear();
      codes.value = result;
      if (result.length) resetAfter(180000);
      state.value = {
        enabled: op !== "disable",
        remaining: result.length,
        available: state.value?.available ?? false,
      };
      message.value =
        op === "disable"
          ? t(
              "Doble verificación desactivada. Se cerraron las demás sesiones.",
              "Two-step verification disabled. Other sessions were closed.",
            )
          : t(
              "Doble verificación activa. Se cerraron las demás sesiones.",
              "Two-step verification enabled. Other sessions were closed.",
            );
    }
  } catch (e) {
    fail(e);
  } finally {
    password.value = code.value = "";
    busy.value = false;
  }
}
onMounted(() => {
  document.addEventListener("visibilitychange", hide);
  void refresh();
});
onUnmounted(() => {
  mounted = false;
  clear();
  document.removeEventListener("visibilitychange", hide);
});
</script>
<template>
  <section
    class="factor-panel"
    aria-labelledby="factor-title"
    :aria-busy="busy"
  >
    <div class="factor-header">
      <h2 id="factor-title">
        <ShieldCheck />{{
          t("Verificación en dos pasos", "Two-step verification")
        }}
      </h2>
      <button
        v-if="!action && !codes.length"
        class="secondary"
        type="button"
        :disabled="busy"
        @click="refresh"
      >
        <RefreshCw />{{ t("Actualizar", "Refresh") }}
      </button>
    </div>
    <p v-if="issue" role="alert">{{ issue }}</p>
    <p v-if="message" role="status">{{ message }}</p>
    <template v-if="state">
      <div class="factor-state">
        <strong>{{
          state.enabled ? t("Activa", "Enabled") : t("Desactivada", "Disabled")
        }}</strong>
        <span v-if="state.enabled"
          >{{
            t("Códigos de recuperación disponibles", "Recovery codes left")
          }}
          · {{ state.remaining }}</span
        >
        <span v-else>{{
          t(
            "Añade un código temporal de una app de autenticación a tu contraseña.",
            "Add a temporary code from an authenticator app to your password.",
          )
        }}</span>
      </div>
      <p v-if="!state.available">
        {{
          t(
            "El cifrado del autenticador requiere configuración en el servidor.",
            "Authenticator encryption requires server configuration.",
          )
        }}
      </p>
      <template v-if="codes.length">
        <h3>
          <KeyRound />{{
            t(
              "Guarda tus ocho códigos de recuperación",
              "Save all eight recovery codes",
            )
          }}
        </h3>
        <p>
          {{
            t(
              "Guárdalos fuera del dispositivo, en un lugar privado. Cada uno se usa una vez junto con tu contraseña. Se ocultarán en tres minutos y no podrás volver a verlos.",
              "Store them privately away from your device. Use each code once with your password. They clear in three minutes and cannot be shown again.",
            )
          }}
        </p>
        <div v-if="show" class="factor-codes">
          <code v-for="(value, i) in codes" :key="i">{{ value }}</code>
        </div>
        <div class="factor-actions">
          <button class="secondary" type="button" @click="show = !show">
            <EyeOff v-if="show" /><Eye v-else />{{
              show
                ? t("Ocultar códigos", "Hide codes")
                : t("Mostrar códigos", "Show codes")
            }}
          </button>
          <button class="primary" type="button" @click="clear">
            {{ t("Listo", "Done") }}
          </button>
        </div>
      </template>
      <form v-else-if="action" @submit.prevent="submit">
        <template v-if="action === 'confirm'">
          <p>
            {{
              t(
                "En tu autenticador añade una cuenta manual llamada AidFlow. Selecciona contraseña por tiempo (TOTP), SHA-1, 6 dígitos y 30 segundos. Introduce esta clave privada en los próximos 10 minutos.",
                "Add AidFlow manually to your authenticator app. Select time-based (TOTP), SHA-1, 6 digits, 30 seconds. Enter this private key within 10 minutes.",
              )
            }}
          </p>
          <div class="factor-actions">
            <code v-if="show">{{ seed }}</code>
            <button class="secondary" type="button" @click="show = !show">
              <EyeOff v-if="show" /><Eye v-else />{{
                show
                  ? t("Ocultar clave", "Hide key")
                  : t("Mostrar clave", "Show key")
              }}
            </button>
          </div>
        </template>
        <template v-else>
          <p v-if="action === 'disable'">
            {{
              t(
                "La cuenta volverá a usar solo contraseña. Se invalidarán los códigos de recuperación y las demás sesiones.",
                "This account will use only a password. Recovery codes and other sessions will be invalidated.",
              )
            }}
          </p>
          <p v-else-if="action === 'renew'">
            {{
              t(
                "Los códigos de recuperación anteriores dejarán de funcionar y se cerrarán las demás sesiones.",
                "Previous recovery codes will stop working and other sessions will close.",
              )
            }}
          </p>
          <p v-else>
            {{
              t(
                "Confirma tu contraseña. El segundo paso solo se activará cuando verifiques el primer código del autenticador.",
                "Confirm your password. Two-step verification activates only after you verify your first authenticator code.",
              )
            }}
          </p>
          <input
            type="hidden"
            name="username"
            autocomplete="username"
            :value="user?.username"
          />
          <label
            >{{ t("Contraseña actual", "Current password")
            }}<input
              v-model="password"
              required
              name="current-password"
              autocomplete="current-password"
              type="password"
              :disabled="busy"
          /></label>
        </template>
        <label v-if="action !== 'start'"
          >{{
            action === "confirm"
              ? t("Código de 6 dígitos", "6-digit code")
              : t(
                  "Código nuevo del autenticador o de recuperación",
                  "Fresh authenticator or recovery code",
                )
          }}
          <input
            v-model.trim="code"
            type="password"
            name="factor-code"
            autocomplete="one-time-code"
            :inputmode="action === 'confirm' ? 'numeric' : 'text'"
            :maxlength="action === 'confirm' ? 6 : 48"
            required
            :disabled="busy"
          />
        </label>
        <div class="factor-actions">
          <button class="primary" type="submit" :disabled="busy">
            {{
              action === "start"
                ? t("Continuar", "Continue")
                : action === "confirm"
                  ? t("Verificar y activar", "Verify and enable")
                  : action === "renew"
                    ? t(
                        "Renovar y cerrar otras sesiones",
                        "Renew and sign out elsewhere",
                      )
                    : t("Confirmar desactivación", "Confirm disabling")
            }}
          </button>
          <button
            type="button"
            class="secondary"
            :disabled="busy"
            @click="clear"
          >
            {{ t("Cancelar", "Cancel") }}
          </button>
        </div>
      </form>
      <div class="factor-actions" v-else-if="state.enabled">
        <button class="primary" type="button" @click="choose('renew')">
          {{ t("Renovar códigos", "Renew codes") }}
        </button>
        <button class="secondary" type="button" @click="choose('disable')">
          {{ t("Desactivar verificación", "Disable verification") }}
        </button>
      </div>
      <div v-else>
        <button
          type="button"
          class="primary"
          :disabled="!state.available || busy"
          @click="choose('start')"
        >
          {{ t("Configurar autenticador", "Set up authenticator") }}
        </button>
      </div>
    </template>
  </section>
</template>
<style scoped>
.factor-panel {
  width: min(760px, 100%);
  margin: 18px auto;
  background: #fff;
  padding: clamp(16px, 3vw, 28px);
  border-radius: 16px;
  border: 1px solid var(--line);
  overflow-wrap: anywhere;
}
.factor-panel,
form,
.factor-codes {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 15px;
}
form {
  padding: 0;
}
form label,
p {
  margin: 0;
}
.factor-header,
.factor-actions,
h3,
.factor-state {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
}
.factor-header {
  justify-content: space-between;
}
h3 {
  font-size: 16px;
  margin: 0;
}
p,
.factor-state {
  font-size: 14px;
  color: var(--muted);
  line-height: 1.55;
}
.factor-state {
  background: #f3f8f6;
  padding: 13px;
  border-radius: 10px;
}
strong,
h3 svg,
[role="status"] {
  color: var(--dark);
}
[role="alert"] {
  color: #932d24;
}
code {
  font-size: 14px;
  padding: 10px;
  user-select: all;
  background: #ebf6f3;
  color: var(--ink);
  border-radius: 8px;
  word-break: break-all;
}
.factor-codes {
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 315px), 1fr));
  gap: 7px;
}
@media (max-width: 480px) {
  .factor-actions button {
    flex: 1 1 auto;
  }
  code {
    font-size: 12px;
  }
}
</style>
