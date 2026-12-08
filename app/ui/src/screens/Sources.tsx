import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { label, size, t, when } from "../it";
import type { AppError, ImportPreview, ImportStatus, SourceDetail, SourceSummary, UpdateCheck } from "../types";
import type { Shell } from "../App";

function sourceLabel(s: SourceSummary): string {
  return s.display_name ?? s.url ?? s.id;
}

function shortSha(sha: string | null | undefined): string {
  return sha && /^[0-9a-f]{40}$/.test(sha) ? sha.slice(0, 12) : t.unknown;
}

function Sha({ sha }: { sha: string | null | undefined }) {
  return sha && /^[0-9a-f]{40}$/.test(sha) ? <span className="path nowrap" title={sha}>{sha.slice(0, 12)}</span> : <em className="unknown">{t.unknown}</em>;
}

export function Sources({ shell, openId, onOpen, onOpenCatalog }: {
  shell: Shell; openId: string | null; onOpen: (id: string | null) => void; onOpenCatalog: (id: string) => void;
}) {
  const [items, setItems] = useState<SourceSummary[] | null>(null);
  const [reload, setReload] = useState(0);
  const { fail } = shell;

  useEffect(() => {
    call<{ items: SourceSummary[] }>("source_list").then((r) => setItems(r.items)).catch(fail);
  }, [reload, fail]);

  const refresh = useCallback(() => setReload((n) => n + 1), []);

  return (
    <section aria-labelledby="sources-title" className="split">
      <div className="split-main">
        <header className="bar">
          <h1 id="sources-title">Fonti</h1>
          <div className="bar-actions">
            <button type="button" onClick={() => shell.go("import")}>Importa da una nuova fonte</button>
          </div>
        </header>
        <p className="lead">Qui trovi da dove vengono i tuoi componenti (repository GitHub, cartelle e file .zip) e la versione esatta che Plutonio ha letto.</p>
        {items === null && <p className="muted">Sto leggendo le fonti…</p>}
        {items?.length === 0 && (
          <p className="empty">Non hai ancora importato nulla. Usa «Importa» per leggere un repository GitHub, una cartella o un file .zip.</p>
        )}
        {items && items.length > 0 && (
          <table className="grid" data-testid="sources">
            <thead><tr><th>Fonte</th><th>Versione letta</th><th>Licenza</th><th>Componenti</th></tr></thead>
            <tbody>
              {items.map((s) => (
                <tr key={s.id} className={openId === s.id ? "selected" : undefined}>
                  <td>
                    <button type="button" className="row-link" onClick={() => onOpen(s.id)}>{sourceLabel(s)}</button>
                    <span className="row-sub">{label(t.sourceKind, s.kind)}{s.url && s.url !== s.display_name && `, ${s.url}`}</span>
                  </td>
                  <td>{s.import_count === 0 ? <span className="muted small">caricata da un file JSON, non letta da Plutonio</span> : <>
                    <Sha sha={s.last_import?.commit_sha} />
                    <span className="row-sub">{when(s.last_import?.imported_at)}</span></>}</td>
                  <td>{s.declared_license === "unknown" ? <em className="unknown">{t.unknown}</em> : s.declared_license}</td>
                  <td>{s.component_count}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
      {openId && <SourcePanel id={openId} shell={shell} onClose={() => onOpen(null)} onChanged={refresh} onOpenCatalog={onOpenCatalog} />}
    </section>
  );
}

function SourcePanel({ id, shell, onClose, onChanged, onOpenCatalog }: {
  id: string; shell: Shell; onClose: () => void; onChanged: () => void; onOpenCatalog: (id: string) => void;
}) {
  const [s, setS] = useState<SourceDetail | null>(null);
  const [check, setCheck] = useState<UpdateCheck | null>(null);
  const [busy, setBusy] = useState<"check" | "reimport" | null>(null);
  const [reload, setReload] = useState(0);
  const { fail, say } = shell;

  useEffect(() => setCheck(null), [id]);
  useEffect(() => {
    call<SourceDetail>("source_get", { id }).then(setS).catch(fail);
  }, [id, reload, fail]);

  async function checkUpdate() {
    setBusy("check");
    try {
      const c = await call<UpdateCheck>("source_check_update", { id });
      setCheck(c);
      setReload((n) => n + 1);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(null);
    }
  }

  async function reimport() {
    if (!s) return;
    const source = s.kind === "github"
      ? { kind: "github", repo: s.display_name ?? "" }
      : { kind: s.kind, path: s.url ?? "" };
    setBusy("reimport");
    try {
      const p = await call<ImportPreview>("import_preview", { source });
      await call("import_start", { job_id: p.job_id });
      for (;;) {
        const st = await call<ImportStatus>("import_status", { job_id: p.job_id });
        if (st.status !== "running") {
          if (st.status === "completed" && st.result) {
            say(`Fonte letta di nuovo: ${st.result.versions_created} componenti nuovi o cambiati, ${st.result.versions_unchanged} invariati. Plutonio non ha avviato nessuno script.`);
          } else {
            fail(st.error ?? ({ message: "Non sono riuscito a leggere di nuovo la fonte. Non è stato salvato nulla." } as AppError));
          }
          break;
        }
        await new Promise((r) => setTimeout(r, 300));
      }
      setReload((n) => n + 1);
      onChanged();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(null);
    }
  }

  if (!s) return <aside className="card" aria-label="Fonte"><p className="muted">Sto aprendo la fonte…</p></aside>;
  const last = s.last_import;
  const m = s.metrics;
  return (
    <aside className="card" aria-labelledby="source-title" data-testid="source-panel">
      <header className="bar">
        <h2 id="source-title">{sourceLabel(s)}</h2>
        <button type="button" className="quiet" onClick={onClose}>Chiudi</button>
      </header>
      <table className="facts">
        <tbody>
          <tr><th scope="row">Da dove viene</th><td>{label(t.sourceKind, s.kind)}{s.url && <span className="path block">{s.url}</span>}
            {s.url_origin === "user" && <span className="origin origin-user">l'indirizzo d'origine l'hai scritto tu: Plutonio non l'ha controllato</span>}</td></tr>
          <tr><th scope="row">Versione letta</th><td>{last?.commit_sha ? <span className="path">{last.commit_sha}</span> : <em className="unknown">{t.unknown}</em>}
            {last?.resolved_ref && <span className="muted small block">ramo o tag: {last.resolved_ref}</span>}
            {last?.content_hash && <span className="muted small block">impronta: <span className="path">{last.content_hash}</span></span>}</td></tr>
          <tr><th scope="row">Ultima importazione</th><td>{when(last?.imported_at)}{last && last.file_count !== null && `: ${last.file_count} file, ${size(last.total_bytes ?? 0)}`}
            <span className="muted small block">Plutonio non ha avviato nessuno script.</span></td></tr>
          <tr><th scope="row">Licenza</th><td>{s.declared_license === "unknown" ? <em className="unknown">{t.unknown}</em> : s.declared_license}</td></tr>
        </tbody>
      </table>

      {s.licenses.length > 0 && (
        <>
          <h3>Da dove viene la licenza</h3>
          <ul className="evidence">
            {s.licenses.map((l, i) => (
              <li key={i}><strong>{l.value}</strong> <span className="muted small">{l.scope_path || "tutta la fonte"}: {l.evidence}</span>{" "}
                <span className={`origin origin-${l.origin}`}>{t.origin[l.origin]}{l.confidence !== null && l.origin === "inferred" && ` (fiducia ${Math.round(l.confidence * 100)}%)`}</span></li>
            ))}
          </ul>
        </>
      )}

      <h3>Componenti</h3>
      {s.component_types.length === 0 ? <p className="muted">Nessuno.</p> : (
        <ul className="tally">{s.component_types.map((c) => <li key={c.component_type}><span>{label(t.type, c.component_type)}</span><span>{c.count}</span></li>)}</ul>
      )}
      <button type="button" className="link" onClick={() => onOpenCatalog(s.id)}>Vedi questi componenti nel catalogo</button>

      {s.marketplace.length > 0 && (
        <>
          <h3>Plugin presenti nell'elenco della fonte</h3>
          <ul className="evidence">
            {s.marketplace.map((e, i) => (
              <li key={i}>{e.plugin} <span className="muted small">({e.source_type}{e.fetched ? "" : ", non scaricato"})</span></li>
            ))}
          </ul>
        </>
      )}

      {s.kind === "github" && (
        <>
          <h3>Dati di GitHub</h3>
          {m ? (
            <p className="metrics">
              {m.stars ?? "?"} stelle, {m.forks ?? "?"} fork{m.pushed_at && `, ultima modifica ${when(m.pushed_at)}`}{m.archived && ", archiviato"}.
              <span className="muted small block">Letti il {when(m.observed_at)} da {m.source}. Sono solo informazioni: non dicono se un componente è sicuro e non cambiano le tue decisioni.</span>
            </p>
          ) : <p className="muted">Non ancora letti.</p>}
          {check && (
            <p className={check.update_available ? "verdict verdict-bad" : "verdict verdict-ok"} role="status" data-testid="update-check">
              {check.update_available
                ? `Su GitHub c'è una versione più recente (ramo ${check.branch}, versione ${shortSha(check.current_commit)}). Non è ancora stata scaricata.`
                : `Nessun aggiornamento: su GitHub (ramo ${check.branch}) c'è ancora la versione che hai importato.`}
            </p>
          )}
        </>
      )}

      {s.import_count === 0 && <p className="muted">Questa fonte è arrivata con un file JSON caricato nel catalogo: Plutonio non l'ha mai letta direttamente. Per farla leggere, usa «Importa».</p>}
      {s.import_count > 0 && <footer className="card-foot bar-actions">
        {s.kind === "github" && (
          <button type="button" className="quiet" onClick={checkUpdate} disabled={busy !== null}>
            {busy === "check" ? "Sto controllando…" : "Cerca aggiornamenti"}
          </button>
        )}
        <button type="button" className="quiet" onClick={reimport} disabled={busy !== null || (s.kind !== "github" && !s.url)}>
          {busy === "reimport" ? "Sto leggendo…" : "Leggi di nuovo"}
        </button>
      </footer>}
    </aside>
  );
}
