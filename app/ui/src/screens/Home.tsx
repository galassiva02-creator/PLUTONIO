import { useEffect, useState } from "react";
import { call } from "../api";
import { when } from "../it";
import type { AppStatus } from "../types";
import type { Shell } from "../App";

export function Home({ shell }: { shell: Shell }) {
  const [status, setStatus] = useState<AppStatus | null>(null);
  useEffect(() => {
    call<AppStatus>("app_status").then(setStatus).catch(shell.fail);
  }, [shell.fail]);

  if (!status) return <p className="muted">Sto aprendo i tuoi dati…</p>;
  const empty = status.components === 0;
  return (
    <section aria-labelledby="home-title">
      <h1 id="home-title">Inizio</h1>
      {status.warnings.length > 0 && (
        <ul className="warnings" aria-label="Avvisi">
          {status.warnings.map((w) => <li key={w}>{w}</li>)}
        </ul>
      )}
      <dl className="ledger">
        <div>
          <dt>Componenti nel catalogo</dt>
          <dd data-testid="count-components">{status.components}</dd>
          <button type="button" className="link" onClick={() => shell.go("catalog")}>
            {empty ? "Carica i primi componenti" : "Apri il catalogo"}
          </button>
        </div>
        <div>
          <dt>Progetti</dt>
          <dd data-testid="count-projects">{status.projects}</dd>
          <button type="button" className="link" onClick={() => shell.go("projects")}>
            {status.projects === 0 ? "Crea un progetto" : "Vedi i progetti"}
          </button>
        </div>
        <div>
          <dt>Ultima copia di sicurezza</dt>
          <dd className="ledger-text">{when(status.last_backup_at)}</dd>
          <button type="button" className="link" onClick={() => shell.go("data")}>Vai alle copie di sicurezza</button>
        </div>
        <div>
          <dt>Attività registrate</dt>
          <dd>{status.audit_events}</dd>
          <button type="button" className="link" onClick={() => shell.go("audit")}>Apri il registro</button>
        </div>
      </dl>
      <p className="muted small">
        Plutonio {status.core_version} (formato dei dati {status.schema_version}). I tuoi dati sono nella cartella <span className="path">{status.data_dir}</span>
      </p>
    </section>
  );
}
