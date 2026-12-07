// Ponte tipizzato verso il backend Rust (comandi Tauri).
import { invoke } from "@tauri-apps/api/core";
import type { PlutonioApi, SearchResult, ToolName, ToolResult } from "./types";

export const api: PlutonioApi = {
  shell: "Tauri",
  search: (query: string) => invoke<SearchResult>("search", { query }),
  runTool: (name: ToolName) => invoke<ToolResult>("run_tool", { name }),
  benchMode: () => invoke<boolean>("bench_mode"),
  markReady: () => invoke<void>("mark_ready"),
  benchDone: (results: unknown) => invoke<void>("bench_done", { results }),
};
