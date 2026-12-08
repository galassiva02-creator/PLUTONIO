import { useEffect, useRef, useState } from "react";
import { call } from "../api";
import { label, size, t, when } from "../it";
import type { AppError, ImportPreview, ImportSource, ImportStatus } from "../types";
import type { Shell } from "../App";

type Kind = ImportSource["kind"];

const KINDS: { kind: Kind; title: string; help: string }[] = [
  { kind: "github", title: "Repository GitHub", help: "Solo repository pubblici. Plutonio scarica i file della versione esatta, senza bisogno di un account e senza avviare altri programmi." },
  { kind: "local_dir", title: "Cartella su questo computer", help: "Plutonio legge i file e ne tiene una copia nel suo archivio. La tua cartella resta com'è." },
  { kind: "archive", title: "File .zip", help: "Plutonio legge il file .zip senza estrarlo sul disco. Rifiuta i file troppo grandi e quelli che cercano di scrivere fuori posto." },
];

/** Accetta «proprietario/nome» oppure un indirizzo github.com, anche con /tree/<ramo>. */
export function parseGithub(input: string): { repo: string; ref?: string } | null {
  const text = input.trim().replace(/\.git$/, "").replace(/\/+$/, "");
  const url = text.match(/^(?:https:\/\/)?(?:www\.)?github\.com\/([^/\s]+)\/([^/\s]+)(?:\/tree\/(.+))?$/i);
  const repo = url ? `${url[1]}/${url[2]}` : text;
  if (!/^[A-Za-z0-9][A-Za-z0-9-]{0,38}\/[A-Za-z0-9._-]{1,100}$/.test(repo)) return null;
  return url?.[3] ? { repo, ref: decodeURIComponent(url[3]) } : { repo };
}

function isTauri(): boolean {
  return Boolean(window.__TAURI_INTERNALS__);
}

function retryHint(e: AppError): string {
  const at = typeof e.details?.reset_at === "string" ? e.details.reset_at : null;
  return at ? ` Potrai riprovare dalle ${new Date(at).toLocaleTimeString("it-IT", { hour: "2-digit", minute: "2-digit" })}.` : "";
}

