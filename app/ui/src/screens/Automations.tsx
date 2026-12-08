// Pannello «Controlli automatici» (in «Impostazioni e dati › Processi interni»): controlli ricorrenti e compiti ricorrenti, solo mentre Plutonio è aperto.
// Le esecuzioni perse quando Plutonio era chiuso si vedono qui e non si recuperano da sole.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { AppError, Automation, AutomationRun } from "../types";
import type { Shell } from "../App";

const KIND: Record<string, string> = {
  source_updates: "Cerca aggiornamenti delle fonti su GitHub",
  reaudit: "Verifica di nuovo quando cambiano le regole",
  brain_reindex: "Tieni aggiornato il Second Brain",
  recurring_task: "Compito ricorrente",
};
const OUTCOME: Record<string, string> = {
  ok: "Fatto", failed: "Non riuscito", skipped_missed: "Saltato", stopped_budget: "Fermato: raggiunto il limite di spesa", stopped_plan_changed: "Fermato: il piano è cambiato",
  stopped_offline: "Fermato: manca la connessione a Internet", running: "In corso",
};
const STATE: Record<string, string> = { active: "Attiva", paused: "In pausa", needs_approval: "Aspetta la tua conferma" };
const EVERY: [number, string][] = [[60, "Ogni ora"], [1440, "Ogni giorno"], [10080, "Ogni settimana"]];
const usd = (n: number | null | undefined) => (n == null ? "—" : `${n.toFixed(2).replace(".", ",")} $`);
const every = (m: number) => EVERY.find(([v]) => v === m)?.[1] ?? `Ogni ${m} minuti`;

interface RunItem { run_id: string; state: string; request: string | null; created_at: string }
interface Preview { request?: string; steps?: number; writes?: boolean; max_usd_per_run: number; max_usd_per_month: number; every_minutes: number }

