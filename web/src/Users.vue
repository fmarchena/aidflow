<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import {
  Eye,
  EyeOff,
  KeyRound,
  ListChecks,
  RefreshCw,
  Search,
  UserPlus,
  UsersRound,
  X,
} from "lucide-vue-next";
import { ApiError } from "./api";
import { useAuth, roles, roleName, type Role, type User } from "./auth";
import type { T } from "./scenario";

type Account = User & {
  active: boolean;
  revision: number;
  force_change: boolean;
  approved: boolean;
  mfa: boolean;
  locked: boolean;
  expired: boolean;
  sessions: number;
  last_login: number;
};
type Entry = {
  at: number;
  event: string;
  actor: string;
  target: string;
  detail: string;
};
type Issued = { user: User; temporary_password: string };
type Operation = "update" | "reset" | "revoke" | "activate";

const { t } = defineProps<{ t: T }>();
const { user, request, reauthenticate } = useAuth();
const proofRequired = ref(false);
const proofPassword = ref("");
const proofCode = ref("");
const needsApproval = ref(false);
const awaiting = computed(() =>
  accounts.value.filter((a) => a.active && !a.approved),
);
const newlyIssued = computed(() =>
  awaiting.value.find((a) => a.id === issued.value?.user.id),
);
function review() {
  const target = newlyIssued.value;
  if (!target) return;
  clearSecret();
  search.value = target.username;
  edit(target);
  action.value = "activate";
}
function clearProof() {
  proofPassword.value = proofCode.value = "";
  proofRequired.value = false;
}
async function confirmIdentity() {
  await run(async () => {
    try {
      await reauthenticate(proofPassword.value, proofCode.value);
      clearProof();
      notice.value = t(
        "Identidad confirmada. Revisa y confirma tu acción de nuevo.",
        "Identity verified. Review and confirm your action again.",
      );
    } finally {
      proofPassword.value = proofCode.value = "";
    }
  });
}
const admin = computed(() => user.value?.role === "admin");
const accounts = ref<Account[]>([]);
const events = ref<Entry[]>([]);
const busy = ref(false);
const issue = ref("");
const notice = ref("");
const search = ref("");
const creating = ref(false);
const username = ref("");
const role = ref<Role>("observer");
const selected = ref<Account>();
const active = ref(false);
const action = ref<Operation>();
const issued = ref<Issued>();
const reveal = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;
const filtered = computed(() => {
  const query = search.value.trim().toLowerCase();
  return (needsApproval.value ? awaiting.value : accounts.value).filter((u) =>
    [u.username, roleName(u.role, t)].some((s) =>
      s.toLowerCase().includes(query),
    ),
  );
});
const date = (ms: number) =>
  ms
    ? new Date(ms).toLocaleString(t("es-PA", "en-US"), {
        dateStyle: "medium",
        timeStyle: "short",
      })
    : t("Sin acceso previo", "Never signed in");
const eventName = (key: string) =>
  (
    ({
      bootstrap: t("Alta inicial", "Initial account"),
      login: t("Inicio de sesión", "Signed in"),
      denied: t("Acceso rechazado", "Sign-in denied"),
      logout: t("Cierre de sesión", "Signed out"),
      locked: t("Bloqueo temporal", "Temporary lock"),
      create: t("Alta de cuenta", "Account created"),
      activate: t("Activación manual", "Account approved"),
      reauth: t("Identidad confirmada", "Identity verified"),
      mfa_start: t("Inicio de configuración TOTP", "TOTP setup started"),
      mfa_enabled: t(
        "Doble verificación activa",
        "Two-step verification enabled",
      ),
      mfa_rejected: t(
        "Código de configuración rechazado",
        "Setup code rejected",
      ),
      mfa_renewed: t("Códigos renovados", "Recovery codes renewed"),
      mfa_disabled: t(
        "Doble verificación desactivada",
        "Two-step verification disabled",
      ),
      recovery_used: t(
        "Código de recuperación consumido",
        "Recovery code used",
      ),
      update: t("Cuenta actualizada", "Account updated"),
      disable: t("Cuenta desactivada", "Account disabled"),
      revoke: t("Sesiones cerradas", "Sessions revoked"),
      reset: t("Clave temporal emitida", "Temporary password issued"),
      password: t("Cambio de contraseña", "Password changed"),
    }) as Record<string, string>
  )[key] || key;
