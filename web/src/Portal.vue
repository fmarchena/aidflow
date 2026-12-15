<script setup lang="ts">
import { view } from "./lazy";
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import {
  ArrowLeft,
  Globe2,
  KeyRound,
  ShieldEllipsis,
  LogOut,
  MapPinned,
  ShieldCheck,
  UsersRound,
} from "lucide-vue-next";
const App = view(() => import("./App.vue"));
const Community = view(() => import("./Community.vue"));
const Security = view(() => import("./Security.vue"));
import Login from "./Login.vue";
const Users = view(() => import("./Users.vue"));
const Field = view(() => import("./Field.vue"));
import { roleName, useAuth } from "./auth";

const { user, pending, token, logout } = useAuth();
const field = ref(location.hash === "#campo");
const community = ref(location.hash === "#ayudar");
const prefersEnglish = () =>
  (localStorage.getItem("lang") || navigator.language).slice(0, 2) !== "es";
const en = ref(prefersEnglish());
const t = (es: string, english: string) => (en.value ? english : es);
const section = ref<"field" | "users" | "password" | "security">("field");
const canManage = computed(
  () => user.value?.role === "admin" || user.value?.role === "auditor",
);
function language() {
  en.value = !en.value;
  document.documentElement.lang = t("es", "en");
  localStorage.setItem("lang", document.documentElement.lang);
}
function exit() {
  section.value = "field";
  void logout();
}
function show() {
  const next = location.hash === "#campo";
  const help = location.hash === "#ayudar";
  if (next === field.value && help === community.value) return;
  if (field.value && !next) exit();
  if (next || help) {
    en.value = prefersEnglish();
    document.documentElement.lang = t("es", "en");
  }
  field.value = next;
  community.value = help;
  window.scrollTo(0, 0);
}
function hide() {
  if (field.value && token.value) exit();
}
watch(
  () => user.value?.id,
  () => {
    section.value = "field";
  },
);
onMounted(() => {
  if (field.value || community.value)
    document.documentElement.lang = t("es", "en");
  window.addEventListener("hashchange", show);
  window.addEventListener("pagehide", hide);
});
onUnmounted(() => {
  window.removeEventListener("hashchange", show);
  window.removeEventListener("pagehide", hide);
  hide();
});
</script>
<template>
  <Community v-if="community" :t="t" :en="en" @language="language" />
  <App v-else-if="!field" />
  <template v-else>
    <header>
      <div class="wrap portal-top">
        <span class="brand"><img src="/mark.svg" alt="" />AidFlow</span>
        <a
          href="#simulador"
          class="back-sim"
          :title="
            user || pending
              ? t(
                  'Cerrar sesión y volver al simulador',
                  'Sign out and return to simulator',
                )
              : t('Volver al simulador', 'Return to simulator')
          "
        >
          <ArrowLeft />{{ t("Simulador", "Simulator") }}
        </a>
        <button
          type="button"
          class="portal-lang"
          @click="language"
          :title="t('Cambiar a inglés', 'Switch to Spanish')"
        >
          <Globe2 />{{ t("EN", "ES") }}
        </button>
      </div>
    </header>
    <main class="wrap portal-main">
      <div v-if="user" class="access-bar">
        <div class="identity">
          <ShieldCheck />
          <div>
            <strong>{{ user.username }}</strong><small>{{
              roleName(user.role, t)
            }}</small>
          </div>
        </div>
        <div class="access-actions">
          <button
            type="button"
            :aria-pressed="section === 'field'"
            @click="section = 'field'"
          >
            <MapPinned />{{ t("Campo", "Field") }}
          </button>
          <button
            type="button"
            v-if="canManage"
            :aria-pressed="section === 'users'"
            @click="section = 'users'"
          >
            <UsersRound />{{
              user.role === "admin"
                ? t("Usuarios", "Users")
                : t("Auditoría", "Audit")
            }}
          </button>
          <button
            type="button"
            :aria-pressed="section === 'password'"
            @click="section = 'password'"
          >
            <KeyRound />{{ t("Contraseña", "Password") }}
          </button>
          <button
            type="button"
            :aria-pressed="section === 'security'"
            @click="section = 'security'"
          >
            <ShieldEllipsis />{{ t("Seguridad", "Security") }}
          </button>
          <button type="button" @click="exit">
            <LogOut />{{ t("Salir", "Sign out") }}
          </button>
        </div>
      </div>
      <Login
        v-if="!user || section === 'password'"
        :t="t"
        @done="section = 'field'"
      />
      <Users v-else-if="section === 'users' && canManage" :t="t" />
      <Security v-else-if="section === 'security'" :t="t" />
      <Field v-else :t="t" />
    </main>
  </template>
