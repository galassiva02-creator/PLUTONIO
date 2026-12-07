// Unico passaggio tra interfaccia e core. L'interfaccia non tocca mai file o database.
import type { AppError } from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

function asAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "code" in e && "message" in e) return e as AppError;
  return { code: "internal", message: "Errore imprevisto.", details: { cause: String(e) }, retryable: false };
}

export async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const request = { command, args };
  if (window.__TAURI_INTERNALS__) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      return await invoke<T>("ipc", { request });
    } catch (e) {
      throw asAppError(e);
    }
  }
  if (import.meta.env.DEV) {
    // Solo in sviluppo: ponte locale verso il core (app/devbridge).
    const res = await fetch("/ipc", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(request) });
    const body = await res.json();
    if (body.ok) return body.data as T;
    throw asAppError(body.error);
  }
  throw asAppError("core non raggiungibile");
}
