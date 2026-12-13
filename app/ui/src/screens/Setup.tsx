// Schermata «Quick Setup» (prima «Prepara tutto») (Fase 9, regola D-40): la configurazione standard in un solo gesto.
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { call } from "../api";
import { when } from "../it";
import type { Shell } from "../App";
import { HealthSummary, Icon, useHealth } from "./ui";
import { opStart, pageFail } from "../ops";

type LogItem = { expected_id: string; name: string; what: string; outcome: string; detail: string };
type Status = { phase: string; done: boolean; ok?: number; skipped?: number; waiting?: number; failed?: number; blocked?: number; log: LogItem[] };
type PlanItem = { id: string; name: string; readiness: string; reason: string; action: string; install_mode: string; warning?: string;
  level?: string; module?: string; rollout?: string; license?: string; license_use?: string; commit?: string; gate?: string };

const LEVEL: Record<string, string> = { STANDARD: "Base", AVANZATO: "Avanzato", SPECIALISTICO: "Su richiesta", ESCLUSO: "Escluso", RIFERIMENTO: "Riferimento" };

/** Livello, versione fissata e licenza di una voce, in sola lettura (blueprint 1.2.0 §6). */
function EntryFacts({ it }: { it: PlanItem }) {
  const full = it.commit && /^[0-9a-f]{40}$/.test(it.commit) ? it.commit : null;
  return (
    <span className="small" data-testid={`facts-${it.id}`}>
      {it.level && <span>{LEVEL[it.level] ?? it.level}{it.module ? ` · ${it.module}` : ""}</span>}
      <span className="row-sub">
        Versione: {full ? <code title={full}>{full.slice(0, 7)}</code> : "non fissata"}
        {" · "}Licenza: {it.license && it.license !== "unknown" ? it.license : "da verificare"}
        {it.license_use === "personal_only" ? " (solo uso personale)" : ""}
      </span>
      {it.rollout && it.gate === "rollout" && <span className="row-sub">Arriva con Plutonio {it.rollout}</span>}
      {it.gate === "module" && <span className="row-sub">Fa parte dei moduli Avanzati: si accende dalla scheda «Moduli»</span>}
    </span>
  );
}
type Plan = { items: PlanItem[] };
type Consent = { active: { id: string; granted_at: string } | null };
type Step = { step: string; outcome: string; reason: string; actions?: { action: string }[] };
const STEP_ACTION: Record<string, string> = { claude_login: "Accedi a Claude", install_claude_winget: "Installa Claude Code" };
type Report = { steps: Step[] };

const STEP: Record<string, string> = {
  ecosystem: "0. Ecosistema", computer: "1. Computer", claude_code: "2. Claude Code", second_brain: "3. Second Brain",
  orchestrator: "4. Orchestratore", components: "5. Componenti", final_check: "6. Controllo finale",
};
const STEP_OUTCOME: Record<string, string> = { ok: "A posto", todo: "Da fare", impossible: "Non possibile" };

const PHASE: Record<string, string> = {
  none: "Non è ancora partita.",
  start: "Preparo l'elenco di che cosa serve…",
  importing: "Prendo i componenti da GitHub, in sola lettura…",
  auditing: "Controllo i componenti (sicurezza, licenze, doppioni)…",
  approving: "Approvo i componenti previsti che hanno passato i controlli…",
  installing: "Installo in Claude Code…",
  done: "Finito.",
};

const READY: Record<string, string> = {
  pronto: "Pronto", da_importare: "Da prendere da GitHub", da_verificare: "Da controllare", da_installare: "Da installare",
  da_configurare: "Da controllare dopo l'installazione", solo_riferimento: "Solo da consultare", escluso: "Escluso da te",
};

/** Perché una voce non entra adesso (blueprint 1.2.0 §4): vince sullo stato calcolato. */
const GATE: Record<string, string> = { rollout: "In arrivo con una versione successiva", level: "Fuori dalla configurazione standard", s08: "Versione o licenza da fissare", module: "Nei moduli: si accende dalla scheda Moduli" };

