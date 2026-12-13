// Pezzi comuni dell'interfaccia (piano R.UI): icone disegnate nel codice, stato con colore e parola,
// e il controllo dello stato reale dell'ecosistema (§4-bis) usato dalla panoramica e da «Verifiche».
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import { opStart } from "../ops";
import type { Shell, Screen } from "../App";

export type IconName = "home" | "flow" | "atom" | "pulse" | "search" | "chevron" | "bolt" | "box" | "plug" | "spark" | "cloud" | "warning" | "monitor" | "up" | "rocket" | "plus" | "layers" | "shield" | "brain" | "gear" | "collapse" | "expand" | "check" | "alert" | "x" | "dot" | "refresh" | "wrench" | "arrow";

const PATHS: Record<IconName, string> = {
  home: "M4 11.5 12 5l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5h-5v5H5a1 1 0 0 1-1-1v-7.5Z",
  flow: "M6 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4Zm12 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4ZM8 7h5a3 3 0 0 1 3 3v5M6 9v6a2 2 0 0 0 2 2h8",
  atom: "M12 12m-1.6 0a1.6 1.6 0 1 0 3.2 0 1.6 1.6 0 1 0-3.2 0M12 4c4.4 0 8 3.6 8 8s-3.6 8-8 8-8-3.6-8-8 3.6-8 8-8ZM5.1 8c2.2-3.8 7.1-5.1 10.9-2.9M18.9 16c-2.2 3.8-7.1 5.1-10.9 2.9",
  pulse: "M3 12h4l2-5 4 10 2-5h6",
  search: "M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12Zm9 15-4.3-4.3",
  chevron: "M8 10l4 4 4-4",
  bolt: "M13 3 5 14h6l-1 7 8-11h-6l1-7Z",
  box: "M12 3 4 7v10l8 4 8-4V7l-8-4Zm-8 4 8 4 8-4M12 11v10",
  plug: "M9 3v5m6-5v5M7 8h10v3a5 5 0 0 1-10 0V8Zm5 8v5",
  spark: "M12 3v4m0 10v4M3 12h4m10 0h4M6.3 6.3l2.8 2.8m5.8 5.8 2.8 2.8m0-11.4-2.8 2.8m-5.8 5.8-2.8 2.8",
  cloud: "M7 18h10a4 4 0 0 0 .5-8A6 6 0 0 0 6 9.5 4.3 4.3 0 0 0 7 18Z",
  warning: "M12 8v5m0 3v.5M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z",
  monitor: "M4 5h16v11H4zM9 20h6m-3-4v4",
  up: "M7 17 17 7M9 7h8v8",
  rocket: "M5 15c-1.5 1.5-2 4-2 4s2.5-.5 4-2m3-9 4-4c2-2 5-2 5-2s0 3-2 5l-4 4m-7-3 3-3h3m4 4v3l-3 3m-4-4 4 4",
  plus: "M12 5v14M5 12h14",
  layers: "M12 3 3 8l9 5 9-5-9-5Zm-9 9 9 5 9-5M3 16l9 5 9-5",
  shield: "M12 3 5 6v5c0 4.5 3 8 7 10 4-2 7-5.5 7-10V6l-7-3Zm-3 9 2 2 4-4",
  brain: "M9 4a3 3 0 0 0-3 3 3 3 0 0 0-2 5 3 3 0 0 0 2 5 3 3 0 0 0 6 1V5a2 2 0 0 0-3-1Zm6 0a3 3 0 0 1 3 3 3 3 0 0 1 2 5 3 3 0 0 1-2 5 3 3 0 0 1-6 1",
  gear: "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Zm7.4 3a7.4 7.4 0 0 0-.1-1.3l2-1.6-2-3.4-2.4 1a7 7 0 0 0-2.2-1.3L14.3 3h-4l-.4 2.4a7 7 0 0 0-2.2 1.3l-2.4-1-2 3.4 2 1.6a7.4 7.4 0 0 0 0 2.6l-2 1.6 2 3.4 2.4-1a7 7 0 0 0 2.2 1.3l.4 2.4h4l.4-2.4a7 7 0 0 0 2.2-1.3l2.4 1 2-3.4-2-1.6c.1-.4.1-.9.1-1.3Z",
  collapse: "M15 6l-6 6 6 6",
  expand: "M9 6l6 6-6 6",
  check: "M5 12l5 5 9-10",
  alert: "M12 8v5m0 3v.5M10.3 4 2.5 18a2 2 0 0 0 1.7 3h15.6a2 2 0 0 0 1.7-3L13.7 4a2 2 0 0 0-3.4 0Z",
  x: "M6 6l12 12M18 6 6 18",
  dot: "M12 11a1 1 0 1 0 0 2 1 1 0 0 0 0-2Z",
  refresh: "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7",
  wrench: "M14.5 5.5a4 4 0 0 0 5 5L12 18a2.1 2.1 0 0 1-3-3l7.5-7.5a4 4 0 0 0-2-2ZM6 18l-2 2",
  arrow: "M5 12h14m-6-6 6 6-6 6",
};

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg className="icon" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}

