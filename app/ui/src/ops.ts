// 1.8.0 (FR-084, FR-085, FR-086): operazioni, notifiche e diagnostica in un posto solo.
//
// - Ogni operazione che cambia qualcosa ha un nome, un gruppo e una notifica con quattro stati
//   (in corso, completata, non riuscita, annullata).
// - La stessa operazione premuta due volte non parte due volte; due operazioni dello stesso gruppo non partono
//   insieme (gruppi diversi sì). Il core ha lo stesso controllo per i cambiamenti a Claude Code (cc_lock.rs).
// - La Diagnostica tiene le ultime operazioni e gli errori con i dettagli tecnici, solo in memoria.
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { AppError } from "./types";

export type OpGroup = "claude" | "brain" | "library" | "orchestrator" | "ecosystem" | "data" | "free";
export type OpState = "running" | "done" | "failed" | "cancelled" | "blocked";

export const GROUP_LABEL: Record<OpGroup, string> = {
  claude: "Claude Code", brain: "Second Brain", library: "Libreria", orchestrator: "Orchestratore", ecosystem: "Più computer", data: "Dati", free: "Plutonio",
};

export interface Toast {
  id: number;
  label: string;
  group: OpGroup;
  state: OpState;
  text: string;
  progress?: string;
  error?: AppError;
  /** Messaggio di pagina (vecchio «avviso»): sparisce cambiando schermata. */
  page?: boolean;
  at: number;
}

export interface DiagEntry {
  id: number;
  at: string;
  kind: "operation" | "call";
  label: string;
  state: OpState | "ok" | "error";
  ms?: number;
  code?: string;
  message?: string;
  details?: unknown;
}

const MAX_DIAG = 200;
let toasts: Toast[] = [];
let diag: DiagEntry[] = [];
let seq = 1;
const running = new Map<string, { group: OpGroup; label: string }>();
const listeners = new Set<() => void>();
let snapshot = { toasts, diag, running: new Map(running) };

function emit() {
  snapshot = { toasts, diag, running: new Map(running) };
  listeners.forEach((l) => l());
}
function subscribe(l: () => void) {
  listeners.add(l);
  return () => { listeners.delete(l); };
}
const getSnapshot = () => snapshot;

/** Segreti mascherati prima di finire nella Diagnostica (stesse regole del registro: token GitHub e simili). */
const SECRET = /(gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9-]{20,}|xox[abp]-[A-Za-z0-9-]{10,})/g;
export function maskSecrets<T>(v: T): T {
  if (v == null) return v;
  try {
    return JSON.parse(JSON.stringify(v).replace(SECRET, "«segreto nascosto»")) as T;
  } catch {
    return v;
  }
}

export function logDiag(e: Omit<DiagEntry, "id" | "at">) {
  diag = [{ ...maskSecrets(e), id: seq++, at: new Date().toISOString() }, ...diag].slice(0, MAX_DIAG);
  emit();
}
export function clearDiag() {
  diag = [];
  emit();
}

const timers = new Map<number, number>();
function autoClose(id: number, ms: number) {
  const old = timers.get(id);
  if (old) window.clearTimeout(old);
  timers.set(id, window.setTimeout(() => dismiss(id), ms));
}
function put(t: Toast) {
  // Lo stesso esito ripetuto (es. due «Ripara» finiti uguali) prende il posto del vecchio invece di impilarsi.
  if (t.state !== "running") toasts = toasts.filter((x) => x.id === t.id || x.state === "running" || x.label !== t.label || x.text !== t.text || x.state !== t.state);
  const j = toasts.findIndex((x) => x.id === t.id);
  toasts = j >= 0 ? toasts.map((x) => (x.id === t.id ? t : x)) : [...toasts, t].slice(-5);
  emit();
}
export function dismiss(id: number) {
  toasts = toasts.filter((t) => t.id !== id);
  timers.delete(id);
  emit();
}
/** Cambiando schermata spariscono i messaggi di pagina; le operazioni in corso restano. */
export function clearPageToasts() {
  if (!toasts.some((t) => t.page)) return;
  toasts = toasts.filter((t) => !t.page);
  emit();
}

