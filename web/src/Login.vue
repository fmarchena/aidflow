<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  ArrowRight,
  Eye,
  EyeOff,
  KeyRound,
  LockKeyhole,
  ShieldCheck,
} from "lucide-vue-next";
import { ApiError } from "./api";
import { useAuth } from "./auth";
import type { T } from "./scenario";

const { t } = defineProps<{ t: T }>();
const emit = defineEmits<{ done: [] }>();
const { user, pending, busy, signedOut, login, logout, changePassword } =
  useAuth();
const account = computed(() => pending.value ?? user.value);
const name = ref("");
const current = ref("");
const code = ref("");
const needsCode = ref(false);
const codeInput = ref<HTMLInputElement>();
const next = ref("");
const repeat = ref("");
const reveal = ref(false);
const error = ref("");
const length = computed(() => Array.from(next.value).length);

function clear() {
  current.value = next.value = repeat.value = error.value = "";
  reveal.value = false;
  code.value = "";
  needsCode.value = false;
}
watch(account, clear, { flush: "sync" });
function cancel() {
  clear();
  if (pending.value) void logout();
  else emit("done");
}
async function submit() {
  error.value = "";
  reveal.value = false;
  if (busy.value) return;
  if (account.value && (length.value < 15 || length.value > 128)) {
    error.value = t(
      "Usa entre 15 y 128 caracteres.",
      "Use 15 to 128 characters.",
    );
    return;
  }
  if (account.value && next.value !== repeat.value) {
    error.value = t(
      "Las contraseñas nuevas no coinciden.",
      "The new passwords don't match.",
    );
    return;
  }
  const changing = !!account.value;
  try {
    if (changing) await changePassword(current.value, next.value, code.value);
    else await login(name.value, current.value, code.value);
    clear();
    if (user.value) emit("done");
  } catch (e) {
    const status = e instanceof ApiError ? e.status : 0;
    code.value = "";
    if (status === 428) {
      needsCode.value = true;
      await nextTick();
      codeInput.value?.focus();
      return;
    }
    current.value = "";
    if (status === 401 && !changing && needsCode.value)
      error.value = t(
        "Revisa tu contraseña y usa un código nuevo del autenticador o uno de recuperación.",
        "Check your password and use a fresh authenticator or recovery code.",
      );
    else if (status === 401 && !changing)
      error.value = t(
        "No se pudo iniciar sesión. Revisa tus datos o vuelve a intentarlo en 15 minutos.",
        "Unable to sign in. Check your credentials or try again in 15 minutes.",
      );
    else if (status === 401)
      error.value = t(
        "La sesión caducó. Inicia sesión de nuevo.",
        "Session expired. Sign in again.",
      );
    else if (status === 422)
      error.value = t(
        "Usa una frase distinta de la actual y evita secuencias comunes.",
        "Choose a different passphrase and avoid common sequences.",
      );
    else if (status === 403)
      error.value = t(
        "No se pudo confirmar la contraseña actual. Revisa tus datos o inténtalo en 15 minutos.",
        "Could not verify the current password. Check your details or try again in 15 minutes.",
      );
    else if (status === 429)
      error.value = t(
        "El servicio está ocupado. Espera un momento y vuelve a intentar.",
        "The service is busy. Try again shortly.",
      );
    else
      error.value = t(
        "No pudimos conectar. Verifica la conexión y vuelve a intentarlo.",
        "Could not connect. Check your connection and try again.",
      );
  }
}
</script>