const OUTCOME: Record<string, string> = { ok: "Fatto", skipped: "Già a posto", waiting: "In attesa", failed: "Non riuscito", blocked: "Bloccato dai controlli" };
const WHAT: Record<string, string> = { import: "Presa da GitHub", audit: "Controllo", approve: "Approvazione", install: "Installazione", connector: "Connettore", program: "Programma", manual: "A mano", routing: "Tabella" };

// 1.8.0 (FR-084): «Prepara tutto» avanza un passo alla volta (mai due richieste insieme) e continua anche se
// si cambia schermata; è un'operazione del gruppo Claude Code, con la sua notifica.
let prep: Status | null = null;
let looping = false;
let stopAsked = false;
const prepListeners = new Set<() => void>();
const setPrep = (s: Status | null) => { prep = s; prepListeners.forEach((l) => l()); };

async function prepareLoop(after: () => void) {
  if (looping) return;
  const op = opStart("prepare", "Prepara tutto", "claude");
  if (!op) return;
  looping = true;
  stopAsked = false;
  try {
    for (let i = 0; i < 20000; i++) {
      if (stopAsked) { op.cancel("Configurazione automatica fermata."); return; }
      const s = await call<Status>("setup_prepare_tick");
      setPrep(s);
      op.progress(PHASE[s.phase] ?? "Sto preparando…");
      if (s.done) {
        const text = `Configurazione finita: ${s.ok ?? 0} fatti, ${s.skipped ?? 0} già a posto, ${s.failed ?? 0} non riusciti.`;
        op.done(text);
        after();
        return;
      }
      await new Promise((r) => setTimeout(r, 400));
    }
  } catch (e) {
    if (stopAsked) op.cancel("Configurazione automatica fermata.");
    else { op.fail(e); pageFail(e); }
  } finally {
    looping = false;
  }
}

