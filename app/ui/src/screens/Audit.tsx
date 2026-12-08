import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { label, t, when } from "../it";
import type { AuditPage, Installation, InstallPreview, VerifyReport } from "../types";
import type { Shell } from "../App";

const PAGE = 50;

export function Audit({ shell }: { shell: Shell }) {
  const [page, setPage] = useState(0);
  const [outcome, setOutcome] = useState("");
  const [data, setData] = useState<AuditPage | null>(null);
  const [report, setReport] = useState<VerifyReport | null>(null);
  const [install, setInstall] = useState<{ installation: Installation & { plan_hash: string; approval_id?: string; backup_id?: string }; preview: InstallPreview | null } | null>(null);
  const { fail } = shell;

  async function openInstall(id: string) {
    try {
      setInstall(await call("install_get", { installation_id: id }));
    } catch (e) {
      fail(e);
    }
  }

  const load = useCallback(() => {
    const args: Record<string, unknown> = { limit: PAGE, offset: page * PAGE };
    if (outcome) args.outcome = outcome;
    call<AuditPage>("audit_list", args).then(setData).catch(fail);
  }, [page, outcome, fail]);
  useEffect(load, [load]);

  async function verify() {
    try {
      setReport(await call<VerifyReport>("audit_verify"));
    } catch (e) {
      fail(e);
    }
  }

  return (
    <section aria-labelledby="audit-title">
      <header className="bar">
        <h1 id="audit-title">Registro attività</h1>
        <button type="button" onClick={verify}>Controlla che il registro sia intatto</button>
      </header>
      <p className="lead">Qui viene scritta ogni modifica. Le righe del registro non si possono cambiare né cancellare.</p>

      {report && (
        <p className={report.intact ? "verdict verdict-ok" : "verdict verdict-bad"} role="status">
          {report.intact
            ? `Registro integro: ${report.checked} eventi controllati, nessuna alterazione.`
            : `Il registro è stato manomesso a partire dalla riga ${report.first_broken_seq}. Le righe precedenti (${report.checked}) sono intatte.`}
        </p>
      )}

      <form className="filters" onSubmit={(e) => e.preventDefault()}>
        <label>
          <span>Risultato</span>
          <select value={outcome} onChange={(e) => { setPage(0); setOutcome(e.target.value); }}>
            <option value="">Tutti</option>
            <option value="ok">{t.outcome.ok}</option>
            <option value="denied">{t.outcome.denied}</option>
            <option value="failed">{t.outcome.failed}</option>
          </select>
        </label>
      </form>

      {data && data.items.length === 0 && <p className="empty">Nessuna attività con questo risultato.</p>}
      {data && data.items.length > 0 && (
        <table className="grid">
          <thead><tr><th>N.</th><th>Quando</th><th>Chi</th><th>Che cosa</th><th>Risultato</th></tr></thead>
          <tbody>
            {data.items.map((e) => (
              <tr key={e.id}>
                <td>{e.seq}</td>
                <td>{when(e.at)}</td>
                <td>{label(t.actor, e.actor)}</td>
                <td>
                  {t.action[e.action] ?? e.action}
                  {typeof e.details.name === "string" && <span className="row-sub">{e.details.name}</span>}
                  {typeof e.details.plugin === "string" && <span className="row-sub">{e.details.plugin}</span>}
                  {e.subject_type === "installation" && e.subject_id && e.action !== "install.package_prepared" && e.action !== "install.refused" && (
                    <button type="button" className="link block" onClick={() => openInstall(e.subject_id!)}>Vedi i dettagli della modifica</button>
                  )}
                </td>
                <td><span className={`outcome outcome-${e.outcome}`}>{t.outcome[e.outcome]}</span></td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {data && data.total > PAGE && !outcome && (
        <div className="pager">
          <button type="button" className="quiet" disabled={page === 0} onClick={() => setPage(page - 1)}>Più recenti</button>
          <span>{data.total} attività in tutto</span>
          <button type="button" className="quiet" disabled={(page + 1) * PAGE >= data.total} onClick={() => setPage(page + 1)}>Meno recenti</button>
        </div>
      )}
      {install && (
        <div className="dialog-back">
          <div className="dialog install-dialog" role="dialog" aria-modal="true" aria-labelledby="audit-install-title" data-testid="audit-install">
            <h2 id="audit-install-title">{install.preview?.title ?? "Modifica a Claude Code"}</h2>
            <dl className="install-facts">
              <dt>Risultato</dt><dd>{t.installState[install.installation.state] ?? install.installation.state}</dd>
              <dt>Dove</dt><dd>{install.preview?.where ?? t.unknown}</dd>
              <dt>Impronta della modifica</dt><dd className="path">{install.installation.plan_hash}</dd>
              <dt>Approvazione</dt><dd>{install.installation.approval_id ? <>tua, <span className="path">{install.installation.approval_id}</span></> : "nessuna: la modifica non è partita"}</dd>
              <dt>Copia di sicurezza</dt><dd>{install.installation.backup_id ? "fatta e controllata" : "non fatta (la modifica si è fermata prima)"}</dd>
              <dt>Iniziata</dt><dd>{when(install.installation.started_at)}</dd>
            </dl>
            {install.installation.steps.length > 0 && (
              <ol className="steps">
                {install.installation.steps.map((st) => (
                  <li key={st.seq}>{t.installStep[st.kind] ?? st.kind}<span className={`verdict-mark step-${st.status}`}>{t.installStepStatus[st.status] ?? st.status}</span></li>
                ))}
              </ol>
            )}
            {install.installation.health && (
              <ul className="tally checks-list">
                {install.installation.health.checks.map((c) => (
                  <li key={c.name}><span>{t.installCheck[c.name] ?? c.name}<span className="row-sub">{c.detail}</span></span><span className={`verdict-mark check-${c.ok ? "ok" : "failed"}`}>{c.ok ? "sì" : "no"}</span></li>
                ))}
              </ul>
            )}
            {install.installation.error && <p className="small">{install.installation.error.message}</p>}
            {install.installation.remaining && <ul className="warnings">{install.installation.remaining.map((r) => <li key={r}>{r}</li>)}</ul>}
            <div className="dialog-actions"><button type="button" onClick={() => setInstall(null)}>Chiudi</button></div>
          </div>
        </div>
      )}
    </section>
  );
}
