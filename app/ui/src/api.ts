// Unico passaggio tra interfaccia e core. L'interfaccia non tocca mai file o database.
// 1.8.0 (FR-086): le letture brevi hanno un limite di tempo; un core che non risponde o una connessione
// persa diventano un errore chiaro invece di bloccare la schermata. Ogni errore finisce nella Diagnostica.
import type { AppError } from "./types";
import { groupOfCall, logDiag, trackCall } from "./ops";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

function asAppError(e: unknown): AppError {
  if (e && typeof e === "object" && "code" in e && "message" in e) return e as AppError;
  return { code: "internal", message: "Errore imprevisto.", details: { cause: String(e) }, retryable: false };
}

/**
 * Letture che devono rispondere in fretta: oltre il limite si smette di aspettare (il core continua da solo,
 * non si perde nulla). Le operazioni che cambiano qualcosa non hanno limite: si aspetta sempre la risposta vera,
 * per non dire «non riuscito» a qualcosa che invece è riuscito.
 */
// I «tick» non hanno limite: ogni passo di «Ripara» o del controllo può durare decine di secondi (GitHub,
// Claude Code). Nemmeno `import_preview`, che legge da GitHub.
const READ = /(_list|_get|_status|_last|_search|_summary|_preview|_items|_item|_questions|_graph|_report|_job|_runtime|_environment|_backups)$|^app_status$/;
const NO_LIMIT = new Set(["import_preview"]);
export const READ_TIMEOUT_MS = 60_000;
/** Solo per le prove: limite più corto. */
let readTimeout = READ_TIMEOUT_MS;
export function setReadTimeoutForTests(ms: number) {
  readTimeout = ms;
}

// Solo nel server di sviluppo (prove e2e): limite delle letture regolabile dalla pagina. Nell'app vera non c'è.
if (import.meta.env.DEV) (window as unknown as { __plutonioReadTimeout?: (ms: number) => void }).__plutonioReadTimeout = setReadTimeoutForTests;

export function isRead(command: string): boolean {
  return READ.test(command) && !NO_LIMIT.has(command);
}

function withTimeout<T>(p: Promise<T>, ms: number, command: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const t = window.setTimeout(() => reject({
      code: "network_unavailable",
      message: "Plutonio non risponde in tempo. Riprova tra poco: il lavoro in corso non si è perso.",
      details: { command, timeout_ms: ms },
      retryable: true,
    } satisfies AppError), ms);
    p.then((v) => { window.clearTimeout(t); resolve(v); }, (e) => { window.clearTimeout(t); reject(e); });
  });
}

async function raw<T>(command: string, args: Record<string, unknown>): Promise<T> {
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
    let res: Response;
    try {
      res = await fetch("/ipc", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(request) });
    } catch (e) {
      throw { code: "network_unavailable", message: "Non riesco a raggiungere il core di Plutonio. Controlla che l'app sia aperta e riprova.", details: { command, cause: String(e) }, retryable: true } satisfies AppError;
    }
    let body: { ok: boolean; data?: T; error?: unknown };
    try {
      body = await res.json();
    } catch (e) {
      throw { code: "network_unavailable", message: "Il core di Plutonio ha risposto in modo incompleto. Riprova.", details: { command, status: res.status, cause: String(e) }, retryable: true } satisfies AppError;
    }
    if (body.ok) return body.data as T;
    throw asAppError(body.error);
  }
  throw asAppError("core non raggiungibile");
}

/** Richieste che cambiano qualcosa ancora in corso: la stessa richiesta ripetuta riceve la stessa risposta. */
const inflight = new Map<string, Promise<unknown>>();
/**
 * Doppio clic «lento»: la stessa richiesta ripetuta entro 700 ms dalla fine della prima è lo stesso gesto,
 * non una richiesta nuova (prova T-133: tre clic rapidi creavano due copie di sicurezza).
 */
const REPEAT_MS = 700;
const recent = new Map<string, { at: number; result: Promise<unknown> }>();

export async function call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  const started = performance.now();
  const mutating = groupOfCall(command);
  let key = "";
  let tracked: { end: () => void } | null = null;
  if (mutating) {
    key = `${command}:${JSON.stringify(args)}`;
    const same = inflight.get(key);
    if (same) return same as Promise<T>; // doppio clic o invio ripetuto: niente seconda richiesta al core
    const r = recent.get(key);
    if (r && performance.now() - r.at < REPEAT_MS) return r.result as Promise<T>;
    const t = trackCall(command, JSON.stringify(args));
    if ("blocked" in t) {
      logDiag({ kind: "call", label: command, state: "error", ms: 0, code: t.blocked.code, message: t.blocked.message, details: t.blocked.details });
      throw t.blocked;
    }
    tracked = t;
  }
  // eslint-disable-next-line prefer-const
  let run!: Promise<T>;
  run = (async () => {
    try {
      const p = raw<T>(command, args);
      return await (isRead(command) ? withTimeout(p, readTimeout, command) : p);
    } catch (e) {
      const err = asAppError(e);
      logDiag({ kind: "call", label: command, state: "error", ms: Math.round(performance.now() - started), code: err.code, message: err.message, details: err.details });
      throw err;
    } finally {
      if (mutating) {
        inflight.delete(key);
        recent.set(key, { at: performance.now(), result: run });
        if (recent.size > 50) recent.delete(recent.keys().next().value as string);
      }
      tracked?.end();
    }
  })();
  if (mutating) inflight.set(key, run);
  return run;
}
