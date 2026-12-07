import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { label, t, when } from "../it";
import type { AuditPage, VerifyReport } from "../types";
import type { Shell } from "../App";

const PAGE = 50;

export function Audit({ shell }: { shell: Shell }) {
  const [page, setPage] = useState(0);
  const [outcome, setOutcome] = useState("");
  const [data, setData] = useState<AuditPage | null>(null);
  const [report, setReport] = useState<VerifyReport | null>(null);
  const { fail } = shell;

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
        <button type="button" onClick={verify}>Verifica che il registro sia integro</button>
      </header>
      <p className="lead">Ogni modifica viene scritta qui e non si può cambiare né cancellare.</p>

      {report && (
        <p className={report.intact ? "verdict verdict-ok" : "verdict verdict-bad"} role="status">
          {report.intact
            ? `Registro integro: ${report.checked} eventi controllati, nessuna alterazione.`
            : `Registro alterato a partire dall'evento numero ${report.first_broken_seq}. Gli eventi precedenti (${report.checked}) sono integri.`}
        </p>
      )}

      <form className="filters" onSubmit={(e) => e.preventDefault()}>
        <label>
          <span>Esito</span>
          <select value={outcome} onChange={(e) => { setPage(0); setOutcome(e.target.value); }}>
            <option value="">Tutti</option>
            <option value="ok">{t.outcome.ok}</option>
            <option value="denied">{t.outcome.denied}</option>
            <option value="failed">{t.outcome.failed}</option>
          </select>
        </label>
      </form>

      {data && data.items.length === 0 && <p className="empty">Nessun evento con questo esito.</p>}
      {data && data.items.length > 0 && (
        <table className="grid">
          <thead><tr><th>N.</th><th>Quando</th><th>Chi</th><th>Che cosa</th><th>Esito</th></tr></thead>
          <tbody>
            {data.items.map((e) => (
              <tr key={e.id}>
                <td>{e.seq}</td>
                <td>{when(e.at)}</td>
                <td>{label(t.actor, e.actor)}</td>
                <td>
                  {t.action[e.action] ?? e.action}
                  {typeof e.details.name === "string" && <span className="row-sub">{e.details.name}</span>}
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
          <span>{data.total} eventi in tutto</span>
          <button type="button" className="quiet" disabled={(page + 1) * PAGE >= data.total} onClick={() => setPage(page + 1)}>Meno recenti</button>
        </div>
      )}
    </section>
  );
}