export function Setup({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [plan, setPlan] = useState<Plan | null>(null);
  const [consent, setConsent] = useState<Consent | null>(null);
  const status = useSyncExternalStore((l) => { prepListeners.add(l); return () => { prepListeners.delete(l); }; }, () => prep);
  const setStatus = setPrep;
  const [report, setReport] = useState<Report | null>(null);
  const [probeMissing, setProbeMissing] = useState<string | null>(null);

  const load = useCallback(() => {
    call<Plan>("align_plan").then(setPlan).catch(fail);
    call<Consent>("consent_status").then(setConsent).catch(fail);
    call<{ report: Report | null }>("setup_report").then((r) => setReport(r.report)).catch(fail);
    call<Status>("setup_prepare_status").then((s) => {
      setStatus(s.phase === "none" ? null : s);
      // Una preparazione rimasta a metà (per esempio dopo aver ricaricato la finestra) riprende da sola.
      if (s.phase !== "none" && !s.done && !looping && !stopAsked) prepareLoop(() => {});
    }).catch(fail);
  }, [fail, setStatus]);
  useEffect(load, [load]);

  async function prepareAll() {
    if (looping) return;
    try {
      const s = await call<Status>("setup_prepare_all");
      setStatus(s);
      setConsent(await call<Consent>("consent_status"));
      prepareLoop(load);
    } catch (e) {
      fail(e);
    }
  }

  async function checkComputer() {
    try {
      setReport(await call<Report>("setup_run"));
      setProbeMissing(null);
    } catch (e) {
      setProbeMissing((e as { message?: string })?.message ?? "Controllo non disponibile.");
    }
  }

  async function stepAction(action: string) {
    try {
      const r = await call<{ started: boolean; message: string }>("setup_action", { action });
      if (r.started) say(r.message);
      else fail(new Error(r.message));
    } catch (e) {
      fail(e);
    }
  }

  async function stop() {
    try {
      stopAsked = true;
      await call("consent_revoke");
      say("Configurazione automatica fermata. Quello che è già installato resta com'è.");
      load();
    } catch (e) {
      fail(e);
    }
  }

  async function exclude(item: PlanItem, excluded: boolean) {
    try {
      await call("align_exclude", { id: item.id, excluded });
      say(excluded ? `«${item.name}» non verrà installato. Se c'è già in Claude Code, resta: per toglierlo serve la tua conferma.` : `«${item.name}» torna tra i componenti previsti.`);
      load();
    } catch (e) {
      fail(e);
    }
  }

  const health = useHealth(shell, false);
  const configured = health.report?.areas.find((a) => a.id === "standard_package")?.status === "working";
  const running = looping || (status !== null && !status.done && status.phase !== "none");

  return (
    <section aria-labelledby="setup-title">
      <h1 id="setup-title">Quick Setup</h1>
      {configured && (
        <div data-testid="setup-done">
          <p className="lead">La configurazione è completa. Da qui puoi controllare l'installazione o ripararla, senza rifare la guida.</p>
          <HealthSummary h={health} compact />
        </div>
      )}
      <details className="guide" open={!configured} data-testid="setup-guide">
      <summary>{configured ? "Rivedi i passi della configurazione" : "Guida alla prima configurazione"}</summary>
      {!configured && (
        <ol className="stepper" aria-label="Passi">
          <li>Controlla il computer e Claude Code</li>
          <li>Premi «Prepara tutto»: Plutonio prende, verifica e installa il pacchetto standard</li>
          <li>Fai tu solo gli accessi ai tuoi account (per esempio Figma) in Claude Code</li>
        </ol>
      )}
      <p className="lead">
        Con un solo clic Plutonio prepara la configurazione standard: prende da GitHub i componenti previsti, li controlla, installa in
        Claude Code quelli che passano i controlli e salta quelli che ci sono già. Non ti chiede conferma a ogni passo.
      </p>
      <ul className="small" data-testid="setup-rule">
        <li>Ti chiede il permesso solo per aggiungere un componente <strong>nuovo</strong>, che non è tra quelli previsti, oppure per <strong>togliere</strong> qualcosa da Claude Code.</li>
        <li>Un componente bloccato dai controlli non si installa mai.</li>
        <li>Gli accessi ai tuoi account (per esempio Figma o ElevenLabs) li fai tu in Claude Code. Windows potrebbe chiederti un permesso per alcuni programmi.</li>
      </ul>

      <h2>Il tuo computer</h2>
      <div className="actions">
        <button type="button" className="quiet" data-testid="setup-check" onClick={checkComputer}>Controlla il computer</button>
      </div>
      {probeMissing && <p className="small muted" data-testid="setup-check-missing">{probeMissing}</p>}
      {report && (
        <table className="grid" data-testid="setup-steps">
          <thead><tr><th>Passo</th><th>Stato</th><th>Che cosa vuol dire</th></tr></thead>
          <tbody>
            {report.steps.map((st) => (
              <tr key={st.step}><td>{STEP[st.step] ?? st.step}</td><td>{STEP_OUTCOME[st.outcome] ?? st.outcome}</td><td className="small">{st.reason}
                {st.outcome !== "ok" && (st.actions ?? []).filter((a) => STEP_ACTION[a.action]).map((a) => (
                  <div key={a.action}><button type="button" className="quiet" data-testid={`setup-action-${a.action}`} onClick={() => stepAction(a.action)}>{STEP_ACTION[a.action]}</button></div>
                ))}</td></tr>
            ))}
          </tbody>
        </table>
      )}

      <h2>Configurazione standard</h2>
      <GithubTokenPanel shell={shell} />
      <div className="actions">
        <button type="button" data-testid="setup-prepare-all" onClick={prepareAll} disabled={running}>Prepara tutto</button>
        {consent?.active && <button type="button" className="quiet" data-testid="setup-stop" onClick={stop}>Ferma la configurazione automatica</button>}
      </div>
      {consent?.active && <p className="small muted" data-testid="setup-consent">Configurazione automatica attiva dal {when(consent.active.granted_at)}.</p>}

      {status && (
        <div data-testid="setup-progress">
          <p aria-live="polite"><strong>{PHASE[status.phase] ?? status.phase}</strong></p>
          {status.log.length > 0 && (
            <table className="grid">
              <thead><tr><th>Componente</th><th>Passo</th><th>Risultato</th><th>Dettagli</th></tr></thead>
              <tbody>
                {status.log.map((l, i) => (
                  <tr key={i}><td>{l.name}</td><td>{WHAT[l.what] ?? l.what}</td><td>{OUTCOME[l.outcome] ?? l.outcome}</td><td className="small">{l.detail}</td></tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      )}

      <OutsideBasePanel shell={shell} plan={plan} reload={load} />
      <ConnectorsPanel shell={shell} plan={plan} reload={load} />
      <ProgramsPanel shell={shell} plan={plan} reload={load} />

      <h2>Componenti previsti</h2>
      {plan && <PlanTable plan={plan} exclude={exclude} />}
      </details>
    </section>
  );
}

/** 1.8.0 (FR-083): l'elenco dei componenti previsti in ordine alfabetico, con ricerca e filtro per stato. */
function PlanTable({ plan, exclude }: { plan: Plan; exclude: (it: PlanItem, excluded: boolean) => void }) {
  const [text, setText] = useState("");
  const [ready, setReady] = useState("");
  const q = text.trim().toLowerCase();
  const states = [...new Set(plan.items.map((it) => it.readiness))];
  const items = plan.items
    .filter((it) => (!ready || it.readiness === ready) && (!q || `${it.name} ${it.id} ${it.reason}`.toLowerCase().includes(q)))
    .sort((a, b) => a.name.localeCompare(b.name, "it", { sensitivity: "base" }));
  return (
    <>
      <div className="list-tools">
        <label className="search-field">
          <span className="sr">Cerca tra i componenti previsti</span>
          <Icon name="search" size={16} />
          <input type="search" placeholder={`Cerca tra ${plan.items.length} componenti`} value={text} onChange={(e) => setText(e.target.value)} data-testid="setup-plan-search" />
        </label>
        <select value={ready} onChange={(e) => setReady(e.target.value)} aria-label="Filtra per stato" data-testid="setup-plan-filter" style={{ width: "auto" }}>
          <option value="">Tutti gli stati</option>
          {states.map((st) => <option key={st} value={st}>{READY[st] ?? st}</option>)}
        </select>
        <span className="muted small" data-testid="setup-plan-count">{items.length === plan.items.length ? `${items.length} componenti` : `${items.length} su ${plan.items.length}`}</span>
      </div>
      {items.length === 0 ? <p className="empty">Nessun componente corrisponde alla ricerca.</p> : (
        <table className="grid" data-testid="setup-plan">
          <thead><tr><th>Nome</th><th>Livello e versione</th><th>Su questo computer</th><th>Perché</th><th></th></tr></thead>
          <tbody>
            {items.map((it) => (
              <tr key={it.id} data-testid={`setup-item-${it.id}`}>
                <td>{it.name}{it.warning && <span className="row-sub">Attenzione: {it.warning}</span>}</td>
                <td><EntryFacts it={it} /></td>
                <td>{(it.gate && GATE[it.gate]) ?? READY[it.readiness] ?? it.readiness}</td>
                <td className="small">{it.reason}</td>
                <td>
                  {it.readiness === "escluso"
                    ? <button type="button" className="quiet" onClick={() => exclude(it, false)}>Rimetti tra i previsti</button>
                    : it.readiness !== "solo_riferimento" && <button type="button" className="quiet" onClick={() => exclude(it, true)}>Non installarlo</button>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}

type Connector = { name: string; expected_id: string | null; url: string; owned: boolean; state: string; status: string; checked_at: string | null };
const CONN_STATUS: Record<string, string> = { connected: "Collegato", needs_auth: "Manca il tuo accesso", failed: "Non si collega", unknown: "Non controllato" };
const CONN_STATE: Record<string, string> = { added: "Aggiunto da Plutonio", present: "C'era già", conflict: "C'era già, con un altro indirizzo", failed: "Non aggiunto", removed: "Tolto" };

/** Connettori remoti (tappa 9.6): stato, indirizzo da dare (n8n), controllo e rimozione con conferma (D-40 B). */
function ConnectorsPanel({ shell, plan, reload }: { shell: Shell; plan: Plan | null; reload: () => void }) {
  const { fail, say } = shell;
  const [list, setList] = useState<Connector[]>([]);
  const [urls, setUrls] = useState<Record<string, string>>({});
  const [asking, setAsking] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => {
    call<{ connectors: Connector[] }>("install_connector_list").then((r) => setList(r.connectors)).catch(fail);
  }, [fail]);
  useEffect(load, [load, plan]);
  const needUrl = (plan?.items ?? []).filter((it) => it.action === "connector_url");

  async function saveUrl(it: PlanItem) {
    try {
      await call("install_connector_url", { expected_id: it.id, url: (urls[it.id] ?? "").trim() });
      say(`Indirizzo salvato. «${it.name}» si aggiunge con «Prepara tutto».`);
      reload();
    } catch (e) {
      fail(e);
    }
  }
  async function act(c: Connector, what: "check" | "remove") {
    setBusy(true);
    try {
      if (what === "check") {
        const r = await call<{ status: string; exists: boolean }>("install_connector_check", { name: c.name });
        say(r.exists ? `«${c.name}»: ${CONN_STATUS[r.status] ?? r.status}.` : `«${c.name}» non c'è più in Claude Code.`);
      } else {
        await call("install_connector_remove", { name: c.name, confirmed: true });
        say(`«${c.name}» tolto da Claude Code.`);
        setAsking(null);
      }
      load();
      reload();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  if (list.length === 0 && needUrl.length === 0) return null;
  return (
    <div data-testid="setup-connectors">
      <h2>Connettori</h2>
      <p className="small muted">I connettori collegano Claude Code ai tuoi servizi. Plutonio li aggiunge; l'accesso al tuo account lo fai tu: in Claude Code scrivi /mcp e scegli il connettore.</p>
      {needUrl.map((it) => (
        <div key={it.id} className="actions">
          <label>
            Indirizzo di {it.name}
            <input type="url" placeholder="https://…" value={urls[it.id] ?? ""} onChange={(e) => setUrls({ ...urls, [it.id]: e.target.value })} />
          </label>
          <button type="button" className="quiet" onClick={() => saveUrl(it)} disabled={!(urls[it.id] ?? "").startsWith("https://")}>Salva l'indirizzo</button>
        </div>
      ))}
      {list.length > 0 && (
        <table className="grid">
          <thead><tr><th>Connettore</th><th>Situazione</th><th>Collegamento</th><th></th></tr></thead>
          <tbody>
            {list.map((c) => (
              <tr key={c.name} data-testid={`connector-${c.name}`}>
                <td>{c.name}<span className="row-sub">{c.url}</span></td>
                <td>{CONN_STATE[c.state] ?? c.state}</td>
                <td>{c.state === "removed" ? "—" : CONN_STATUS[c.status] ?? c.status}</td>
                <td>
                  {c.state !== "removed" && c.state !== "failed" && (
                    asking === c.name ? (
                      <span>
                        <span className="row-sub">Togli «{c.name}» da Claude Code? Claude non potrà più usare questo servizio finché non lo aggiungi di nuovo. {c.owned ? "" : "Non l'ha aggiunto Plutonio."}</span>
                        <button type="button" className="danger" onClick={() => act(c, "remove")} disabled={busy}>Sì, toglilo</button>{" "}
                        <button type="button" className="quiet" onClick={() => setAsking(null)}>Annulla</button>
                      </span>
                    ) : (
                      <>
                        <button type="button" className="quiet" onClick={() => act(c, "check")} disabled={busy}>Controlla</button>{" "}
                        <button type="button" className="quiet" onClick={() => setAsking(c.name)}>Togli da Claude Code</button>
                      </>
                    )
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}

type Program = { expected_id: string; name: string | null; channel: string; package: string; version: string; owned: boolean; state: string; detail: string | null };
const PROG_STATE: Record<string, string> = { installed: "Installato da Plutonio", present: "C'era già", failed: "Non riuscito", removed: "Disinstallato" };
const CHANNEL: Record<string, string> = { winget: "WinGet", npm_global: "npm", uv_tool: "uv" };

/** Programmi esterni (tappa 9.7): stato e disinstallazione con conferma (D-40 B). */
function ProgramsPanel({ shell, plan, reload }: { shell: Shell; plan: Plan | null; reload: () => void }) {
  const { fail, say } = shell;
  const [list, setList] = useState<Program[]>([]);
  const [asking, setAsking] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => {
    call<{ programs: Program[] }>("install_program_list").then((r) => setList(r.programs)).catch(fail);
  }, [fail]);
  useEffect(load, [load, plan]);

  async function uninstall(p: Program) {
    setBusy(true);
    try {
      await call("install_program_uninstall", { expected_id: p.expected_id, confirmed: true });
      say(`«${p.name ?? p.package}» disinstallato. «Prepara tutto» non lo rimette: per riaverlo, «Rimetti tra i previsti».`);
      setAsking(null);
      load();
      reload();
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  if (list.length === 0) return null;
  return (
    <div data-testid="setup-programs">
      <h2>Programmi</h2>
      <table className="grid">
        <thead><tr><th>Programma</th><th>Situazione</th><th>Versione</th><th></th></tr></thead>
        <tbody>
          {list.map((p) => (
            <tr key={p.expected_id}>
              <td>{p.name ?? p.package}<span className="row-sub">{CHANNEL[p.channel] ?? p.channel}: {p.package}</span></td>
              <td>{PROG_STATE[p.state] ?? p.state}{p.detail && <span className="row-sub">{p.detail}</span>}</td>
              <td>{p.version}</td>
              <td>
                {p.state === "installed" && p.owned && (asking === p.expected_id ? (
                  <span>
                    <span className="row-sub">Disinstallare «{p.name ?? p.package}»? Le skill che lo usano non funzioneranno finché non lo reinstalli.</span>
                    <button type="button" className="danger" onClick={() => uninstall(p)} disabled={busy}>Sì, disinstalla</button>{" "}
                    <button type="button" className="quiet" onClick={() => setAsking(null)}>Annulla</button>
                  </span>
                ) : (
                  <button type="button" className="quiet" onClick={() => setAsking(p.expected_id)}>Disinstalla</button>
                ))}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

type Outside = { installation_id: string; plugin: string; version: string; scope: string; source: string | null; why?: string; duplicate?: boolean };

/** Plugin che «Prepara tutto» ha installato ma che non sono nella base (per esempio un marketplace intero):
 *  si tolgono da Claude Code solo con il sì della persona, tutti insieme (D-40 B). */
function OutsideBasePanel({ shell, plan, reload }: { shell: Shell; plan: Plan | null; reload: () => void }) {
  const { fail, say } = shell;
  const [list, setList] = useState<Outside[]>([]);
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const load = useCallback(() => {
    call<{ items: Outside[] }>("install_outside_base").then((r) => setList(r.items)).catch(fail);
  }, [fail]);
  useEffect(load, [load, plan]);

  async function removeAll() {
    let done = 0;
    const left: string[] = [];
    for (const it of list) {
      setBusy(it.plugin);
      try {
        const p = await call<{ installation_id: string; plan_hash: string }>("install_prepare", { action: "remove", installation_id: it.installation_id });
        const r = await call<{ installation: { state: string } }>("install_run", { installation_id: p.installation_id, confirmed_plan_hash: p.plan_hash });
        if (r.installation.state === "removed") done += 1;
        else left.push(it.plugin);
      } catch {
        left.push(it.plugin);
      }
    }
    setBusy(null);
    setAsking(false);
    say(left.length === 0 ? `Tolti da Claude Code ${done} plugin fuori dalla base.` : `Tolti ${done} plugin; non riuscito per: ${left.join(", ")}.`);
    load();
    reload();
  }

  if (list.length === 0) return null;
  return (
    <div data-testid="setup-outside-base">
      <h2>Da togliere: fuori dalla base o doppioni</h2>
      <p className="small">Questi {list.length} plugin sono stati installati in Claude Code da «Prepara tutto», ma non servono:
        o non fanno parte della base, o in Claude Code c'era già lo stesso plugin, preso da un altro elenco. Se li togli, i doppioni restano
        nella versione che avevi già; gli altri puoi sempre rimetterli uno per uno dal catalogo. Le copie di sicurezza delle impostazioni restano.</p>
      <ul className="small">{list.map((it) => <li key={it.installation_id}><b>{it.plugin}</b>: {it.why ?? "non fa parte della base."}</li>)}</ul>
      {asking ? (
        <div className="actions">
          <span className="row-sub">{busy ? `Tolgo «${busy}»…` : `Togliere questi ${list.length} plugin da Claude Code?`}</span>
          <button type="button" className="danger" data-testid="outside-base-confirm" onClick={removeAll} disabled={busy !== null}>Sì, toglili</button>{" "}
          <button type="button" className="quiet" onClick={() => setAsking(false)} disabled={busy !== null}>Annulla</button>
        </div>
      ) : (
        <div className="actions">
          <button type="button" className="quiet" data-testid="outside-base-remove" onClick={() => setAsking(true)}>Togli questi plugin da Claude Code</button>
        </div>
      )}
    </div>
  );
}

/** Token GitHub di sola lettura (D-41): senza, GitHub concede 60 richieste l'ora e la base non si prende in un colpo solo. */
function GithubTokenPanel({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [saved, setSaved] = useState<boolean | null>(null);
  const [token, setToken] = useState("");
  const load = useCallback(() => {
    call<{ saved: boolean }>("setup_github_token_status").then((r) => setSaved(r.saved)).catch(fail);
  }, [fail]);
  useEffect(load, [load]);
  async function save() {
    try {
      await call("setup_github_token_save", { token: token.trim() });
      setToken("");
      say("Token salvato e protetto su questo computer.");
      load();
    } catch (e) {
      fail(e);
    }
  }
  async function remove() {
    try {
      await call("setup_github_token_remove");
      say("Token tolto: Plutonio torna a usare GitHub senza account.");
      load();
    } catch (e) {
      fail(e);
    }
  }
  if (saved === null) return null;
  return (
    <div data-testid="github-token">
      {saved ? (
        <p className="small">Accesso a GitHub in sola lettura: attivo.{" "}
          <button type="button" className="quiet" onClick={remove}>Togli il token</button></p>
      ) : (
        <>
          <p className="small">Senza account GitHub concede 60 richieste l'ora: la base ne chiede di più. Crea un token di sola lettura su
            github.com (Impostazioni → Developer settings → Fine-grained tokens → Generate new token; in «Repository access» scegli
            «Public repositories», senza altri permessi) e incollalo qui. Resta protetto su questo computer e serve solo a leggere.</p>
          <div className="actions">
            <label>Token GitHub <input type="password" autoComplete="off" value={token} onChange={(e) => setToken(e.target.value)} placeholder="github_pat_…" /></label>
            <button type="button" className="quiet" onClick={save} disabled={!token.trim().startsWith("github_pat_")}>Salva il token</button>
          </div>
        </>
      )}
    </div>
  );
}
