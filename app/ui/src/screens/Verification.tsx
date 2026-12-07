// Parti della verifica (Fase 3) usate dalla schermata «Verifiche» e dalla scheda del componente.
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { label, t, when } from "../it";
import type { AuditGet, AuditReason, AuditRun, AuditScope, Decision, DecidePreview, Evidence, Relation } from "../types";
import type { Shell } from "../App";

/** Esito della verifica come etichetta. Il colore ripete il testo, non lo sostituisce. */
export function OutcomeMark({ outcome, stale }: { outcome: string | null | undefined; stale?: boolean }) {
  const key = outcome ?? "not_audited";
  return (
    <span className={`verdict-mark verdict-${key}`} data-outcome={key}>
      {label(t.verdict, key)}
      {stale && <span className="verdict-stale"> · da rifare</span>}
    </span>
  );
}

/** Avvio e avanzamento di una verifica: un solo ciclo di interrogazione alla volta. */
export function useAuditRun(shell: Shell, onDone?: (run: AuditRun) => void) {
  const [run, setRun] = useState<AuditRun | null>(null);
  const timer = useRef<number | null>(null);
  const done = useRef(onDone);
  done.current = onDone;
  const { fail } = shell;

  const poll = useCallback(async (id: string) => {
    try {
      const r = await call<AuditRun>("audit_status", { run_id: id });
      setRun(r);
      if (r.status === "running") timer.current = window.setTimeout(() => poll(id), 250);
      else done.current?.(r);
    } catch (e) {
      fail(e);
    }
  }, [fail]);

  useEffect(() => () => { if (timer.current) window.clearTimeout(timer.current); }, []);

  const start = useCallback(async (scope: AuditScope) => {
    try {
      const r = await call<AuditRun>("audit_start", { scope });
      setRun(r);
      poll(r.id);
    } catch (e) {
      fail(e);
    }
  }, [poll, fail]);

  const cancel = useCallback(async () => {
    if (!run) return;
    try {
      setRun(await call<AuditRun>("audit_cancel", { run_id: run.id }));
    } catch (e) {
      fail(e);
    }
  }, [run, fail]);

  return { run, start, cancel, running: run?.status === "running" };
}

export function RunProgress({ run, onCancel }: { run: AuditRun; onCancel: () => void }) {
  if (run.status !== "running") return null;
  return (
    <div className="progress-panel" aria-live="polite" data-testid="audit-progress">
      <p className="small">
        Verifico {run.total_units ? `${Math.min(run.done_units, run.total_units)} di ${run.total_units} componenti` : "i componenti"}
        {run.phase && <span className="muted">, fase: {run.phase}</span>}.
        Plutonio legge soltanto: non esegue nulla.
      </p>
      <progress max={run.total_units || 1} value={run.total_units ? Math.min(run.done_units, run.total_units) : undefined} aria-label="Avanzamento della verifica" />
      <button type="button" className="quiet" onClick={onCancel} disabled={run.cancel_requested}>
        {run.cancel_requested ? "Annullo…" : "Annulla la verifica"}
      </button>
    </div>
  );
}

function EvidenceList({ items }: { items: Evidence[] }) {
  if (items.length === 0) return null;
  return (
    <ul className="evidence small">
      {items.slice(0, 5).map((e, i) => (
        <li key={i}>
          <span className="path">{e.path}{e.line ? `, riga ${e.line}` : ""}</span>
          {e.excerpt && <pre className="excerpt">{e.excerpt}</pre>}
        </li>
      ))}
      {items.length > 5 && <li className="muted">e altre {items.length - 5} prove</li>}
    </ul>
  );
}

function ReasonItem({ r }: { r: AuditReason }) {
  return (
    <li className={`finding reason effect-${r.effect}`}>
      <div className="finding-head">
        <strong>{r.rule} {label(t.auditRule, r.rule)}</strong>
        <span className="small">{label(t.effect, r.effect)}</span>
      </div>
      <p className="small">{r.message}</p>
      {r.origin === "inferred" && (
        <p className="small origin-inferred">
          Dedotto da Plutonio{r.confidence !== undefined && `, fiducia ${Math.round(r.confidence * 100)}%`}{r.method && ` (${r.method})`}
        </p>
      )}
      <EvidenceList items={r.evidence} />
    </li>
  );
}

