//! Comandi `brain_*` per l'interfaccia (blueprint Fase 7 §7, tappa 7.6).
//!
//! `BrainHost` sta sopra gli altri host (compiti, installatore, Builder): esegue i comandi del Second Brain e
//! passa gli altri sotto. Ogni richiesta è controllata con lo schema `ipc-request`. Le azioni lunghe
//! (scaricamento del modello, calcolo dei vettori, domande a Claude) partono in un lavoro in sottofondo, una
//! alla volta, si seguono con `brain_job` e si fermano con `brain_cancel`.
//!
//! Qui non c'è rete: lo scaricamento vero del modello lo fa `plutonio-fetch`, passato da chi crea l'host.
use crate::{ask, docs, export, graph, lessons, proposals, semantic, sources};
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::ipc::validate_request;
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_embed::{EmbeddingProvider, HashingProvider, ProviderInfo, E5_SMALL};
use plutonio_model::ModelProvider;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Result<T> = std::result::Result<T, AppError>;

/// L'host sotto: gestisce gli altri comandi e dà l'archivio.
pub trait Inner {
    fn handle(&mut self, request: &Value) -> Result<Value>;
    fn store(&self) -> &Store;
    fn store_mut(&mut self) -> &mut Store;
    fn log(&self, level: &str, message: &str);
}

/// Scaricamento di un file del modello: `(file, sha256, byte massimi, destinazione, «Ferma», byte arrivati)`.
pub type Getter = Arc<dyn Fn(&str, &str, u64, &Path, &AtomicBool, &AtomicU64) -> Result<semantic::FileGot> + Send + Sync>;

/// Da dove viene il modello per la ricerca per significato.
pub enum EmbedSource {
    /// Il modello vero (ONNX), con la libreria ONNX Runtime che viaggia con l'app.
    Onnx { runtime: Option<PathBuf> },
    /// Solo per le prove: vettori finti calcolati dalle lettere, registrati senza scaricare nulla.
    TestHashing,
}

type Embedder = Box<dyn EmbeddingProvider + Send>;

#[derive(Default)]
struct Job {
    running: bool,
    action: String,
    result: Option<Value>,
    error: Option<AppError>,
}

pub struct BrainHost<I: Inner> {
    inner: I,
    model: Option<Arc<dyn ModelProvider + Send + Sync>>,
    getter: Option<Getter>,
    source: EmbedSource,
    embedder: Arc<Mutex<Option<Embedder>>>,
    /// Dati del modello caricato, leggibili anche mentre un lavoro lo sta usando.
    loaded: Arc<Mutex<Option<ProviderInfo>>>,
    job: Arc<Mutex<Job>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
    pub ask_options: Arc<Mutex<ask::AskOptions>>,
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Nomi leggibili per le estremità dei collegamenti: titolo della voce, nome del componente, tipo dell'oggetto.
fn label_links(conn: &rusqlite::Connection, pid: &str, links: Vec<graph::Link>) -> Result<Vec<Value>> {
    let name = |r: &str| -> Result<String> {
        let (kind, id) = r.split_once(':').unwrap_or(("", r));
        let found: Option<String> = match kind {
            "item" => conn
                .query_row(
                    "SELECT title FROM knowledge_item ki WHERE id = ?1 AND (project_id = ?2 OR EXISTS (SELECT 1 FROM knowledge_share s WHERE s.item_id = ki.id AND s.to_project_id = ?2 AND s.revoked_at IS NULL))",
                    params![id, pid],
                    |x| x.get(0),
                )
                .optional()?,
            "component" => conn.query_row("SELECT 'componente «' || name || '»' FROM component WHERE id = ?1", [id], |x| x.get(0)).optional()?,
            "task_run" => Some("un compito".into()),
            "installation" => Some("un'installazione".into()),
            _ => None,
        };
        Ok(found.unwrap_or_else(|| r.to_string()))
    };
    links
        .into_iter()
        .map(|l| Ok(json!({"id": l.id, "type": l.ty, "from": l.from, "to": l.to, "from_label": name(&l.from)?, "to_label": name(&l.to)?, "origin": l.origin,
                           "confidence": l.confidence, "method": l.method, "verification_state": l.verification_state, "depth": l.depth})))
        .collect()
}

fn busy_err() -> AppError {
    AppError::new(ErrorCode::Conflict, "Il Second Brain sta già lavorando: aspetta che finisca o fermalo.")
}

impl<I: Inner> BrainHost<I> {
    pub fn new(inner: I, model: Option<Arc<dyn ModelProvider + Send + Sync>>, getter: Option<Getter>, source: EmbedSource) -> Self {
        let host = BrainHost {
            inner,
            model,
            getter,
            source,
            embedder: Default::default(),
            loaded: Default::default(),
            job: Default::default(),
            cancel: Default::default(),
            progress: Default::default(),
            ask_options: Default::default(),
        };
        if matches!(host.source, EmbedSource::TestHashing) {
            let p = HashingProvider::new(64);
            if semantic::register_test_provider(host.inner.store().conn(), p.info()).is_ok() {
                *host.loaded.lock().expect("modello") = Some(p.info().clone());
                *host.embedder.lock().expect("modello") = Some(Box::new(p));
            }
        }
        host
    }

