// Tipi condivisi (copia identica in electron-app/src/types.ts).
export type ToolName = "git" | "claude";
export interface SearchHit { id: number; title: string; snippet: string }
export interface SearchResult { hits: SearchHit[]; total: number; backendMs: number }
export interface ToolResult {
  program: string;
  ok: boolean;
  exitCode: number | null;
  stdout: string;
  stderr: string;
  backendMs: number;
}
export interface PlutonioApi {
  shell: string;
  search(query: string): Promise<SearchResult>;
  runTool(name: ToolName): Promise<ToolResult>;
  benchMode(): Promise<boolean>;
  markReady(): Promise<void>;
  benchDone(results: unknown): Promise<void>;
}