/** Una relazione vista da uno dei due lati: mostra l'altro componente, con il collegamento alla sua scheda. */
export function RelationItem({ rel, self, onOpen }: { rel: Relation; self?: string; onOpen?: (componentId: string) => void }) {
  const other = rel.from_version_id === self ? rel.to : rel.from;
  const ends = self ? [other] : [rel.from, rel.to];
  return (
    <li className={`finding relation rel-${rel.type}`}>
      <div className="finding-head">
        <strong>{label(t.relation, rel.type)} <span className="muted small">{rel.rule} {label(t.auditRule, rel.rule)}</span></strong>
        {rel.score !== undefined && <span className="small">somiglianza {Math.round(rel.score * 100)}%</span>}
      </div>
      <p className="small">
        {ends.map((end, i) => (
          <span key={i}>
            {i > 0 && " e "}
            {end.component_id && onOpen
              ? <button type="button" className="link" onClick={() => onOpen(end.component_id!)}>{end.name}</button>
              : <strong>{end.name ?? t.unknown}</strong>}
            {end.component_type && <span className="muted"> ({label(t.type, end.component_type).toLowerCase()})</span>}
          </span>
        ))}
      </p>
      {rel.explanation && <p className="small">{rel.explanation}</p>}
      {rel.consequence && <p className="small"><strong>Che cosa succede in Claude Code:</strong> {rel.consequence}</p>}
      {rel.origin === "inferred" && (
        <p className="small origin-inferred">Dedotto da Plutonio{rel.confidence !== undefined && `, fiducia ${Math.round(rel.confidence * 100)}%`}</p>
      )}
      <EvidenceList items={rel.evidence} />
    </li>
  );
}

