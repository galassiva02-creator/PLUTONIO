// Panoramica (piano R.UI §4 e §4-bis): si apre all'avvio. Tutti i dati vengono dai comandi veri del core;
// se un dato non c'è la scheda lo dice. In cima lo stato reale dell'ecosistema, sotto le schede di monitoraggio.
import { useCallback, useEffect, useState } from "react";
import { call } from "../api";
import { t, when } from "../it";
import type { AppStatus, AuditPage, AuditSummary, InstallList, Automation } from "../types";
import type { Shell } from "../App";
import { HealthRows, HealthSummary, Icon, useHealth } from "./ui";
import { SpaceCard } from "./SpaceCard";
import { BulkCard } from "./BulkCard";
import { BaseCard } from "./BaseCard";
import { HooksCard } from "./HooksCard";
import { ModulesCard } from "./ModulesCard";

type SetupReport = { report: { all_ok: boolean } | null; new_pc: boolean };
type Eco = { device: { name: string } | null; ecosystem: { name: string; last_pull_at: string | null } | null; members: { state: string; is_self: boolean }[]; outbox: number; problems: unknown[] };
type Connector = { name: string; state: string; status: string };
type TaskRun = { run_id: string; state: string; changes_state: string; request: string | null };

interface Data {
  app?: AppStatus;
  setup?: SetupReport;
  installs?: InstallList;
  connectors?: Connector[];
  audit?: AuditSummary;
  eco?: Eco;
  recent?: AuditPage;
  tasks?: TaskRun[];
  automations?: Automation[];
  proposals?: unknown[];
  cleanup?: number;
}

/** Una chiamata che non riesce lascia la scheda «non disponibile», senza fermare le altre. */
function grab<T>(p: Promise<T>): Promise<T | undefined> {
  return p.catch(() => undefined);
}

