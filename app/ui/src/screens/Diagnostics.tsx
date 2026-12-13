// Diagnostica (1.8.0, FR-085): le ultime operazioni e gli errori con i dettagli tecnici del core.
// Resta solo nella memoria dell'app (si svuota alla chiusura) e non va in rete; i segreti sono mascherati.
import { useMemo, useState } from "react";
import type { Shell } from "../App";
import { clearDiag, GROUP_LABEL, useOps, type DiagEntry } from "../ops";
import { when } from "../it";
import { Icon } from "./ui";

const STATE_WORD: Record<DiagEntry["state"], string> = {
  running: "In corso", done: "Completata", failed: "Non riuscita", cancelled: "Annullata", blocked: "Non avviata", ok: "Riuscita", error: "Errore",
};

export function Diagnostics({ shell }: { shell: Shell }) {
  const { diag, running } = useOps();
  const [only, setOnly] = useState<"all" | "errors">("errors");
  const [text, setText] = useState("");
  const rows = useMemo(() => {
    const q = text.trim().toLowerCase();
    return diag.filter((d) => (only === "all" || ["failed", "blocked", "error"].includes(d.state)) && (!q || `${d.label} ${d.message ?? ""} ${d.code ?? ""}`.toLowerCase().includes(q)));
  }, [diag, only, text]);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(JSON.stringify(rows, null, 2));
      shell.say("Diagnostica copiata negli appunti.");
    } catch (e) {
      shell.fail({ code: "io_denied", message: "Non riesco a copiare negli appunti.", details: { cause: String(e) }, retryable: false });
    }
  };
  return (
    <section aria-labelledby="diag-title" data-testid="diagnostics">
      <header className="page-head">
        <div>
          <h1 id="diag-title">Diagnostica</h1>
          <p className="lead">Che cosa sta facendo Plutonio e, quando qualcosa non riesce, il motivo tecnico. Serve soprattutto se devi segnalare un problema.</p>
        </div>
      </header>

      <div className="panel">
        <h2 className="panel-title">In corso adesso</h2>
        {running.size === 0 ? (
          <p className="muted" data-testid="diag-idle">Nessuna operazione in corso.</p>
        ) : (
          <ul className="plain" data-testid="diag-running">
            {[...running.entries()].map(([k, r]) => (
              <li key={k}><span className="spinner" aria-hidden="true" /> {r.label} <span className="muted small">· {GROUP_LABEL[r.group]}</span></li>
            ))}
          </ul>
        )}
      </div>

      <div className="filters">
        <div className="segmented" role="tablist" aria-label="Che cosa mostrare">
          <button type="button" role="tab" aria-selected={only === "errors"} onClick={() => setOnly("errors")}>Solo errori</button>
          <button type="button" role="tab" aria-selected={only === "all"} onClick={() => setOnly("all")}>Tutto</button>
        </div>
        <label className="grow search-field">
          <span className="sr">Cerca nella diagnostica</span>
          <Icon name="search" size={16} />
          <input type="search" placeholder="Cerca per comando, messaggio o codice" value={text} onChange={(e) => setText(e.target.value)} />
        </label>
        <button type="button" className="quiet" onClick={copy} disabled={!rows.length}>Copia</button>
        <button type="button" className="quiet" onClick={clearDiag} disabled={!diag.length}>Svuota</button>
      </div>

      {rows.length === 0 ? (
        <p className="empty" data-testid="diag-empty">{only === "errors" ? "Nessun errore da quando hai aperto Plutonio." : "Ancora nessuna operazione registrata."}</p>
      ) : (
        <ul className="diag-list" data-testid="diag-list">
          {rows.map((d) => (
            <li key={d.id} className={`diag diag-${d.state}`}>
              <div className="diag-head">
                <strong>{d.label}</strong>
                <span className={`badge badge-${["failed", "error"].includes(d.state) ? "broken" : d.state === "blocked" ? "warning" : d.state === "running" ? "unchecked" : "working"}`}>{STATE_WORD[d.state]}</span>
                <span className="muted small">{when(d.at)}{d.ms != null ? ` · ${d.ms} ms` : ""}{d.kind === "call" ? " · richiesta al core" : ""}</span>
              </div>
              {d.message && <p className="small">{d.message}</p>}
              {(d.code || d.details != null) && (
                <details>
                  <summary>Dettagli tecnici</summary>
                  {d.code && <p className="small">Codice: <code>{d.code}</code></p>}
                  {d.details != null && Object.keys(d.details as object).length > 0 && <pre className="excerpt">{JSON.stringify(d.details, null, 2)}</pre>}
                </details>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