export function ImportScreen({ shell, onOpenSource, onOpenCatalog }: { shell: Shell; onOpenSource: (id: string) => void; onOpenCatalog: (sourceId: string) => void }) {
  const [kind, setKind] = useState<Kind>("github");
  const [repo, setRepo] = useState("");
  const [ref, setRef] = useState("");
  const [path, setPath] = useState("");
  const [declared, setDeclared] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [status, setStatus] = useState<ImportStatus | null>(null);
  const timer = useRef<number | null>(null);
  const { fail, say } = shell;

  useEffect(() => () => { if (timer.current) window.clearTimeout(timer.current); }, []);

  function reset() {
    setPreview(null);
    setStatus(null);
    setProblem(null);
  }

  function source(): ImportSource | null {
    if (kind === "github") {
      const g = parseGithub(repo);
      if (!g) {
        setProblem("Scrivi il repository nella forma proprietario/nome (per esempio anthropics/skills) oppure incolla il suo indirizzo github.com.");
        return null;
      }
      const wanted = ref.trim() || g.ref;
      return wanted ? { kind, repo: g.repo, ref: wanted } : { kind, repo: g.repo };
    }
    if (!path.trim()) {
      setProblem(kind === "local_dir" ? "Scegli la cartella da importare." : "Scegli il file .zip da importare.");
      return null;
    }
    const url = declared.trim();
    if (url && !/^https:\/\/\S+$/.test(url)) {
      setProblem("L'indirizzo d'origine deve cominciare con https://. Se non lo sai, lascialo vuoto.");
      return null;
    }
    return url ? { kind, path: path.trim(), declared_url: url } : { kind, path: path.trim() };
  }

  async function choose() {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open(kind === "local_dir"
        ? { directory: true, multiple: false, title: "Scegli la cartella da importare" }
        : { directory: false, multiple: false, title: "Scegli il file .zip", filters: [{ name: "Archivio zip", extensions: ["zip"] }] });
      if (typeof picked === "string") setPath(picked);
    } catch (e) {
      fail(e);
    }
  }

  async function showPreview(e: React.FormEvent) {
    e.preventDefault();
    reset();
    const s = source();
    if (!s) return;
    setBusy(true);
    try {
      setPreview(await call<ImportPreview>("import_preview", { source: s }));
    } catch (err) {
      const ae = err as AppError;
      setProblem(`${ae.message ?? "Non sono riuscito a preparare l'anteprima."}${ae.code === "rate_limited" ? retryHint(ae) : ""}`);
    } finally {
      setBusy(false);
    }
  }

  async function poll(jobId: string) {
    try {
      const s = await call<ImportStatus>("import_status", { job_id: jobId });
      setStatus(s);
      if (s.status === "running") {
        timer.current = window.setTimeout(() => poll(jobId), 300);
        return;
      }
      if (s.status === "completed") say("Importazione finita. Plutonio non ha avviato nessuno script.");
    } catch (e) {
      fail(e);
    }
  }

  async function start() {
    if (!preview) return;
    try {
      await call("import_start", { job_id: preview.job_id });
      setStatus({ job_id: preview.job_id, status: "running", phase: "avvio", done: 0, total: 0, preview, result: null, error: null });
      poll(preview.job_id);
    } catch (e) {
      fail(e);
    }
  }

  async function cancel() {
    if (!status) return;
    try {
      await call("import_cancel", { job_id: status.job_id });
    } catch (e) {
      fail(e);
    }
  }

  const running = status?.status === "running";
  const finished = status && status.status !== "running" && status.status !== "previewed";

  return (
    <section aria-labelledby="import-title" className="import">
      <h1 id="import-title">Importa</h1>
      <p className="lead">Plutonio legge i file senza avviarli e ne conserva una copia nel suo archivio. Script, azioni automatiche (hook) e programmi vengono solo elencati, mai avviati.</p>

      {!status && (
        <form onSubmit={showPreview} className="import-form" aria-describedby="import-note">
          <fieldset className="choices">
            <legend className="sr">Da dove importare</legend>
            {KINDS.map((k) => (
              <label key={k.kind} className="choice">
                <input type="radio" name="kind" value={k.kind} checked={kind === k.kind} onChange={() => { setKind(k.kind); reset(); }} />
                <span><strong>{k.title}</strong><span className="muted small">{k.help}</span></span>
              </label>
            ))}
          </fieldset>

          {kind === "github" ? (
            <div className="fields">
              <label className="grow">
                <span>Repository</span>
                <input type="text" value={repo} onChange={(e) => setRepo(e.target.value)} placeholder="proprietario/nome oppure https://github.com/…"
                  autoComplete="off" spellCheck={false} />
              </label>
              <label>
                <span>Ramo o tag (facoltativo)</span>
                <input type="text" value={ref} onChange={(e) => setRef(e.target.value)} placeholder="ramo predefinito" spellCheck={false} />
              </label>
            </div>
          ) : (
            <div className="fields">
              <label className="grow">
                <span>{kind === "local_dir" ? "Cartella" : "File .zip"}</span>
                <span className="inline">
                  <input type="text" value={path} onChange={(e) => setPath(e.target.value)} spellCheck={false}
                    placeholder={kind === "local_dir" ? "C:\\Users\\…\\cartella" : "C:\\Users\\…\\archivio.zip"} />
                  {isTauri() && <button type="button" className="quiet" onClick={choose}>Scegli…</button>}
                </span>
              </label>
              <label className="grow">
                <span>Indirizzo d'origine (facoltativo)</span>
                <input type="text" value={declared} onChange={(e) => setDeclared(e.target.value)} placeholder="https://github.com/…" spellCheck={false} />
              </label>
            </div>
          )}
          <p id="import-note" className="muted small">
            {kind === "github"
              ? "Per l'anteprima Plutonio fa due richieste a GitHub. Senza un account, GitHub ne permette 60 all'ora."
              : "Se scrivi l'indirizzo d'origine, verrà segnato come «inserito da te»: Plutonio non lo controlla."}
          </p>
          <div className="bar-actions">
            <button type="submit" disabled={busy}>{busy ? "Sto leggendo…" : "Mostra l'anteprima"}</button>
          </div>
        </form>
      )}

      {problem && <p className="verdict verdict-bad" role="alert">{problem}</p>}

      {preview && !status && <PreviewPanel preview={preview} onStart={start} onBack={reset} />}

      {running && status && (
        <div className="progress-panel" aria-live="polite">
          <h2>Importazione di {status.preview?.display_name ?? preview?.display_name}</h2>
          <p><strong>{label(t.phase, status.phase)}</strong>
            {status.total > 0 && status.phase !== "scaricamento" && <span className="muted"> {status.done} di {status.total}</span>}
            {status.phase === "scaricamento" && status.done > 0 && <span className="muted"> {size(status.done)} scaricati</span>}
          </p>
          <progress max={status.total || 1} value={status.total ? Math.min(status.done, status.total) : undefined} aria-label="Avanzamento" />
          <p className="muted small">Se annulli, non resta nulla di questa importazione.</p>
          <button type="button" className="quiet" onClick={cancel} disabled={status.cancel_requested}>
            {status.cancel_requested ? "Annullamento in corso…" : "Annulla l'importazione"}
          </button>
        </div>
      )}

      {finished && status && (
        <ResultPanel status={status} onAgain={() => { reset(); }} onOpenSource={onOpenSource} onOpenCatalog={onOpenCatalog} />
      )}
    </section>
  );
}