const state = (u: Account) =>
  !u.active
    ? t("Inactiva", "Inactive")
    : u.locked
      ? t("Bloqueada 15 min", "Locked 15 min")
      : u.expired
        ? t("Clave vencida", "Password expired")
        : !u.approved
          ? t("Activación pendiente", "Activation pending")
          : u.force_change
            ? t("Debe cambiar la contraseña", "Password change required")
            : t("Activa", "Active");
const confirmation = computed(() => {
  switch (action.value) {
    case "activate":
      return t(
        "Confirma la identidad y el rol. Podrás incorporar la cuenta al equipo. Para entrar y realizar entregas deberá sustituir su contraseña temporal.",
        "Verify the identity and role. The account can then join a team. Field access and deliveries require a personal password.",
      );
    case "reset":
      return t(
        "Se cerrarán sus sesiones y se emitirá una contraseña temporal. La anterior dejará de funcionar.",
        "Their sessions will close and a temporary password will replace the current password.",
      );
    case "revoke":
      return t(
        "Se cerrarán todas sus sesiones. Podrá volver a entrar con su contraseña.",
        "All their sessions will close. They can sign back in with their password.",
      );
    default:
      return (
        (active.value ? roleName(role.value, t) : t("Desactivar", "Disable")) +
        ". " +
        t(
          "Se cerrarán todas sus sesiones y se revisará el acceso GPS.",
          "All their sessions will close and GPS access will be rechecked.",
        )
      );
  }
});
function clearSecret() {
  clearTimeout(timer);
  reveal.value = false;
  issued.value = undefined;
}
onUnmounted(clearSecret);
function edit(u?: Account) {
  selected.value = u;
  action.value = undefined;
  creating.value = false;
  role.value = u?.role ?? "observer";
  active.value = u?.active ?? true;
  username.value = "";
  issue.value = notice.value = "";
}
async function refresh() {
  const [list, log] = await Promise.all([
    admin.value ? request<Account[]>("/auth/users") : Promise.resolve([]),
    request<Entry[]>("/auth/audit"),
  ]);
  accounts.value = list;
  events.value = log;
}
async function run(fn: () => Promise<void>) {
  if (busy.value) return;
  issue.value = notice.value = "";
  busy.value = true;
  try {
    await fn();
  } catch (e) {
    const status = e instanceof ApiError ? e.status : 0;
    if (status === 412) {
      proofRequired.value = true;
    } else if ((status === 403 || status === 428) && proofRequired.value)
      issue.value = t(
        "Verifica tu contraseña y, si tienes doble verificación, usa un código nuevo.",
        "Check your password and, if using two-step verification, enter a fresh code.",
      );
    else if (status === 409)
      issue.value = creating.value
        ? t(
            "Ese usuario ya existe. Usa un nombre distinto.",
            "That username already exists. Choose a different name.",
          )
        : t(
            "La cuenta cambió. Cierra la edición y actualiza la lista.",
            "The account changed. Close the editor and refresh the list.",
          );
    else if (status === 422)
      issue.value = t(
        "Revisa el usuario y el rol.",
        "Check the username and role.",
      );
    else if (status === 403)
      issue.value = t(
        "Tu cuenta no tiene permiso para esta acción.",
        "Your account cannot perform this action.",
      );
    else if (status === 429)
      issue.value = t(
        "Servicio ocupado. Intenta de nuevo en un momento.",
        "Service busy. Try again shortly.",
      );
    else
      issue.value = t(
        "No se pudo confirmar la operación. Actualiza antes de repetirla.",
        "Could not confirm this request. Refresh before trying again.",
      );
  } finally {
    busy.value = false;
  }
}
async function apply() {
  await run(async () => {
    const u = selected.value;
    let result: Issued | undefined;
    if (creating.value)
      result = await request<Issued>("/auth/create", {
        username: username.value.trim().toLowerCase(),
        role: role.value,
      });
    else if (u && action.value) {
      const target = { id: u.id, revision: u.revision };
      if (action.value === "reset")
        result = await request<Issued>("/auth/reset", target);
      else if (action.value === "activate")
        await request("/auth/activate", target);
      else if (action.value === "revoke") await request("/auth/revoke", target);
      else
        await request("/auth/update", {
          ...target,
          role: role.value,
          active: active.value,
        });
    } else return;
    const approved = action.value === "activate";
    if (approved) needsApproval.value = false;
    edit();
    if (result) {
      issued.value = result;
      timer = setTimeout(clearSecret, 120000);
    } else
      notice.value = approved
        ? t(
            "Cuenta activada. Debe cambiar su contraseña antes de operar.",
            "Account approved. A password change is required before field access.",
          )
        : t("Cambio registrado.", "Change saved.");
    await refresh();
  });
}
onMounted(() => run(refresh));
</script>