export function Dashboard({ shell }: { shell: Shell }) {
  const h = useHealth(shell, true);
  const [d, setD] = useState<Data | null>(null);

  const load = useCallback(async () => {
    const [app, setup, installs, connectors, audit, eco, recent, tasks, automations, proposals, cleanup] = await Promise.all([
      grab(call<AppStatus>("app_status")),
      grab(call<SetupReport>("setup_report")),
      grab(call<InstallList>("install_list")),
      grab(call<{ connectors: Connector[] }>("install_connector_list").then((r) => r.connectors.filter((c) => c.state !== "removed"))),
      grab(call<AuditSummary>("audit_summary", { scope: { kind: "all" } })),
      grab(call<Eco>("ecosystem_status")),
      grab(call<AuditPage>("audit_list", { limit: 5, offset: 0 })),
      grab(call<{ runs: TaskRun[] }>("task_list", { limit: 20 }).then((r) => r.runs)),
      grab(call<{ automations: Automation[] }>("automation_list").then((r) => r.automations)),
      grab(call<{ proposals: unknown[] }>("brain_proposal_list", { state: "pending" }).then((r) => r.proposals)),
      grab(call<{ total: number }>("setup_cleanup_preview", { count_only: true }).then((r) => r.total)),
    ]);
    setD({ app, setup, installs, connectors, audit, eco, recent, tasks, automations, proposals, cleanup });
  }, []);
  useEffect(() => { load(); }, [load, h.report?.checked_at]);

  const pkg = h.report?.areas.find((a) => a.id === "standard_package");
  const firstRun = d?.setup?.new_pc || !d?.setup?.report || (pkg ? pkg.status !== "working" : false);
  const unavailable = <span className="muted">non disponibile</span>;

  const installed = d?.installs?.installed ?? [];
  const looseSkills = d?.installs?.inventory?.data?.loose_skills?.length;
  const healthBad = (id: string) => h.report?.areas.find((a) => a.id === id)?.problems.length ?? 0;
  const waitingApply = (d?.tasks ?? []).filter((r) => r.changes_state === "changes_ready");
  const stopped = (d?.automations ?? []).filter((a) => a.state === "needs_approval");
  const decide = waitingApply.length + stopped.length + (d?.proposals?.length ?? 0);
  const members = (d?.eco?.members ?? []).filter((m) => m.state === "accepted");

  return (
    <section aria-labelledby="home-title" className="dashboard">
      <header className="page-head">
        <div>
          <h1 id="home-title">Panoramica</h1>
          <p className="lead">Lo stato di Plutonio e del tuo Claude Code, controllato davvero.</p>
        </div>
      </header>

      {d && firstRun && (
        <div className="callout" data-testid="setup-callout">
          <Icon name="rocket" size={22} />
          <div>
            <strong>Completa la configurazione</strong>
            <p className="small">Quick Setup collega Claude Code e installa da solo il pacchetto standard: Second Brain, orchestratore, skill, plugin e connettori già approvati.</p>
          </div>
          <button type="button" onClick={() => shell.go("setup")}>Apri Quick Setup</button>
        </div>
      )}

      {(d?.cleanup ?? 0) > 0 && (
        <div className="callout" data-testid="cleanup-callout">
          <Icon name="wrench" size={22} />
          <div>
            <strong>{d?.cleanup === 1 ? "C'è 1 voce da pulire" : `Ci sono ${d?.cleanup} voci da pulire`}</strong>
            <p className="small">Resti di versioni precedenti che non servono più. Prima vedi l'elenco; niente si cancella e si può rimettere tutto com'era.</p>
          </div>
          <button type="button" onClick={() => shell.go("installed")}>Apri la Pulizia</button>
        </div>
      )}

      <HealthSummary h={h} />
      <HealthRows h={h} shell={shell} />
      <SpaceCard h={h} shell={shell} />
      <HooksCard h={h} shell={shell} />
      <ModulesCard shell={shell} />
      <BulkCard shell={shell} />
      <BaseCard shell={shell} />

      <h2>Monitoraggio</h2>
      <div className="cards">
        <article className="tile" data-testid="card-components">
          <header className="card-head"><h3>Componenti</h3></header>
          {d?.installs ? (
            <dl className="stats">
              <div><dt>Plugin installati</dt><dd data-testid="count-plugins">{installed.length}</dd></div>
              <div><dt>Skill fuori dai plugin</dt><dd data-testid="count-skills">{looseSkills ?? "—"}</dd></div>
              <div><dt>Connettori</dt><dd data-testid="count-connectors">{d.connectors?.length ?? "—"}</dd></div>
            </dl>
          ) : unavailable}
          <p className="small">{h.report ? (healthBad("skills_plugins") + healthBad("connectors") === 0 ? "Nessuna anomalia trovata." : `${healthBad("skills_plugins") + healthBad("connectors")} anomalie da guardare.`) : "Anomalie: in attesa del controllo."}</p>
          <button type="button" className="link" onClick={() => shell.go("installed")}>Vedi gli installati</button>
        </article>

        <article className="tile" data-testid="card-checks">
          <header className="card-head"><h3>Verifiche</h3></header>
          {d?.audit ? (
            <>
              <p className="small">Ultima verifica dei componenti: <strong>{when(d.audit.last_run?.finished_at ?? d.audit.last_run?.started_at)}</strong></p>
              <dl className="stats">
                <div><dt>Bloccati</dt><dd data-testid="count-blocked">{d.audit.by_outcome.blocked ?? 0}</dd></div>
                <div><dt>In contrasto</dt><dd>{d.audit.conflicts}</dd></div>
                <div><dt>Da verificare</dt><dd>{d.audit.not_audited + d.audit.stale}</dd></div>
              </dl>
            </>
          ) : unavailable}
          <button type="button" className="link" onClick={() => shell.go("checks")}>Apri Verifiche</button>
        </article>

        <article className="tile" data-testid="card-computers">
          <header className="card-head"><h3>Installazioni</h3></header>
          {d?.eco ? (
            d.eco.ecosystem ? (
              <>
                <p className="small">Ecosistema <strong>{d.eco.ecosystem.name}</strong>: {members.length} {members.length === 1 ? "computer collegato" : "computer collegati"}.</p>
                <p className="small">{d.eco.outbox > 0 ? `${d.eco.outbox} modifiche da inviare agli altri computer.` : `Sincronizzato. Ultimo allineamento: ${when(d.eco.ecosystem.last_pull_at)}.`}</p>
              </>
            ) : (
              <p className="small" data-testid="computers-alone">Solo questo computer{d.eco.device ? ` («${d.eco.device.name}»)` : ""}: nessun ecosistema condiviso.</p>
            )
          ) : unavailable}
          <button type="button" className="link" onClick={() => shell.go("computers")}>Computer collegati</button>
        </article>

        <article className="tile card-wide" data-testid="card-recent">
          <header className="card-head"><h3>Attività recenti</h3></header>
          {d?.recent ? (
            d.recent.items.length ? (
              <ul className="recent">
                {d.recent.items.map((e) => (
                  <li key={e.id}><span className={`dot dot-${e.outcome}`} aria-hidden="true" />{t.action[e.action] ?? e.action}<span className="muted small"> · {when(e.at)}</span></li>
                ))}
              </ul>
            ) : <p className="small muted">Ancora nessuna attività.</p>
          ) : unavailable}
          <button type="button" className="link" onClick={() => shell.go("audit")}>Apri il Registro attività</button>
        </article>

        {decide > 0 && (
          <article className="tile card-attention" data-testid="card-decide">
            <header className="card-head"><h3>Da decidere</h3></header>
            <ul className="small">
              {waitingApply.length > 0 && <li>{waitingApply.length === 1 ? "1 compito aspetta" : `${waitingApply.length} compiti aspettano`} «Applica». <button type="button" className="link" onClick={() => shell.go("tasks")}>Apri</button></li>}
              {stopped.length > 0 && <li>{stopped.length === 1 ? "1 controllo automatico è fermo" : `${stopped.length} controlli automatici sono fermi`} e aspetta la tua conferma. <button type="button" className="link" onClick={() => shell.go("automations")}>Apri</button></li>}
              {(d?.proposals?.length ?? 0) > 0 && <li>{d?.proposals?.length} note proposte da Claude Code per il Second Brain. <button type="button" className="link" onClick={() => shell.go("brain")}>Apri</button></li>}
            </ul>
          </article>
        )}
      </div>

      <h2>Azioni rapide</h2>
      <div className="quick">
        <button type="button" className="quick-action" onClick={() => h.start(false)} disabled={!!h.run}><Icon name="shield" /> Avvia una verifica</button>
        <button type="button" className="quick-action" onClick={() => shell.go("builder")}><Icon name="plus" /> Crea o importa un componente</button>
        <button type="button" className="quick-action" onClick={() => shell.go("installed")}><Icon name="layers" /> Consulta gli installati</button>
        <button type="button" className="quick-action" onClick={() => shell.go("brain")}><Icon name="brain" /> Apri il Second Brain</button>
      </div>

      {d?.app && (
        <p className="muted small foot">
          Plutonio {d.app.core_version} · {d.app.components} componenti nel catalogo · ultima copia di sicurezza: {when(d.app.last_backup_at)} · dati in <span className="path">{d.app.data_dir}</span>
        </p>
      )}
      {d?.app && d.app.warnings.length > 0 && (
        <ul className="warnings" aria-label="Avvisi">{d.app.warnings.map((w) => <li key={w}>{w}</li>)}</ul>
      )}
    </section>
  );
}