// ------------------------------------------------------------------ Stato reale (§4-bis)

export type HealthStatus = "working" | "warning" | "broken" | "unchecked";
export interface HealthProblem { what: string; why: string; auto_fix: boolean; needs_you: string | null; section: string; fix?: string }
export interface HealthArea {
  id: string;
  name: string;
  status: HealthStatus;
  summary: string;
  levels: { installed: boolean | null; configured: boolean | null; connected: boolean | null; working: boolean | null };
  problems: HealthProblem[];
  facts: string[];
}
export interface HealthReport {
  status: HealthStatus;
  summary: string;
  checked_at: string;
  full: boolean;
  problems: number;
  auto_fixable: number;
  needs_you: number;
  areas: HealthArea[];
  /** Versione di Plutonio che ha fatto il controllo (dalla 1.3.0). */
  version?: string;
  /** Contatore dello spazio in Claude Code (1.3.0, FR-048). */
  space?: SpaceReport | null;
  /** Scheda «Hook» (1.5.0 §5). */
  hooks?: HooksPanel | null;
}

export interface HookEntry { event: string; matcher: string; type: string; run: string; async: boolean }
export type HookPluginStatus = "plutonio" | "accettato" | "cambiato" | "da_decidere" | "spento";
export interface ModulesPanel {
  modules: {
    id: string;
    label: string;
    summary: string;
    release: string;
    available: boolean;
    plugin: string | null;
    listing_chars: number | null;
    whole: { id: string; chars: number | null }[];
    per_project: { id: string; plugin: string; chars: number | null; install?: boolean }[];
    doubles_on?: string[];
    connectors: { id: string; name: string; label: string }[];
    programs?: { id: string; label: string }[];
    on_user: boolean;
    on_projects: { root: string; name: string; plugins: string[]; connectors: string[] }[];
    generated: string | null;
    missing: string[] | null;
  }[];
  projects: { id: string; name: string; root: string }[];
  space_chars: number | null;
  space_red: boolean;
  advice: string;
}

export interface HooksPanel {
  own: { id: string; name: string; description: string; package?: "standard" | "avanzato"; default_enabled?: boolean; enabled: boolean; last: { ts: string; outcome: string; ms: number } | null }[];
  generated: string | null;
  inventory: {
    at_start: number;
    plutonio: number;
    to_decide: number;
    plugins: { id: string; origin: string; enabled: boolean; status: HookPluginStatus; fingerprint: string; count: number; hooks: HookEntry[] }[];
  };
  permissions: { checked: boolean; ok?: boolean; missing?: string[]; error?: string; added_by_plutonio?: unknown[] | null };
}