export function errorOf(e: unknown): AppError {
  const err = e as Partial<AppError> | undefined;
  if (err && typeof err === "object" && typeof err.message === "string") {
    return { code: (err.code ?? "internal") as AppError["code"], message: err.message, details: (err.details ?? {}) as Record<string, unknown>, retryable: !!err.retryable };
  }
  return { code: "internal", message: "È successo un errore imprevisto.", details: { cause: String(e) }, retryable: false };
}

/** Messaggio di pagina riuscito (il vecchio `shell.say`). */
export function pageOk(text: string) {
  // Un messaggio uguale a quello già mostrato non si ripete.
  toasts = toasts.filter((t) => !(t.page && t.state === "done"));
  const id = seq++;
  put({ id, label: "", group: "free", state: "done", text, page: true, at: Date.now() });
  autoClose(id, 12_000);
}
/** Errore di pagina (il vecchio `shell.fail`): resta finché non lo chiudi o cambi schermata. */
export function pageFail(e: unknown) {
  const err = errorOf(e);
  toasts = toasts.filter((t) => !(t.page && t.state === "failed"));
  put({ id: seq++, label: "", group: "free", state: "failed", text: err.message, error: err, page: true, at: Date.now() });
  logDiag({ kind: "operation", label: "Messaggio d'errore", state: "failed", code: err.code, message: err.message, details: err.details });
}

export interface OpHandle {
  progress: (text: string) => void;
  done: (text?: string) => void;
  fail: (e: unknown) => void;
  cancel: (text?: string) => void;
}

/** Chi sta già lavorando in un gruppo, se qualcuno. */
export function busyIn(group: OpGroup): string | null {
  if (group === "free") return null;
  for (const r of running.values()) if (r.group === group) return r.label;
  return null;
}

/**
 * Apre un'operazione. Ritorna `null` se la stessa è già in corso (doppio clic) o se il suo gruppo è occupato
 * (in quel caso lo dice con una notifica «non avviata»).
 */
export function opStart(key: string, label: string, group: OpGroup): OpHandle | null {
  if (running.has(key)) return null;
  const other = busyIn(group);
  if (other) {
    const id = seq++;
    put({ id, label, group, state: "blocked", text: `Non avviata: c'è già «${other}» in corso (${GROUP_LABEL[group]}). Riprova quando ha finito.`, at: Date.now() });
    autoClose(id, 8_000);
    logDiag({ kind: "operation", label, state: "blocked", message: `gruppo ${group} occupato da «${other}»` });
    return null;
  }
  const id = seq++;
  const started = performance.now();
  running.set(key, { group, label });
  put({ id, label, group, state: "running", text: "In corso…", at: Date.now() });
  let closed = false;
  const end = (state: OpState, text: string, error?: AppError) => {
    if (closed) return;
    closed = true;
    running.delete(key);
    put({ id, label, group, state, text, error, at: Date.now() });
    if (state === "done" || state === "cancelled") autoClose(id, 6_000);
    logDiag({ kind: "operation", label, state, ms: Math.round(performance.now() - started), code: error?.code, message: error ? error.message : text, details: error?.details });
  };
  return {
    progress: (text) => {
      if (closed) return;
      const cur = toasts.find((t) => t.id === id);
      if (cur && cur.progress !== text) put({ ...cur, progress: text });
    },
    done: (text) => end("done", text ?? "Completata."),
    fail: (e) => {
      const err = errorOf(e);
      // Il core rifiuta con «conflict» quando un'altra operazione sta cambiando Claude Code: non è un guasto.
      end(err.code === "conflict" ? "blocked" : err.code === "cancelled" ? "cancelled" : "failed", err.message, err);
    },
    cancel: (text) => end("cancelled", text ?? "Annullata."),
  };
}