export function Automations({ shell }: { shell: Shell }) {
  const [list, setList] = useState<Automation[]>([]);
  const [runs, setRuns] = useState<Record<string, AutomationRun[]>>({});
  const [tasks, setTasks] = useState<RunItem[]>([]);
  const [kind, setKind] = useState("source_updates");
  const [label, setLabel] = useState("");
  const [minutes, setMinutes] = useState(1440);
  const [template, setTemplate] = useState("");
  const [perRun, setPerRun] = useState("0.50");
  const [perMonth, setPerMonth] = useState("2.00");
  const [confirm, setConfirm] = useState<{ what: "create" | "resume"; id?: string; preview: Preview } | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const { fail, say } = shell;

  const load = useCallback(() => {
    call<{ automations: Automation[] }>("automation_list").then((r) => setList(r.automations)).catch(fail);
    call<{ runs: RunItem[] }>("task_list", { limit: 50 }).then((r) => setTasks(r.runs.filter((x) => x.state === "succeeded"))).catch(fail);
  }, [fail]);
  useEffect(load, [load]);

  function args(confirmed: boolean) {
    const a: Record<string, unknown> = { kind, label: label.trim() || KIND[kind], every_minutes: minutes, confirmed };
    if (kind === "recurring_task") Object.assign(a, { template_run_id: template, max_usd_per_run: Number(perRun.replace(",", ".")), max_usd_per_month: Number(perMonth.replace(",", ".")) });
    return a;
  }

  async function create(confirmed: boolean) {
    setProblem(null);
    try {
      await call("automation_create", args(confirmed));
      setConfirm(null);
      setLabel("");
      say("Automazione attivata: funziona solo mentre Plutonio è aperto.");
      load();
    } catch (e) {
      const ae = e as AppError;
      if (ae.code === "approval_required" && ae.details?.preview) setConfirm({ what: "create", preview: ae.details.preview as Preview });
      else setProblem(ae.message);
    }
  }

  async function setState(a: Automation, state: "active" | "paused", confirmed = false) {
    try {
      await call("automation_update", { automation_id: a.id, changes: { state }, confirmed });
      setConfirm(null);
      say(state === "paused" ? `«${a.label}» in pausa.` : `«${a.label}» di nuovo attiva.`);
      load();
    } catch (e) {
      const ae = e as AppError;
      if (ae.code === "approval_required" && ae.details?.preview) setConfirm({ what: "resume", id: a.id, preview: ae.details.preview as Preview });
      else fail(e);
    }
  }

  async function showRuns(a: Automation) {
    try {
      const r = await call<{ runs: AutomationRun[] }>("automation_runs", { automation_id: a.id, limit: 20 });
      setRuns((x) => ({ ...x, [a.id]: r.runs }));
    } catch (e) {
      fail(e);
    }
  }

  return (
    <section aria-labelledby="automations-title">
      <h1 id="automations-title">Automazioni</h1>
      <p className="lead">Controlli e compiti che si ripetono da soli, <strong>ma solo mentre Plutonio è aperto</strong>: quando lo chiudi non resta acceso niente. Se il computer era spento, qui vedi le volte saltate, che non vengono recuperate da sole.</p>

      {list.length === 0 && <p className="empty" data-testid="automations-empty">Non hai ancora automazioni.</p>}
      {list.length > 0 && (
        <table className="grid" data-testid="automations">
          <thead><tr><th>Automazione</th><th>Quando</th><th>Ultimo risultato</th><th>Spesa del mese</th><th></th></tr></thead>
          <tbody>
            {list.map((a) => (
              <tr key={a.id} data-testid={`automation-${a.kind}`}>
                <td><strong>{a.label}</strong><span className="row-sub">{KIND[a.kind]} · {STATE[a.state]}</span>
                  {runs[a.id] && <ul className="row-sub" data-testid="automation-runs">{runs[a.id].map((r) => <li key={r.run_id}>{when(r.due_at)}: {OUTCOME[r.outcome] ?? r.outcome}{r.cost_usd > 0 ? ` (${usd(r.cost_usd)})` : ""}</li>)}</ul>}
                </td>
                <td>{every(a.every_minutes)}<span className="row-sub">prossima: {a.state === "active" ? when(a.next_due_at) : "—"}</span></td>
                <td>{a.status.last ? OUTCOME[a.status.last.outcome] ?? a.status.last.outcome : <em className="unknown">mai</em>}
                  {a.status.missed_last_30_days > 0 && <span className="row-sub" data-testid="automation-missed">{a.status.missed_last_30_days} volte saltate negli ultimi 30 giorni (Plutonio era chiuso)</span>}
                </td>
                <td>{a.kind === "recurring_task" ? <>{usd(a.status.spent_this_month_usd)} su {usd(a.max_usd_per_month)}<span className="row-sub">al massimo {usd(a.max_usd_per_run)} a volta</span></> : "—"}</td>
                <td className="row-actions">
                  <button type="button" className="quiet" onClick={() => showRuns(a)}>Storico</button>
                  {a.state === "active"
                    ? <button type="button" className="quiet" onClick={() => setState(a, "paused")}>Metti in pausa</button>
                    : <button type="button" className="quiet" onClick={() => setState(a, "active")}>Riprendi</button>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <h2>Nuova automazione</h2>
      <form className="filters" onSubmit={(e) => { e.preventDefault(); create(false); }}>
        <label className="grow"><span>Che cosa</span>
          <select aria-label="Che cosa" value={kind} onChange={(e) => setKind(e.target.value)}>
            {Object.entries(KIND).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
          </select>
        </label>
        <label className="grow"><span>Nome</span><input value={label} onChange={(e) => setLabel(e.target.value)} placeholder={KIND[kind]} /></label>
        <label className="grow"><span>Ogni quanto</span>
          <select aria-label="Ogni quanto" value={minutes} onChange={(e) => setMinutes(Number(e.target.value))}>
            {EVERY.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
          </select>
        </label>
        {kind === "recurring_task" && (
          <>
            <label className="grow"><span>Compito da ripetere</span>
              <select aria-label="Compito da ripetere" value={template} onChange={(e) => setTemplate(e.target.value)}>
                <option value="">Scegli un compito riuscito…</option>
                {tasks.map((r) => <option key={r.run_id} value={r.run_id}>{r.request ?? r.run_id} ({when(r.created_at)})</option>)}
              </select>
            </label>
            <label className="grow"><span>Spesa massima ogni volta ($)</span><input value={perRun} onChange={(e) => setPerRun(e.target.value)} inputMode="decimal" /></label>
            <label className="grow"><span>Spesa massima al mese ($)</span><input value={perMonth} onChange={(e) => setPerMonth(e.target.value)} inputMode="decimal" /></label>
            <p className="muted small" style={{ flexBasis: "100%" }}>Si ripete esattamente il piano che hai già approvato. Se il piano cambia, o se si supererebbe la spesa massima, si ferma e ti chiede cosa fare. Le modifiche restano in una copia finché non premi «Applica».</p>
          </>
        )}
        <button type="submit" disabled={kind === "recurring_task" && !template}>Attiva</button>
      </form>
      {problem && <p className="verdict verdict-bad" data-testid="automation-problem">{problem}</p>}

      {confirm && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="automation-confirm-title">
            <h2 id="automation-confirm-title">{confirm.what === "create" ? "Attivare il compito ricorrente?" : "Riprendere il compito ricorrente?"}</h2>
            {confirm.preview.request && <p>«{confirm.preview.request}»{confirm.preview.steps ? `, ${confirm.preview.steps} passi` : ""}.</p>}
            <p>{every(confirm.preview.every_minutes)}, solo mentre Plutonio è aperto. Al massimo {usd(confirm.preview.max_usd_per_run)} ogni volta e {usd(confirm.preview.max_usd_per_month)} al mese, dentro il tuo abbonamento.</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setConfirm(null)}>Annulla</button>
              <button type="button" onClick={() => {
                if (confirm.what === "create") create(true);
                else { const a = list.find((x) => x.id === confirm.id); if (a) setState(a, "active", true); }
              }}>Conferma: attiva</button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