export type SpaceColor = "green" | "yellow" | "red";
export interface SpaceRow { value: number; color?: SpaceColor; raw?: number; count?: number; green?: number; yellow?: number }
export interface SpaceSource { id: string; origin: string; enabled: boolean; skills: number; chars: number; share: number; agents: number; commands: number; scope?: string; project?: string | null }
export interface SpaceProposal { plugin: string; category: "heavy" | "duplicate" | "level"; reason: string; who: "plutonio" | "you"; skills: number; chars: number; share: number; level?: string | null; used_30d?: number | null; lose: string[] }
export interface SpaceReport {
  reference_tokens: number;
  status: SpaceColor;
  rows: Record<"descriptions" | "skills" | "agents" | "session_start" | "user_prompt" | "always_loaded" | "commands", SpaceRow>;
  breakdown: SpaceSource[];
  duplicates: { skill: string; sources: string[] }[];
  proposals: SpaceProposal[];
  modules?: { module: string; entries: number; chars: number; unmeasured: number }[];
}
interface HealthRun { running: boolean; full: boolean; phase: string; step: number; steps: number; report: HealthReport | null }

export const STATUS_TEXT: Record<HealthStatus, string> = { working: "Funzionante", warning: "Attenzione", broken: "Non funzionante", unchecked: "Non verificato" };
const STATUS_ICON: Record<HealthStatus, IconName> = { working: "check", warning: "alert", broken: "x", unchecked: "dot" };

export function StatusBadge({ status, testId }: { status: HealthStatus; testId?: string }) {
  return (
    <span className={`badge badge-${status}`} data-testid={testId}>
      <Icon name={STATUS_ICON[status]} size={14} />
      {STATUS_TEXT[status]}
    </span>
  );
}

const LEVELS: [keyof HealthArea["levels"], string][] = [["installed", "Installato"], ["configured", "Configurato"], ["connected", "Collegato"], ["working", "Funzionante"]];

/** Dove approfondire un problema. */
export const SECTION_OF: Record<string, { screen: Screen; label: string }> = {
  setup: { screen: "setup", label: "Apri Quick Setup" },
  installed: { screen: "installed", label: "Apri Installati" },
  checks: { screen: "checks", label: "Apri Verifiche" },
  brain: { screen: "brain", label: "Apri il Second Brain" },
  settings: { screen: "audit", label: "Apri il Registro attività" },
};

/** Il controllo dello stato reale: ultimo rapporto, avvio, avanzamento a passi, riparazione. */
// Stato del controllo e di «Ripara» condiviso da tutte le schermate: cambiare sezione non ferma né
// nasconde un lavoro in corso, e non si può premere «Ripara» due volte (segnalazione di Valerio, 8 dic 2026).
type HealthState = { report: HealthReport | null; run: HealthRun | null; repairing: string | null; loaded: boolean };
let hs: HealthState = { report: null, run: null, repairing: null, loaded: false };
const listeners = new Set<() => void>();
function setHs(patch: Partial<HealthState>) {
  hs = { ...hs, ...patch };
  listeners.forEach((l) => l());
}
let following = false;
let firstLoad: Promise<void> | null = null;

async function follow(shell: Shell) {
  if (following) return;
  following = true;
  try {
    for (;;) {
      const s = await call<HealthRun>("setup_health_tick");
      setHs({ run: s });
      if (!s.running) {
        if (s.report) setHs({ report: s.report });
        break;
      }
      await new Promise((r) => setTimeout(r, 250));
    }
  } catch (e) {
    shell.fail(e);
  } finally {
    following = false;
    setHs({ run: null });
  }
}

let staleVersion = false;

async function startCheck(shell: Shell, full: boolean) {
  if (hs.repairing) return;
  if (following) {
    // Controllo rapido in corso: «Verifica completa» lo fa diventare completo, senza ricominciare.
    if (full && hs.run && !hs.run.full) {
      try {
        setHs({ run: await call<HealthRun>("setup_health_check", { full: true }) });
      } catch (e) {
        shell.fail(e);
      }
    }
    return;
  }
  try {
    const s = await call<HealthRun>("setup_health_check", { full });
    setHs({ run: s });
    if (!s.running && s.report) setHs({ report: s.report, run: null });
    else await follow(shell);
  } catch (e) {
    shell.fail(e);
  }
}