/**
 * Esegue `fn` come operazione con notifica. Doppio clic: la seconda pressione non fa nulla.
 * Ritorna il risultato, oppure `undefined` se non è partita o non è riuscita.
 */
export async function runOp<T>(
  key: string,
  label: string,
  group: OpGroup,
  fn: (h: OpHandle) => Promise<T>,
  success?: string | ((r: T) => string),
): Promise<T | undefined> {
  const h = opStart(key, label, group);
  if (!h) return undefined;
  try {
    const r = await fn(h);
    h.done(typeof success === "function" ? success(r) : success);
    return r;
  } catch (e) {
    h.fail(e);
    return undefined;
  }
}

export function useOps() {
  return useSyncExternalStore(subscribe, getSnapshot);
}

/** Vero mentre l'operazione `key` è in corso (per disattivare il pulsante che l'ha avviata). */
export function useOpBusy(key: string): boolean {
  return useOps().running.has(key);
}
/** Nome dell'operazione in corso nel gruppo, se c'è. */
export function useGroupBusy(group: OpGroup): string | null {
  const { running: r } = useOps();
  for (const v of r.values()) if (v.group === group) return v.label;
  return null;
}

/**
 * Risposte vecchie scartate (FR-086): la promessa avvolta si risolve solo se è l'ultima chiesta e la schermata
 * è ancora aperta; altrimenti non si risolve mai, così non sovrascrive dati più nuovi.
 */
export function useLatest() {
  const n = useRef(0);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => { alive.current = false; };
  }, []);
  return useCallback(<T,>(p: Promise<T>): Promise<T> => {
    const mine = ++n.current;
    return new Promise<T>((resolve, reject) => {
      p.then(
        (v) => { if (alive.current && mine === n.current) resolve(v); },
        (e) => { if (alive.current && mine === n.current) reject(e); },
      );
    });
  }, []);
}

/** Valore che segue `value` dopo una pausa nella scrittura (ricerca mentre si scrive). */
export function useDebounced<T>(value: T, ms = 250): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = window.setTimeout(() => setV(value), ms);
    return () => window.clearTimeout(t);
  }, [value, ms]);
  return v;
}

// ---------------------------------------------------------------- Richieste che cambiano qualcosa (FR-084)

