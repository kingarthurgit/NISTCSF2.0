import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Tauri expects a fixed dev server port
export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Stop Vite from walking up and loading the parent repo's postcss.config.js;
  // Tailwind v4 runs via its Vite plugin, not PostCSS.
  css: { postcss: {} },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    target: "chrome105",
  },
});
