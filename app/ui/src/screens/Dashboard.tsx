// Panoramica 1.8.0 (FR-081): sintetica, solo dati veri. In alto l'indicatore dello stato generale (aree che
// funzionano su quelle controllate), sotto otto schede con il dato vero o «non disponibile», in fondo la fascia
// «Da fare» e le attività recenti. Le liste lunghe stanno nella sezione Claude Code.
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { call } from "../api";
import { t, when } from "../it";
import type { AppStatus, AuditPage, InstallList, Automation } from "../types";
import type { Shell, Screen } from "../App";
import { Icon, StatusBadge, useHealth, STATUS_TEXT, type HealthArea, type HealthStatus, type IconName } from "./ui";
import { useLatest, useOps } from "../ops";

type SetupReport = { report: { all_ok: boolean } | null; new_pc: boolean };
type Eco = { device: { name: string } | null; ecosystem: { name: string; last_pull_at: string | null } | null; members: { state: string; is_self: boolean }[]; outbox: number; problems: unknown[] };
type Connector = { name: string; state: string; status: string };
type TaskRun = { run_id: string; state: string; changes_state: string; request: string | null; created_at?: string };
type BaseStatus = { active: "updated" | "embedded"; entries: number; created_at: string | null; from_ecosystem: { changes: number } | null };

interface Data {
  app?: AppStatus;
  setup?: SetupReport;
  installs?: InstallList;
  connectors?: Connector[];
  eco?: Eco;
  recent?: AuditPage;
  tasks?: TaskRun[];
  automations?: Automation[];
  proposals?: unknown[];
  cleanup?: number;
  base?: BaseStatus;
}

/** Una chiamata che non riesce lascia la scheda «non disponibile», senza fermare le altre. */
function grab<T>(p: Promise<T>): Promise<T | undefined> {
  return p.catch(() => undefined);
}

const fmt = (v: number) => String(v).replace(/\B(?=(\d{3})+(?!\d))/g, ".");

