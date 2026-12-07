// Schermata «Second Brain» (Fase 7): documenti e conoscenza di un progetto, ricerca per parole e per significato,
// domande a Claude con le fonti controllate, collegamenti, lezioni e procedure, modello locale, esportazione.
// Tutto resta su questo computer; a Claude vanno solo i pezzi scelti per una domanda, con il consenso del progetto.
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "../api";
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
  document: "Documento", decision: "Decisione", sop: "Procedura", incident: "Incidente", lesson: "Lezione", note: "Nota", task_result: "Risultato di un compito",
};
const TRUTH: Record<string, string> = {
  verified_fact: "fatto verificato", source_claim: "dice la fonte", inference: "deduzione", hypothesis: "ipotesi da verificare",
  preference: "preferenza", approved_decision: "decisione approvata",
};
const STAGE: Record<string, string> = {
  proposed: "Proposta", repeatability_check: "Da confermare: è successo una volta sola", under_review: "In revisione",
  approved: "Approvata", published: "Pubblicata", rejected: "Scartata",
};
const LINK: Record<string, string> = {
  mentions: "parla di", about: "riguarda", records: "registra", resolves: "risolve", learned_from: "imparata da", derived_from: "deriva da",
  supersedes: "sostituisce", relates_to: "collegata a",
};
const mb = (b: number) => `${Math.round(b / 1_000_000)} MB`;
const usd = (n: number) => `${n.toFixed(3).replace(".", ",")} $`;