<template>
  <section class="access-gate" aria-labelledby="access-title">
    <div class="access-heading">
      <span><KeyRound v-if="account" /><LockKeyhole v-else /></span>
      <div>
        <small>{{
          account?.username || t("Operaciones de campo", "Field operations")
        }}</small>
        <h2 id="access-title">
          {{
            pending
              ? t("Crea tu contraseña", "Create your password")
              : user
                ? t("Cambia tu contraseña", "Change your password")
                : t("Inicia sesión", "Sign in")
          }}
        </h2>
      </div>
    </div>
    <p v-if="pending">
      {{
        t(
          "Tu contraseña es temporal. Escríbela de nuevo y elige una frase privada para activar el acceso.",
          "Your password is temporary. Re-enter it and choose a private passphrase to activate access.",
        )
      }}
    </p>
    <p v-else-if="user">
      {{
        t(
          "Al guardar se cerrarán tus otras sesiones.",
          "Saving will sign you out on your other devices.",
        )
      }}
    </p>
    <p v-else>
      {{
        t(
          "Usa la cuenta que te asignó el equipo de coordinación.",
          "Use the account assigned by your coordination team.",
        )
      }}
    </p>
    <form @submit.prevent="submit" :aria-busy="busy">
      <input
        v-if="account"
        type="hidden"
        autocomplete="username"
        name="username"
        :value="account.username"
      />
      <label v-else
        >{{ t("Usuario", "Username") }}
        <input
          v-model="name"
          @input="
            needsCode = false;
            code = '';
          "
          name="username"
          type="text"
          autocapitalize="none"
          autocomplete="username"
          spellcheck="false"
          required
          maxlength="40"
          :disabled="busy"
        />
      </label>
      <label
        >{{
          pending
            ? t("Contraseña temporal", "Temporary password")
            : user
              ? t("Contraseña actual", "Current password")
              : t("Contraseña", "Password")
        }}
        <span class="secret-field">
          <input
            v-model="current"
            :type="reveal ? 'text' : 'password'"
            name="password"
            autocomplete="current-password"
            spellcheck="false"
            autocapitalize="none"
            required
            :disabled="busy"
          />
          <button
            type="button"
            :aria-label="
              reveal
                ? t('Ocultar contraseña', 'Hide password')
                : t('Mostrar contraseña', 'Show password')
            "
            @click="reveal = !reveal"
          >
            <EyeOff v-if="reveal" /><Eye v-else />
          </button>
        </span>
      </label>
      <label v-if="needsCode"
        >{{ t("Código de verificación", "Verification code") }}
        <input
          name="verification-code"
          ref="codeInput"
          type="password"
          v-model.trim="code"
          maxlength="48"
          :disabled="busy"
          autocomplete="one-time-code"
          spellcheck="false"
          autocapitalize="none"
          required
        />
        <small>{{
          t(
            "Usa un código nuevo de 6 dígitos o un código de recuperación de un solo uso.",
            "Use a fresh 6-digit code or a one-time recovery code.",
          )
        }}</small>
      </label>
      <template v-if="account">
        <label
          >{{ t("Nueva contraseña", "New password") }}
          <input
            type="password"
            name="new-password"
            v-model="next"
            required
            autocomplete="new-password"
            :disabled="busy"
            aria-describedby="phrase-hint"
          />
          <small id="phrase-hint">{{
            t(
              "Entre 15 y 128 caracteres. Puedes usar espacios.",
              "15 to 128 characters. Spaces are allowed.",
            )
          }}</small>
        </label>
        <label
          >{{ t("Repite la nueva contraseña", "Repeat new password") }}
          <input
            type="password"
            name="repeat-password"
            v-model="repeat"
            required
            autocomplete="new-password"
            :disabled="busy"
          />
        </label>
      </template>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-else-if="signedOut" role="status">
        {{
          t(
            "La sesión local terminó. Inicia sesión para continuar.",
            "Your local session ended. Sign in to continue.",
          )
        }}
      </p>
      <div>
        <button
          v-if="account"
          type="button"
          class="secondary"
          :disabled="busy"
          @click="cancel"
        >
          {{ t("Cancelar", "Cancel") }}
        </button>
        <button type="submit" class="primary" :disabled="busy">
          {{
            busy
              ? t("Verificando…", "Verifying…")
              : account
                ? t("Guardar contraseña", "Save password")
                : t("Entrar", "Sign in")
          }}<ArrowRight />
        </button>
      </div>
    </form>
    <a v-if="!account" href="#ayudar" class="public-entry">
      {{
        t(
          "Donar, ofrecer servicios o consultar mi ayuda",
          "Donate, volunteer or track my offer",
        )
      }}
      <ArrowRight />
    </a>
    <p class="session-note">
      <ShieldCheck />{{
        t(
          "Por seguridad, inicia sesión otra vez al recargar la página.",
          "For security, sign in again after reloading this page.",
        )
      }}
    </p>
  </section>
</template>

<style scoped>
.public-entry {
  min-height: 40px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 14px;
  font-weight: 700;
  color: var(--dark);
}
.public-entry svg {
  flex: 0 0 18px;
}
.access-gate {
  display: grid;
  gap: 17px;
  width: min(440px, 100%);
  padding: clamp(18px, 4vw, 30px);
  margin: clamp(18px, 4vw, 54px) auto;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 18px;
  box-shadow: 0 8px 24px #15353008;
  overflow-wrap: anywhere;
}
form {
  padding: 0;
}
.access-heading,
.session-note,
form > div {
  display: flex;
  align-items: center;
  gap: 12px;
}
.access-heading > span {
  display: grid;
  place-items: center;
  border-radius: 13px;
  background: var(--pale);
  color: var(--dark);
  width: 46px;
  height: 46px;
  flex-shrink: 0;
}
.access-heading svg:not(.terrain) {
  width: 23px;
  height: 23px;
}
.access-heading small {
  font-size: 12px;
  font-weight: 650;
  color: var(--teal);
}
h2 {
  font-size: 23px;
  margin-top: 2px;
}
p,
label small {
  color: var(--muted);
  line-height: 1.5;
  font-size: 14px;
}
label small {
  font-size: 12px;
  display: block;
  margin-top: 5px;
  font-weight: 450;
}
input {
  min-width: 0;
}
.secret-field {
  display: block;
  position: relative;
}
.secret-field input {
  padding-right: 50px;
}
.secret-field button {
  position: absolute;
  right: 0;
  top: 0;
  width: 46px;
  height: 100%;
  color: var(--dark);
}
form > div {
  flex-wrap: wrap;
  margin-top: 20px;
  gap: 9px;
}
.primary {
  flex: 1 1 auto;
}
[role="alert"] {
  color: #932d24;
}
.session-note {
  padding-top: 15px;
  border-top: 1px solid var(--line);
  font-size: 12px;
  gap: 9px;
}
.session-note svg {
  color: var(--teal);
}
</style>
