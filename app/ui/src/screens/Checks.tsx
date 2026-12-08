import { useEffect, useState } from "react";
import { call } from "../api";
import { label, t, when } from "../it";
import type { AuditScope, AuditSummary, RelationPage, SourceSummary } from "../types";
import type { Shell } from "../App";
import { ComponentCard } from "./ComponentCard";
import { RelationItem, RunProgress, useAuditRun } from "./Verification";
import { HealthRows, HealthSummary, useHealth } from "./ui";

const OUTCOMES = ["blocked", "conflicting", "redundant", "not_verifiable", "compatible_with_conditions", "compatible"] as const;
const PAGE = 30;

export function Checks({ shell, onOpenCatalog, onOpenSource }: {
  shell: Shell; onOpenCatalog: (outcome: string) => void; onOpenSource: (id: string) => void;
}) {
  const [sources, setSources] = useState<SourceSummary[]>([]);
  const [kind, setKind] = useState<AuditScope["kind"]>("all");
  const [source, setSource] = useState("");
  const [summary, setSummary] = useState<AuditSummary | null>(null);
  const [relType, setRelType] = useState<"duplicates" | "conflicts_with">("conflicts_with");
  const [relations, setRelations] = useState<RelationPage | null>(null);
  const [page, setPage] = useState(0);
  const [openId, setOpenId] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  const { fail, say } = shell;

  const audit = useAuditRun(shell, (r) => {
    if (r.status === "completed") {
      const n = r.summary ? Object.values(r.summary.by_outcome).reduce((a, b) => a + b, 0) : r.done_units;
      say(`Verifica finita: ${n} componenti controllati. Plutonio non ha avviato né installato nulla.`);
    } else if (r.status === "cancelled") {
      say("Verifica annullata. I risultati già pronti restano salvati; quelli a metà sono stati scartati.");
    } else if (r.status === "failed") {
      fail(r.error ?? { code: "internal", message: "La verifica non è riuscita.", details: {}, retryable: true });
    }
    setReload((n) => n + 1);
  });

  useEffect(() => {
    call<{ items: SourceSummary[] }>("source_list").then((r) => setSources(r.items)).catch(fail);
  }, [fail]);

  const scope: AuditScope = kind === "source" && source ? { kind: "source", ref: source } : kind === "source" ? { kind: "all" } : { kind };
  const summaryScope: AuditScope = scope.kind === "source" ? scope : { kind: "all" };
  const scopeKey = JSON.stringify(summaryScope);

  useEffect(() => {
    call<AuditSummary>("audit_summary", { scope: JSON.parse(scopeKey) }).then(setSummary).catch(fail);
  }, [scopeKey, reload, fail]);

  useEffect(() => {
    call<RelationPage>("relation_list", { type: [relType], limit: PAGE, offset: page * PAGE }).then(setRelations).catch(fail);
  }, [relType, page, reload, fail]);

  const audited = summary ? summary.total - summary.not_audited : 0;
  const health = useHealth(shell, false);
  const last = summary?.last_run ?? null;
  const pages = relations ? Math.max(1, Math.ceil(relations.total / PAGE)) : 1;

  return (
    <section aria-labelledby="checks-title" className="split">
      <div className="split-main">
        <h1 id="checks-title">Verifiche</h1>
        <h2>Stato del sistema</h2>
        <p className="lead">Claude Code, pacchetto standard, orchestratore, Second Brain, connettori, skill e plugin: Plutonio controlla che funzionino davvero, non solo che i file ci siano.</p>
        <HealthSummary h={health} />
        <HealthRows h={health} shell={shell} />
        <h2>Controlli dei componenti</h2>
        <p className="lead">
          La verifica legge i file di ogni componente e li controlla con un elenco di regole scritte, ognuna con la sua fonte.
          Non avvia nessun programma, non usa l'intelligenza artificiale e non installa niente. Un buon risultato non è però una garanzia di sicurezza.
        </p>

        <form className="import-form" onSubmit={(e) => { e.preventDefault(); audit.start(scope); }}>
          <fieldset className="choices">
            <legend className="small muted">Che cosa verificare</legend>
            {(["all", "unverified", "source"] as const).map((k) => (
              <label key={k} className="choice">
                <input type="radio" name="scope" value={k} checked={kind === k} onChange={() => setKind(k)} disabled={k === "source" && sources.length === 0} />
                <span>
                  <strong>{t.scope[k]}</strong>
                  <span className="muted small">
                    {k === "all" && "Controlla di nuovo tutti i componenti, anche quelli già verificati."}
                    {k === "unverified" && "Solo i componenti mai verificati e quelli da rifare perché le regole sono cambiate."}
                    {k === "source" && (sources.length ? "Solo i componenti che vengono da una certa fonte." : "Non hai ancora importato nessuna fonte.")}
                  </span>
                </span>
              </label>
            ))}
          </fieldset>
          {kind === "source" && (
            <div className="fields">
              <label className="grow">
                <span>Fonte</span>
                <select value={source} onChange={(e) => setSource(e.target.value)} data-testid="checks-source">
                  <option value="">Scegli una fonte</option>
                  {sources.map((s) => <option key={s.id} value={s.id}>{s.display_name ?? s.url ?? s.id}</option>)}
                </select>
              </label>
            </div>
          )}
          <div className="bar-actions">
            <button type="submit" disabled={audit.running || (kind === "source" && !source)}>Avvia la verifica</button>
          </div>
        </form>

        {audit.run && <RunProgress run={audit.run} onCancel={audit.cancel} />}

        {summary && (
          <>
            <h2 className="section-title">Risultati {scope.kind === "source" ? "di questa fonte" : "del catalogo"}</h2>
            {summary.total === 0 ? (
              <p className="empty">Il catalogo è vuoto. Importa qualche componente dalla sezione «Importa», poi torna qui per verificarlo.</p>
            ) : (
              <>
                <p className="small" data-testid="checks-coverage">
                  {audited} di {summary.total} componenti verificati
                  {summary.not_audited > 0 && <>, <button type="button" className="link" onClick={() => onOpenCatalog("not_audited")}>{summary.not_audited} ancora da verificare</button></>}
                  {summary.stale > 0 && <>, <button type="button" className="link" onClick={() => onOpenCatalog("stale")}>{summary.stale} da rifare</button></>}.
                </p>
                <dl className="outcomes" data-testid="checks-summary">
                  {OUTCOMES.map((o) => (
                    <div key={o} className={`outcome-cell verdict-${o}`}>
                      <dt>{label(t.verdict, o)}</dt>
                      <dd data-testid={`count-${o}`}>{summary.by_outcome[o] ?? 0}</dd>
                      {(summary.by_outcome[o] ?? 0) > 0 && (
                        <button type="button" className="link" onClick={() => onOpenCatalog(o)}>Vedi nel catalogo</button>
                      )}
                    </div>
                  ))}
                </dl>
                <p className="muted small">
                  Regole {summary.rules_version}, analizzatore {summary.analyzer_version}.
                  {last && <> Ultima verifica: {when(last.started_at)}, {label(t.scope, last.scope.kind).toLowerCase()}, {label(t.runStatus, last.status).toLowerCase()}.</>}
                </p>
              </>
            )}
          </>
        )}

        {summary && summary.total > 0 && (
          <>
            <h2 className="section-title">Doppioni e contrasti</h2>
            <div className="tabs" role="tablist" aria-label="Relazioni tra componenti">
              {(["conflicts_with", "duplicates"] as const).map((k) => (
                <button key={k} type="button" role="tab" aria-selected={relType === k} className="tab"
                  onClick={() => { setRelType(k); setPage(0); }}>
                  {k === "duplicates" ? `Doppioni (${summary.duplicates})` : `Conflitti (${summary.conflicts})`}
                </button>
              ))}
            </div>
            {relations && relations.total === 0 && (
              <p className="muted">{relType === "duplicates" ? "Nessun doppione trovato." : "Nessun contrasto trovato."}</p>
            )}
            {relations && relations.total > 0 && (
              <ul className="findings" data-testid="checks-relations">
                {relations.items.map((r) => <RelationItem key={r.id} rel={r} onOpen={setOpenId} />)}
              </ul>
            )}
            {pages > 1 && (
              <div className="pager">
                <button type="button" className="quiet" disabled={page === 0} onClick={() => setPage(page - 1)}>Pagina precedente</button>
                <span>Pagina {page + 1} di {pages}</span>
                <button type="button" className="quiet" disabled={page + 1 >= pages} onClick={() => setPage(page + 1)}>Pagina successiva</button>
              </div>
            )}
          </>
        )}
      </div>

      {openId && (
        <ComponentCard id={openId} shell={shell} onClose={() => setOpenId(null)} onOpenSource={onOpenSource}
          onOpenComponent={setOpenId} onChanged={() => setReload((n) => n + 1)}
          onArchived={() => { setOpenId(null); setReload((n) => n + 1); }} />
      )}
    </section>
  );
}
