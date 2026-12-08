// Schermata «Compiti» (Fase 6): richiesta, piano, anteprima, avvio, avanzamento, «Ferma», risultato, modifiche.
// Il lavoro lo fa Claude Code su una copia del progetto; il progetto vero cambia solo con «Applica».
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { Shell } from "../App";
import type { Project } from "../types";

interface PlanStep {
  id: string; title: string; goal: string; done_when: string; mode: "read" | "write"; tools: string[];
  components: { version_id: string; kind: string; invoke_as: string }[]; depends_on: string[]; write_paths?: string[];
}
interface TaskPlan {
  id: string; request: string; assumptions?: string[]; steps: PlanStep[]; writes: boolean; estimated_cost_usd: number;
  required_approvals: string[]; warnings: string[]; plan_hash: string; expires_at: string;
  limits: { max_budget_usd_total: number; timeout_s_per_step: number; max_parallel_read: number };
}
type Proposal =
  | { kind: "question"; text: string; options: string[] }
  | { kind: "plan"; plan_id: string; run_id: string; plan: TaskPlan; needs_confirmation: boolean; excluded: { name: string; reasons: string[] }[] };
interface Job { running: boolean; action: string; run_id: string | null; result: unknown; error: { code: string; message: string } | null }
interface StepRow { step_id: string; state: string; error: string | null; output: string | null; cost_usd: number | null; duration_ms: number | null }
interface TaskEvent { step_id: string; kind: string; tool?: string; name?: string; path?: string; reason?: string; detail?: string; limit?: string; verdict?: string }
interface TaskResult {
  outcome: "verified" | "not_verified" | "failed" | "cancelled";
  summary: { done: string[]; used_components: string[]; permissions: string[]; not_verified: string[]; remaining: string[] };
  steps: { step_id: string; verdict: string; notes?: string }[]; cost_usd_total: number;
}
interface TaskRun {
  run_id: string; project_id: string; state: string; changes_state: string; cost_usd: number; plan: TaskPlan; needs_confirmation: boolean;
  steps: StepRow[]; events: TaskEvent[]; result: TaskResult | null; error: { code: string; message: string } | null;
  changes: { path: string; change: string; backup_verified: boolean }[]; created_at: string;
}
interface RunItem { run_id: string; state: string; request: string | null; outcome: string | null; created_at: string; cost_usd: number }
interface Diff { path: string; change: string; before: string | null; after: string | null }

const STEP_STATE: Record<string, string> = {
  pending: "In attesa", running: "In corso", verifying: "In controllo", passed: "Fatto e controllato", failed: "Non riuscito",
  blocked_by_guard: "Fermato dal controllo di sicurezza", cancelled: "Annullato",
};
const RUN_STATE: Record<string, string> = {
  planned: "Pronto da avviare", awaiting_approval: "Aspetta la tua conferma", running: "In corso", verifying: "In controllo",
  succeeded: "Riuscito", failed: "Non riuscito", cancelled: "Annullato",
};
const OUTCOME: Record<string, string> = {
  verified: "Fatto e controllato", not_verified: "Fatto, ma non controllato", failed: "Non riuscito", cancelled: "Annullato da te",
};
const REASON: Record<string, string> = {
  tool_not_allowed: "ha provato a usare uno strumento non concesso", skill_not_in_plan: "ha provato a usare una skill fuori dal piano",
  agent_not_in_plan: "ha provato a usare un agente fuori dal piano", path_outside_workdir: "ha provato a usare un file fuori dalla copia del progetto",
  unexpected_plugin: "all'avvio c'era un plugin non previsto", unexpected_mcp_server: "all'avvio c'era un connettore (MCP) non previsto",
  unexpected_tools_at_start: "all'avvio aveva strumenti diversi da quelli concessi", plugin_load_error: "un componente non si è caricato",
  write_in_read_step: "ha cambiato un file in un passo di sola lettura", write_outside_paths: "ha cambiato un file non previsto dal piano",
  missing_field: "Claude Code ha risposto in un formato incompleto", unknown_event_shape: "Claude Code ha risposto in un formato sconosciuto",
};
const CHANGE: Record<string, string> = { added: "nuovo", modified: "modificato", deleted: "cancellato" };
const usd = (n: number) => `${n.toFixed(2).replace(".", ",")} $`;