/** «Ripara» (1.1.0, D-55): ripara i connettori e rifà i controlli, senza installare nulla; poi ricontrolla. */
async function runRepair(shell: Shell) {
  if (hs.repairing || following) return;
  // 1.8.0: «Ripara» è un'operazione del gruppo Claude Code: non parte se un'altra lo sta già cambiando.
  const op = opStart("repair", "Ripara", "claude");
  if (!op) return;
  const { say } = shell;
  const fail = (e: unknown) => op.fail(e);
  const setRepairing = (text: string | null) => {
    setHs({ repairing: text });
    if (text) op.progress(text);
  };
  setRepairing("Avvio la riparazione…");
  try {
    type Step = { done: boolean; phase: string; log?: { name: string; outcome: string; detail: string }[] };
    let s = await call<Step>("setup_repair");
    for (let i = 0; i < 5000 && !s.done; i++) {
      setRepairing(REPAIR_PHASE[s.phase] ?? "Sto riparando…");
      await new Promise((r) => setTimeout(r, 200));
      s = await call<Step>("setup_prepare_tick");
    }
    // Ciò che resta in attesa (plugin con parti eseguibili, D-56) non è un errore: lo dice il rapporto.
    // Ciò che non è riuscito si dice subito, con il motivo: non resta nascosto dietro il numero di «Ripara».
    const failed = (s.log ?? []).filter((l) => l.outcome === "failed" || l.outcome === "blocked");
    const notDone = failed.length > 0 ? ` Non riuscito: ${failed.map((l) => `«${l.name}»: ${l.detail}`).join("; ")}.` : "";
    // Il modello locale del Second Brain (D-40: configurazione standard del Second Brain): si scarica qui,
    // perché «Prepara tutto» non lo fa. Premere «Ripara» è la conferma nell'app (D-27).
    const needsModel = hs.report?.areas.some((a) => a.problems.some((p) => p.fix === "brain_model" && p.auto_fix));
    if (needsModel) {
      setRepairing("Scarico il modello locale per la ricerca per significato (circa 490 MB)…");
      try {
        await call("brain_model_download", { confirmed: true });
        for (let i = 0; i < 20000; i++) {
          await new Promise((r) => setTimeout(r, 500));
          const j = await call<{ running: boolean; error: { message?: string } | null; progress_bytes: number }>("brain_job");
          if (!j.running) {
            if (j.error) say(`Il modello non si è scaricato: ${j.error.message ?? "errore"}.`);
            break;
          }
          setRepairing(`Scarico il modello locale: ${Math.round(j.progress_bytes / 1_000_000)} MB…`);
        }
      } catch (e) {
        say(`Il modello non si è scaricato: ${e instanceof Error ? e.message : String(e)}.`);
      }
    }
    say(`Riparazione finita: ora ricontrollo.${notDone}`);
    if (failed.length) op.fail({ code: "internal", message: `Riparazione finita, ma ${failed.length === 1 ? "una voce non è riuscita" : `${failed.length} voci non sono riuscite`}: i motivi sono nei dettagli.`, details: { failed }, retryable: true });
    else op.done("Riparazione finita: ricontrollo lo stato.");
    setHs({ repairing: null });
    await startCheck(shell, false);
  } catch (e) {
    setHs({ repairing: null });
    fail(e);
  }
}