    pub fn inner(&self) -> &I {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut I {
        &mut self.inner
    }

    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let command = request.get("command").and_then(Value::as_str).unwrap_or("");
        if !command.starts_with("brain_") {
            return self.inner.handle(request);
        }
        let result = validate_request(request).and_then(|_| self.brain(command, &request["args"]));
        if let Err(e) = &result {
            self.inner.log("WARN", &format!("{command}: {e} {}", e.details));
        }
        result
    }

    fn busy(&self) -> bool {
        self.job.lock().expect("lavoro").running
    }

    /// Carica il modello vero se è pronto e non è già caricato. Errore leggibile se manca la libreria.
    fn ensure_embedder(&self) -> Option<String> {
        // Occupato da un lavoro in sottofondo: allora è già caricato.
        let Ok(mut slot) = self.embedder.try_lock() else { return None };
        if slot.is_some() {
            return None;
        }
        let EmbedSource::Onnx { runtime } = &self.source else { return None };
        let st = semantic::status(self.inner.store().conn()).ok()?;
        if st.state != "ready" {
            return None;
        }
        let Some(lib) = runtime else { return Some("Manca un file di Plutonio che serve alla ricerca per significato (onnxruntime.dll): reinstalla Plutonio.".into()) };
        if let Err(e) = plutonio_embed::init_runtime(lib) {
            return Some(format!("Il motore per la ricerca per significato non parte: {e}"));
        }
        match plutonio_embed::OnnxE5::load(&semantic::model_dir(self.inner.store(), &E5_SMALL), E5_SMALL, E5_SMALL.revision) {
            Ok(m) => {
                *self.loaded.lock().expect("modello") = Some(m.info().clone());
                *slot = Some(Box::new(m));
                None
            }
            Err(e) => Some(format!("Il modello per la ricerca per significato non si apre: {e}")),
        }
    }

    fn info(&self) -> Option<ProviderInfo> {
        self.loaded.lock().expect("modello").clone()
    }

