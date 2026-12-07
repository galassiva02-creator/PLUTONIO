import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// In sviluppo le richieste vanno al ponte locale (app/devbridge); nell'app vera passano da Tauri.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    proxy: { "/ipc": "http://127.0.0.1:4599" },
  },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
});
