import { defineAsyncComponent, defineComponent, h, type Component } from "vue";
import { AlertCircle, RotateCw } from "lucide-vue-next";

const Failure = defineComponent({
  setup() {
    const en = document.documentElement.lang.startsWith("en");
    return () =>
      h("div", { class: "load-trouble panel", role: "alert" }, [
        h(AlertCircle, { "aria-hidden": true }),
        h(
          "span",
          en
            ? "This view could not load. Reloading signs you out of Field."
            : "No se pudo cargar la vista. Recargar cierra la sesión de Campo.",
        ),
        h("button", { class: "secondary", onClick: () => location.reload() }, [
          h(RotateCw, { "aria-hidden": true }),
          en ? "Reload" : "Recargar",
        ]),
      ]);
  },
});
export function view<C extends Component>(
  loader: () => Promise<{ default: C }>,
) {
  return defineAsyncComponent<C>({
    loader,
    errorComponent: Failure,
    loadingComponent: defineComponent({
      setup: () => () =>
        h(
          "div",
          { class: "load-wait", role: "status" },
          document.documentElement.lang.startsWith("en")
            ? "Loading…"
            : "Cargando…",
        ),
    }),
    delay: 180,
    timeout: 25000,
    onError(e, retry, fail, attempts) {
      if (
        attempts < 2 &&
        navigator.onLine &&
        /fetch|load|import/i.test(e.message)
      )
        setTimeout(retry, 500);
      else fail();
    },
  });
}