/** Sezione «Verifica» della scheda: esito, motivi, controlli fatti e non fatti, relazioni, decisione. */
export function VerificationSection({ componentId, versionId, shell, onChanged, onOpenComponent }: {
  componentId: string; versionId: string; shell: Shell; onChanged: () => void; onOpenComponent?: (id: string) => void;
}) {
  const [data, setData] = useState<AuditGet | null>(null);
  const [reload, setReload] = useState(0);
  const [preview, setPreview] = useState<DecidePreview | null>(null);
  const [asking, setAsking] = useState<Decision | null>(null);
  const [limits, setLimits] = useState("");
  const [busy, setBusy] = useState(false);
  const { fail, say } = shell;
  const audit = useAuditRun(shell, (r) => {
    if (r.status === "completed") say("Verifica conclusa. Nulla è stato eseguito.");
    setReload((n) => n + 1);
    onChanged();
  });

  useEffect(() => {
    call<AuditGet>("audit_get", { version_id: versionId }).then(setData).catch(fail);
    call<DecidePreview>("component_decide_preview", { version_id: versionId }).then(setPreview).catch(fail);
  }, [versionId, reload, fail]);

  async function decide() {
    if (!asking || !preview) return;
    setBusy(true);
    try {
      await call("component_decide", {
        version_id: versionId, plan_hash: preview.plan_hash, decision: asking,
        ...(asking === "restricted" ? { conditions: limits.trim() } : {}),
      });
      say(`Decisione registrata: ${label(t.decision, asking).toLowerCase()}. Non è stato installato nulla.`);
      setAsking(null);
      setLimits("");
      setReload((n) => n + 1);
      onChanged();
    } catch (e) {
      fail(e);
      setAsking(null);
    } finally {
      setBusy(false);
    }
  }

  if (!data || !preview) return null;
  const res = data.result;
  const others = data.relations.filter((r) => r.type !== "contains");
  const contains = data.relations.filter((r) => r.type === "contains");

  return (
    <section className="verification" aria-labelledby="verify-title" data-testid="verification">
      <div className="bar">
        <h3 id="verify-title">Verifica</h3>
        <button type="button" className="quiet" disabled={audit.running}
          onClick={() => audit.start({ kind: "component", ref: componentId })}>
          {res ? "Verifica di nuovo" : "Verifica questo componente"}
        </button>
      </div>
      {audit.run && <RunProgress run={audit.run} onCancel={audit.cancel} />}

      {!res ? (
        <p className="muted">Non ancora verificato. La verifica legge i file e applica regole scritte: non esegue nulla e non usa modelli di intelligenza artificiale.</p>
      ) : (
        <>
          <div className={`verdict-box verdict-${res.outcome}`}>
            <OutcomeMark outcome={res.outcome} stale={res.stale} />
            <p className="small">{t.verdictHelp[res.outcome]}</p>
            {res.stale && <p className="small"><strong>Le regole sono cambiate dopo questa verifica: va rifatta prima di approvare.</strong></p>}
            <p className="muted small">Verificato il {when(res.created_at)} con le regole {res.rules_version}.</p>
          </div>

          {res.reasons.length > 0 && (
            <>
              <h4>Motivi</h4>
              <ul className="findings" data-testid="audit-reasons">
                {res.reasons.map((r, i) => <ReasonItem key={i} r={r} />)}
              </ul>
            </>
          )}

          {res.conditions.length > 0 && (
            <>
              <h4>Condizioni per usarlo</h4>
              <ul className="tally" data-testid="audit-conditions">
                {res.conditions.map((c, i) => (
                  <li key={i}><span>{label(t.conditionKind, c.kind)}</span><span className="path">{c.value}</span></li>
                ))}
              </ul>
            </>
          )}

          <h4>Ridistribuzione</h4>
          <p className="small"><strong>{label(t.redistribution, res.redistribution.status)}</strong>
            {res.redistribution.reasons.length > 0 && `: ${res.redistribution.reasons.join(" ")}`}
          </p>

          <h4>Che cosa è stato controllato</h4>
          <p className="small">Regole applicate: {res.checks_performed.join(", ")}.</p>
          <p className="small"><strong>Non controllato:</strong></p>
          <ul className="evidence small" data-testid="audit-not-performed">
            {res.checks_not_performed.map((c) => <li key={c.check}>{label(t.check, c.check)}: {c.reason}</li>)}
          </ul>
        </>
      )}

      {others.length > 0 && (
        <>
          <h4>Componenti collegati</h4>
          <ul className="findings" data-testid="audit-relations">
            {others.map((r) => <RelationItem key={r.id} rel={r} self={versionId} onOpen={onOpenComponent} />)}
          </ul>
        </>
      )}
      {contains.length > 0 && (
        <p className="small muted">
          {contains[0].from_version_id === versionId
            ? `Contiene ${contains.length} ${contains.length === 1 ? "componente" : "componenti"}.`
            : `Fa parte di ${contains.map((c) => c.from.name).join(", ")}.`}
        </p>
      )}

      <h4>La tua decisione</h4>
      <p className="small">Stato attuale: <strong>{label(t.state, preview.state)}</strong>. {preview.note}</p>
      {preview.blocked_reason && <p className="verdict verdict-bad small" data-testid="decide-blocked">{preview.blocked_reason.message}</p>}
      <div className="inline" data-testid="decide-actions">
        {(["approved", "restricted", "rejected"] as Decision[]).map((d) => (
          <button key={d} type="button" className={d === "rejected" ? "quiet" : undefined}
            disabled={!preview.allowed_decisions.includes(d) || audit.running} onClick={() => setAsking(d)}>
            {t.decideAction[d]}
          </button>
        ))}
      </div>

      {asking && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="decide-title">
            <h2 id="decide-title">{t.decideAction[asking]} «{preview.name}»?</h2>
            <p>La decisione vale solo per questo contenuto esatto (<span className="path">{preview.plan_hash.slice(0, 19)}…</span>). Se il componente cambia, la verifica e la decisione vanno rifatte.</p>
            {preview.outcome && <p>Esito della verifica: <OutcomeMark outcome={preview.outcome} /></p>}
            {asking !== "rejected" && (preview.conditions?.length ?? 0) > 0 && (
              <p>Condizioni: {preview.conditions!.map((c) => `${label(t.conditionKind, c.kind).toLowerCase()} (${c.value})`).join("; ")}.</p>
            )}
            {asking === "restricted" && (
              <label className="field">
                <span>Limiti da rispettare (obbligatori)</span>
                <input type="text" value={limits} onChange={(e) => setLimits(e.target.value)} placeholder="Per esempio: solo nel progetto del sito" />
              </label>
            )}
            <p>Approvare non installa nulla e non cambia il livello di fiducia. La decisione resta nel registro attività.</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setAsking(null)} disabled={busy}>Annulla</button>
              <button type="button" className={asking === "rejected" ? "danger" : undefined} onClick={decide}
                disabled={busy || (asking === "restricted" && !limits.trim())}>
                Conferma: {t.decideAction[asking].toLowerCase()}
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
