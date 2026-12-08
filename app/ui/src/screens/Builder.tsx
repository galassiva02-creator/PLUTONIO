// Builder (blueprint della Fase 4, §5): conversazione, riepilogo, pacchetto generato.
// Le azioni che chiamano Claude Code partono in sottofondo: la schermata le segue con builder_job.
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { label, t, when } from "../it";
import type {
  AppError, BuilderJob, BuilderRuntime, BuilderSessionDetail, BuilderSessionSummary, BuilderSettings,
  GeneratedPackage, PackageFileEntry,
} from "../types";
import type { Shell } from "../App";
import { InstallFlow } from "./InstallFlow";

const STEP: Record<string, string> = {
  start: "Claude sta leggendo la tua richiesta…",
  answer: "Claude sta leggendo la tua risposta…",
  plan: "Plutonio cerca nel catalogo e Claude prepara il piano…",
  generate: "Claude scrive le istruzioni, poi Plutonio costruisce il pacchetto e lo controlla…",
};

export function Builder({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [runtime, setRuntime] = useState<BuilderRuntime | null>(null);
  const [settings, setSettings] = useState<BuilderSettings | null>(null);
  const [sessions, setSessions] = useState<BuilderSessionSummary[]>([]);
  const [sessionId, setSessionId] = useState<string | null>(null);
  const [detail, setDetail] = useState<BuilderSessionDetail | null>(null);
  const [job, setJob] = useState<BuilderJob | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [request, setRequest] = useState("");
  const [reply, setReply] = useState("");
  const polling = useRef<number | null>(null);

  const loadList = useCallback(() => {
    call<{ items: BuilderSessionSummary[] }>("builder_session_list", { limit: 30 }).then((r) => setSessions(r.items)).catch(fail);
  }, [fail]);
  const loadDetail = useCallback(async (id: string) => {
    try {
      setDetail(await call<BuilderSessionDetail>("builder_session_get", { session_id: id }));
    } catch (e) {
      fail(e);
    }
  }, [fail]);

  useEffect(() => {
    call<BuilderRuntime>("builder_runtime").then(setRuntime).catch(fail);
    call<BuilderSettings>("builder_settings_get").then(setSettings).catch(fail);
    call<BuilderJob>("builder_job").then((j) => { if (j.running) setJob(j); }).catch(fail);
    loadList();
  }, [fail, loadList]);

  useEffect(() => { if (sessionId) loadDetail(sessionId); else setDetail(null); }, [sessionId, loadDetail]);

  // Segue il lavoro in corso; quando finisce, aggiorna la conversazione.
  const finished = useCallback(async (j: BuilderJob) => {
    const sid = (j.result?.session_id as string | undefined) ?? j.session_id ?? sessionId;
    if (sid) {
      setSessionId(sid);
      await loadDetail(sid);
    }
    loadList();
    if (j.error) {
      setProblem(j.error.message);
      return;
    }
    // Specifica pronta: si passa da soli al piano (ricerca nel catalogo, poi Claude).
    if (j.result?.kind === "spec_ready" && sid) await run("builder_plan", { session_id: sid });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sessionId, loadDetail, loadList]);

  useEffect(() => {
    if (!job?.running) return;
    polling.current = window.setInterval(async () => {
      try {
        const j = await call<BuilderJob>("builder_job");
        if (!j.running) {
          window.clearInterval(polling.current ?? undefined);
          setJob(null);
          await finished(j);
        }
      } catch (e) {
        fail(e);
      }
    }, 400);
    return () => window.clearInterval(polling.current ?? undefined);
  }, [job?.running, finished, fail]);

  async function run(command: string, args: Record<string, unknown>) {
    setProblem(null);
    try {
      const r = await call<{ started: string }>(command, args);
      setJob({ running: true, action: r.started, session_id: (args.session_id as string) ?? null, result: null, error: null });
    } catch (e) {
      setProblem((e as AppError).message ?? "Non è riuscito.");
    }
  }

  async function giveConsent() {
    try {
      setSettings(await call<BuilderSettings>("builder_settings_set", { consent: true }));
      say("Consenso salvato. Puoi ritirarlo quando vuoi da «Impostazioni e dati».");
    } catch (e) {
      fail(e);
    }
  }

  function newSession() {
    setSessionId(null);
    setDetail(null);
    setProblem(null);
    setRequest("");
  }

  async function start(e: React.FormEvent) {
    e.preventDefault();
    if (!request.trim()) return;
    setSessionId(null);
    await run("builder_start", { request: request.trim() });
  }

  async function answer(text: string | null) {
    if (!detail) return;
    const args = text === null ? { session_id: detail.session.id, choose_for_me: true } : { session_id: detail.session.id, text };
    setReply("");
    await run("builder_answer", args);
  }

  async function build() {
    if (!detail?.plan) return;
    try {
      await call("builder_confirm", { session_id: detail.session.id, plan_id: detail.plan.id });
      await run("builder_generate", { session_id: detail.session.id, plan_id: detail.plan.id });
    } catch (e) {
      setProblem((e as AppError).message ?? "Non è riuscito.");
    }
  }

  async function stop() {
    try {
      await call("builder_cancel");
    } catch (e) {
      fail(e);
    }
  }

  const busy = !!job?.running;
  const ready = runtime?.ready && settings?.consent;
  const openTurn = detail?.turns.find((x) => x.answer === null);
  const status = detail?.session.status;

  return (
    <section aria-labelledby="builder-title" className="builder">
      <div className="bar">
        <h1 id="builder-title">Crea un plugin</h1>
        <div className="bar-actions">
          <button type="button" className="quiet" onClick={newSession} disabled={busy}>Nuova conversazione</button>
        </div>
      </div>
      <p className="lead">Descrivi con parole tue che cosa ti serve. Claude ti farà al massimo cinque domande, una alla volta. Le scelte tecniche le fa Plutonio, e alla fine te le mostra nel riepilogo.</p>

      {runtime && !runtime.ready && (
        <div className="verdict verdict-bad" role="alert" data-testid="runtime-problem">
          {runtime.message}
          <span className="block small">Per lavorare usa il Claude Code già installato sul tuo computer, con il tuo abbonamento.</span>
        </div>
      )}
      {runtime?.ready && settings && !settings.consent && (
        <div className="consent" data-testid="consent">
          <h2>Prima di cominciare</h2>
          <p>Per costruire un plugin, Plutonio manda a Claude (tramite Claude Code) la tua richiesta, le tue risposte e il nome e la descrizione dei componenti del catalogo che potrebbero servire. Prima dell'invio nasconde password e chiavi. I file del catalogo non vengono mandati.</p>
          <button type="button" onClick={giveConsent}>Va bene, usa Claude Code</button>
        </div>
      )}

      <div className="builder-layout">
        <aside className="builder-history" aria-label="Conversazioni">
          <h2 className="section-title">Conversazioni</h2>
          {sessions.length === 0 && <p className="muted small">Non ce ne sono ancora.</p>}
          <ul className="files">
            {sessions.map((s) => (
              <li key={s.id}>
                <button type="button" className="link" aria-current={s.id === sessionId ? "true" : undefined} onClick={() => { setProblem(null); setSessionId(s.id); }} disabled={busy}>
                  {s.request.slice(0, 60)}{s.request.length > 60 ? "…" : ""}
                </button>
                <span className="row-sub">{label(t.builderStatus, s.status)} · {when(s.created_at)}</span>
              </li>
            ))}
          </ul>
        </aside>

        <div className="builder-main">
          {!detail && !busy && (
            <form className="import-form" onSubmit={start}>
              <label className="field">
                <span>Che cosa vuoi che faccia Claude?</span>
                <textarea rows={4} value={request} onChange={(e) => setRequest(e.target.value)} maxLength={4000} data-testid="builder-request"
                  placeholder="Per esempio: voglio che Claude controlli i miei progetti e mi dica che cosa migliorare, dal punto più importante." />
              </label>
              <div><button type="submit" disabled={!ready || !request.trim()}>Comincia</button></div>
            </form>
          )}

          {detail && (
            <ol className="conversation" aria-label="Conversazione">
              <li className="say say-you"><span className="who">Tu</span>{detail.session.request}</li>
              {detail.turns.filter((x) => x.answered_by !== "default").map((x) => (
                <li key={x.seq} className="turn">
                  <div className="say say-claude">
                    <span className="who">Domanda {x.seq}</span>
                    {x.question.text}
                    <span className="block small muted">Perché te lo chiedo: {x.question.why}</span>
                  </div>
                  {x.answer !== null && (
                    <div className="say say-you">
                      <span className="who">Tu</span>
                      {x.answered_by === "user_said_choose" ? <>Non lo so, scegli tu. <span className="muted">Scelta: {x.answer}</span></> : x.answer}
                    </div>
                  )}
                </li>
              ))}
            </ol>
          )}

          {busy && (
            <div className="working" role="status" data-testid="builder-working">
              <span>{STEP[job?.action ?? ""] ?? "Sto lavorando…"}</span>
              <button type="button" className="quiet" onClick={stop}>Ferma</button>
            </div>
          )}
          {problem && !(detail && (status === "failed" || status === "cancelled")) && <p className="verdict verdict-bad" role="alert" data-testid="builder-problem">{problem}</p>}

          {detail && !busy && openTurn && status === "asking" && (
            <div className="answer" data-testid="builder-question">
              {openTurn.question.options.length > 0 && (
                <div className="answer-options">
                  {openTurn.question.options.map((o) => (
                    <button key={o.label} type="button" className="option" onClick={() => answer(o.label)} title={o.meaning}>
                      <strong>{o.label}</strong><span className="small">{o.meaning}</span>
                    </button>
                  ))}
                </div>
              )}
              <form className="inline" onSubmit={(e) => { e.preventDefault(); if (reply.trim()) answer(reply.trim()); }}>
                <input value={reply} onChange={(e) => setReply(e.target.value)} maxLength={2000} placeholder="Oppure scrivi la tua risposta" aria-label="La tua risposta" />
                <button type="submit" disabled={!reply.trim()}>Rispondi</button>
              </form>
              <button type="button" className="quiet" onClick={() => answer(null)}>Non lo so, scegli tu</button>
            </div>
          )}

          {detail && !busy && status === "spec_ready" && !detail.plan && (
            <div className="bar"><button type="button" onClick={() => run("builder_plan", { session_id: detail.session.id })}>Prepara il piano</button></div>
          )}

          {detail?.spec && detail.plan && <Summary detail={detail} busy={busy} onBuild={build} />}
          {detail?.package && <PackageView pkg={detail.package} shell={shell} onChange={() => sessionId && loadDetail(sessionId)} />}

          {detail && !busy && (status === "failed" || status === "cancelled") && (
            <p className="verdict verdict-bad" data-testid="builder-ended">
              {status === "cancelled" ? "Hai fermato questa conversazione." : detail.session.error?.message ?? "La conversazione si è interrotta per un errore."}
              <span className="block small">La conversazione resta salvata. Se vuoi, cominciane una nuova.</span>
            </p>
          )}
          {detail && (
            <p className="muted small">
              Chiamate a Claude: {detail.model_calls}
              {detail.cost_usd_estimate !== null && <> · Costo stimato da Claude Code: {detail.cost_usd_estimate.toFixed(3).replace(".", ",")} $ (con l'abbonamento è solo un'indicazione, non lo paghi a parte)</>}
              {" "}· Modello: {detail.session.model}
            </p>
          )}
        </div>
      </div>
    </section>
  );
}

function Summary({ detail, busy, onBuild }: { detail: BuilderSessionDetail; busy: boolean; onBuild: () => void }) {
  const spec = detail.spec!.spec;
  const plan = detail.plan!.plan;
  const confirmed = !!detail.plan!.confirmed_at;
  return (
    <div className="summary" data-testid="builder-summary">
      <h2>Riepilogo: {spec.title}</h2>
      <p>{spec.goal}</p>
      <p className="muted">{t.buildMode[plan.mode]}. {plan.rationale}</p>
      <div className="columns">
        <div>
          <h3>Che cosa verrà creato</h3>
          {plan.generate.length === 0 && <p className="muted small">Nessuna parte nuova.</p>}
          <ul className="tally">
            {plan.generate.map((g) => <li key={g.name}><strong>{label(t.type, g.kind)} {g.name}</strong><span className="row-sub">{g.purpose}</span></li>)}
          </ul>
          <h3>Componenti riusati dal catalogo</h3>
          {plan.reuse.length === 0 && <p className="muted small">Nessuno: nel catalogo non c'era nulla di adatto che tu avessi approvato.</p>}
          <ul className="tally">
            {plan.reuse.map((r) => (
              <li key={r.version_id}>
                <strong>{r.name}</strong> <span className="verdict-mark">{t.decision[r.decision]}</span>
                <span className="row-sub">{r.role} · licenza {r.license}</span>
                {r.limits?.map((l) => <span key={l} className="row-sub">Limite: {l}</span>)}
              </li>
            ))}
          </ul>
          {plan.excluded.length > 0 && <p className="muted small">{plan.excluded.length} componenti del catalogo lasciati fuori (perché non approvati, bloccati, senza licenza, in contrasto con altri o di un tipo che non si può riusare).</p>}
        </div>
        <div>
          <h3>Come si comporterà</h3>
          <ul className="evidence">{spec.behavior.map((b) => <li key={b}>{b}</li>)}</ul>
          {spec.must_not && spec.must_not.length > 0 && <><h3>Che cosa non deve fare</h3><ul className="evidence">{spec.must_not.map((b) => <li key={b}>{b}</li>)}</ul></>}
          <h3>Scelte fatte al posto tuo</h3>
          {spec.assumptions.length === 0 && <p className="muted small">Nessuna.</p>}
          <ul className="evidence">{spec.assumptions.map((a) => <li key={a.topic + a.choice}><strong>{a.topic.replace(/[?:.]+$/, "")}:</strong> {a.choice} <span className="muted">({a.reason})</span></li>)}</ul>
          <h3>Limiti</h3>
          <ul className="evidence">{plan.limits.map((l) => <li key={l}>{l}</li>)}</ul>
        </div>
      </div>
      {!confirmed && (
        <div className="bar">
          <p className="muted small">«Costruisci» crea solo dei file in una cartella di Plutonio. Nel tuo Claude Code non viene installato nulla.</p>
          <button type="button" onClick={onBuild} disabled={busy} data-testid="builder-build">Costruisci</button>
        </div>
      )}
    </div>
  );
}

function PackageView({ pkg, shell, onChange }: { pkg: GeneratedPackage; shell: Shell; onChange: () => void }) {
  const [open, setOpen] = useState<{ path: string; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [folder, setFolder] = useState("");
  const [installing, setInstalling] = useState(false);
  const v = pkg.verify;
  const tauri = !!window.__TAURI_INTERNALS__;

  async function show(f: PackageFileEntry) {
    try {
      const r = await call<{ path: string; text: string }>("builder_package_file", { package_id: pkg.id, path: f.path });
      setOpen(r);
    } catch (e) {
      shell.fail(e);
    }
  }
  async function save() {
    setBusy(true);
    try {
      await call("builder_package_save", { package_id: pkg.id });
      shell.say("Salvato nel catalogo come «creato da Plutonio». Ora va approvato: trovi la verifica e la decisione nella sua scheda.");
      onChange();
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  }
  async function exportTo(parent: string) {
    setBusy(true);
    try {
      const r = await call<{ destination: string }>("builder_package_export", { package_id: pkg.id, parent_dir: parent });
      shell.say(`Esportato in ${r.destination}.`);
    } catch (e) {
      shell.fail(e);
    } finally {
      setBusy(false);
    }
  }
  async function chooseAndExport() {
    try {
      const { open: pick } = await import("@tauri-apps/plugin-dialog");
      const picked = await pick({ directory: true, multiple: false, title: "Scegli dove creare la cartella del plugin" });
      if (typeof picked === "string") await exportTo(picked);
    } catch (e) {
      shell.fail(e);
    }
  }

  const checks: { name: string; status: string; note?: string }[] = [
    { name: "Regole di Plutonio per i plugin creati", status: "ok", note: v.notes.length ? v.notes.join(" ") : undefined },
    { name: "Password, chiavi e dati personali", status: v.sensitive_data_in.length ? "failed" : "ok", note: v.sensitive_data_in.length ? `Trovati in: ${v.sensitive_data_in.join(", ")}` : undefined },
    {
      name: "Verifica come per gli altri componenti",
      status: v.audit.components.some((c) => c.outcome === "blocked") ? "failed" : v.audit.components.every((c) => c.outcome === "compatible") && v.audit.findings.length === 0 ? "ok" : "limits",
      note: v.audit.components.filter((c) => c.outcome !== "compatible").map((c) => `${c.name}: ${label(t.verdict, c.outcome)}`).join("; ") || undefined,
    },
    { name: "Controllo ufficiale di Claude Code", status: v.validate.status, note: v.validate.errors.map((e) => e.message).join(" ") || undefined },
    { name: "Installazione di prova in un Claude Code separato", status: v.trial_install.status, note: v.trial_install.errors.map((e) => e.message).join(" ") || undefined },
  ];

  return (
    <div className="package" data-testid="builder-package">
      <h2>Pacchetto generato: {pkg.plugin_name}</h2>
      <p className={`verdict ${pkg.verify_status === "failed" ? "verdict-bad" : "verdict-ok"}`} data-testid="package-status">
        <strong>{t.verifyStatus[pkg.verify_status]}</strong>
        <span className="block small">{t.verifyStatusHelp[pkg.verify_status]}</span>
      </p>
      <ul className="tally checks-list">
        {checks.map((c) => (
          <li key={c.name}>
            <span className={`verdict-mark check-${c.status}`}>{t.checkStatus[c.status] ?? c.status}</span> {c.name}
            {c.note && <span className="row-sub">{c.note}</span>}
          </li>
        ))}
      </ul>
      <p className="muted small">Questi controlli guardano com'è fatto il pacchetto: non provano che Claude usi bene le istruzioni durante una conversazione.</p>

      <h3>File ({pkg.files.length})</h3>
      <ul className="files">
        {pkg.files.map((f) => (
          <li key={f.path}>
            <button type="button" className="link path" onClick={() => show(f)}>{f.path}</button>
            <span className="row-sub">{t.provenance[f.provenance]}</span>
          </li>
        ))}
      </ul>
      {open && (
        <div className="card-foot">
          <div className="bar"><strong className="path">{open.path}</strong><button type="button" className="quiet" onClick={() => setOpen(null)}>Chiudi</button></div>
          <pre className="file-text" data-testid="package-file-text">{open.text}</pre>
        </div>
      )}

      {pkg.verify_status !== "failed" && (
        <div className="bar package-actions">
          {pkg.version_id
            ? (
              <>
                <p className="muted">È nel catalogo. Quando lo avrai approvato dalla sua scheda, potrai installarlo.</p>
                <button type="button" onClick={() => setInstalling(true)} disabled={busy} data-testid="package-install">Installa in Claude Code…</button>
              </>
            )
            : <button type="button" onClick={save} disabled={busy}>Salva nel catalogo</button>}
          {tauri
            ? <button type="button" className="quiet" onClick={chooseAndExport} disabled={busy}>Esporta in una cartella…</button>
            : (
              <form className="inline" onSubmit={(e) => { e.preventDefault(); if (folder.trim()) exportTo(folder.trim()); }}>
                <input value={folder} onChange={(e) => setFolder(e.target.value)} placeholder="Cartella in cui creare il plugin" aria-label="Cartella di destinazione" />
                <button type="submit" className="quiet" disabled={busy || !folder.trim()}>Esporta</button>
              </form>
            )}
        </div>
      )}
      {installing && <InstallFlow shell={shell} request={{ action: "install", name: pkg.plugin_name, package_id: pkg.id }} onClose={() => setInstalling(false)} />}
    </div>
  );
}