<template>
  <section class="users-admin" aria-labelledby="users-title" :aria-busy="busy">
    <div class="users-top">
      <h2 id="users-title">
        <UsersRound />{{
          admin
            ? t("Cuentas y permisos", "Accounts and permissions")
            : t("Auditoría de acceso", "Access audit")
        }}
      </h2>
      <div class="users-actions" v-if="!selected && !creating && !issued">
        <button
          type="button"
          class="secondary"
          :disabled="busy"
          @click="run(refresh)"
        >
          <RefreshCw />{{ t("Actualizar", "Refresh") }}
        </button>
        <button
          type="button"
          v-if="admin"
          class="primary"
          :disabled="busy"
          @click="
            edit();
            creating = true;
          "
        >
          <UserPlus />{{ t("Crear cuenta", "Create account") }}
        </button>
      </div>
    </div>
    <p v-if="issue" role="alert">{{ issue }}</p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <form
      v-if="proofRequired"
      class="users-form"
      @submit.prevent="confirmIdentity"
    >
      <h3>{{ t("Confirma tu identidad", "Verify your identity") }}</h3>
      <p>
        {{
          t(
            "Pasaron más de 10 minutos desde la última verificación. Confirma tu identidad para gestionar cuentas.",
            "More than 10 minutes have passed since verification. Verify your identity to manage accounts.",
          )
        }}
      </p>
      <input
        type="hidden"
        name="username"
        autocomplete="username"
        :value="user?.username"
      />
      <div class="user-pair">
        <label
          >{{ t("Tu contraseña", "Your password")
          }}<input
            type="password"
            name="reauth-password"
            v-model="proofPassword"
            required
            autocomplete="current-password"
            :disabled="busy"
        /></label>
        <label
          >{{
            t(
              "Código si usas doble verificación",
              "Code if using two-step verification",
            )
          }}<input
            type="password"
            name="reauth-code"
            v-model.trim="proofCode"
            maxlength="48"
            autocomplete="one-time-code"
            :disabled="busy"
        /></label>
      </div>
      <div class="users-actions">
        <button class="primary" type="submit" :disabled="busy">
          {{ t("Verificar", "Verify") }}
        </button>
        <button
          class="secondary"
          type="button"
          :disabled="busy"
          @click="
            clearProof();
            edit();
          "
        >
          {{ t("Cancelar", "Cancel") }}
        </button>
      </div>
    </form>
    <div v-if="issued" class="users-form" role="status">
      <h3>
        <KeyRound />{{ t("Contraseña temporal de", "Temporary password for") }}
        {{ issued.user.username }}
      </h3>
      <p>
        {{
          t(
            "Compártela en privado. Caduca en 24 horas y requiere cambio al entrar. Desaparecerá de esta vista en 2 minutos.",
            "Share privately. It expires in 24 hours and must be changed at sign-in. This display will clear in 2 minutes.",
          )
        }}
      </p>
      <p v-if="newlyIssued">
        {{
          t(
            "Esta cuenta necesita activación manual antes de entrar.",
            "This account needs administrator approval before sign-in.",
          )
        }}
      </p>
      <div class="user-secret">
        <code aria-live="off">{{
          reveal ? issued.temporary_password : "••••••••••••"
        }}</code>
        <button type="button" class="secondary" @click="reveal = !reveal">
          <EyeOff v-if="reveal" /><Eye v-else />{{
            reveal ? t("Ocultar", "Hide") : t("Mostrar", "Show")
          }}
        </button>
        <button
          v-if="newlyIssued"
          class="primary"
          type="button"
          :disabled="busy"
          @click="review"
        >
          {{ t("Revisar activación", "Review activation") }}
        </button>
        <button type="button" class="secondary" @click="clearSecret">
          {{ t("Cerrar", "Close") }}
        </button>
      </div>
    </div>
    <template v-if="admin && !proofRequired">
      <form v-if="creating" class="users-form" @submit.prevent="apply">
        <h3>{{ t("Nueva cuenta", "New account") }}</h3>
        <p>
          {{
            t(
              "Revisa la identidad antes de activar una cuenta. Se requieren activación manual y cambio de contraseña.",
              "Verify identity before approval. Manual activation and a password change are required.",
            )
          }}
        </p>
        <div class="user-pair">
          <label
            >{{ t("Usuario", "Username") }}
            <input
              v-model="username"
              name="new-username"
              type="text"
              required
              minlength="3"
              maxlength="40"
              autocapitalize="none"
              pattern="[a-zA-Z0-9][a-zA-Z0-9._\-]{2,39}"
              :disabled="busy"
              autocomplete="off"
            />
            <small>{{
              t(
                "De 3 a 40 caracteres. Empieza con una letra o número. Puedes usar punto, guion y guion bajo.",
                "3–40 characters. Start with a letter or number. Dots, dashes and underscores are allowed.",
              )
            }}</small>
          </label>
          <label
            >{{ t("Rol", "Role")
            }}<select name="new-role" v-model="role" :disabled="busy">
              <option v-for="r in roles" :key="r" :value="r">
                {{ roleName(r, t) }}
              </option>
            </select></label
          >
        </div>
        <p v-if="role === 'admin'">
          {{
            t(
              "Este rol tiene acceso a todas las operaciones y cuentas.",
              "This role can access every operation and manage accounts.",
            )
          }}
        </p>
        <div class="users-actions">
          <button type="submit" class="primary" :disabled="busy">
            {{
              t("Generar contraseña temporal", "Generate temporary password")
            }}
          </button>
          <button
            type="button"
            class="secondary"
            :disabled="busy"
            @click="edit()"
          >
            {{ t("Cancelar", "Cancel") }}
          </button>
        </div>
      </form>
      <div v-else-if="!issued" class="users-search">
        <button
          type="button"
          class="secondary"
          :disabled="!!selected"
          :aria-pressed="needsApproval"
          @click="
            needsApproval = !needsApproval;
            search = '';
          "
        >
          {{
            needsApproval
              ? t("Ver todas", "View all")
              : t("Pendientes", "Pending")
          }}
          · {{ awaiting.length }}
        </button>
        <Search /><input
          type="search"
          :aria-label="t('Buscar cuenta', 'Search accounts')"
          :placeholder="
            t('Buscar por usuario o rol', 'Search username or role')
          "
          v-model="search"
          :disabled="!!selected"
        />
        <strong>{{ filtered.length }} / {{ accounts.length }}</strong>
      </div>
      <div class="users-list" v-if="!issued && !creating">
        <p v-if="!filtered.length">
          {{
            busy
              ? t("Cargando…", "Loading…")
              : t("No hay coincidencias.", "No matches.")
          }}
        </p>
        <article v-for="u in filtered" :key="u.id">
          <div class="user-summary">
            <div>
              <strong>{{ u.username }}</strong>
              <p>{{ roleName(u.role, t) }}</p>
              <small v-if="u.mfa">{{
                t("Doble verificación", "Two-step verification")
              }}</small>
            </div>
            <div>
              <span :class="{ ok: u.active && !u.locked && !u.force_change }">{{
                state(u)
              }}</span>
            </div>
            <div>
              <b
                >{{ u.sessions }}
                {{
                  u.sessions === 1
                    ? t("sesión", "session")
                    : t("sesiones", "sessions")
                }}</b
              >
              <p>{{ date(u.last_login) }}</p>
            </div>
            <button
              v-if="u.id !== user?.id"
              type="button"
              class="secondary"
              :disabled="busy || (!!selected && selected.id !== u.id)"
              :aria-expanded="selected?.id === u.id"
              @click="edit(selected?.id === u.id ? undefined : u)"
            >
              <X v-if="selected?.id === u.id" />{{
                selected?.id === u.id
                  ? t("Cerrar", "Close")
                  : t("Gestionar", "Manage")
              }}
            </button>
            <small v-else>{{ t("Tu cuenta", "Your account") }}</small>
          </div>
          <div v-if="selected?.id === u.id" class="users-form">
            <template v-if="!action">
              <p v-if="!u.approved && u.expired">
                {{
                  t(
                    "Restablece la contraseña vencida antes de activar la cuenta.",
                    "Reset the expired password before approving the account.",
                  )
                }}
              </p>
              <div class="user-pair">
                <label
                  >{{ t("Rol", "Role")
                  }}<select name="edit-role" v-model="role">
                    <option v-for="r in roles" :key="r" :value="r">
                      {{ roleName(r, t) }}
                    </option>
                  </select></label
                >
                <label
                  >{{ t("Estado", "Status")
                  }}<select name="edit-active" v-model="active">
                    <option :value="true">{{ t("Activa", "Active") }}</option>
                    <option :value="false">
                      {{ t("Inactiva", "Inactive") }}
                    </option>
                  </select></label
                >
              </div>
              <div class="users-actions">
                <button
                  v-if="!u.approved"
                  type="button"
                  class="primary"
                  :disabled="
                    busy ||
                    !u.active ||
                    u.expired ||
                    active !== u.active ||
                    role !== u.role
                  "
                  @click="action = 'activate'"
                >
                  {{ t("Activar cuenta", "Activate account") }}
                </button>
                <button
                  type="button"
                  class="primary"
                  :disabled="busy || (role === u.role && active === u.active)"
                  @click="action = 'update'"
                >
                  {{ t("Guardar", "Save") }}
                </button>
                <button
                  type="button"
                  class="secondary"
                  :disabled="busy || !u.active"
                  @click="action = 'reset'"
                >
                  {{ t("Restablecer contraseña", "Reset password") }}
                </button>
                <button
                  type="button"
                  class="secondary"
                  :disabled="busy || !u.active"
                  @click="action = 'revoke'"
                >
                  {{ t("Cerrar sesiones", "Revoke sessions") }}
                </button>
              </div>
            </template>
            <template v-else>
              <p>
                <strong>{{ u.username }}</strong> · {{ roleName(u.role, t) }}
              </p>
              <p>{{ confirmation }}</p>
              <div class="users-actions">
                <button
                  type="button"
                  class="primary"
                  :disabled="busy"
                  @click="apply"
                >
                  {{ t("Confirmar", "Confirm") }}
                </button>
                <button
                  type="button"
                  class="secondary"
                  :disabled="busy"
                  @click="action = undefined"
                >
                  {{ t("Cancelar", "Cancel") }}
                </button>
              </div>
            </template>
          </div>
        </article>
      </div>
    </template>
    <details :open="!admin">
      <summary>
        <ListChecks />{{ t("Registro de acceso", "Access log") }} ·
        {{ events.length }}
      </summary>
      <p>
        {{
          t(
            "Hasta 100 eventos recientes en la hora local del dispositivo.",
            "Up to 100 recent events in the device's local time.",
          )
        }}
      </p>
      <div class="audit-list">
        <div v-for="(e, i) in events" :key="i">
          <time>{{ date(e.at) }}</time>
          <b>{{ eventName(e.event) }}</b>
          <span
            >{{ e.actor || "—"
            }}<template v-if="e.target && e.actor !== e.target">
              → {{ e.target }}</template
            ></span
          >
          <small>{{
            e.detail === "temporary"
              ? t("Temporal", "Temporary")
              : roles.find((r) => r === e.detail)
                ? roleName(e.detail as Role, t)
                : ""
          }}</small>
        </div>
      </div>
    </details>
  </section>
