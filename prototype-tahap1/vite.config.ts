import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Konfigurasi bersama: `npm run dev` (web/online) dan `npm run tauri dev` (desktop).
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ["VITE_", "TAURI_"],
  build: { target: "es2022", outDir: "dist" },
});
