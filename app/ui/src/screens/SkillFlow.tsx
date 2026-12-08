// Flusso di un'operazione su una skill in Gemini CLI o Codex: dove → anteprima → conferma → esito.
import { useState } from "react";
import { call } from "../api";
import type { AppError, SkillPlan } from "../types";
import type { Shell } from "../App";

export interface SkillRequest {
  action: "install" | "disable" | "enable" | "remove";
  name: string;
  version_id?: string;
  installation_id?: string;
}

export const RUNTIME_NAME: Record<string, string> = { gemini_cli: "Gemini CLI", codex: "Codex", claude_code: "Claude Code" };
export const TARGET_NAME: Record<string, string> = {
  gemini_own: "Cartella delle skill di Gemini CLI",
  codex_own: "Cartella delle skill di Codex",
  shared_agents: "Cartella comune, che leggono sia Gemini CLI sia Codex",
};
const TITLE = { install: "Installa in un altro programma", disable: "Disattiva la skill", enable: "Riattiva la skill", remove: "Rimuovi la skill" };

export function SkillFlow({ shell, request, onClose }: { shell: Shell; request: SkillRequest; onClose: (changed: boolean) => void }) {
  const [runtime, setRuntime] = useState("gemini_cli");
  const [target, setTarget] = useState("gemini_own");
  const [plan, setPlan] = useState<SkillPlan | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function preview() {
    setBusy(true);
    setProblem(null);
    try {
      const args: Record<string, unknown> = { action: request.action };
      if (request.action === "install") Object.assign(args, { version_id: request.version_id, runtime, target });
      else args.installation_id = request.installation_id;
      setPlan(await call<SkillPlan>("skill_plan", args));
    } catch (e) {
      setProblem((e as AppError).message);
    } finally {
      setBusy(false);
    }
  }

  async function go() {
    if (!plan) return;
    setBusy(true);
    try {
      const r = await call<{ state: string; warnings: string[] }>("skill_apply", { plan_id: plan.plan_id, plan_hash: plan.plan_hash, confirmed: true });
      setDone(r.state === "installed" ? "Fatto: la skill è al suo posto." : r.state === "disabled" ? "Fatto: la skill è disattivata." : "Fatto.");
    } catch (e) {
      setProblem((e as AppError).message);
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  }

  const pick = (rt: string) => {
    setRuntime(rt);
    setTarget(rt === "codex" ? "codex_own" : "gemini_own");
    setPlan(null);
  };

  return (
    <div className="dialog-back">
      <div className="dialog install-dialog" role="dialog" aria-modal="true" aria-labelledby="skill-flow-title" data-testid="skill-dialog">
        <h2 id="skill-flow-title">{TITLE[request.action]}: «{request.name}»</h2>
        {request.action === "install" && !plan && !done && (
          <>
            <label>Programma
              <select aria-label="Programma" value={runtime} onChange={(e) => pick(e.target.value)}>
                <option value="gemini_cli">Gemini CLI</option>
                <option value="codex">Codex</option>
              </select>
            </label>
            <fieldset>
              <legend>Dove</legend>
              {[runtime === "codex" ? "codex_own" : "gemini_own", "shared_agents"].map((tg) => (
                <label key={tg} className="choice">
                  <input type="radio" name="skill-target" checked={target === tg} onChange={() => setTarget(tg)} /> {TARGET_NAME[tg]}
                </label>
              ))}
            </fieldset>
            <p className="muted small">Plutonio copia solo la cartella della skill: non avvia il programma e non tocca le sue impostazioni.</p>
          </>
        )}
        {plan && !done && (
          <div data-testid="skill-preview">
            <p><strong>{plan.preview.what}</strong></p>
            <p>La leggono: {plan.preview.readers.map((r) => RUNTIME_NAME[r] ?? r).join(" e ")}
              {plan.preview.readers_found.length < plan.preview.readers.length && <span className="muted"> (non tutti sono installati su questo computer)</span>}.</p>
            {plan.preview.changes.length > 0 && <ul>{plan.preview.changes.map((c) => <li key={c}>{c}</li>)}</ul>}
            {plan.preview.warnings.length > 0 && <ul className="warnings" data-testid="skill-warnings">{plan.preview.warnings.map((w) => <li key={w}>{w}</li>)}</ul>}
            <p className="muted small">{plan.needs_confirmation ? "Serve la tua conferma." : "Con l'autonomia che hai scelto non serve altro."} Si può annullare: ciò che c'era prima viene messo da parte, non cancellato.</p>
          </div>
        )}
        {done && <p className="verdict verdict-ok" data-testid="skill-done">{done}</p>}
        {problem && <p className="verdict verdict-bad" data-testid="skill-problem">{problem}</p>}
        <div className="dialog-actions">
          <button type="button" className="quiet" onClick={() => onClose(!!done)} data-testid="skill-close">{done ? "Chiudi" : "Annulla"}</button>
          {!plan && !done && <button type="button" onClick={preview} disabled={busy}>Mostra l'anteprima</button>}
          {plan && !done && <button type="button" onClick={go} disabled={busy} data-testid="skill-go">{plan.needs_confirmation ? "Conferma" : "Procedi"}</button>}
        </div>
      </div>
    </div>
  );
}