</template>

<style scoped>
.users-admin {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 18px;
  border: 1px solid var(--line);
  padding: clamp(15px, 2.3vw, 28px);
  background: #fff;
  border-radius: 16px;
  overflow-wrap: anywhere;
}
.users-top,
.users-actions,
.user-secret,
.users-search,
summary,
h3 {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.users-top {
  justify-content: space-between;
}
.users-admin p,
small,
time {
  font-size: 13px;
  color: var(--muted);
  line-height: 1.5;
}
h3 {
  margin: 0;
  font-size: 16px;
}
.users-admin [role="alert"] {
  color: #992f21;
}
.users-admin [role="status"] {
  color: var(--dark);
}
.users-form {
  background: #f2f8f6;
  padding: 16px;
  border: 1px solid #d5e7e3;
  border-radius: 12px;
  display: grid;
  gap: 13px;
  grid-template-columns: minmax(0, 1fr);
}
.user-pair {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(230px, 100%), 1fr));
  gap: 12px;
}
.users-form label {
  margin: 0;
  min-width: 0;
}
.users-admin small {
  font-size: 12px;
  font-weight: 450;
}
.user-secret code {
  background: #fff;
  padding: 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  user-select: all;
  letter-spacing: 0.035em;
  font-size: 15px;
}
.users-search input {
  margin: 0;
  flex: 1;
  min-width: 120px;
  font-size: 14px;
}
.users-search strong {
  font-size: 12px;
  color: var(--muted);
}
.users-search svg,
.users-form svg,
summary svg {
  color: var(--teal);
}
.users-list article {
  border-top: 1px solid var(--line);
  padding: 14px 0;
}
.user-summary,
.audit-list > div {
  display: grid;
  grid-template-columns: 1.3fr 1fr 1.15fr minmax(110px, 0.8fr);
  gap: 12px;
  align-items: center;
}
.user-summary > div,
.audit-list > div > * {
  min-width: 0;
}
.user-summary span {
  display: inline-block;
  padding: 5px 9px;
  border-radius: 8px;
  font-size: 12px;
  background: #fff2df;
  color: #794407;
  font-weight: 650;
}
.user-summary span.ok {
  background: var(--pale);
  color: var(--dark);
}
.user-summary b,
.audit-list {
  font-size: 13px;
}
.user-summary button,
.user-summary small {
  justify-self: end;
}
.user-summary + .users-form {
  margin-top: 12px;
}
summary {
  color: var(--teal);
  cursor: pointer;
  font-weight: 650;
  margin: 8px 0;
}
summary::after {
  content: "+";
  margin-left: auto;
}
details[open] > summary::after {
  content: "−";
}
.audit-list > div {
  border-top: 1px solid var(--line);
  padding: 12px 0;
}
.audit-list {
  margin-top: 12px;
  max-height: 480px;
  overflow: auto;
}
@media (max-width: 760px) {
  .user-summary,
  .audit-list > div {
    grid-template-columns: 1fr 1fr;
  }
  .user-summary div:nth-child(2) {
    justify-self: end;
  }
  .users-actions > * {
    flex: 1 1 auto;
  }
  .users-form {
    padding: 12px;
  }
  .user-pair input,
  .user-pair select {
    font-size: 16px;
    min-width: 0;
  }
}
</style>
