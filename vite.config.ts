import { defineConfig } from "vite";
import vue from "@vitejs/plugin-vue";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: ["es2021", "chrome105", "safari13"],
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (!id.includes("node_modules")) return undefined;
          if (id.includes("/konva/") || id.includes("/vue-konva/")) return "vendor-konva";
          if (id.includes("/vue/") || id.includes("/@vue/")) return "vendor-vue";
          if (id.includes("/lucide-vue-next/")) return "vendor-icons";
          if (id.includes("/vue-sonner/")) return "vendor-toast";
          return undefined;
        },
      },
    },
  },
});