</template>
<style scoped>
.portal-top,
.identity,
.access-bar,
.access-actions {
  display: flex;
  align-items: center;
}
.portal-top {
  min-height: 72px;
  gap: 24px;
}
.back-sim {
  margin-left: auto;
  color: var(--dark);
}
.portal-lang,
.back-sim {
  gap: 6px;
  font-size: 13px;
  min-height: 42px;
}
.portal-lang {
  color: var(--muted);
}
.portal-top .brand {
  display: inline-flex;
  align-items: center;
}
.portal-main {
  padding-block: 20px 42px;
}
.access-bar {
  gap: 16px;
  flex-wrap: wrap;
  justify-content: space-between;
  margin-bottom: 20px;
}
.identity {
  gap: 9px;
  min-width: 0;
  overflow-wrap: anywhere;
}
.identity svg:not(.terrain) {
  width: 24px;
  height: 24px;
  color: var(--teal);
}
.identity small {
  display: block;
  margin-top: 3px;
  color: var(--muted);
}
.access-actions {
  flex-wrap: wrap;
  gap: 5px;
}
.access-actions button {
  min-height: 40px;
  font-size: 13px;
  padding: 7px 12px;
  border-radius: 9px;
  color: #41555f;
  gap: 7px;
}
.access-actions button:hover,
.portal-lang:hover,
.back-sim:hover {
  color: var(--teal);
}
.access-actions [aria-pressed="true"] {
  background: var(--pale);
  color: var(--dark);
}
@media (max-width: 670px) {
  .portal-top {
    min-height: 57px;
    gap: 14px;
  }
  .portal-main {
    padding-block: 14px 28px;
  }
  .access-bar {
    gap: 11px;
  }
  .access-actions {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 5px;
  }
  .access-actions button {
    font-size: 12px;
    padding: 6px;
    flex: 1 1 auto;
    gap: 5px;
  }
}
@media (max-width: 670px) {
  .access-actions:has(button:nth-child(5)) {
    grid-template-columns: repeat(5, minmax(0, 1fr));
  }
  .access-actions button {
    flex-direction: column;
    padding: 8px 2px;
    font-size: clamp(10px, 2.2vw, 12px);
    overflow-wrap: anywhere;
    min-width: 0;
  }
  .access-actions button svg {
    width: 18px;
    height: 18px;
  }
}
@media (max-width: 445px) {
  .access-actions button {
    flex-direction: column;
    padding: 7px 3px;
    font-size: clamp(10px, 2.8vw, 11px);
  }
  .portal-top {
    gap: 10px;
  }
  .portal-top button,
  .back-sim {
    font-size: 12px;
    gap: 4px;
  }
}
@media (max-width: 345px) {
  .portal-top .brand {
    font-size: 20px;
    gap: 4px;
  }
  .portal-top .brand img {
    width: 25px;
  }
}
@media (max-width: 379px) {
  .access-actions:has(button:nth-child(5)) {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
}
</style>
<style>
.load-trouble,
.load-wait {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: 12px;
  padding: 24px;
  color: var(--muted);
}
.load-trouble span {
  max-width: 48ch;
}
@media (prefers-reduced-motion: reduce) {
  .portal-main * {
    transition: none !important;
    animation: none !important;
  }
}
</style>
