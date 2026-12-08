// Ponte tipizzato verso il processo principale (esposto da preload.js).
import type { PlutonioApi } from "./types";

declare global {
  interface Window {
    plutonio: Omit<PlutonioApi, "shell">;
  }
}

const p = window.plutonio;
export const api: PlutonioApi = {
  shell: "Electron",
  search: (query) => p.search(query),
  runTool: (name) => p.runTool(name),
  benchMode: () => p.benchMode(),
  markReady: () => p.markReady(),
  benchDone: (results) => p.benchDone(results),
};