    fn brain(&mut self, command: &str, args: &Value) -> Result<Value> {
        let pid = arg(args, "project_id").to_string();
        match command {
            "brain_status" => {
                let problem = self.ensure_embedder();
                let store = self.inner.store();
                let conn = store.conn();
                let model = semantic::status(conn)?;
                let info = self.info();
                let mut out = json!({
                    "model": model,
                    "semantic_active": info.is_some(),
                    "semantic_problem": problem,
                    "can_download": self.getter.is_some() && matches!(self.source, EmbedSource::Onnx { .. }),
                    "claude_available": self.model.is_some(),
                    "job": self.job_view(),
                });
                if !pid.is_empty() {
                    plutonio_core::projects::get(conn, &pid)?;
                    let pending = match &info {
                        Some(i) => semantic::pending_count(conn, i, &pid)?,
                        None => 0,
                    };
                    out["project"] = json!({"consent": ask::has_consent(store, &pid)?, "use_in_tasks": lessons::use_in_tasks(conn, &pid)?, "pending_vectors": pending});
                }
                Ok(out)
            }
            // Note proposte da Claude Code (tappa 9.9): entrano solo col sì della persona.
            "brain_proposal_list" => Ok(json!({"proposals": proposals::list(self.inner.store(), arg(args, "state"))?})),
            "brain_proposal_decide" => {
                let r = proposals::decide(self.inner.store_mut(), arg(args, "id"), arg(args, "decision"))?;
                if r["decision"] == "approved" {
                    self.after_add();
                }
                Ok(r)
            }
            "brain_sync" => Ok(json!(sources::sync_automatic(self.inner.store_mut())?)),
            "brain_add_text" => {
                let a = docs::add_document(self.inner.store_mut(), &pid, arg(args, "name"), arg(args, "text").as_bytes())?;
                self.after_add();
                Ok(json!(a))
            }
            "brain_add_paths" => {
                let mut added = vec![];
                let mut refused = vec![];
                for p in args["paths"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    let path = PathBuf::from(p);
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if path.is_dir() {
                        let r = docs::add_folder(self.inner.store_mut(), &pid, &path)?;
                        added.extend(r.added.into_iter().map(|(n, a)| json!({"name": n, "added": a})));
                        refused.extend(r.refused.into_iter().map(|(n, why)| json!({"name": n, "reason": why})));
                    } else {
                        match docs::add_file(self.inner.store_mut(), &pid, &path, &name) {
                            Ok(a) => added.push(json!({"name": name, "added": a})),
                            Err(e) => refused.push(json!({"name": name, "reason": e.message})),
                        }
                    }
                }
                self.after_add();
                Ok(json!({"added": added, "refused": refused}))
            }
            "brain_items" => self.items(&pid, args),
            "brain_item" => self.item(&pid, arg(args, "item_id")),
            "brain_open" => {
                let text = docs::original_text(self.inner.store(), &pid, arg(args, "version_id"))?;
                Ok(json!({"version_id": arg(args, "version_id"), "text": text}))
            }
            "brain_search" => {
                self.ensure_embedder();
                let limit = args["limit"].as_u64().unwrap_or(10) as usize;
                let conn = self.inner.store().conn();
                // Se il modello è occupato da un lavoro (una domanda, il calcolo dei vettori) si cerca per parole.
                let mut r = match self.embedder.try_lock() {
                    Ok(mut slot) => {
                        let p: Option<&mut dyn EmbeddingProvider> = match slot.as_mut() {
                            Some(b) => Some(b.as_mut()),
                            None => None,
                        };
                        semantic::search(conn, p, &pid, arg(args, "query"), limit)?
                    }
                    Err(_) => {
                        let mut r = semantic::search(conn, None, &pid, arg(args, "query"), limit)?;
                        r.semantic.reason = Some("Il modello è occupato da un lavoro in corso: questa volta solo ricerca per parole.".into());
                        r
                    }
                };
                // La domanda tornata all'interfaccia è mascherata come il resto (T-14).
                r.query = self.inner.store().masker().mask_text(&r.query);
                if r.semantic.active {
                    if let Some(i) = self.info() {
                        let missing = semantic::pending_count(conn, &i, &pid)?;
                        if missing > 0 {
                            r.semantic.reason = Some(format!("{missing} pezzi non hanno ancora il vettore: la ricerca per significato li vedrà dopo il calcolo."));
                        }
                    }
                }
                Ok(json!(r))
            }
            "brain_graph" => {
                let depth = args["depth"].as_u64().unwrap_or(1) as u8;
                let conn = self.inner.store().conn();
                Ok(json!({"links": label_links(conn, &pid, graph::neighbors(conn, &pid, arg(args, "node"), depth)?)?}))
            }
            "brain_link_verify" => {
                graph::set_verification(self.inner.store(), &pid, arg(args, "link_id"), args["verified"] == true)?;
                Ok(json!({"ok": true}))
            }
            "brain_share" => self.share(&pid, arg(args, "item_id"), arg(args, "to_project_id"), args["share"] == true),
            "brain_lesson_propose" => {
                let incidents: Vec<String> = args["incidents"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
                let id = lessons::propose(self.inner.store_mut(), &pid, arg(args, "kind"), arg(args, "title"), arg(args, "text"), &incidents, false)?;
                self.after_add();
                Ok(json!({"item_id": id}))
            }
            "brain_lesson_action" => {
                let item = arg(args, "item_id");
                let s = self.inner.store_mut();
                match arg(args, "action") {
                    "repeatability" => {
                        let ok = lessons::check_repeatability(s, &pid, item, args["single_case_confirmed"] == true)?;
                        return Ok(json!({"passed": ok, "lesson": lessons::view(s.conn(), &pid, item)?}));
                    }
                    "approve" => lessons::approve(s, &pid, item)?,
                    "publish" => lessons::publish(s, &pid, item)?,
                    _ => lessons::reject(s, &pid, item)?,
                }
                Ok(json!({"lesson": lessons::view(s.conn(), &pid, item)?}))
            }
            "brain_settings_set" => {
                lessons::set_use_in_tasks(self.inner.store_mut(), &pid, args["use_in_tasks"] == true)?;
                Ok(json!({"use_in_tasks": lessons::use_in_tasks(self.inner.store().conn(), &pid)?}))
            }
            "brain_questions" => {
                let conn = self.inner.store().conn();
                let mut st = conn.prepare("SELECT id, question, state, answer_json, cost_usd, created_at FROM brain_question WHERE project_id = ?1 ORDER BY created_at DESC LIMIT 30")?;
                let rows: Vec<Value> = st
                    .query_map([&pid], |r| {
                        Ok(json!({"question_id": r.get::<_, String>(0)?, "question": r.get::<_, String>(1)?, "state": r.get::<_, String>(2)?,
                                  "answer": r.get::<_, Option<String>>(3)?.and_then(|a| serde_json::from_str::<Value>(&a).ok()),
                                  "cost_usd": r.get::<_, Option<f64>>(4)?, "created_at": r.get::<_, String>(5)?}))
                    })?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(json!({"questions": rows}))
            }
            "brain_export" => {
                let dest = PathBuf::from(arg(args, "folder"));
                if !dest.is_dir() {
                    return Err(AppError::new(ErrorCode::ValidationFailed, "Scegli una cartella esistente."));
                }
                let name = format!("plutonio-second-brain-{}", audit_log::now_utc(self.inner.store().conn())?.replace([':', '.'], "-"));
                let r = export::export(self.inner.store_mut(), &pid, &dest.join(&name))?;
                Ok(json!({"folder": dest.join(name).to_string_lossy(), "report": r}))
            }
            "brain_restore" => {
                let r = export::restore(self.inner.store_mut(), &pid, Path::new(arg(args, "folder")), args["confirmed"] == true)?;
                self.after_add();
                Ok(json!(r))
            }
            "brain_ask" => self.start_ask(&pid, arg(args, "question")),
            "brain_model_download" => self.start_download(args["confirmed"] == true),
            "brain_index" => self.start_index(),
            "brain_job" => Ok(self.job_view()),
            "brain_cancel" => {
                self.cancel.store(true, Ordering::SeqCst);
                Ok(json!({"cancelling": self.busy()}))
            }
            _ => Err(AppError::new(ErrorCode::ValidationFailed, "Il Second Brain non conosce questo comando.")),
        }
    }

    /// Dopo un'aggiunta: con il modello pronto, i vettori dei pezzi nuovi si calcolano subito (pochi pezzi;
    /// per molti c'è «Calcola» in sottofondo).
    fn after_add(&mut self) {
        if self.busy() {
            return;
        }
        if let Ok(mut slot) = self.embedder.try_lock() {
            if let Some(p) = slot.as_mut() {
                let _ = semantic::index_pending(self.inner.store(), p.as_mut(), None, 64);
            }
        }
    }

    fn job_view(&self) -> Value {
        let j = self.job.lock().expect("lavoro");
        json!({"running": j.running, "action": j.action, "result": j.result, "error": j.error, "progress_bytes": self.progress.load(Ordering::SeqCst)})
    }

    fn spawn<F>(&mut self, action: &str, f: F) -> Result<Value>
    where
        F: FnOnce(&mut Store, &AtomicBool) -> Result<Value> + Send + 'static,
    {
        if self.busy() {
            return Err(busy_err());
        }
        self.cancel.store(false, Ordering::SeqCst);
        self.progress.store(0, Ordering::SeqCst);
        let mut worker = self.inner.store().worker()?;
        *self.job.lock().expect("lavoro") = Job { running: true, action: action.into(), result: None, error: None };
        let (job, cancel) = (self.job.clone(), self.cancel.clone());
        std::thread::spawn(move || {
            let out = f(&mut worker, &cancel);
            let mut j = job.lock().expect("lavoro");
            match out {
                Ok(v) => j.result = Some(v),
                Err(e) => j.error = Some(e),
            }
            j.running = false;
        });
        Ok(json!({"started": action}))
    }

    fn start_ask(&mut self, pid: &str, question: &str) -> Result<Value> {
        let model = self.model.clone().ok_or_else(|| AppError::new(ErrorCode::ModelUnavailable, "Claude Code non è disponibile su questo computer: le domande non possono partire."))?;
        // Controlli rapidi prima di partire, così l'errore arriva subito.
        if !ask::has_consent(self.inner.store(), pid)? {
            return Err(AppError::new(ErrorCode::ApprovalRequired, "Per fare domande serve il consenso del progetto: i pezzi di documento trovati vengono mandati a Claude."));
        }
        self.ensure_embedder();
        let (pid, question) = (pid.to_string(), question.to_string());
        let (embedder, opts) = (self.embedder.clone(), self.ask_options.clone());
        self.spawn("ask", move |store, _| {
            let o = opts.lock().expect("opzioni");
            let o = ask::AskOptions { model: o.model.clone(), timeout: o.timeout, max_chunks: o.max_chunks };
            let mut slot = embedder.lock().expect("modello");
            let p: Option<&mut dyn EmbeddingProvider> = match slot.as_mut() {
                Some(b) => Some(b.as_mut()),
                None => None,
            };
            let r = ask::ask(store, &*model, p, &pid, &question, &o)?;
            Ok(json!(r))
        })
    }

    fn start_download(&mut self, confirmed: bool) -> Result<Value> {
        if !confirmed {
            return Err(AppError::new(ErrorCode::ApprovalRequired, "Per scaricare il modello serve la tua conferma."));
        }
        let getter = self.getter.clone().ok_or_else(|| AppError::new(ErrorCode::NetworkUnavailable, "Questa versione di Plutonio non può scaricare il modello."))?;
        let progress = self.progress.clone();
        let (embedder, loaded) = (self.embedder.clone(), self.loaded.clone());
        let runtime = match &self.source {
            EmbedSource::Onnx { runtime } => runtime.clone(),
            EmbedSource::TestHashing => None,
        };
        self.spawn("download", move |store, cancel| {
            let got = semantic::download_model(store, true, &|path, sha, max, dest| getter(path, sha, max, dest, cancel, &progress))?;
            // Modello pronto: si carica e si calcolano i vettori di tutti i pezzi.
            let mut done = 0;
            if let Some(lib) = runtime {
                plutonio_embed::init_runtime(&lib).map_err(|e| AppError::new(ErrorCode::ModelFailed, format!("Il motore per la ricerca per significato non parte: {e}")))?;
                let m = plutonio_embed::OnnxE5::load(&semantic::model_dir(store, &E5_SMALL), E5_SMALL, E5_SMALL.revision)
                    .map_err(|e| AppError::new(ErrorCode::ModelFailed, format!("Il modello per la ricerca per significato non si apre: {e}")))?;
                let mut slot = embedder.lock().expect("modello");
                *loaded.lock().expect("modello") = Some(m.info().clone());
                *slot = Some(Box::new(m));
                let p = slot.as_mut().expect("appena caricato");
                while !cancel.load(Ordering::SeqCst) {
                    let n = semantic::index_pending(store, p.as_mut(), None, 64)?;
                    done += n;
                    if n == 0 {
                        break;
                    }
                }
            }
            Ok(json!({"model": got, "indexed": done}))
        })
    }

    fn start_index(&mut self) -> Result<Value> {
        if let Some(problem) = self.ensure_embedder() {
            return Err(AppError::new(ErrorCode::ModelUnavailable, problem));
        }
        if self.info().is_none() {
            return Err(AppError::new(ErrorCode::ModelUnavailable, "Il modello per la ricerca per significato non è scaricato."));
        }
        let embedder = self.embedder.clone();
        self.spawn("index", move |store, cancel| {
            let mut done = 0;
            while !cancel.load(Ordering::SeqCst) {
                // Un gruppo alla volta, lasciando libero il modello per le ricerche fra un gruppo e l'altro.
                let n = {
                    let mut slot = embedder.lock().expect("modello");
                    let Some(p) = slot.as_mut() else { break };
                    semantic::index_pending(store, p.as_mut(), None, 32)?
                };
                done += n;
                if n == 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(json!({"indexed": done}))
        })
    }

    fn items(&self, pid: &str, args: &Value) -> Result<Value> {
        let conn = self.inner.store().conn();
        plutonio_core::projects::get(conn, pid)?;
        let kind = args.get("kind").and_then(Value::as_str);
        let state = args.get("state").and_then(Value::as_str);
        let mut st = conn.prepare(
            "SELECT ki.id, ki.kind, ki.title, ki.epistemic_status, ki.state, ki.origin, ki.origin_ref, coalesce(ki.updated_at, ki.created_at),
                    (SELECT max(version) FROM knowledge_version WHERE item_id = ki.id), ki.project_id <> ?1,
                    (SELECT stage FROM lesson_review WHERE item_id = ki.id)
             FROM knowledge_item ki
             WHERE (ki.project_id = ?1 OR EXISTS (SELECT 1 FROM knowledge_share s WHERE s.item_id = ki.id AND s.to_project_id = ?1 AND s.revoked_at IS NULL))
               AND (?2 IS NULL OR ki.kind = ?2) AND (?3 IS NULL OR ki.state = ?3)
             ORDER BY coalesce(ki.updated_at, ki.created_at) DESC LIMIT 500",
        )?;
        let rows: Vec<Value> = st
            .query_map(params![pid, kind, state], |r| {
                Ok(json!({"item_id": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "title": r.get::<_, String>(2)?,
                          "epistemic_status": r.get::<_, String>(3)?, "state": r.get::<_, String>(4)?, "origin": r.get::<_, String>(5)?,
                          "origin_ref": r.get::<_, Option<String>>(6)?, "updated_at": r.get::<_, String>(7)?, "version": r.get::<_, Option<i64>>(8)?,
                          "shared": r.get::<_, bool>(9)?, "lesson_stage": r.get::<_, Option<String>>(10)?}))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(json!({"items": rows}))
    }

    fn item(&self, pid: &str, item_id: &str) -> Result<Value> {
        let conn = self.inner.store().conn();
        let row = conn
            .query_row(
                "SELECT kind, title, epistemic_status, state, origin, origin_ref, project_id FROM knowledge_item ki WHERE id = ?1
                   AND (project_id = ?2 OR EXISTS (SELECT 1 FROM knowledge_share s WHERE s.item_id = ki.id AND s.to_project_id = ?2 AND s.revoked_at IS NULL))",
                params![item_id, pid],
                |r| {
                    Ok(json!({"item_id": item_id, "kind": r.get::<_, String>(0)?, "title": r.get::<_, String>(1)?, "epistemic_status": r.get::<_, String>(2)?,
                              "state": r.get::<_, String>(3)?, "origin": r.get::<_, String>(4)?, "origin_ref": r.get::<_, Option<String>>(5)?,
                              "shared": r.get::<_, String>(6)? != pid}))
                },
            )
            .optional()?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Voce non trovata in questo progetto."))?;
        let versions: Vec<Value> = conn
            .prepare("SELECT id, version, sha256, author, created_at FROM knowledge_version WHERE item_id = ?1 ORDER BY version DESC")?
            .query_map([item_id], |r| {
                Ok(json!({"version_id": r.get::<_, String>(0)?, "version": r.get::<_, i64>(1)?, "sha256": r.get::<_, String>(2)?, "author": r.get::<_, String>(3)?, "created_at": r.get::<_, String>(4)?}))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let shares: Vec<Value> = if row["shared"] == true {
            vec![]
        } else {
            conn.prepare("SELECT s.to_project_id, p.name FROM knowledge_share s JOIN project p ON p.id = s.to_project_id WHERE s.item_id = ?1 AND s.revoked_at IS NULL")?
                .query_map([item_id], |r| Ok(json!({"project_id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?})))?
                .collect::<rusqlite::Result<_>>()?
        };
        let lesson = lessons::view(conn, pid, item_id).ok();
        let links = label_links(conn, pid, graph::neighbors(conn, pid, &format!("item:{item_id}"), 1)?)?;
        Ok(json!({"item": row, "versions": versions, "shares": shares, "lesson": lesson, "links": links}))
    }

    /// Condivisione di una voce con un altro progetto (con conferma nell'interfaccia) o ritiro.
    fn share(&mut self, pid: &str, item_id: &str, to: &str, on: bool) -> Result<Value> {
        let store = self.inner.store();
        let conn = store.conn();
        let own: bool = conn.query_row("SELECT count(*) FROM knowledge_item WHERE id = ?1 AND project_id = ?2", params![item_id, pid], |r| r.get::<_, i64>(0))? == 1;
        if !own {
            return Err(AppError::new(ErrorCode::NotFound, "Si possono condividere solo le voci di questo progetto."));
        }
        plutonio_core::projects::get(conn, to)?;
        let at = audit_log::now_utc(conn)?;
        if on {
            conn.execute(
                "INSERT INTO knowledge_share (item_id, to_project_id, shared_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(item_id, to_project_id) DO UPDATE SET shared_at = excluded.shared_at, revoked_at = NULL",
                params![item_id, to, at],
            )
            .map_err(|e| match e.to_string().contains("share_same_project") {
                true => AppError::new(ErrorCode::ValidationFailed, "La voce fa già parte di quel progetto."),
                false => e.into(),
            })?;
        } else {
            conn.execute("UPDATE knowledge_share SET revoked_at = ?3 WHERE item_id = ?1 AND to_project_id = ?2 AND revoked_at IS NULL", params![item_id, to, at])?;
        }
        audit_log::append(
            conn,
            store.masker(),
            NewEvent {
                actor: Actor::User,
                action: if on { "brain.share" } else { "brain.unshare" },
                subject_type: Some("knowledge_item"),
                subject_id: Some(item_id),
                outcome: Outcome::Ok,
                details: json!({"from": pid, "to": to}),
            },
        )?;
        Ok(json!({"shared": on}))
    }

    /// Per le prove: aspetta la fine del lavoro in corso.
    pub fn wait(&self, max: Duration) -> bool {
        let t = std::time::Instant::now();
        while self.busy() {
            if t.elapsed() > max {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }
}
