// Flusso di un'operazione su Claude Code: dove → anteprima → conferma → avanzamento ed esito.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { label, t } from "../it";
import type { AppError, InstallAction, InstallPrepared, InstallRun, Project } from "../types";
import type { Shell } from "../App";

export interface InstallRequest {
  action: InstallAction;
  name: string;
  package_id?: string;
  version_id?: string;
  installation_id?: string;
}

export function InstallFlow({ shell, request, onClose }: { shell: Shell; request: InstallRequest; onClose: (changed: boolean) => void }) {
  const [projects, setProjects] = useState<Project[]>([]);
  const [scope, setScope] = useState<"user" | "local">("user");
  const [projectId, setProjectId] = useState("");
  const [prepared, setPrepared] = useState<InstallPrepared | null>(null);
  const [run, setRun] = useState<InstallRun | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const { fail } = shell;
  const isInstall = request.action === "install";

  const prepare = useCallback(async () => {
    setBusy(true);
    setProblem(null);
    try {
      const args: Record<string, unknown> = { action: request.action };
      if (isInstall) {
        if (request.package_id) args.package_id = request.package_id; else args.version_id = request.version_id;
        args.scope = scope;
        if (scope === "local") args.project_id = projectId;
      } else {
        args.installation_id = request.installation_id;
        if (request.action === "update") args.package_id = request.package_id;
      }
      setPrepared(await call<InstallPrepared>("install_prepare", args));
    } catch (e) {
      setProblem((e as AppError).message ?? "È successo un errore imprevisto.");
    } finally {
      setBusy(false);
    }
  }, [request, isInstall, scope, projectId]);

  useEffect(() => {
    if (isInstall) call<Project[]>("project_list").then((p) => setProjects(p.filter((x) => x.root_path && !x.archived_at))).catch(fail);
    else prepare();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function go() {
    if (!prepared) return;
    setBusy(true);
    try {
      const args: Record<string, unknown> = { installation_id: prepared.installation_id };
      // Con conferma richiesta, il pulsante dichiara l'impronta dell'anteprima che hai visto.
      if (prepared.preview.confirmation.needed) args.confirmed_plan_hash = prepared.plan_hash;
      setRun(await call<InstallRun>("install_run", args));
    } catch (e) {
      setProblem((e as AppError).message ?? "È successo un errore imprevisto.");
    } finally {
      setBusy(false);
    }
  }

  const verb = t.installAction[request.action];
  const p = prepared?.preview;
  // Un avviso già spiegato nel riquadro della conferma non si ripete.
  const notes = (p?.warnings ?? []).filter((w) => !(p?.confirmation.needed && Object.values(t.installReason).includes(w)));
  const done = run?.result.state;
  const good = done === "installed" || done === "disabled" || done === "removed";

  return (
    <div className="dialog-back">
      <div className="dialog install-dialog" role="dialog" aria-modal="true" aria-labelledby="install-title" data-testid="install-dialog">
        <h2 id="install-title">{p?.title ?? `${verb} «${request.name}»`}</h2>

        {problem && <p className="verdict verdict-bad small" role="alert" data-testid="install-problem">{problem}</p>}

        {!prepared && isInstall && (
          <>
            <fieldset className="choices" data-testid="install-where">
              <legend className="section-title">Dove lo vuoi installare?</legend>
              <label className="choice">
                <input type="radio" name="scope" checked={scope === "user"} onChange={() => setScope("user")} />
                <span><strong>In tutti i progetti (consigliato)</strong><span className="muted small">Claude Code lo può usare in qualunque progetto.</span></span>
              </label>
              <label className="choice">
                <input type="radio" name="scope" checked={scope === "local"} disabled={projects.length === 0} onChange={() => setScope("local")} />
                <span><strong>Solo in un progetto, solo per te</strong>
                  <span className="muted small">{projects.length === 0 ? "Prima crea un progetto con una cartella («Impostazioni e dati › Progetti»)." : "Claude Code lo segna nelle impostazioni personali di quel progetto, che non finiscono nel repository."}</span></span>
              </label>
            </fieldset>
            {scope === "local" && (
              <label className="field">
                <span>Progetto</span>
                <select value={projectId} onChange={(e) => setProjectId(e.target.value)} aria-label="Progetto">
                  <option value="">Scegli…</option>
                  {projects.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
                </select>
              </label>
            )}
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => onClose(false)}>Annulla</button>
              <button type="button" onClick={prepare} disabled={busy || (scope === "local" && !projectId)}>Mostra l'anteprima</button>
            </div>
          </>
        )}

        {!prepared && !isInstall && !problem && <p className="muted">Sto preparando l'anteprima…</p>}
        {!prepared && !isInstall && problem && (
          <div className="dialog-actions"><button type="button" onClick={() => onClose(false)}>Chiudi</button></div>
        )}

        {p && prepared && !run && (
          <div data-testid="install-preview">
            <dl className="install-facts">
              <dt>Dove</dt><dd>{p.where}</dd>
              <dt>Che cosa fa</dt><dd>{p.what_it_does}</dd>
              {prepared.previous_version && <><dt>Versione</dt><dd>{prepared.previous_version} → <strong>{prepared.version}</strong></dd></>}
            </dl>
            {p.adds.length > 0 && (
              <>
                <h3 className="section-title">Che cosa viene aggiunto</h3>
                <ul className="files">{p.adds.map((a) => <li key={`${a.kind}:${a.name}`}><strong>{label(t.type, a.kind)}</strong> {a.name}</li>)}</ul>
              </>
            )}
            {prepared.file_changes.length > 0 && (
              <>
                <h3 className="section-title">Che cosa cambia, file per file</h3>
                <ul className="files" data-testid="install-file-changes">
                  {prepared.file_changes.map((f) => <li key={f.path}><span className="path">{f.path}</span><span className="row-sub">{t.fileChange[f.change]}</span></li>)}
                </ul>
              </>
            )}
            <h3 className="section-title">Permessi</h3>
            <ul className="files" data-testid="install-permissions">
              {p.permissions.map((x) => <li key={x} className={x.startsWith("NUOVO") ? "new-permission" : undefined}>{x}</li>)}
            </ul>
            <h3 className="section-title">Che cosa cambia in Claude Code</h3>
            {p.settings_changes.length === 0
              ? <p className="muted small">Le impostazioni di Claude Code non cambiano.</p>
              : <ul className="files">{p.settings_changes.map((c) => <li key={c.file + c.line}>{c.file}<span className="row-sub path">{c.line}</span></li>)}</ul>}
            <p className="muted small">I file di Claude Code li modifica Claude Code stesso, con i suoi comandi ufficiali. Plutonio scrive solo nella propria cartella e prima salva una copia delle impostazioni.</p>
            {notes.length > 0 && <ul className="warnings" data-testid="install-warnings">{notes.map((w) => <li key={w}>{w}</li>)}</ul>}
            {isInstall && <p className="muted small">{p.how_to_remove}</p>}
            {p.confirmation.needed && (
              <div className="verdict verdict-ask" data-testid="install-confirmation">
                <strong>Serve la tua conferma</strong>
                <ul>{p.confirmation.reasons.map((r) => <li key={r}>{t.installReason[r] ?? r}</li>)}</ul>
              </div>
            )}
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => onClose(false)} disabled={busy}>Annulla</button>
              <button type="button" className={request.action === "remove" ? "danger" : undefined} onClick={go} disabled={busy} data-testid="install-go">
                {busy ? "Sto lavorando…" : p.confirmation.needed ? `Confermo: ${verb.toLowerCase()}` : verb}
              </button>
            </div>
          </div>
        )}

        {run && (
          <div data-testid="install-result">
            <p className={`verdict ${good ? "verdict-ok" : "verdict-bad"}`} data-testid="install-state">
              <strong>{t.installState[run.result.state] ?? run.result.state}</strong>
              {run.result.error && <span className="block small">{run.result.error.message}</span>}
            </p>
            {run.installation.steps.length > 0 && (
              <ol className="steps" data-testid="install-steps">
                {run.installation.steps.map((s) => (
                  <li key={s.seq}>{t.installStep[s.kind] ?? s.kind}<span className={`verdict-mark step-${s.status}`}>{t.installStepStatus[s.status] ?? s.status}</span></li>
                ))}
              </ol>
            )}
            {run.installation.health && good && (
              <ul className="tally checks-list">
                {run.installation.health.checks.map((c) => (
                  <li key={c.name}><span>{t.installCheck[c.name] ?? c.name}</span><span className={`verdict-mark check-${c.ok ? "ok" : "failed"}`}>{c.ok ? "sì" : "no"}</span></li>
                ))}
              </ul>
            )}
            {run.result.remaining && run.result.remaining.length > 0 && (
              <>
                <h3 className="section-title">Che cosa resta da sistemare</h3>
                <ul className="warnings" data-testid="install-remaining">{run.result.remaining.map((r) => <li key={r}>{r}</li>)}</ul>
              </>
            )}
            {run.result.files_left && run.result.files_left.length > 0 && (
              <p className="small">File lasciati dove sono perché modificati a mano: {run.result.files_left.join(", ")}</p>
            )}
            {run.result.previous_version_kept_at && <p className="small">La versione di prima, con i file modificati a mano, è stata salvata qui: <span className="path">{run.result.previous_version_kept_at}</span></p>}
            {good && <p className="muted small">Se Claude Code è già aperto, scrivi <span className="path">/reload-plugins</span> oppure chiudilo e riaprilo per vedere il cambiamento.</p>}
            <div className="dialog-actions"><button type="button" onClick={() => onClose(true)} data-testid="install-close">Chiudi</button></div>
          </div>
        )}
      </div>
    </div>
  );
}
