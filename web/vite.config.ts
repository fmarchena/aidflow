import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
export default defineConfig(({ mode }) => ({
  plugins: [vue()],
  build: {
    sourcemap: false,
    // Offline hand-off combines the files into a self-contained HTML document.
    ...(mode === "portable"
      ? {
          cssCodeSplit: false,
          rolldownOptions: { output: { codeSplitting: false } },
        }
      : {}),
  },
}));