export function Brain({ shell }: { shell: Shell }) {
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
          else if (j.action === "download") say("Modello scaricato e controllato: la ricerca per significato è attiva.");
          else if (j.action === "index") say("Vettori calcolati.");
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
    try { setFound(await call<SearchResult>("brain_search", { project_id: pid, query, limit: 10 })); } catch (err) { fail(err); }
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
      say(a.outcome === "unchanged" ? "Nessun cambiamento: il documento è già uguale." : `«${noteName.trim()}» aggiunto (versione ${a.version}).${a.held_for_secret ? " Contiene qualcosa che sembra un segreto: è in revisione e il segreto è nascosto nella ricerca." : ""}`);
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
      if (action === "repeatability") say(r.passed ? "La lezione passa in revisione." : "È collegata a un solo incidente: conferma che vale lo stesso, oppure aspetta un secondo caso.");
      loadItems(pid, kind);
      if (detail?.item.item_id === itemId) openItem(itemId);
    } catch (e) { fail(e); }
  }
  async function propose(e: React.FormEvent) {
    e.preventDefault();
    try {
      await call("brain_lesson_propose", { project_id: pid, ...lesson });
      say("Proposta registrata. Diventa una regola solo se la approvi e la pubblichi.");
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
      <p className="lead">La conoscenza di un progetto: documenti, decisioni, incidenti, lezioni. Ogni risultato dice da dove viene; un progetto non vede quella degli altri, se non gliela condividi tu.</p>
      {!projects.length && <p className="empty">Crea prima un progetto nella sezione «Progetti».</p>}
      {job?.running && (
        <p className="working" data-testid="brain-working">
          {job.action === "ask" ? "Claude sta scrivendo la risposta…" : job.action === "download" ? `Scaricamento del modello: ${mb(job.progress_bytes)} di ${mb(status?.model.download_bytes ?? 0)}…` : "Calcolo dei vettori…"}{" "}
          <button type="button" className="quiet" onClick={() => call("brain_cancel").catch(fail)}>Ferma</button>
        </p>
      )}
      {pid && (
        <>
          <div className="tabs" role="tablist">
            {([["search", "Cerca"], ["ask", "Domanda"], ["add", "Aggiungi"], ["lessons", "Lezioni e procedure"], ["settings", "Impostazioni"]] as [Tab, string][]).map(([k, label]) => (
              <button key={k} type="button" role="tab" className="tab" aria-selected={tab === k} onClick={() => { setTab(k); loadStatus(pid); }}>{label}</button>
            ))}
          </div>

          {tab === "search" && (
            <div className="split">
              <div>
                <form className="inline" onSubmit={search}>
                  <label className="sr" htmlFor="brain-q">Cerca</label>
                  <input id="brain-q" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Parole o una frase, anche con parole diverse" />
                  <button type="submit">Cerca</button>
                </form>
                {found && (
                  <div data-testid="brain-results">
                    <p className="small muted" data-testid="brain-semantic">
                      {found.semantic.active ? "Ricerca per parole e per significato." : "Ricerca per parole."} {found.semantic.reason ?? ""}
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
                {!items.length && <p className="empty">Ancora niente: aggiungi un documento, oppure lavora con i compiti.</p>}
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
                    <p className="small muted">{KIND[detail.item.kind]} · {TRUTH[detail.item.epistemic_status]} · {detail.item.origin === "user" ? "aggiunta da te" : detail.item.origin === "model" ? "proposta dal modello" : "registrata da Plutonio"}{detail.item.origin_ref && detail.item.origin !== "user" ? ` (${detail.item.origin_ref})` : ""}</p>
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
                      <button type="button" className="quiet" onClick={() => call<{ links: Link[] }>("brain_graph", { project_id: pid, node: `item:${detail.item.item_id}`, depth: 2 }).then((r) => setMore(r.links)).catch(fail)}>Mostra anche a due passi</button>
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
              {!status?.claude_available && <p className="notice notice-error">Claude Code non è disponibile su questo computer: le domande non possono partire.</p>}
              {status?.project && !status.project.consent && (
                <p className="consent" data-testid="brain-consent">Per fare domande serve il consenso del progetto (lo stesso dei Compiti): i pezzi di documento trovati per ogni domanda vengono mandati a Claude. Lo dai nella sezione «Compiti».</p>
              )}
              <form onSubmit={ask}>
                <label className="field">Domanda
                  <textarea value={question} onChange={(e) => setQuestion(e.target.value)} rows={3} maxLength={1000} placeholder="Per esempio: come si annulla un'installazione?" />
                </label>
                <button type="submit" disabled={!question.trim() || !!job?.running || !status?.project?.consent}>Chiedi</button>
              </form>
              <p className="small muted">Claude risponde solo con i documenti di questo progetto. Plutonio controlla ogni fonte citata: le frasi senza fonte sono segnate.</p>
              {asked && (
                <div className="card" data-testid="brain-answer">
                  {asked.answer.parts.map((p, i) => (
                    <p key={i} className={p.supported ? "" : "unknown"}>
                      {p.text}{" "}
                      {p.citations.map((c, n) => {
                        const s = sources.get(c);
                        return s ? <button key={c} type="button" className="link" title={`${s.title}, righe ${s.line_start}–${s.line_end}`} onClick={() => { setTab("search"); openOriginal(s.title, s.version, s.version_id, [s.line_start, s.line_end]); }}>[{n + 1}: {s.title}]</button> : null;
                      })}
                      {!p.supported && <span className="small"> (non sostenuta dalle fonti)</span>}
                    </p>
                  ))}
                  {asked.answer.rejected_citations.length > 0 && <p className="small">Fonti citate ma scartate perché non fra quelle del progetto: {asked.answer.rejected_citations.length}.</p>}
                  <p className="small muted">Consumo stimato: {usd(asked.answer.cost_usd)} del tuo abbonamento. Fonti mandate a Claude: {asked.sources.length}.</p>
                </div>
              )}
              <h2>Domande precedenti</h2>
              {!history.length && <p className="empty">Nessuna domanda ancora.</p>}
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
                <p className="small muted">Stesso nome con testo diverso: diventa una versione nuova, la vecchia resta.</p>
                <button type="submit" disabled={!noteName.trim() || !noteText.trim()}>Aggiungi</button>
              </form>
              <form onSubmit={addPaths} className="card">
                <h2>Aggiungi file o una cartella</h2>
                <p className="small muted">Solo file di testo (Markdown, testo, HTML, JSON, YAML, CSV, codice), al massimo 5 MB. File con password o chiavi (come .env) sono rifiutati. Plutonio conserva l'originale così com'è.</p>
                <label className="field">Percorsi, uno per riga<textarea value={paths} onChange={(e) => setPaths(e.target.value)} rows={4} /></label>
                <div className="row-actions">
                  <button type="button" className="quiet" onClick={() => choose(false, setPaths)}>Scegli documenti…</button>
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
              {!lessons.length && <p className="empty">Nessuna lezione o procedura.</p>}
              <table className="ledger" data-testid="brain-lessons">
                <tbody>
                  {lessons.map((l) => (
                    <tr key={l.item_id}>
                      <td><button type="button" className="row-link" onClick={() => { setTab("search"); openItem(l.item_id); }}>{l.title}</button><span className="row-sub small muted">{KIND[l.kind]} · {l.origin === "model" ? "proposta dal modello" : "proposta da te"}</span></td>
                      <td className="small">{STAGE[l.lesson_stage ?? ""] ?? l.lesson_stage}</td>
                      <td className="row-actions">
                        {(l.lesson_stage === "proposed" || l.lesson_stage === "repeatability_check") && <>
                          <button type="button" className="quiet" onClick={() => lessonAction(l.item_id, "repeatability")}>Controlla ripetibilità</button>
                          {l.lesson_stage === "repeatability_check" && <button type="button" className="quiet" onClick={() => lessonAction(l.item_id, "repeatability", { single_case_confirmed: true })}>Vale lo stesso</button>}
                        </>}
                        {l.lesson_stage === "under_review" && <button type="button" onClick={() => setConfirm({ title: "Approvare?", ok: "Conferma: approva", text: `«${l.title}» diventa approvata. Per usarla nei compiti va anche pubblicata.`, run: () => lessonAction(l.item_id, "approve", { confirmed: true }) })}>Approva</button>}
                        {l.lesson_stage === "approved" && <button type="button" onClick={() => setConfirm({ title: "Pubblicare?", ok: "Conferma: pubblica", text: `«${l.title}» sarà pubblicata. Se attivi l'uso nei compiti, il pianificatore la riceverà come dato.`, run: () => lessonAction(l.item_id, "publish", { confirmed: true }) })}>Pubblica</button>}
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
                <p>Modello locale {status.model.model} (licenza {status.model.license}), {mb(status.model.download_bytes)} da scaricare una volta da Hugging Face. Dopo funziona senza internet: i testi non escono dal computer.</p>
                <p><strong>{status.semantic_active ? "Attiva" : status.model.state === "ready" ? "Scaricato" : status.model.state === "downloading" ? "In scaricamento" : status.model.state === "failed" ? "Scaricamento non riuscito" : "Non scaricato"}</strong>{status.semantic_problem ? ` — ${status.semantic_problem}` : ""}</p>
                {status.project && status.semantic_active && status.project.pending_vectors > 0 && (
                  <p>{status.project.pending_vectors} pezzi senza vettore. <button type="button" className="quiet" onClick={() => call("brain_index").then(() => setJob({ running: true, action: "index", result: null, error: null, progress_bytes: 0 })).catch(fail)}>Calcola ora</button></p>
                )}
                {status.can_download && status.model.state !== "ready" && (
                  <button type="button" disabled={!!job?.running} onClick={() => setConfirm({
                    title: "Scaricare il modello?", ok: "Conferma: scarica",
                    text: `Plutonio scaricherà ${mb(status.model.download_bytes)} da Hugging Face e controllerà ogni file con la sua impronta. Nessun tuo dato viene inviato.`,
                    run: async () => { await call("brain_model_download", { confirmed: true }); setJob({ running: true, action: "download", result: null, error: null, progress_bytes: 0 }); },
                  })}>Scarica il modello</button>
                )}
              </div>
              <div className="card">
                <h2>Uso nei compiti</h2>
                <p>Se attivo, il pianificatore dei compiti di «{project?.name}» riceve le lezioni e le procedure pubblicate di questo progetto, come dati e non come ordini. Il piano dice quali ha ricevuto.</p>
                <label className="choice">
                  <input type="checkbox" data-testid="brain-use-in-tasks" checked={!!status.project?.use_in_tasks} onChange={(e) => {
                    const on = e.target.checked;
                    if (!on) { call("brain_settings_set", { project_id: pid, use_in_tasks: false, confirmed: true }).then(() => loadStatus(pid)).catch(fail); return; }
                    setConfirm({ title: "Usare le procedure nei compiti?", ok: "Conferma: attiva", text: "Le lezioni e procedure pubblicate di questo progetto andranno al pianificatore dei compiti, che le manda a Claude.",
                      run: async () => { await call("brain_settings_set", { project_id: pid, use_in_tasks: true, confirmed: true }); loadStatus(pid); } });
                  }} /> Usa le procedure pubblicate nei compiti
                </label>
              </div>
              <div className="card">
                <h2>Esporta e ripristina</h2>
                <p className="small muted">L'esportazione crea, nella cartella scelta, una cartella leggibile con gli originali, una scheda per voce e i collegamenti. Il ripristino controlla ogni impronta prima di scrivere.</p>
                <label className="field">Cartella<input value={folder} onChange={(e) => setFolder(e.target.value)} /></label>
                <div className="row-actions">
                  <button type="button" className="quiet" onClick={() => choose(true, setFolder)}>Scegli…</button>
                  <button type="button" disabled={!folder.trim()} onClick={() => call<{ folder: string; report: { items: number } }>("brain_export", { project_id: pid, folder: folder.trim() }).then((r) => say(`Esportate ${r.report.items} voci in ${r.folder}.`)).catch(fail)}>Esporta</button>
                  <button type="button" className="quiet" disabled={!folder.trim()} onClick={() => setConfirm({
                    title: "Ripristinare in questo progetto?", ok: "Conferma: ripristina",
                    text: `Le voci dell'esportazione saranno aggiunte a «${project?.name}». Lezioni e procedure tornano da approvare.`,
                    run: async () => { const r = await call<{ restored: number; already_present: number }>("brain_restore", { project_id: pid, folder: folder.trim(), confirmed: true }); say(`Ripristinate ${r.restored} voci (${r.already_present} erano già presenti).`); loadItems(pid, kind); },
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