/** Gruppo dei comandi del core che cambiano qualcosa. «Ripara» e «Prepara tutto» hanno la loro operazione. */
const CALL_GROUP: Record<string, OpGroup> = {};
const CALL_LABEL: Record<string, string> = {
  install_run: "Modifica a Claude Code", install_existing_remove: "Rimozione da Claude Code", install_existing_restore: "Rimessa in Claude Code",
  install_connector_add: "Aggiunta di un connettore", install_connector_remove: "Rimozione di un connettore", install_program_install: "Installazione di un programma",
  install_program_uninstall: "Disinstallazione di un programma", install_hooks_deploy: "Hook di Plutonio", install_hooks_remove: "Hook di Plutonio",
  install_plugin_toggle: "Accensione di un plugin", install_module_deploy: "Modulo", install_module_toggle: "Modulo", install_module_connector: "Connettore di un modulo",
  install_module_foreign_toggle: "Plugin di un modulo", install_reset_apply: "Ripristino di Claude Code", install_reset_restore: "Ripristino: rimetti com'era", install_reset_delete: "Copia del ripristino eliminata", setup_bulk_remove: "Pulizia in blocco", setup_bulk_restore: "Pulizia in blocco: rimessa",
  setup_cleanup_apply: "Pulizia", setup_cleanup_restore: "Pulizia: rimessa", setup_space_disable: "Spegnimento di plugin", setup_space_enable: "Riaccensione di un plugin",
  setup_hooks_accept: "Accettazione degli hook", setup_hooks_toggle: "Hook di Plutonio", setup_permissions_apply: "Regole di permesso", setup_modules_set: "Modulo",
  setup_modules_extra: "Modulo", setup_base_apply: "Aggiornamento della base", setup_base_apply_ecosystem: "Aggiornamento della base", setup_base_restore: "Base di prima",
  setup_align_modules_apply: "Allineamento dei moduli", skill_apply: "Skill negli altri programmi",
  brain_add_text: "Nota nel Second Brain", brain_add_paths: "File nel Second Brain", brain_index: "Indicizzazione del Second Brain", brain_model_download: "Modello locale",
  brain_restore: "Ripristino del Second Brain", brain_lesson_propose: "Lezione proposta", brain_proposal_decide: "Nota proposta",
  import_start: "Importazione", audit_start: "Verifica dei componenti", component_decide: "Decisione su un componente", catalog_load_fixtures: "Esempi nel catalogo", catalog_load_json: "Caricamento nel catalogo",
  collection_create: "Raccolta", collection_import: "Importazione di una raccolta",
  task_start: "Compito", task_approve: "Compito: applica", ecosystem_sync: "Sincronizzazione", ecosystem_create: "Ecosistema nuovo", ecosystem_join: "Collegamento all'ecosistema",
  backup_create: "Copia di sicurezza", backup_restore: "Ripristino dei dati",
  project_create: "Progetto nuovo", project_update: "Modifica del progetto", project_archive: "Archiviazione del progetto", settings_set: "Impostazione",
};
for (const k of Object.keys(CALL_LABEL)) {
  CALL_GROUP[k] = k.startsWith("brain_") ? "brain"
    : k.startsWith("import_") || k.startsWith("audit_") || k.startsWith("component_") || k.startsWith("catalog_") || k.startsWith("collection_") ? "library"
    : k.startsWith("task_") ? "orchestrator"
    : k.startsWith("ecosystem_") ? "ecosystem"
    : k.startsWith("backup_") || k.startsWith("project_") || k.startsWith("settings_") ? "data"
    : "claude";
}
/** Comandi che possono stare insieme ad altri dello stesso gruppo (operazioni brevi su voci diverse). */
const PARALLEL_OK = new Set(["brain_proposal_decide", "component_decide", "brain_add_text", "brain_lesson_propose", "project_create", "project_update", "project_archive", "settings_set"]);

export function groupOfCall(command: string): OpGroup | null {
  return CALL_GROUP[command] ?? null;
}

/**
 * Segna una richiesta che cambia qualcosa: la stessa richiesta ripetuta mentre la prima lavora non parte
 * (doppio clic); una richiesta di un gruppo occupato da un'altra non parte (risponde «conflict», come il core).
 * Se dura più di un secondo e mezzo, compare la notifica «in corso».
 */
export function trackCall(command: string, argsKey: string): { end: () => void } | { blocked: AppError } {
  const group = CALL_GROUP[command];
  const label = CALL_LABEL[command] ?? command;
  const key = `call:${command}:${argsKey}`;
  if (!PARALLEL_OK.has(command)) {
    const other = busyIn(group);
    if (other) {
      logDiag({ kind: "operation", label, state: "blocked", message: `gruppo ${group} occupato da «${other}»` });
      return { blocked: { code: "conflict", message: `Non avviata: c'è già «${other}» in corso (${GROUP_LABEL[group]}). Riprova quando ha finito.`, details: { command, busy: other }, retryable: true } };
    }
  }
  running.set(key, { group: PARALLEL_OK.has(command) ? "free" : group, label });
  emit();
  let toastId: number | null = null;
  const timer = window.setTimeout(() => {
    toastId = seq++;
    put({ id: toastId, label, group, state: "running", text: "In corso…", at: Date.now() });
  }, 1500);
  return {
    end: () => {
      window.clearTimeout(timer);
      running.delete(key);
      if (toastId != null) dismiss(toastId); else emit();
    },
  };
}