function PreviewPanel({ preview: p, onStart, onBack }: { preview: ImportPreview; onStart: () => void; onBack: () => void }) {
  const lic = p.declared_license;
  return (
    <div className="preview" data-testid="import-preview">
      <h2>{p.display_name}</h2>
      <table className="facts">
        <tbody>
          <tr><th scope="row">Da dove viene</th><td>{label(t.sourceKind, p.source.kind)}{"path" in p.source && <span className="path block">{p.source.path}</span>}</td></tr>
          <tr><th scope="row">Versione esatta</th><td>{p.commit_sha === "unknown" ? <em className="unknown">{t.unknown}: Plutonio la riconoscerà dall'impronta del contenuto</em> : <span className="path">{p.commit_sha}</span>}
            {p.resolved_ref && <span className="muted small block">ramo o tag: {p.resolved_ref}</span>}</td></tr>
          <tr><th scope="row">File</th><td>{p.file_count === "unknown" ? <em className="unknown">si sapranno dopo averli scaricati</em> : `${p.file_count} file, ${size(p.total_bytes as number)}`}</td></tr>
          <tr><th scope="row">Licenza</th><td>{lic.value === "unknown" ? <em className="unknown">{t.unknown}</em> : lic.value}
            {lic.evidence && <span className="muted small block">{lic.origin === "inferred" ? "dedotta da" : "trovata in"} {lic.evidence}</span>}</td></tr>
          {p.metrics?.pushed_at && (
            // Le stelle compaiono solo nella schermata Sorgenti (blueprint §4, invariante 8).
            <tr><th scope="row">Ultima modifica su GitHub</th><td>{when(p.metrics.pushed_at)}
              <span className="muted small block">Informazione letta il {when(p.metrics.observed_at)}.</span></td></tr>
          )}
        </tbody>
      </table>
      {p.warnings.length > 0 && (
        <ul className="warnings" aria-label="Avvisi">{p.warnings.map((w) => <li key={w}>{w}</li>)}</ul>
      )}
      {p.already_imported && <p className="muted">Hai già importato questa versione: importarla di nuovo non crea doppioni.</p>}
      <div className="bar-actions">
        <button type="button" onClick={onStart}>Importa</button>
        <button type="button" className="quiet" onClick={onBack}>Torna indietro</button>
      </div>
    </div>
  );
}

function ResultPanel({ status, onAgain, onOpenSource, onOpenCatalog }: {
  status: ImportStatus; onAgain: () => void; onOpenSource: (id: string) => void; onOpenCatalog: (id: string) => void;
}) {
  const r = status.result;
  if (status.status !== "completed" || !r) {
    const cancelled = status.status === "cancelled" || status.error?.code === "cancelled";
    return (
      <div className="preview">
        <h2>{cancelled ? "Importazione annullata" : "L'importazione non è riuscita"}</h2>
        <p className={cancelled ? "verdict verdict-ok" : "verdict verdict-bad"} role={cancelled ? "status" : "alert"}>
          {cancelled ? "Non è stato salvato nulla." : `${status.error?.message ?? "È successo un errore imprevisto."} Non è stato salvato nulla.`}
          {status.error?.code === "rate_limited" && retryHint(status.error)}
        </p>
        <button type="button" onClick={onAgain}>Ricomincia</button>
      </div>
    );
  }
  const types = Object.entries(r.components).sort((a, b) => b[1] - a[1]);
  const findings = Object.entries(r.findings).sort((a, b) => b[1] - a[1]);
  const totalComponents = types.reduce((n, [, c]) => n + c, 0);
  const totalFindings = findings.reduce((n, [, c]) => n + c, 0);
  return (
    <div className="preview" data-testid="import-result">
      <h2>Importazione finita</h2>
      <p className="verdict verdict-ok">Letti {r.file_count} file ({size(r.total_bytes)}) in {(r.duration_ms / 1000).toFixed(1).replace(".", ",")} secondi. Plutonio non ha avviato nessuno script.</p>
      <dl className="ledger">
        <div><dt>Componenti riconosciuti</dt><dd data-testid="result-components">{totalComponents}</dd>
          <span className="muted small">{r.versions_created} nuovi o cambiati, {r.versions_unchanged} già presenti</span></div>
        <div><dt>Segnalazioni</dt><dd data-testid="result-findings">{totalFindings}</dd></div>
        <div><dt>Parti che contengono programmi</dt><dd>{r.executable_surfaces}</dd>
          <span className="muted small">elencate, mai avviate</span></div>
      </dl>
      <div className="columns">
        <div>
          <h3>Per tipo</h3>
          {types.length === 0 ? <p className="muted">Nessun componente riconosciuto.</p> : (
            <ul className="tally">{types.map(([k, n]) => <li key={k}><span>{label(t.type, k)}</span><span>{n}</span></li>)}</ul>
          )}
        </div>
        <div>
          <h3>Segnalazioni per tipo</h3>
          {findings.length === 0 ? <p className="muted">Nessuna.</p> : (
            <ul className="tally">{findings.map(([k, n]) => <li key={k}><span>{label(t.rule, k)}</span><span>{n}</span></li>)}</ul>
          )}
        </div>
      </div>
      {r.skipped.length > 0 && (
        <details className="skipped">
          <summary>{r.skipped.length} file non letti (vedi il motivo)</summary>
          <ul>{r.skipped.slice(0, 200).map((s) => <li key={s.path}><span className="path">{s.path}</span>: {s.reason}</li>)}</ul>
        </details>
      )}
      <div className="bar-actions">
        <button type="button" onClick={() => onOpenCatalog(r.repository_id)}>Vedi i componenti nel catalogo</button>
        <button type="button" className="quiet" onClick={() => onOpenSource(r.repository_id)}>Vedi la fonte</button>
        <button type="button" className="quiet" onClick={onAgain}>Importa qualcos'altro</button>
      </div>
    </div>
  );
}
