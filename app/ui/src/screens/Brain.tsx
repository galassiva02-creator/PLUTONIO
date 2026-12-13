// Schermata «Second Brain» (Fase 7): documenti e conoscenza di un progetto, ricerca per parole e per significato,
// domande a Claude con le fonti controllate, collegamenti, lezioni e procedure, modello locale, esportazione.
// Tutto resta su questo computer; a Claude vanno solo i pezzi scelti per una domanda, con il consenso del progetto.
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
import { useLatest } from "../ops";
import { when } from "../it";
import type { Shell } from "../App";
import type { Project } from "../types";

type Tab = "search" | "ask" | "add" | "lessons" | "settings";
interface Hit {
  chunk_id: string; item_id: string; version_id: string; title: string; kind: string; version: number; section: string | null;
  line_start: number; line_end: number; snippet: string; epistemic_status: string; matched_by: string[]; shared: boolean;
}
interface SearchResult { results: Hit[]; semantic: { active: boolean; model: string | null; reason: string | null } }
interface Link { id: string; type: string; from: string; to: string; from_label: string; to_label: string; origin: string; confidence: number | null; verification_state: string; depth: number }
interface ItemRow { item_id: string; kind: string; title: string; epistemic_status: string; state: string; origin: string; updated_at: string; version: number | null; shared: boolean; lesson_stage: string | null }
interface Lesson { item_id: string; stage: string; incident_refs: string[]; single_case_confirmed: boolean; approved_by: string | null; approved_at: string | null }
interface ItemDetail {
  item: { item_id: string; kind: string; title: string; epistemic_status: string; state: string; origin: string; origin_ref: string | null; shared: boolean };
  versions: { version_id: string; version: number; created_at: string }[]; shares: { project_id: string; name: string }[]; lesson: Lesson | null; links: Link[];
}
interface Part { text: string; citations: string[]; supported: boolean }
interface Answer { question_id: string; parts: Part[]; rejected_citations: string[]; cost_usd: number }
interface Asked { answer: Answer; sources: Hit[] }
interface Job { running: boolean; action: string; result: unknown; error: { message: string } | null; progress_bytes: number }
interface Status {
  model: { state: string; model: string; license: string; download_bytes: number }; semantic_active: boolean; semantic_problem: string | null;
  can_download: boolean; claude_available: boolean; job: Job; project?: { consent: boolean; use_in_tasks: boolean; pending_vectors: number };
}
type Confirm = { title: string; text: string; ok: string; run: () => Promise<void> } | null;

const KIND: Record<string, string> = {
  document: "Documento", decision: "Decisione", sop: "Procedura", incident: "Problema capitato", lesson: "Lezione", note: "Nota", task_result: "Risultato di un compito",
};
const TRUTH: Record<string, string> = {
  verified_fact: "fatto controllato", source_claim: "lo dice la fonte", inference: "deduzione", hypothesis: "ipotesi da controllare",
  preference: "preferenza", approved_decision: "decisione approvata",
};
const STAGE: Record<string, string> = {
  proposed: "Proposta", repeatability_check: "Da confermare: è successo una volta sola", under_review: "Da controllare",
  approved: "Approvata", published: "Pubblicata", rejected: "Scartata",
};
const LINK: Record<string, string> = {
  mentions: "parla di", about: "riguarda", records: "registra", resolves: "risolve", learned_from: "imparata da", derived_from: "deriva da",
  supersedes: "sostituisce", relates_to: "collegata a",
};
const mb = (b: number) => `${Math.round(b / 1_000_000)} MB`;
const usd = (n: number) => `${n.toFixed(3).replace(".", ",")} $`;