export function useHealth(shell: Shell, autoStart: boolean) {
  const [state, setState] = useState(hs);
  const shellRef = useRef(shell);
  shellRef.current = shell;

  useEffect(() => {
    const l = () => setState(hs);
    listeners.add(l);
    setState(hs);
    return () => { listeners.delete(l); };
  }, []);

  useEffect(() => {
    // Il primo caricamento si fa una volta sola; dopo, le schermate leggono lo stato condiviso.
    if (!firstLoad) {
      firstLoad = call<{ report: HealthReport | null; running: boolean; version?: string }>("setup_health_last")
        .then((r) => {
          // 1.3.0 (FR-050): un controllo fatto da un'altra versione di Plutonio non vale più.
          if (r.report && r.version && r.report.version !== r.version) staleVersion = true;
          setHs({ report: r.report, loaded: true });
          if (r.running) follow(shellRef.current);
        })
        .catch((e) => { setHs({ loaded: true }); shellRef.current.fail(e); });
    }
    if (autoStart) {
      firstLoad.then(() => {
        if (following || hs.repairing) return;
        const age = hs.report ? Date.now() - new Date(hs.report.checked_at).getTime() : Infinity;
        if (staleVersion || !(age < 60 * 60 * 1000)) {
          staleVersion = false;
          startCheck(shellRef.current, false);
        }
      });
    }
  }, [autoStart]);

  const start = useCallback((full: boolean) => startCheck(shellRef.current, full), []);
  const repair = useCallback(() => runRepair(shellRef.current), []);
  return { report: state.report, run: state.run, start, repair, repairing: state.repairing, loaded: state.loaded };
}

const REPAIR_PHASE: Record<string, string> = {
  start: "Preparo l'elenco di che cosa serve…", importing: "Prendo i componenti da GitHub, in sola lettura…",
  auditing: "Controllo i componenti…", approving: "Approvo i componenti previsti che hanno passato i controlli…", installing: "Installo in Claude Code…",
};