export function Dashboard({ shell }: { shell: Shell }) {
  const h = useHealth(shell, true);
  const latest = useLatest();
  const { diag } = useOps();
  const [d, setD] = useState<Data | null>(null);

  const load = useCallback(async () => {
    const all = Promise.all([
      grab(call<AppStatus>("app_status")),
      grab(call<SetupReport>("setup_report")),
      grab(call<InstallList>("install_list")),
      grab(call<{ connectors: Connector[] }>("install_connector_list").then((r) => r.connectors.filter((c) => c.state !== "removed"))),
      grab(call<Eco>("ecosystem_status")),
      grab(call<AuditPage>("audit_list", { limit: 6, offset: 0 })),
      grab(call<{ runs: TaskRun[] }>("task_list", { limit: 20 }).then((r) => r.runs)),
      grab(call<{ automations: Automation[] }>("automation_list").then((r) => r.automations)),
      grab(call<{ proposals: unknown[] }>("brain_proposal_list", { state: "pending" }).then((r) => r.proposals)),
      grab(call<{ total: number }>("setup_cleanup_preview", { count_only: true }).then((r) => r.total)),
      grab(call<BaseStatus>("setup_base_status")),
    ]);
    // Solo l'ultima lettura conta: una risposta lenta non sovrascrive dati più nuovi (FR-086).
    const [app, setup, installs, connectors, eco, recent, tasks, automations, proposals, cleanup, base] = await latest(all);
    setD({ app, setup, installs, connectors, eco, recent, tasks, automations, proposals, cleanup, base });
  }, [latest]);
  useEffect(() => { load(); }, [load, h.report?.checked_at]);

  const report = h.report;
  const area = (id: string) => report?.areas.find((a) => a.id === id);
  const pkg = area("standard_package");
  const firstRun = d?.setup?.new_pc || !d?.setup?.report || (pkg ? pkg.status !== "working" : false);
  const installed = d?.installs?.installed ?? [];
  const plugins = d?.installs?.inventory?.data?.plugins;
  const skillsOn = report?.space?.rows.skills.value;
  const waitingApply = (d?.tasks ?? []).filter((r) => r.changes_state === "changes_ready");
  const stopped = (d?.automations ?? []).filter((a) => a.state === "needs_approval");
  const members = (d?.eco?.members ?? []).filter((m) => m.state === "accepted");
  const recentErrors = useMemo(() => diag.filter((x) => x.state === "failed" || x.state === "error").length, [diag]);
  const areas = report?.areas ?? [];
  const working = areas.filter((a) => a.status === "working").length;

  const todo: { id: string; icon: IconName; title: string; text: string; action: string; to?: Screen; onClick?: () => void; testId?: string }[] = [];
  if (d && firstRun) todo.push({ id: "setup", icon: "rocket", title: "Completa la configurazione", text: "Quick Setup collega Claude Code e installa da solo il pacchetto standard: Second Brain, orchestratore, skill, plugin e connettori già approvati.", action: "Apri Quick Setup", to: "setup", testId: "setup-callout" });
  if ((d?.cleanup ?? 0) > 0) todo.push({ id: "cleanup", icon: "wrench", title: d?.cleanup === 1 ? "C'è 1 voce da pulire" : `Ci sono ${d?.cleanup} voci da pulire`, text: "Resti di versioni precedenti che non servono più. Prima vedi l'elenco; niente si cancella e si può rimettere tutto com'era.", action: "Apri la Pulizia", to: "cleanup", testId: "cleanup-callout" });
  if (waitingApply.length) todo.push({ id: "apply", icon: "flow", title: waitingApply.length === 1 ? "1 compito aspetta «Applica»" : `${waitingApply.length} compiti aspettano «Applica»`, text: "L'orchestratore ha preparato delle modifiche: guardale prima di applicarle al progetto.", action: "Apri i Compiti", to: "tasks", testId: "card-decide" });
  if (stopped.length) todo.push({ id: "auto", icon: "bolt", title: stopped.length === 1 ? "1 controllo automatico è fermo" : `${stopped.length} controlli automatici sono fermi`, text: "Aspettano la tua conferma per ripartire.", action: "Apri i Controlli automatici", to: "automations" });
  if ((d?.proposals?.length ?? 0) > 0) todo.push({ id: "brain", icon: "brain", title: `${d?.proposals?.length} note proposte per il Second Brain`, text: "Claude Code ha proposto delle note: tienile o scartale.", action: "Apri il Second Brain", to: "brain" });
  const needYou = areas.flatMap((a) => a.problems.filter((p) => !p.auto_fix)).length;
  if (needYou) todo.push({ id: "you", icon: "alert", title: needYou === 1 ? "1 problema richiede te" : `${needYou} problemi richiedono te`, text: "Plutonio non può sistemarli da solo: in Verifiche trovi che cosa fare, passo per passo.", action: "Apri Verifiche", to: "checks" });

  return (
    <section aria-labelledby="home-title" className="dashboard">
      <Hero h={h} working={working} total={areas.length} />

      <div className="tiles" data-testid="health-rows">
        <AreaTile a={area("claude_code")} icon="monitor" title="Claude Code" to="setup" shell={shell}
          word={area("claude_code") ? (area("claude_code")?.levels.connected ? "Collegato" : area("claude_code")?.levels.installed === false ? "Non installato" : "Non collegato") : undefined} />
        <AreaTile a={area("orchestrator")} icon="flow" title="Orchestratore" to="tasks" shell={shell}
          value={d?.tasks ? fmt(d.tasks.length) : undefined} unit={d?.tasks ? (d.tasks.length === 1 ? "compito recente" : "compiti recenti") : undefined} />
        <AreaTile a={area("second_brain")} icon="brain" title="Second Brain" to="brain" shell={shell}
          value={d?.proposals ? fmt(d.proposals.length) : undefined} unit="note da decidere" />
        <AreaTile a={area("skills_plugins")} icon="box" title="Plugin" to="installed" shell={shell} testId="card-components"
          value={plugins ? fmt(plugins.length) : d?.installs ? fmt(installed.length) : undefined} unit={plugins ? "in Claude Code" : "da Plutonio"}
          extra={d?.installs ? <span className="tile-sub"><span data-testid="count-plugins">{installed.length}</span> installati da Plutonio</span> : null} />
        <Tile icon="spark" title="Skill" to="space" shell={shell} testId="tile-skills"
          status={report?.space ? ({ green: "working", yellow: "warning", red: "broken" } as const)[report.space.status] : undefined}
          value={skillsOn != null ? fmt(skillsOn) : undefined} unit="accese"
          summary={report?.space ? (report.space.status === "green" ? "L'elenco delle skill entra tutto nello spazio di Claude." : "L'elenco delle skill è troppo pieno: alcune descrizioni non arrivano a Claude.") : "Il conteggio arriva con il controllo dello stato."} />
        <AreaTile a={area("connectors")} icon="plug" title="Connettori" to="setup" shell={shell}
          value={d?.connectors ? fmt(d.connectors.length) : undefined} unit="registrati"
          extra={d?.connectors ? <span className="sr" data-testid="count-connectors">{d.connectors.length}</span> : null} />
        <AreaTile a={pkg} icon="cloud" title="Aggiornamenti" to="base" shell={shell} testId="tile-updates"
          value={d?.app ? d.app.core_version : undefined} unit="versione"
          extra={<span className="tile-sub" data-testid="updates-line">
            {d?.base ? (d.base.active === "updated" ? `Base aggiornata (${d.base.entries} voci)` : `Base interna (${d.base.entries} voci)`) : "Base: non disponibile"}
            {d?.base?.from_ecosystem ? ` · ${d.base.from_ecosystem.changes} novità dagli altri computer` : ""}
            {d?.eco ? (d.eco.ecosystem ? ` · ${members.length} ${members.length === 1 ? "computer" : "computer collegati"}` : " · solo questo computer") : ""}
          </span>} />
        <Tile icon="warning" title="Errori" to="diagnostics" shell={shell} testId="tile-errors"
          status={!report ? undefined : report.problems + recentErrors === 0 ? "working" : report.problems > 0 ? (report.status === "broken" ? "broken" : "warning") : "warning"}
          value={report ? fmt(report.problems) : undefined} unit={report?.problems === 1 ? "problema aperto" : "problemi aperti"}
          summary={`${report ? (report.auto_fixable ? `${report.auto_fixable} li sistema «Ripara». ` : "") : ""}${recentErrors ? `${recentErrors} ${recentErrors === 1 ? "errore" : "errori"} da quando hai aperto Plutonio: vedi la Diagnostica.` : "Nessun errore da quando hai aperto Plutonio."}`} />
      </div>

      <div className="band">
        <div className="band-col">
          <header className="band-head"><h2>Da fare</h2><span className="band-count">{todo.length}</span></header>
          {todo.length === 0 ? (
            <p className="band-empty" data-testid="todo-empty">Niente da fare: Plutonio non ha bisogno di te.</p>
          ) : (
            <ul className="todo">
              {todo.map((x) => (
                <li key={x.id} className="todo-item" data-testid={x.testId}>
                  <span className="ring ring-dark" aria-hidden="true"><Icon name={x.icon} size={16} /></span>
                  <div><strong>{x.title}</strong><p className="small">{x.text}</p></div>
                  <button type="button" className="ghost" onClick={() => (x.onClick ? x.onClick() : x.to && shell.go(x.to))}>{x.action}</button>
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="band-col" data-testid="card-recent">
          <header className="band-head"><h2>Attività recenti</h2><button type="button" className="round round-dark" onClick={() => shell.go("audit")} aria-label="Apri il Registro attività" title="Apri il Registro attività"><Icon name="up" size={15} /></button></header>
          {d?.recent ? (
            d.recent.items.length ? (
              <ul className="recent">
                {d.recent.items.map((e) => (
                  <li key={e.id}><span className={`dot dot-${e.outcome}`} aria-hidden="true" /><span className="recent-what">{t.action[e.action] ?? e.action}</span><span className="recent-when">{when(e.at)}</span></li>
                ))}
              </ul>
            ) : <p className="band-empty">Ancora nessuna attività.</p>
          ) : <p className="band-empty">Non disponibile.</p>}
        </div>
      </div>

      <div className="quick" aria-label="Azioni rapide">
        <button type="button" className="quick-action" onClick={() => shell.go("builder")}><Icon name="plus" /> Crea o importa un componente</button>
        <button type="button" className="quick-action" onClick={() => shell.go("installed")}><Icon name="layers" /> Consulta gli installati</button>
        <button type="button" className="quick-action" onClick={() => shell.go("brain")}><Icon name="brain" /> Apri il Second Brain</button>
        <button type="button" className="quick-action" onClick={() => shell.go("computers")}><Icon name="monitor" /> Computer collegati</button>
      </div>

      {d?.app && (
        <p className="muted small foot">
          Plutonio {d.app.core_version} · {d.app.components} componenti nel catalogo · ultima copia di sicurezza: {when(d.app.last_backup_at)} · dati in <span className="path">{d.app.data_dir}</span>
          <br />I tuoi dati restano su questo computer. Plutonio installa da solo ciò che è previsto e ti chiede il permesso solo per aggiungere qualcosa di nuovo o per togliere qualcosa.
        </p>
      )}
      {d?.app && d.app.warnings.length > 0 && (
        <ul className="warnings" aria-label="Avvisi">{d.app.warnings.map((w) => <li key={w}>{w}</li>)}</ul>
      )}
    </section>
  );
}

/** Indicatore grande: aree funzionanti su quelle controllate, con l'arco, la frase del controllo e le azioni. */
function Hero({ h, working, total }: { h: ReturnType<typeof useHealth>; working: number; total: number }) {
  const { report, run, start, repair, repairing } = h;
  const status: HealthStatus = report?.status ?? "unchecked";
  const ratio = total ? working / total : 0;
  // Mezzo cerchio: la parte piena è proporzionale alle aree che funzionano.
  const a = Math.PI * (1 + ratio);
  return (
    <div className={`hero hero-${status}`} data-testid="health-summary">
      <div className="hero-text">
        <h1 id="home-title">Panoramica</h1>
        <div className="hero-score">
          <span className="score" data-testid="health-score">{report ? working : "—"}</span>
          <span className="score-unit">{report ? `su ${total}` : ""}<br />{report ? (total === 1 ? "area funziona" : "aree funzionano") : "non ancora controllato"}</span>
        </div>
        <StatusBadge status={status} testId="health-overall" />
        <p className="hero-title" data-testid="health-sentence">
          {report ? report.summary : run ? "Sto controllando che tutto funzioni…" : "PLUTONIO non è ancora stato controllato."}
        </p>
        <p className="muted small" data-testid="health-when">
          {report ? `Ultimo controllo: ${when(report.checked_at)}${report.full ? " (verifica completa)" : " (controllo rapido, senza costi)"}` : "Nessun controllo fatto finora."}
        </p>
        {run && (
          <p className="small hero-progress" aria-live="polite" data-testid="health-progress">
            <progress max={run.steps} value={run.step} /> {run.phase}
          </p>
        )}
        {repairing && <p className="small hero-progress" aria-live="polite" data-testid="health-repairing"><span className="spinner" aria-hidden="true" /> {repairing}</p>}
      </div>
      <div className="hero-side">
        <svg className="gauge" viewBox="0 0 180 112" role="img" aria-label={report ? `${working} aree su ${total} funzionano` : "Stato non controllato"}>
          <path d="M 20 100 A 70 70 0 0 1 160 100" className="gauge-track" pathLength={100} />
          {ratio > 0 && <path d="M 20 100 A 70 70 0 0 1 160 100" className={`gauge-fill gauge-${status}`} pathLength={100} strokeDasharray={`${ratio * 100} 100`} />}
          <line x1="90" y1="100" x2={90 + 54 * Math.cos(a)} y2={100 + 54 * Math.sin(a)} className="gauge-needle" />
          <circle cx="90" cy="100" r="4.5" className="gauge-hub" />
        </svg>
        <div className="hero-actions">
          <button type="button" onClick={() => start(true)} disabled={(!!run && run.full) || !!repairing} data-testid="health-full">
            <Icon name="refresh" size={16} /> Verifica completa
          </button>
          {report && report.auto_fixable > 0 && (
            <button type="button" className="quiet" onClick={repair} disabled={!!run || !!repairing} data-testid="health-repair">
              <Icon name="wrench" size={16} /> Ripara ({report.auto_fixable})
            </button>
          )}
          <span className="muted small">La verifica completa fa anche una piccola prova pratica con Claude Code e usa un po' del tuo abbonamento.</span>
        </div>
      </div>
    </div>
  );
}

function Tile({ icon, title, to, shell, status, value, unit, word, summary, extra, testId, children }: {
  icon: IconName; title: string; to: Screen; shell: Shell; status?: HealthStatus; value?: string; unit?: string; word?: string; summary?: string; extra?: ReactNode; testId?: string; children?: ReactNode;
}) {
  const st: HealthStatus = status ?? "unchecked";
  return (
    <article className={`tile metric metric-${st}`} data-testid={testId}>
      <header className="metric-head">
        <span className="ring" aria-hidden="true"><Icon name={icon} size={17} /></span>
        <button type="button" className="round round-dark" onClick={() => shell.go(to)} aria-label={`Apri ${title}`} title={`Apri ${title}`}><Icon name="up" size={15} /></button>
      </header>
      <h3>{title}</h3>
      <div className="metric-value">
        {word ? <span className="word">{word}</span> : value != null ? <><span className="big">{value}</span>{unit && <span className="unit">{unit}</span>}</> : <span className="muted small">non disponibile</span>}
      </div>
      <div className="metric-foot">
        <span className={`badge badge-${st}`}>{STATUS_TEXT[st]}</span>
      </div>
      {summary && <p className="card-summary small">{summary}</p>}
      {extra}
      {children}
    </article>
  );
}

/** Scheda di un'area del controllo reale: stesso stato e stessa frase del core (testid `health-<area>`). */
function AreaTile({ a, ...rest }: { a: HealthArea | undefined } & Omit<Parameters<typeof Tile>[0], "status" | "summary" | "testId" | "children"> & { testId?: string }) {
  return (
    <div className="tile-wrap" data-testid={a ? `health-${a.id}` : undefined}>
      <Tile {...rest} status={a?.status} summary={a ? a.summary : "In attesa del controllo dello stato."}>
        {a && a.problems.length > 0 && (
          <details className="tile-problems">
            <summary>{a.problems.length === 1 ? "1 cosa da sistemare" : `${a.problems.length} cose da sistemare`}</summary>
            <ul className="problems">
              {a.problems.map((p, i) => (
                <li key={i} data-testid="health-problem">
                  <strong>{p.what}</strong>
                  {p.why && <span className="row-sub">{p.why}</span>}
                  <span className={`fix ${p.auto_fix ? "fix-auto" : "fix-you"}`}>{p.auto_fix ? "Plutonio può sistemarlo da solo con «Ripara»." : `Serve te: ${p.needs_you ?? "guarda i dettagli."}`}</span>
                </li>
              ))}
            </ul>
          </details>
        )}
      </Tile>
    </div>
  );
}
