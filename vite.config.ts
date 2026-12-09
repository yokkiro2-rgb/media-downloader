import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { host: "127.0.0.1" },
  build: {
    target: "chrome105",
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("/node_modules/@radix-ui/")) return "radix";
        },
      },
    },
  },
});