export function Brain({ shell }: { shell: Shell }) {
  const latestSearch = useLatest();
  const { fail, say } = shell;
  const [projects, setProjects] = useState<Project[]>([]);
  const [pid, setPid] = useState("");
  const [tab, setTab] = useState<Tab>("search");
  const [status, setStatus] = useState<Status | null>(null);
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<SearchResult | null>(null);
  const [items, setItems] = useState<ItemRow[]>([]);
  const [kind, setKind] = useState("");
  const [detail, setDetail] = useState<ItemDetail | null>(null);
  const [more, setMore] = useState<Link[] | null>(null);
  const [original, setOriginal] = useState<{ title: string; version: number; text: string; lines?: [number, number] } | null>(null);
  const [question, setQuestion] = useState("");
  const [asked, setAsked] = useState<Asked | null>(null);
  const [history, setHistory] = useState<{ question_id: string; question: string; state: string; answer: Answer | null; created_at: string }[]>([]);
  const [noteName, setNoteName] = useState("");
  const [noteText, setNoteText] = useState("");
  const [paths, setPaths] = useState("");
  const [added, setAdded] = useState<{ added: { name: string; added: { outcome: string; version: number } }[]; refused: { name: string; reason: string }[] } | null>(null);
  const [lesson, setLesson] = useState({ kind: "lesson", title: "", text: "" });
  const [shareTo, setShareTo] = useState("");
  const [folder, setFolder] = useState("");
  const [confirm, setConfirm] = useState<Confirm>(null);
  const [job, setJob] = useState<Job | null>(null);
  const timer = useRef<number | null>(null);

  const project = projects.find((p) => p.id === pid);
  const loadStatus = useCallback((p: string) => call<Status>("brain_status", p ? { project_id: p } : {}).then((s) => {
    setStatus(s);
    if (s.job.running) setJob(s.job);
  }).catch(fail), [fail]);
  const loadItems = useCallback((p: string, k: string) => {
    if (p) call<{ items: ItemRow[] }>("brain_items", k ? { project_id: p, kind: k } : { project_id: p }).then((r) => setItems(r.items)).catch(fail);
  }, [fail]);
  const loadHistory = useCallback((p: string) => {
    if (p) call<{ questions: typeof history }>("brain_questions", { project_id: p }).then((r) => setHistory(r.questions)).catch(fail);
  }, [fail]);

  useEffect(() => {
    // Le fonti automatiche (decisioni, incidenti, risultati dei compiti) entrano a ogni apertura, senza doppioni.
    call("brain_sync").catch(() => {}).finally(() => {
      call<Project[]>("project_list").then((p) => {
        const ok = p.filter((x) => !x.archived_at);
        setProjects(ok);
        if (ok.length) setPid((cur) => cur || ok[0].id);
      }).catch(fail);
    });
  }, [fail]);
  useEffect(() => {
    setFound(null); setDetail(null); setOriginal(null); setAsked(null); setMore(null);
    loadStatus(pid); loadItems(pid, kind); loadHistory(pid);
  }, [pid, kind, loadStatus, loadItems, loadHistory]);

  useEffect(() => {
    if (!job?.running) return;
    timer.current = window.setInterval(async () => {
      try {
        const j = await call<Job>("brain_job");
        setJob(j);
        if (!j.running) {
          setJob(null);
          if (j.error) fail(j.error);
          else if (j.action === "ask") { setAsked(j.result as Asked); loadHistory(pid); }
          else if (j.action === "download") say("Modello scaricato e controllato: ora puoi cercare anche per significato.");
          else if (j.action === "index") say("Documenti preparati per la ricerca per significato.");
          loadStatus(pid);
        }
      } catch (e) {
        fail(e);
      }
    }, 400);
    return () => { if (timer.current) window.clearInterval(timer.current); };
  }, [job?.running, fail, say, loadStatus, loadHistory, pid]);

  async function search(e?: React.FormEvent) {
    e?.preventDefault();
    if (!query.trim()) return;
    // 1.8.0: solo l'ultima ricerca conta; una risposta più vecchia arrivata dopo non la sovrascrive.
    try { setFound(await latestSearch(call<SearchResult>("brain_search", { project_id: pid, query, limit: 10 }))); } catch (err) { fail(err); }
  }
  async function openItem(itemId: string) {
    setMore(null);
    try { setDetail(await call<ItemDetail>("brain_item", { project_id: pid, item_id: itemId })); } catch (e) { fail(e); }
  }
  async function openOriginal(title: string, version: number, versionId: string, lines?: [number, number]) {
    try {
      const r = await call<{ text: string }>("brain_open", { project_id: pid, version_id: versionId });
      setOriginal({ title, version, text: r.text, lines });
    } catch (e) { fail(e); }
  }
  async function verifyLink(id: string, ok: boolean) {
    try {
      await call("brain_link_verify", { project_id: pid, link_id: id, verified: ok });
      if (detail) openItem(detail.item.item_id);
    } catch (e) { fail(e); }
  }
  async function ask(e: React.FormEvent) {
    e.preventDefault();
    setAsked(null);
    try {
      await call("brain_ask", { project_id: pid, question });
      setJob({ running: true, action: "ask", result: null, error: null, progress_bytes: 0 });
    } catch (err) { fail(err); }
  }
  async function addNote(e: React.FormEvent) {
    e.preventDefault();
    try {
      const a = await call<{ version: number; outcome: string; held_for_secret: boolean }>("brain_add_text", { project_id: pid, name: noteName.trim(), text: noteText });
      say(a.outcome === "unchanged" ? "Nessun cambiamento: il documento era già uguale." : `«${noteName.trim()}» aggiunto (versione ${a.version}).${a.held_for_secret ? " Contiene qualcosa che sembra una password o una chiave: resta da controllare e nella ricerca quella parte è nascosta." : ""}`);
      setNoteName(""); setNoteText(""); loadItems(pid, kind); loadStatus(pid);
    } catch (err) { fail(err); }
  }
  async function choose(directory: boolean, set: (v: string) => void) {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked: unknown = await open({ directory, multiple: !directory, title: directory ? "Scegli una cartella" : "Scegli i documenti" });
      if (typeof picked === "string") set(picked);
      else if (Array.isArray(picked)) set(picked.map(String).join("\n"));
    } catch (e) { fail(e); }
  }
  async function addPaths(e: React.FormEvent) {
    e.preventDefault();
    const list = paths.split("\n").map((x) => x.trim()).filter(Boolean);
    try {
      setAdded(await call("brain_add_paths", { project_id: pid, paths: list }));
      setPaths(""); loadItems(pid, kind); loadStatus(pid);
    } catch (err) { fail(err); }
  }
  async function lessonAction(itemId: string, action: string, extra: Record<string, unknown> = {}) {
    try {
      const r = await call<{ passed?: boolean }>("brain_lesson_action", { project_id: pid, item_id: itemId, action, ...extra });
      if (action === "repeatability") say(r.passed ? "La lezione passa al controllo." : "È successo una volta sola: conferma che vale lo stesso, oppure aspetta che succeda di nuovo.");
      loadItems(pid, kind);
      if (detail?.item.item_id === itemId) openItem(itemId);
    } catch (e) { fail(e); }
  }
  async function propose(e: React.FormEvent) {
    e.preventDefault();
    try {
      await call("brain_lesson_propose", { project_id: pid, ...lesson });
      say("Proposta salvata. Diventa una regola solo se la approvi e la pubblichi.");
      setLesson({ kind: "lesson", title: "", text: "" }); loadItems(pid, kind);
    } catch (err) { fail(err); }
  }
  async function runConfirm() {
    const c = confirm;
    setConfirm(null);
    if (c) await c.run().catch(fail);
  }

  const lessons = items.filter((i) => i.kind === "lesson" || i.kind === "sop");
  const sources = asked ? new Map(asked.sources.map((s) => [s.chunk_id, s])) : new Map<string, Hit>();

  return (
    <section aria-labelledby="brain-title">
      <div className="bar">
        <h1 id="brain-title">Second Brain</h1>
        <label className="inline">Progetto{" "}
          <select aria-label="Progetto del Second Brain" value={pid} onChange={(e) => setPid(e.target.value)}>
            {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
        </label>
      </div>
      <p className="lead">Qui c'è ciò che sai su un progetto: documenti, decisioni, problemi capitati e lezioni imparate. Ogni risultato dice da dove viene. Un progetto non vede quello degli altri, a meno che non sia tu a condividerlo.</p>
      {!projects.length && <p className="empty">Crea prima un progetto: <button type="button" className="link" onClick={() => shell.go("projects")}>Nuovo progetto</button> (in «Impostazioni e dati › Progetti»).</p>}
      <ProposalsPanel shell={shell} />
      {job?.running && (
        <p className="working" data-testid="brain-working">
          {job.action === "ask" ? "Claude sta scrivendo la risposta…" : job.action === "download" ? `Sto scaricando il modello: ${mb(job.progress_bytes)} di ${mb(status?.model.download_bytes ?? 0)}…` : "Sto preparando i documenti per la ricerca…"}{" "}
          <button type="button" className="quiet" onClick={() => call("brain_cancel").catch(fail)}>Ferma</button>
        </p>
      )}
      {pid && (
        <>
          <div className="tabs" role="tablist">
            {([["search", "Cerca"], ["ask", "Fai una domanda"], ["add", "Aggiungi"], ["lessons", "Lezioni e procedure"], ["settings", "Impostazioni"]] as [Tab, string][]).map(([k, label]) => (
              <button key={k} type="button" role="tab" className="tab" aria-selected={tab === k} onClick={() => { setTab(k); loadStatus(pid); }}>{label}</button>
            ))}
          </div>

          {tab === "search" && (
            <div className="split">
              <div>
                <form className="inline" onSubmit={search}>
                  <label className="sr" htmlFor="brain-q">Cerca</label>
                  <input id="brain-q" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Scrivi parole o una frase: trova anche testi detti con altre parole" />
                  <button type="submit">Cerca</button>
                </form>
                {found && (
                  <div data-testid="brain-results">
                    <p className="small muted" data-testid="brain-semantic">
                      {found.semantic.active ? "Ho cercato per parole e per significato." : "Ho cercato solo per parole."} {found.semantic.reason ?? ""}
                    </p>
                    {!found.results.length && <p className="empty">Nessun risultato in questo progetto.</p>}
                    <ol className="findings">
                      {found.results.map((h) => (
                        <li key={h.chunk_id} className="finding">
                          <div className="finding-head">
                            <button type="button" className="row-link" onClick={() => openItem(h.item_id)}>{h.title}</button>
                            <span className="small muted">{KIND[h.kind] ?? h.kind} · versione {h.version}{h.section ? ` · ${h.section}` : ""} · righe {h.line_start}–{h.line_end} · {TRUTH[h.epistemic_status] ?? h.epistemic_status}{h.shared ? " · condivisa da un altro progetto" : ""}</span>
                          </div>
                          <p className="excerpt">{h.snippet}</p>
                          <p className="small">
                            <span className="muted">Trovato per {h.matched_by.map((m) => (m === "words" ? "parole" : "significato")).join(" e ")}.</span>{" "}
                            <button type="button" className="link" onClick={() => openOriginal(h.title, h.version, h.version_id, [h.line_start, h.line_end])}>Apri l'originale</button>
                          </p>
                        </li>
                      ))}
                    </ol>
                  </div>
                )}
                <h2>Tutte le voci</h2>
                <label className="inline">Tipo{" "}
                  <select aria-label="Tipo di voce" value={kind} onChange={(e) => setKind(e.target.value)}>
                    <option value="">Tutti</option>
                    {Object.entries(KIND).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
                  </select>
                </label>
                {!items.length && <p className="empty">Ancora niente. Aggiungi un documento oppure fai lavorare un compito: i risultati finiscono qui.</p>}
                <table className="ledger" data-testid="brain-items">
                  <tbody>
                    {items.map((i) => (
                      <tr key={i.item_id}>
                        <td><button type="button" className="row-link" onClick={() => openItem(i.item_id)}>{i.title}</button></td>
                        <td className="small">{KIND[i.kind] ?? i.kind}{i.version && i.version > 1 ? ` · v${i.version}` : ""}</td>
                        <td className="small muted">{TRUTH[i.epistemic_status]}</td>
                        <td className="small muted nowrap">{when(i.updated_at)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
              <aside aria-label="Voce scelta" data-testid="brain-detail">
                {original && (
                  <div className="card">
                    <h3>{original.title} — versione {original.version}</h3>
                    {original.lines && <p className="small muted">Il risultato è alle righe {original.lines[0]}–{original.lines[1]}.</p>}
                    <pre className="file-text" data-testid="brain-original">{original.text}</pre>
                    <button type="button" className="quiet" onClick={() => setOriginal(null)}>Chiudi</button>
                  </div>
                )}
                {detail && (
                  <div className="card">
                    <h3>{detail.item.title}</h3>
                    <p className="small muted">{KIND[detail.item.kind]} · {TRUTH[detail.item.epistemic_status]} · {detail.item.origin === "user" ? "aggiunta da te" : detail.item.origin === "model" ? "proposta da Claude" : "salvata da Plutonio"}{detail.item.origin_ref && detail.item.origin !== "user" ? ` (${detail.item.origin_ref})` : ""}</p>
                    <h3>Versioni</h3>
                    <ul>
                      {detail.versions.map((v) => (
                        <li key={v.version_id}>
                          <button type="button" className="link" onClick={() => openOriginal(detail.item.title, v.version, v.version_id)}>Versione {v.version}</button> <span className="small muted">{when(v.created_at)}</span>
                        </li>
                      ))}
                    </ul>
                    <h3>Collegata a</h3>
                    {!detail.links.length && <p className="small muted">Nessun collegamento.</p>}
                    <ul data-testid="brain-links">
                      {(more ?? detail.links).map((l) => (
                        <li key={l.id + l.depth}>
                          {l.depth === 2 ? "↳ " : ""}{LINK[l.type] ?? l.type} <span>{l.from === `item:${detail.item.item_id}` ? l.to_label : l.from_label}</span>{" "}
                          {l.origin === "inferred" && (
                            <span className="small">
                              (dedotto, fiducia {Math.round((l.confidence ?? 0) * 100)}%{l.verification_state === "verified" ? ", confermato" : ""}){" "}
                              {l.verification_state === "unverified" && <>
                                <button type="button" className="link" onClick={() => verifyLink(l.id, true)}>Conferma</button>{" "}
                                <button type="button" className="link" onClick={() => verifyLink(l.id, false)}>Rifiuta</button>
                              </>}
                            </span>
                          )}
                        </li>
                      ))}
                    </ul>
                    {!more && detail.links.length > 0 && (
                      <button type="button" className="quiet" onClick={() => call<{ links: Link[] }>("brain_graph", { project_id: pid, node: `item:${detail.item.item_id}`, depth: 2 }).then((r) => setMore(r.links)).catch(fail)}>Mostra anche i collegamenti indiretti</button>
                    )}
                    {!detail.item.shared && projects.length > 1 && (
                      <>
                        <h3>Condivisione</h3>
                        {detail.shares.map((s) => (
                          <p key={s.project_id} className="small">Condivisa con «{s.name}» <button type="button" className="link" onClick={() => call("brain_share", { project_id: pid, item_id: detail.item.item_id, to_project_id: s.project_id, share: false, confirmed: true }).then(() => openItem(detail.item.item_id)).catch(fail)}>Ritira</button></p>
                        ))}
                        <label className="inline">Condividi con{" "}
                          <select aria-label="Progetto con cui condividere" value={shareTo} onChange={(e) => setShareTo(e.target.value)}>
                            <option value="">—</option>
                            {projects.filter((p) => p.id !== pid).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
                          </select>
                        </label>{" "}
                        <button type="button" disabled={!shareTo} onClick={() => setConfirm({
                          title: "Condividere questa voce?", ok: "Conferma: condividi",
                          text: `Il progetto «${projects.find((p) => p.id === shareTo)?.name}» potrà trovarla nelle ricerche e nelle domande. Puoi ritirare la condivisione quando vuoi.`,
                          run: async () => { await call("brain_share", { project_id: pid, item_id: detail.item.item_id, to_project_id: shareTo, share: true, confirmed: true }); setShareTo(""); openItem(detail.item.item_id); },
                        })}>Condividi</button>
                      </>
                    )}
                  </div>
                )}
              </aside>
            </div>
          )}

          {tab === "ask" && (
            <div>
              {!status?.claude_available && <p className="notice notice-error">Claude Code non è disponibile su questo computer, quindi non puoi fare domande.</p>}
              {status?.project && !status.project.consent && (
                <p className="consent" data-testid="brain-consent">Per fare domande serve il consenso del progetto (lo stesso dei compiti dell'orchestratore), perché i pezzi di documento trovati vengono mandati a Claude. Il consenso si dà nella sezione «Compiti».</p>
              )}
              <form onSubmit={ask}>
                <label className="field">Domanda
                  <textarea value={question} onChange={(e) => setQuestion(e.target.value)} rows={3} maxLength={1000} placeholder="Per esempio: come si annulla un'installazione?" />
                </label>
                <button type="submit" disabled={!question.trim() || !!job?.running || !status?.project?.consent}>Chiedi</button>
              </form>
              <p className="small muted">Claude risponde usando solo i documenti di questo progetto. Plutonio controlla ogni fonte citata e segnala le frasi che non hanno una fonte.</p>
              {asked && (
                <div className="card" data-testid="brain-answer">
                  {asked.answer.parts.map((p, i) => (
                    <p key={i} className={p.supported ? "" : "unknown"}>
                      {p.text}{" "}
                      {p.citations.map((c, n) => {
                        const s = sources.get(c);
                        return s ? <button key={c} type="button" className="link" title={`${s.title}, righe ${s.line_start}–${s.line_end}`} onClick={() => { setTab("search"); openOriginal(s.title, s.version, s.version_id, [s.line_start, s.line_end]); }}>[{n + 1}: {s.title}]</button> : null;
                      })}
                      {!p.supported && <span className="small"> (nessuna fonte la conferma)</span>}
                    </p>
                  ))}
                  {asked.answer.rejected_citations.length > 0 && <p className="small">Fonti citate ma scartate perché non fanno parte del progetto: {asked.answer.rejected_citations.length}.</p>}
                  <p className="small muted">Consumo stimato: {usd(asked.answer.cost_usd)} del tuo abbonamento. Fonti mandate a Claude: {asked.sources.length}.</p>
                </div>
              )}
              <h2>Domande precedenti</h2>
              {!history.length && <p className="empty">Non hai ancora fatto domande.</p>}
              <ul>
                {history.map((q) => (
                  <li key={q.question_id}>{q.question} <span className="small muted">— {q.state === "answered" ? "con risposta" : q.state === "failed" ? "non riuscita" : q.state} · {when(q.created_at)}</span></li>
                ))}
              </ul>
            </div>
          )}

          {tab === "add" && (
            <div className="columns">
              <form onSubmit={addNote} className="card">
                <h2>Scrivi o incolla un documento</h2>
                <label className="field">Nome<input value={noteName} onChange={(e) => setNoteName(e.target.value)} placeholder="procedura-backup.md" /></label>
                <label className="field">Testo<textarea value={noteText} onChange={(e) => setNoteText(e.target.value)} rows={8} /></label>
                <p className="small muted">Se usi lo stesso nome con un testo diverso, nasce una versione nuova e quella vecchia resta.</p>
                <button type="submit" disabled={!noteName.trim() || !noteText.trim()}>Aggiungi</button>
              </form>
              <form onSubmit={addPaths} className="card">
                <h2>Aggiungi file o una cartella</h2>
                <p className="small muted">Solo file di testo (per esempio Markdown, testo semplice, HTML, JSON, CSV o codice), fino a 5 MB l'uno. I file con password o chiavi (come .env) vengono rifiutati. Plutonio conserva l'originale così com'è.</p>
                <label className="field">Percorsi, uno per riga<textarea value={paths} onChange={(e) => setPaths(e.target.value)} rows={4} /></label>
                <div className="row-actions">
                  <button type="button" className="quiet" onClick={() => choose(false, setPaths)}>Scegli i documenti…</button>
                  <button type="button" className="quiet" onClick={() => choose(true, setPaths)}>Scegli una cartella…</button>
                  <button type="submit" disabled={!paths.trim()}>Aggiungi</button>
                </div>
                {added && (
                  <div data-testid="brain-added">
                    <p>Aggiunti: {added.added.length}. Rifiutati: {added.refused.length}.</p>
                    <ul className="small">{added.refused.map((r) => <li key={r.name}>{r.name}: {r.reason}</li>)}</ul>
                  </div>
                )}
              </form>
            </div>
          )}

          {tab === "lessons" && (
            <div>
              <p className="lead">Una lezione o una procedura diventa una regola solo se la approvi e la pubblichi. Plutonio non lo fa mai da solo.</p>
              {!lessons.length && <p className="empty">Non ci sono ancora lezioni o procedure.</p>}
              <table className="ledger" data-testid="brain-lessons">
                <tbody>
                  {lessons.map((l) => (
                    <tr key={l.item_id}>
                      <td><button type="button" className="row-link" onClick={() => { setTab("search"); openItem(l.item_id); }}>{l.title}</button><span className="row-sub small muted">{KIND[l.kind]} · {l.origin === "model" ? "proposta da Claude" : "proposta da te"}</span></td>
                      <td className="small">{STAGE[l.lesson_stage ?? ""] ?? l.lesson_stage}</td>
                      <td className="row-actions">
                        {(l.lesson_stage === "proposed" || l.lesson_stage === "repeatability_check") && <>
                          <button type="button" className="quiet" onClick={() => lessonAction(l.item_id, "repeatability")}>È successo più di una volta?</button>
                          {l.lesson_stage === "repeatability_check" && <button type="button" className="quiet" onClick={() => lessonAction(l.item_id, "repeatability", { single_case_confirmed: true })}>Vale lo stesso</button>}
                        </>}
                        {l.lesson_stage === "under_review" && <button type="button" onClick={() => setConfirm({ title: "Approvare?", ok: "Conferma: approva", text: `«${l.title}» sarà approvata. Per usarla nei compiti dovrai anche pubblicarla.`, run: () => lessonAction(l.item_id, "approve", { confirmed: true }) })}>Approva</button>}
                        {l.lesson_stage === "approved" && <button type="button" onClick={() => setConfirm({ title: "Pubblicare?", ok: "Conferma: pubblica", text: `«${l.title}» sarà pubblicata. Se attivi l'uso nei compiti, Plutonio la passerà a Claude quando prepara il piano, come informazione e non come ordine.`, run: () => lessonAction(l.item_id, "publish", { confirmed: true }) })}>Pubblica</button>}
                        {l.lesson_stage !== "rejected" && l.lesson_stage !== "published" && <button type="button" className="quiet" onClick={() => lessonAction(l.item_id, "reject")}>Scarta</button>}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <form onSubmit={propose} className="card">
                <h2>Proponi una lezione o una procedura</h2>
                <label className="inline">Tipo{" "}
                  <select aria-label="Tipo della proposta" value={lesson.kind} onChange={(e) => setLesson({ ...lesson, kind: e.target.value })}>
                    <option value="lesson">Lezione</option><option value="sop">Procedura</option>
                  </select>
                </label>
                <label className="field">Titolo<input value={lesson.title} onChange={(e) => setLesson({ ...lesson, title: e.target.value })} /></label>
                <label className="field">Testo<textarea value={lesson.text} onChange={(e) => setLesson({ ...lesson, text: e.target.value })} rows={4} /></label>
                <button type="submit" disabled={!lesson.title.trim() || !lesson.text.trim()}>Proponi</button>
              </form>
            </div>
          )}

          {tab === "settings" && status && (
            <div className="columns">
              <div className="card" data-testid="brain-model">
                <h2>Ricerca per significato</h2>
                <p>Usa un modello che gira sul tuo computer ({status.model.model}, licenza {status.model.license}). Va scaricato una volta sola da Hugging Face ({mb(status.model.download_bytes)}); poi funziona anche senza Internet e i tuoi testi non escono dal computer.</p>
                <p><strong>{status.semantic_active ? "Attiva" : status.model.state === "ready" ? "Modello scaricato" : status.model.state === "downloading" ? "Download in corso" : status.model.state === "failed" ? "Download non riuscito" : "Modello non ancora scaricato"}</strong>{status.semantic_problem ? ` — ${status.semantic_problem}` : ""}</p>
                {status.project && status.semantic_active && status.project.pending_vectors > 0 && (
                  <p>{status.project.pending_vectors} pezzi di documento non ancora preparati per la ricerca per significato. <button type="button" className="quiet" onClick={() => call("brain_index").then(() => setJob({ running: true, action: "index", result: null, error: null, progress_bytes: 0 })).catch(fail)}>Preparali ora</button></p>
                )}
                {status.can_download && status.model.state !== "ready" && (
                  <button type="button" disabled={!!job?.running} onClick={() => setConfirm({
                    title: "Scaricare il modello?", ok: "Conferma: scarica",
                    text: `Plutonio scaricherà ${mb(status.model.download_bytes)} da Hugging Face e controllerà che ogni file sia quello giusto. Nessun tuo dato viene mandato fuori.`,
                    run: async () => { await call("brain_model_download", { confirmed: true }); setJob({ running: true, action: "download", result: null, error: null, progress_bytes: 0 }); },
                  })}>Scarica il modello</button>
                )}
              </div>
              <div className="card">
                <h2>Uso nei compiti</h2>
                <p>Se lo attivi, quando Plutonio prepara il piano di un compito in «{project?.name}» passa a Claude le lezioni e le procedure pubblicate, come informazioni e non come ordini. Il piano dice quali ha usato.</p>
                <label className="choice">
                  <input type="checkbox" data-testid="brain-use-in-tasks" checked={!!status.project?.use_in_tasks} onChange={(e) => {
                    const on = e.target.checked;
                    if (!on) { call("brain_settings_set", { project_id: pid, use_in_tasks: false, confirmed: true }).then(() => loadStatus(pid)).catch(fail); return; }
                    setConfirm({ title: "Usare le procedure nei compiti?", ok: "Conferma: attiva", text: "Le lezioni e le procedure pubblicate di questo progetto verranno mandate a Claude quando prepara il piano dei compiti.",
                      run: async () => { await call("brain_settings_set", { project_id: pid, use_in_tasks: true, confirmed: true }); loadStatus(pid); } });
                  }} /> Usa le lezioni e le procedure pubblicate nei compiti
                </label>
              </div>
              <div className="card">
                <h2>Esporta e riporta indietro</h2>
                <p className="small muted">«Esporta» crea nella cartella scelta una copia leggibile: i documenti originali, una scheda per ogni voce e i collegamenti. «Ripristina» riporta quella copia in Plutonio, controllando prima che nessun file sia stato cambiato.</p>
                <label className="field">Cartella<input value={folder} onChange={(e) => setFolder(e.target.value)} /></label>
                <div className="row-actions">
                  <button type="button" className="quiet" onClick={() => choose(true, setFolder)}>Scegli…</button>
                  <button type="button" disabled={!folder.trim()} onClick={() => call<{ folder: string; report: { items: number } }>("brain_export", { project_id: pid, folder: folder.trim() }).then((r) => say(`Esportate ${r.report.items} voci in ${r.folder}.`)).catch(fail)}>Esporta</button>
                  <button type="button" className="quiet" disabled={!folder.trim()} onClick={() => setConfirm({
                    title: "Ripristinare in questo progetto?", ok: "Conferma: ripristina",
                    text: `Le voci esportate verranno aggiunte a «${project?.name}». Lezioni e procedure andranno approvate di nuovo.`,
                    run: async () => { const r = await call<{ restored: number; already_present: number }>("brain_restore", { project_id: pid, folder: folder.trim(), confirmed: true }); say(`Ho riportato ${r.restored} voci (${r.already_present} c'erano già).`); loadItems(pid, kind); },
                  })}>Ripristina</button>
                </div>
              </div>
            </div>
          )}
        </>
      )}

      {confirm && (
        <div className="dialog-back">
          <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="brain-confirm-title">
            <h2 id="brain-confirm-title">{confirm.title}</h2>
            <p>{confirm.text}</p>
            <div className="dialog-actions">
              <button type="button" className="quiet" onClick={() => setConfirm(null)}>Annulla</button>
              <button type="button" onClick={runConfirm}>{confirm.ok}</button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

interface Proposal { id: string; project_id: string; project_name: string; title: string; body: string; created_at: string }

/** Note proposte da Claude Code con il connettore «plutonio-brain» (tappa 9.9): entrano solo col tuo sì. */
function ProposalsPanel({ shell }: { shell: Shell }) {
  const { fail, say } = shell;
  const [list, setList] = useState<Proposal[]>([]);
  const load = useCallback(() => {
    call<{ proposals: Proposal[] }>("brain_proposal_list", { state: "pending" }).then((r) => setList(r.proposals)).catch(fail);
  }, [fail]);
  useEffect(load, [load]);
  async function decide(p: Proposal, decision: "approve" | "reject") {
    try {
      await call("brain_proposal_decide", { id: p.id, decision });
      say(decision === "approve" ? `Nota «${p.title}» salvata nel Second Brain di «${p.project_name}».` : `Nota «${p.title}» scartata.`);
      load();
    } catch (e) {
      fail(e);
    }
  }
  if (!list.length) return null;
  return (
    <div data-testid="brain-proposals">
      <h2>Note proposte da Claude Code</h2>
      <p className="small">Mentre lavori in Claude Code, Claude può proporre una nota. Entra nel Second Brain solo se scegli «Salva».</p>
      <ul className="findings">
        {list.map((p) => (
          <li key={p.id} className="finding">
            <div className="finding-head"><strong>{p.title}</strong> <span className="small muted">{p.project_name} · {when(p.created_at)}</span></div>
            <p className="excerpt">{p.body}</p>
            <p>
              <button type="button" onClick={() => decide(p, "approve")}>Salva</button>{" "}
              <button type="button" className="quiet" onClick={() => decide(p, "reject")}>Scarta</button>
            </p>
          </li>
        ))}
      </ul>
    </div>
  );
}