export function Tasks({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [projects, setProjects] = useState<Project[]>([]);
  const [projectId, setProjectId] = useState("");
  const [request, setRequest] = useState("");
  const [answers, setAnswers] = useState<string[]>([]);
  const [answer, setAnswer] = useState("");
  const [proposal, setProposal] = useState<Proposal | null>(null);
  const [job, setJob] = useState<Job | null>(null);
  const [run, setRun] = useState<TaskRun | null>(null);
  const [runs, setRuns] = useState<RunItem[]>([]);
  const [confirmStart, setConfirmStart] = useState(false);
  const [confirmApply, setConfirmApply] = useState(false);
  const [diff, setDiff] = useState<Diff | null>(null);
  const [busy, setBusy] = useState(false);
  const timer = useRef<number | null>(null);

  const loadRuns = useCallback((pid: string) => {
    if (pid) call<{ runs: RunItem[] }>("task_list", { project_id: pid, limit: 20 }).then((r) => setRuns(r.runs)).catch(fail);
  }, [fail]);
  useEffect(() => {
    call<Project[]>("project_list").then((p) => {
      const ok = p.filter((x) => x.root_path && !x.archived_at);
      setProjects(ok);
      if (ok.length) setProjectId((cur) => cur || ok[0].id);
    }).catch(fail);
    call<Job>("task_job").then((j) => j.running && setJob(j)).catch(() => {});
  }, [fail]);
  useEffect(() => loadRuns(projectId), [projectId, loadRuns]);

  const openRun = useCallback((id: string) => call<TaskRun>("task_get", { run_id: id }).then(setRun).catch(fail), [fail]);

  // Mentre un lavoro è in corso si legge lo stato ogni mezzo secondo.
  useEffect(() => {
    if (!job?.running) return;
    timer.current = window.setInterval(async () => {
      try {
        const j = await call<Job>("task_job");
        if (j.run_id && j.action === "start") call<TaskRun>("task_get", { run_id: j.run_id }).then(setRun).catch(() => {});
        if (!j.running) {
          setJob(null);
          if (j.error) fail(j.error);
          if (j.action === "plan" && j.result) {
            const p = j.result as Proposal;
            setProposal(p);
            if (p.kind === "plan") openRun(p.run_id);
          }
          if (j.action === "start" && j.run_id) {
            openRun(j.run_id);
            loadRuns(projectId);
          }
        }
      } catch (e) {
        fail(e);
      }
    }, 400);
    return () => { if (timer.current) window.clearInterval(timer.current); };
  }, [job?.running, fail, openRun, loadRuns, projectId]);

  async function prepare(extra?: string) {
    const all = extra !== undefined ? [...answers, extra] : [];
    if (extra === undefined) { setAnswers([]); setRun(null); }
    else setAnswers(all);
    setProposal(null);
    setAnswer("");
    try {
      await call("task_plan", { project_id: projectId, request, answers: all });
      setJob({ running: true, action: "plan", run_id: null, result: null, error: null });
    } catch (e) {
      fail(e);
    }
  }

  async function start(explicit: boolean) {
    if (proposal?.kind !== "plan") return;
    setConfirmStart(false);
    setBusy(true);
    try {
      await call("task_approve", { run_id: proposal.run_id, plan_hash: proposal.plan.plan_hash, explicit });
      await call("task_start", { run_id: proposal.run_id });
      setJob({ running: true, action: "start", run_id: proposal.run_id, result: null, error: null });
      setProposal(null);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  async function act(command: "task_apply" | "task_revert" | "task_discard", text: string) {
    if (!run) return;
    setConfirmApply(false);
    setBusy(true);
    try {
      await call(command, command === "task_apply" ? { run_id: run.run_id, confirmed: true } : { run_id: run.run_id });
      say(text);
      await openRun(run.run_id);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  const project = projects.find((p) => p.id === projectId);
  const working = job?.running;
  const planView = proposal?.kind === "plan" ? proposal : null;
  const firstUse = planView?.plan.required_approvals.includes("first_project_use");

  return (
    <section aria-labelledby="tasks-title">
      <h1 id="tasks-title">Compiti</h1>
      <p className="lead">Chiedi un lavoro su un tuo progetto. Plutonio prepara un piano e lo fa svolgere al tuo Claude Code su una copia del progetto; poi controlla ogni passo e ti mostra il risultato. Il progetto vero cambia solo se premi «Applica».</p>

      {projects.length === 0 && <p className="empty" data-testid="tasks-no-project">Per un compito serve un progetto collegato a una cartella del computer: crealo in «Impostazioni e dati › Progetti».</p>}
      {projects.length > 0 && (
        <div className="import-form" data-testid="task-form">
          <div className="fields">
            <label>
              <span>Progetto</span>
              <select value={projectId} onChange={(e) => { setProjectId(e.target.value); setProposal(null); setRun(null); }} disabled={!!working}>
                {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
              </select>
            </label>
            {project && <span className="path small">{project.root_path}</span>}
          </div>
          {projectId && <ProjectConsent key={projectId + (run?.run_id ?? "")} projectId={projectId} shell={shell} />}
          <label className="field">
            <span>Che cosa ti serve?</span>
            <textarea data-testid="task-request" rows={3} value={request} onChange={(e) => setRequest(e.target.value)} maxLength={8000}
              placeholder="Per esempio: controlla i titoli delle pagine e scrivi un elenco in titoli.md" disabled={!!working} />
          </label>
          <div className="bar-actions">
            <button type="button" onClick={() => prepare()} disabled={!!working || !request.trim() || !projectId}>Prepara il piano</button>
          </div>
        </div>
      )}

      {working && (
        <div className="working" role="status" data-testid="task-working">
          <span>{job?.action === "plan" ? "Claude sta preparando il piano…" : "Claude Code sta lavorando su una copia del progetto…"}</span>
          <button type="button" className="quiet" onClick={() => call("task_cancel").catch(fail)}>Ferma</button>
        </div>
      )}

      {proposal?.kind === "question" && (
        <div className="card" data-testid="task-question">
          <h2>Una domanda prima del piano</h2>
          <p>{proposal.text}</p>
          <div className="inline">
            {proposal.options.map((o) => <button key={o} type="button" className="quiet" onClick={() => prepare(o)}>{o}</button>)}
            <button type="button" className="quiet" onClick={() => prepare("Non lo so, scegli tu la soluzione più prudente")}>Non lo so, scegli tu</button>
          </div>
          <label className="field">
            <span>Oppure scrivi la risposta</span>
            <input type="text" value={answer} onChange={(e) => setAnswer(e.target.value)} maxLength={2000} />
          </label>
          <button type="button" onClick={() => prepare(answer)} disabled={!answer.trim()}>Rispondi</button>
        </div>
      )}

      {planView && (
        <div className="card" data-testid="task-plan">
          <h2>Il piano</h2>
          <p className="small muted">Vale fino al {when(planView.plan.expires_at)}. Se il piano cambia, serve una nuova anteprima.</p>
          {(planView.plan.assumptions?.length ?? 0) > 0 && <p>Scelte fatte per te: {planView.plan.assumptions!.join("; ")}</p>}
          <ol className="surfaces" data-testid="task-steps-preview">
            {planView.plan.steps.map((s) => (
              <li key={s.id}>
                <strong>{s.title}</strong> <span className="row-sub">{s.goal}</span>
                <span className="row-sub">{s.mode === "write" ? `Modifica, ma solo nella copia: ${(s.write_paths ?? []).join(", ")}` : "Solo lettura"}
                  {s.components.length > 0 && ` · usa ${s.components.map((c) => c.invoke_as).join(", ")}`}
                  {s.depends_on.length > 0 && ` · dopo ${s.depends_on.join(", ")}`}</span>
                <span className="row-sub">Fatto quando: {s.done_when}</span>
              </li>
            ))}
          </ol>
          <p data-testid="task-cost">Spesa stimata: circa {usd(planView.plan.estimated_cost_usd)} del tuo abbonamento (limite {usd(planView.plan.limits.max_budget_usd_total)}). Nessun passo può avviare programmi o usare Internet.</p>
          {planView.plan.warnings.length > 0 && <ul className="warnings">{planView.plan.warnings.map((w) => <li key={w}>{w}</li>)}</ul>}
          {firstUse && (
            <p className="verdict verdict-bad" data-testid="task-first-use">È il primo compito su questo progetto: i suoi file (tranne password, chiavi e cartelle escluse) verranno mandati a Claude. Serve la tua conferma.</p>
          )}
          <div className="bar-actions">
            <button type="button" data-testid="task-start" disabled={busy}
              onClick={() => (planView.needs_confirmation ? setConfirmStart(true) : start(false))}>Avvia</button>
            <button type="button" className="quiet" onClick={() => setProposal(null)}>Lascia perdere</button>
          </div>
        </div>
      )}

      {run && !planView && <RunView run={run} working={!!working} busy={busy} onApply={() => setConfirmApply(true)}
        onRevert={() => act("task_revert", "Modifiche tolte: il progetto è tornato com'era.")}
        onDiscard={() => act("task_discard", "Modifiche scartate: il progetto non è cambiato.")}
        onDiff={(p) => call<Diff>("task_change_diff", { run_id: run.run_id, path: p }).then(setDiff).catch(fail)} />}

      {diff && (
        <div className="card" data-testid="task-diff">
          <div className="bar"><h2 className="path">{diff.path}</h2><button type="button" className="quiet" onClick={() => setDiff(null)}>Chiudi</button></div>
          <div className="columns">
            <div><h3>Prima</h3><pre className="file-text">{diff.before ?? "(il file non c'era)"}</pre></div>
            <div><h3>Dopo</h3><pre className="file-text">{diff.after ?? "(file cancellato)"}</pre></div>
          </div>
        </div>
      )}

      {runs.length > 0 && (
        <>
          <h2>Compiti su questo progetto</h2>
          <table className="grid" data-testid="task-history">
            <thead><tr><th>Richiesta</th><th>Stato</th><th>Esito</th><th>Spesa stimata</th><th></th></tr></thead>
            <tbody>
              {runs.map((r) => (
                <tr key={r.run_id}>
                  <td>{r.request}<span className="row-sub">{when(r.created_at)}</span></td>
                  <td>{RUN_STATE[r.state] ?? r.state}</td>
                  <td>{r.outcome ? OUTCOME[r.outcome] : "—"}</td>
                  <td>{usd(r.cost_usd)}</td>
                  <td><button type="button" className="quiet" onClick={() => { setProposal(null); openRun(r.run_id); }}>Apri</button></td>
                </tr>
              ))}
            </tbody>
          </table>
        </>
      )}

      {confirmStart && planView && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="start-title">
            <h2 id="start-title">Avviare il compito?</h2>
            {firstUse && <p>I file del progetto «{project?.name}» verranno mandati a Claude per questo compito e per i prossimi. Puoi ritirare il consenso quando vuoi.</p>}
            {planView.plan.writes && <p>I passi che fanno modifiche lavorano su una copia: il progetto vero non cambia finché non premi «Applica».</p>}
            <p>Spesa stimata: circa {usd(planView.plan.estimated_cost_usd)} del tuo abbonamento.</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setConfirmStart(false)}>Annulla</button>
              <button type="button" onClick={() => start(true)}>Conferma: avvia</button>
            </div>
          </div>
        </div>
      )}
      {confirmApply && run && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="apply-title">
            <h2 id="apply-title">Applicare le modifiche al progetto vero?</h2>
            <p>In «{project?.name}» verranno creati, modificati o cancellati {run.changes.length} file. Prima Plutonio salva una copia di ogni file che sostituisce o cancella; se nel frattempo un file è cambiato, si ferma senza toccare nulla. Potrai sempre tornare indietro.</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setConfirmApply(false)}>Annulla</button>
              <button type="button" onClick={() => act("task_apply", "Modifiche applicate al progetto. Plutonio ha salvato una copia di sicurezza.")}>Conferma: applica</button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

function RunView({ run, working, busy, onApply, onRevert, onDiscard, onDiff }: {
  run: TaskRun; working: boolean; busy: boolean; onApply: () => void; onRevert: () => void; onDiscard: () => void; onDiff: (p: string) => void;
}) {
  const r = run.result;
  const stops = run.events.filter((e) => e.kind === "guard_violation");
  const limits = run.events.filter((e) => e.kind === "limit_reached");
  return (
    <div className="card" data-testid="task-run">
      <div className="bar">
        <h2>{run.plan.request}</h2>
        <span data-testid="task-run-state">{RUN_STATE[run.state] ?? run.state}</span>
      </div>
      <table className="grid" data-testid="task-steps">
        <thead><tr><th>Passo</th><th>Stato</th><th>Note</th></tr></thead>
        <tbody>
          {run.steps.map((s) => {
            const p = run.plan.steps.find((x) => x.id === s.step_id);
            const v = r?.steps.find((x) => x.step_id === s.step_id);
            return (
              <tr key={s.step_id} data-testid={`task-step-${s.step_id}`}>
                <td><strong>{p?.title}</strong><span className="row-sub">{p?.mode === "write" ? "modifica la copia" : "solo lettura"}</span></td>
                <td className={s.state === "passed" ? "step-ok" : ["failed", "blocked_by_guard"].includes(s.state) ? "step-failed" : undefined}>{STEP_STATE[s.state] ?? s.state}</td>
                <td>{s.output && <span className="row-sub">{s.output}</span>}{v?.notes && <span className="row-sub">Verifica: {v.notes}</span>}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {stops.length > 0 && (
        <p className="verdict verdict-bad" data-testid="task-guard">
          Il controllo di sicurezza ha fermato un passo: {stops.map((e) => `${e.step_id} ${REASON[e.reason ?? ""] ?? e.reason}${e.detail ? ` (${e.detail})` : ""}`).join("; ")}.
        </p>
      )}
      {limits.length > 0 && <p className="verdict verdict-bad">Limite raggiunto: {limits.map((e) => e.limit).join(", ")}.</p>}
      {r && (
        <div data-testid="task-result">
          <p className={`verdict ${r.outcome === "verified" ? "verdict-ok" : "verdict-bad"}`} data-testid="task-outcome">{OUTCOME[r.outcome]}</p>
          {r.summary.used_components.length > 0 && <p>Componenti usati: {r.summary.used_components.join(", ")}</p>}
          <p className="small">Permessi: {r.summary.permissions.join("; ")}. Spesa stimata: {usd(r.cost_usd_total)}.</p>
          {r.summary.not_verified.length > 0 && <p>Non verificato: {r.summary.not_verified.join("; ")}</p>}
          {r.summary.remaining.length > 0 && <p>Non fatto: {r.summary.remaining.join("; ")}</p>}
        </div>
      )}
      {run.changes.length > 0 && (
        <div data-testid="task-changes">
          <h3>File cambiati nella copia</h3>
          <ul className="files">
            {run.changes.map((c) => (
              <li key={c.path}><button type="button" className="link" onClick={() => onDiff(c.path)}>{c.path}</button> <span className="muted small">{CHANGE[c.change]}</span></li>
            ))}
          </ul>
          {run.changes_state === "changes_ready" && (
            <div className="bar-actions">
              <button type="button" data-testid="task-apply" onClick={onApply} disabled={busy || working}>Applica al progetto…</button>
              <button type="button" className="quiet" onClick={onDiscard} disabled={busy}>Scarta</button>
            </div>
          )}
          {run.changes_state === "applied" && (
            <p data-testid="task-applied">Applicate al progetto (con copia di sicurezza). <button type="button" className="quiet" onClick={onRevert} disabled={busy}>Torna indietro</button></p>
          )}
          {run.changes_state === "reverted" && <p data-testid="task-reverted">Tolte: il progetto è tornato com'era.</p>}
          {run.changes_state === "discarded" && <p>Scartate: il progetto non è cambiato.</p>}
          {run.changes_state === "none" && r && r.outcome !== "verified" && <p className="small muted">Il compito non ha superato il controllo: queste modifiche non si possono applicare.</p>}
        </div>
      )}
    </div>
  );
}

interface Consent { granted: boolean; granted_at?: string; revoked_at?: string | null; excluded: string[]; default_excluded: string[] }

/** Consenso del progetto: chi lo ha dato, quali file non partono mai, ritiro. */
export function ProjectConsent({ projectId, shell }: { projectId: string; shell: Shell }) {
  const { fail, say } = shell;
  const [c, setC] = useState<Consent | null>(null);
  const [extra, setExtra] = useState("");
  useEffect(() => { call<Consent>("task_consent_get", { project_id: projectId }).then((x) => { setC(x); setExtra(x.excluded.join(", ")); }).catch(fail); }, [projectId, fail]);
  if (!c) return null;
  async function save(granted: boolean) {
    const excluded = extra.split(",").map((x) => x.trim()).filter(Boolean);
    try {
      setC(await call<Consent>("task_consent_set", { project_id: projectId, granted, excluded }));
      say(granted ? "Esclusioni salvate." : "Consenso ritirato: il prossimo compito su questo progetto chiederà di nuovo la conferma.");
    } catch (e) {
      fail(e);
    }
  }
  return (
    <details className="card" data-testid="task-consent">
      <summary>{c.granted ? `File mandati a Claude: consenso dato il ${when(c.granted_at)}` : "File mandati a Claude: il consenso si chiede al primo compito"}</summary>
      <p className="small">Non partono mai: {c.default_excluded.join(", ")}.</p>
      <label className="field">
        <span>Altri file o cartelle da non mandare mai (nomi o modelli come *.log, separati da virgole)</span>
        <input type="text" value={extra} onChange={(e) => setExtra(e.target.value)} data-testid="task-excluded" />
      </label>
      <div className="bar-actions">
        {c.granted && <button type="button" className="quiet" onClick={() => save(true)}>Salva le esclusioni</button>}
        {c.granted && <button type="button" className="quiet danger" onClick={() => save(false)}>Ritira il consenso</button>}
      </div>
    </details>
  );
}

interface TaskLimits { max_parallel_read: number; max_turns_per_step: number; max_budget_usd_per_step: number; max_budget_usd_total: number; timeout_s_per_step: number; max_output_bytes: number }

/** Limiti dei compiti, nel centro di controllo. */
export function TaskSettings({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [s, setS] = useState<{ limits: TaskLimits; model: string } | null>(null);
  const [draft, setDraft] = useState<TaskLimits | null>(null);
  useEffect(() => { call<{ limits: TaskLimits; model: string }>("task_settings_get").then((x) => { setS(x); setDraft(x.limits); }).catch(fail); }, [fail]);
  if (!s || !draft) return null;
  const num = (k: keyof TaskLimits, label: string, min: number, max: number, step = 1) => (
    <label className="field">
      <span>{label}</span>
      <input type="number" min={min} max={max} step={step} value={draft[k]} data-testid={`limit-${k}`}
        onChange={(e) => setDraft({ ...draft, [k]: Number(e.target.value) })} />
    </label>
  );
  async function save(args: { limits?: TaskLimits; model?: string }) {
    try {
      const x = await call<{ limits: TaskLimits; model: string }>("task_settings_set", args);
      setS(x); setDraft(x.limits);
      say("Limiti dei compiti salvati.");
    } catch (e) {
      fail(e);
    }
  }
  return (
    <fieldset className="choices" data-testid="task-settings">
      <legend className="sr">Limiti dei compiti</legend>
      {num("max_budget_usd_total", "Spesa massima stimata per compito ($)", 0.1, 50, 0.1)}
      {num("max_budget_usd_per_step", "Spesa massima stimata per passo ($)", 0.1, 20, 0.1)}
      {num("max_turns_per_step", "Numero massimo di scambi con Claude per passo", 1, 100)}
      {num("timeout_s_per_step", "Tempo massimo per passo (secondi)", 30, 3600)}
      {num("max_parallel_read", "Passi di sola lettura che possono andare insieme", 1, 4)}
      <label className="field">
        <span>Modello usato dai compiti</span>
        <select value={s.model} onChange={(e) => save({ model: e.target.value })}>
          <option value="sonnet">Sonnet (consigliato)</option>
          <option value="opus">Opus (più preciso, consuma più abbonamento)</option>
          <option value="haiku">Haiku (più veloce, meno preciso)</option>
        </select>
      </label>
      <button type="button" onClick={() => save({ limits: draft })} data-testid="task-limits-save">Salva i limiti</button>
    </fieldset>
  );
}