export function HealthSummary({ h, compact = false }: { h: ReturnType<typeof useHealth>; compact?: boolean }) {
  const { report, run, start, repair, repairing } = h;
  const status: HealthStatus = report?.status ?? "unchecked";
  return (
    <div className={`hero hero-${status}`} data-testid="health-summary">
      <div className="hero-text">
        <StatusBadge status={status} testId="health-overall" />
        <p className="hero-title" data-testid="health-sentence">
          {report ? report.summary : run ? "Sto controllando che tutto funzioni…" : "PLUTONIO non è ancora stato controllato."}
        </p>
        <p className="muted small" data-testid="health-when">
          {report ? `Ultimo controllo: ${when(report.checked_at)}${report.full ? " (verifica completa)" : " (controllo rapido, senza costi)"}` : "Nessun controllo fatto finora."}
        </p>
        {run && (
          <p className="small" aria-live="polite" data-testid="health-progress">
            <progress max={run.steps} value={run.step} /> {run.phase}
          </p>
        )}
        {repairing && <p className="small" aria-live="polite" data-testid="health-repairing">{repairing}</p>}
      </div>
      <div className="hero-actions">
        <button type="button" onClick={() => start(true)} disabled={(!!run && run.full) || !!repairing} data-testid="health-full">
          <Icon name="refresh" size={16} /> Verifica completa
        </button>
        {report && report.auto_fixable > 0 && (
          <button type="button" className="quiet" onClick={repair} disabled={!!run || !!repairing} data-testid="health-repair">
            <Icon name="wrench" size={16} /> Ripara ({report.auto_fixable})
          </button>
        )}
        {!compact && <span className="muted small">La verifica completa fa anche una piccola prova pratica con Claude Code e usa un po' del tuo abbonamento.</span>}
      </div>
    </div>
  );
}

export function HealthRows({ h, shell }: { h: ReturnType<typeof useHealth>; shell: Shell }) {
  const areas = h.report?.areas ?? [];
  if (!areas.length) return null;
  return (
    <div className="health-grid" data-testid="health-rows">
      {areas.map((a) => (
        <article key={a.id} className={`tile health-card health-${a.status}`} data-testid={`health-${a.id}`}>
          <header className="card-head">
            <h3>{a.name}</h3>
            <StatusBadge status={a.status} />
          </header>
          <p className="card-summary">{a.summary}</p>
          <ul className="levels" aria-label="Gradini del controllo">
            {LEVELS.map(([k, label]) => {
              const v = a.levels[k];
              return (
                <li key={k} className={v === true ? "lv-yes" : v === false ? "lv-no" : "lv-unknown"} title={v === true ? "Sì" : v === false ? "No" : "Non verificato"}>
                  <Icon name={v === true ? "check" : v === false ? "x" : "dot"} size={12} />{label}
                </li>
              );
            })}
          </ul>
          {a.facts.length > 0 && <p className="muted small">{a.facts.map((f) => f.replace(/\d{4}-\d{2}-\d{2}T[\d:.]+Z/g, (m) => when(m))).join(" · ")}</p>}
          {a.problems.length > 0 && (
            <ul className="problems">
              {a.problems.map((p, i) => (
                <li key={i} data-testid="health-problem">
                  <strong>{p.what}</strong>
                  {p.why && <span className="row-sub">{p.why}</span>}
                  <span className={`fix ${p.auto_fix ? "fix-auto" : "fix-you"}`}>
                    {p.auto_fix ? "Plutonio può sistemarlo da solo con «Ripara»." : `Serve te: ${p.needs_you ?? "guarda i dettagli."}`}
                  </span>
                  {SECTION_OF[p.section] && (
                    <button type="button" className="link" onClick={() => shell.go(SECTION_OF[p.section].screen)}>{SECTION_OF[p.section].label}</button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </article>
      ))}
    </div>
  );
}

// ------------------------------------------------------------------ 1.8.4: caricamento visibile

/** Segnaposto mentre una scheda legge i suoi dati: rotellina, frase e righe che pulsano (ferme se Windows chiede di
 *  ridurre le animazioni). Compare dopo un attimo, così un caricamento veloce non lampeggia. Con `error` mostra il
 *  motivo e «Riprova» invece di restare vuoto. */
export function Loading({ what, error, retry, testId = "loading" }: { what: string; error?: string | null; retry?: () => void; testId?: string }) {
  if (error) {
    return (
      <div className="loading-card loading-error" role="alert" data-testid={`${testId}-error`}>
        <p>Non sono riuscito a leggere {what}: {error}</p>
        {retry && <button type="button" onClick={retry}>Riprova</button>}
      </div>
    );
  }
  return (
    <div className="loading-card" role="status" aria-live="polite" data-testid={testId}>
      <p><span className="spinner" aria-hidden="true" /> Sto caricando {what}…</p>
      <span className="skeleton" aria-hidden="true" />
      <span className="skeleton skeleton-short" aria-hidden="true" />
      <span className="skeleton" aria-hidden="true" />
    </div>
  );
}

/** Testo leggibile di un errore del core per `Loading`. */
export function errorText(e: unknown): string {
  return (e as { message?: string } | null)?.message ?? String(e);
}

// ------------------------------------------------------------------ 1.8.0 (FR-083): ricerca negli elenchi lunghi

/** Casella di ricerca con la lente; mostra «N su M» quando filtra. */
export function SearchBox({ value, onChange, total, shown, placeholder, testId }: { value: string; onChange: (v: string) => void; total: number; shown: number; placeholder: string; testId?: string }) {
  return (
    <div className="list-tools">
      <label className="search-field">
        <span className="sr">{placeholder}</span>
        <Icon name="search" size={16} />
        <input type="search" placeholder={placeholder} value={value} onChange={(e) => onChange(e.target.value)} data-testid={testId} />
      </label>
      <span className="muted small">{shown === total ? `${total} ${total === 1 ? "voce" : "voci"}` : `${shown} su ${total}`}</span>
    </div>
  );
}

/** Filtra per testo (senza maiuscole e accenti); mostra la ricerca solo da `min` voci in su. */
export function useSearch<T>(items: T[], text: (x: T) => string, min = 8) {
  const [q, setQ] = useState("");
  const norm = (s: string) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
  const needle = norm(q.trim());
  const shown = needle ? items.filter((x) => norm(text(x)).includes(needle)) : items;
  return { q, setQ, shown, enabled: items.length >= min };
}
