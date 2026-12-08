import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { label, t } from "../it";
import type { Filters, InstallList, LoadReport, SearchResult, SourceSummary } from "../types";
import type { Shell } from "../App";
import { ComponentCard } from "./ComponentCard";
import { OutcomeMark } from "./Verification";

const TYPES = ["skill", "agent", "command", "hook", "mcp_server", "plugin", "output_style", "lsp_server", "monitor", "workflow", "executable", "documentation", "rule_context"];
const STATES = ["imported", "parsed", "reviewed", "approved", "restricted", "rejected"];
const OUTCOMES = ["compatible", "compatible_with_conditions", "redundant", "conflicting", "not_verifiable", "blocked", "not_audited", "stale"];
const DECISIONS = ["approved", "restricted", "rejected", "none"];
const PAGE = 25;

export function Catalog({ shell, source, onSource, onOpenSource, outcome: initialOutcome = "" }: {
  shell: Shell; source: string; onSource: (id: string) => void; onOpenSource: (id: string) => void; outcome?: string;
}) {
  const [sources, setSources] = useState<SourceSummary[]>([]);
  const [text, setText] = useState("");
  const [type, setType] = useState("");
  const [state, setState] = useState("");
  const [host, setHost] = useState("");
  const [license, setLicense] = useState("");
  const [risk, setRisk] = useState("");
  const [outcome, setOutcome] = useState(initialOutcome);
  const [decision, setDecision] = useState("");
  const [page, setPage] = useState(0);
  const [result, setResult] = useState<SearchResult | null>(null);
  const [report, setReport] = useState<LoadReport | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  // Stato di installazione in Claude Code, dai dati veri dell'installatore (plugin installati da Plutonio).
  const [installed, setInstalled] = useState<Map<string, string> | null>(null);
  useEffect(() => {
    call<InstallList>("install_list")
      .then((l) => setInstalled(new Map(l.installed.map((i) => [i.plugin_name, i.state === "disabled" ? "Installato, spento" : i.update ? "Da aggiornare" : "Installato"]))))
      .catch(() => setInstalled(null));
  }, [reload]);
  const file = useRef<HTMLInputElement>(null);
  const { fail, say } = shell;

  useEffect(() => {
    call<{ items: SourceSummary[] }>("source_list").then((r) => setSources(r.items)).catch(fail);
  }, [reload, fail]);

  useEffect(() => {
    const filters: Filters = {};
    if (source) filters.source_repository_id = source;
    if (type) filters.component_type = [type];
    if (state) filters.state = [state];
    if (host.trim()) filters.host = [host.trim()];
    if (license.trim()) filters.license = [license.trim()];
    if (risk) filters.has_executable_surface = risk === "yes";
    if (outcome) filters.audit_outcome = [outcome];
    if (decision) filters.decision = [decision];
    let current = true;
    const timer = setTimeout(() => {
      call<SearchResult>("catalog_search", { text, filters, limit: PAGE, offset: page * PAGE })
        .then((r) => current && setResult(r))
        .catch(fail);
    }, 120);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [text, type, state, host, license, risk, outcome, decision, source, page, reload, fail]);

  const refresh = useCallback(() => setReload((n) => n + 1), []);
  const changed = <T,>(set: (v: T) => void) => (v: T) => {
    setPage(0);
    set(v);
  };

  async function loadFixtures() {
    try {
      const r = await call<LoadReport>("catalog_load_fixtures");
      setReport(r);
      say(`Esempi caricati: ${r.accepted} nuovi, ${r.unchanged} c'erano già.`);
      refresh();
    } catch (e) {
      fail(e);
    }
  }

  async function loadFile(f: File | undefined) {
    if (!f) return;
    try {
      const r = await call<LoadReport>("catalog_load_json", { file_name: f.name, text: await f.text() });
      setReport(r);
      say(`File letto: ${r.accepted} componenti caricati, ${r.unchanged} già presenti, ${r.rejected.length} rifiutati.`);
      refresh();
    } catch (e) {
      fail(e);
    } finally {
      if (file.current) file.current.value = "";
    }
  }

  const total = result?.total ?? 0;
  const pages = Math.max(1, Math.ceil(total / PAGE));
  const filtered = Boolean(text || type || state || host || license || risk || outcome || decision || source);

  return (
    <section aria-labelledby="catalog-title" className="split">
      <div className="split-main">
        <header className="bar">
          <h1 id="catalog-title">Catalogo</h1>
          <div className="bar-actions">
            <button type="button" onClick={() => file.current?.click()}>Carica da un file JSON</button>
            <button type="button" className="quiet" onClick={loadFixtures}>Carica degli esempi</button>
            <input ref={file} type="file" accept=".json,application/json" hidden aria-label="File JSON da caricare"
              onChange={(e) => loadFile(e.target.files?.[0])} />
          </div>
        </header>

        <form className="filters" role="search" onSubmit={(e) => e.preventDefault()}>
          <label className="grow">
            <span>Cerca</span>
            <input type="search" value={text} placeholder="Nome, descrizione, argomento" onChange={(e) => changed(setText)(e.target.value)} />
          </label>
          {sources.length > 0 && (
            <label>
              <span>Fonte</span>
              <select value={source} onChange={(e) => changed(onSource)(e.target.value)} data-testid="filter-source">
                <option value="">Tutte</option>
                {sources.map((s) => <option key={s.id} value={s.id}>{s.display_name ?? s.url ?? s.id}</option>)}
              </select>
            </label>
          )}
          <label>
            <span>Tipo</span>
            <select value={type} onChange={(e) => changed(setType)(e.target.value)}>
              <option value="">Tutti</option>
              {TYPES.map((v) => <option key={v} value={v}>{label(t.type, v)}</option>)}
            </select>
          </label>
          <label>
            <span>Stato</span>
            <select value={state} onChange={(e) => changed(setState)(e.target.value)}>
              <option value="">Tutti</option>
              {STATES.map((v) => <option key={v} value={v}>{label(t.state, v)}</option>)}
            </select>
          </label>
          <label>
            <span>Verifica</span>
            <select value={outcome} onChange={(e) => changed(setOutcome)(e.target.value)} data-testid="filter-outcome">
              <option value="">Tutti gli esiti</option>
              {OUTCOMES.map((v) => <option key={v} value={v}>{label(t.verdict, v)}</option>)}
            </select>
          </label>
          <label>
            <span>Decisione</span>
            <select value={decision} onChange={(e) => changed(setDecision)(e.target.value)}>
              <option value="">Tutte</option>
              {DECISIONS.map((v) => <option key={v} value={v}>{label(t.decision, v)}</option>)}
            </select>
          </label>
          <label>
            <span>Contiene programmi</span>
            <select value={risk} onChange={(e) => changed(setRisk)(e.target.value)}>
              <option value="">Non importa</option>
              <option value="yes">Sì</option>
              <option value="no">No</option>
            </select>
          </label>
          <label>
            <span>Funziona con</span>
            <input type="text" value={host} placeholder="claude-code" onChange={(e) => changed(setHost)(e.target.value)} />
          </label>
          <label>
            <span>Licenza</span>
            <input type="text" value={license} placeholder="MIT, unknown" onChange={(e) => changed(setLicense)(e.target.value)} />
          </label>
        </form>

        {report && report.rejected.length > 0 && (
          <details className="rejected" open>
            <summary>{report.rejected.length} voci dell'ultimo file non accettate</summary>
            <ol>
              {report.rejected.slice(0, 20).map((r) => (
                <li key={r.index}>Record {r.index + 1}: {r.reason}</li>
              ))}
            </ol>
          </details>
        )}

        <p className="muted small" aria-live="polite" data-testid="result-count">
          {result === null ? "Sto cercando…" : total === 1 ? "1 componente" : `${total} componenti`}
        </p>

        {result && total === 0 && (
          <p className="empty">
            {filtered
              ? "Nessun componente corrisponde alla ricerca. Togli un filtro o prova con altre parole."
              : "Il catalogo è vuoto. Importa un repository GitHub, una cartella o un file .zip dalla sezione «Importa», oppure carica degli esempi per vedere come funziona."}
          </p>
        )}

        {result && total > 0 && (
          <table className="grid">
            <thead>
              <tr><th>Nome</th><th>Tipo</th><th>Funziona con</th><th>Licenza</th><th>Verifica</th><th>Stato</th><th>In Claude Code</th></tr>
            </thead>
            <tbody>
              {result.items.map((c) => (
                <tr key={c.id} className={openId === c.id ? "selected" : undefined}>
                  <td>
                    <button type="button" className="row-link" onClick={() => setOpenId(c.id)}>{c.name}</button>
                    <span className="row-sub">{c.description}</span>
                  </td>
                  <td>
                    {label(t.type, c.component_type)}
                    {c.has_executable_surface && <span className="flag" title="Contiene script o programmi che possono essere avviati">contiene programmi</span>}
                  </td>
                  <td>{c.hosts.map((h) => (h === "unknown" ? t.unknown : h)).join(", ")}</td>
                  <td>{c.license === "unknown" ? <em>{t.unknown}</em> : c.license}</td>
                  <td><OutcomeMark outcome={c.audit_outcome} stale={c.audit_stale} /></td>
                  <td>{label(t.state, c.state)}</td>
                  <td data-testid="catalog-installed">{installed === null ? <span className="muted">non disponibile</span> : installed.get(c.slug) ?? installed.get(c.name) ?? (c.state === "rejected" || c.audit_outcome === "blocked" ? "Bloccato" : "Non installato")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}

        {pages > 1 && (
          <div className="pager">
            <button type="button" className="quiet" disabled={page === 0} onClick={() => setPage(page - 1)}>Pagina precedente</button>
            <span>Pagina {page + 1} di {pages}</span>
            <button type="button" className="quiet" disabled={page + 1 >= pages} onClick={() => setPage(page + 1)}>Pagina successiva</button>
          </div>
        )}
      </div>

      {openId && (
        <ComponentCard id={openId} shell={shell} onClose={() => setOpenId(null)} onOpenSource={onOpenSource}
          onOpenComponent={setOpenId} onChanged={refresh}
          onArchived={() => { setOpenId(null); refresh(); }} />
      )}
    </section>
  );
}
