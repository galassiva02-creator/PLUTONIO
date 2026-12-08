//! Comandi `builder_*` per l'interfaccia (blueprint della Fase 4, §5).
//!
//! `Host` sta sopra `plutonio_core::ipc::App`: i comandi del Builder li esegue qui, tutti gli altri
//! li passa al core. Ogni richiesta è controllata con lo schema `ipc-request` prima di tutto.
//! Le azioni che chiamano Claude Code (che possono durare minuti) partono in un lavoro in
//! sottofondo, con una connessione propria all'archivio; l'interfaccia lo segue con `builder_job`
//! e lo può fermare con `builder_cancel`. Un lavoro alla volta.
use crate::package::{self, Verifier};
use crate::session::{has_consent, set_consent, Answer, Builder, Limits};
use plutonio_core::audit_log::now_utc;
use plutonio_core::ipc::{validate_request, App};
use plutonio_core::{AppError, ErrorCode};

type Result<T> = std::result::Result<T, AppError>;
use plutonio_model::{ClaudeCodeProvider, ModelProvider, PluginCli};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Motore del Builder: Claude Code (o, nelle prove, un `claude` finto con le stesse regole).
pub struct Engine {
    pub model: Arc<dyn ModelProvider + Send + Sync>,
    pub cli: Option<Arc<dyn PluginCli + Send + Sync>>,
    pub cancel: Arc<AtomicBool>,
    pub claude_path: Option<PathBuf>,
}

impl Engine {
    /// Claude Code all'indirizzo indicato; le cartelle di lavoro stanno in `<dati>/builder/work`.
    pub fn claude(exe: PathBuf, data_dir: &Path) -> Engine {
        let work = data_dir.join("builder").join("work");
        let _ = std::fs::create_dir_all(&work);
        let provider = Arc::new(ClaudeCodeProvider::new(exe.clone(), work));
        Engine { cancel: provider.cancel_flag(), model: provider.clone(), cli: Some(provider), claude_path: Some(exe) }
    }
}

#[derive(Default)]
struct JobState {
    running: bool,
    action: String,
    session_id: Option<String>,
    result: Option<Value>,
    error: Option<AppError>,
}

enum Action {
    Start(String),
    Answer(String, Answer),
    Plan(String),
    Generate(String, String),
}

impl Action {
    fn name(&self) -> &'static str {
        match self {
            Action::Start(_) => "start",
            Action::Answer(..) => "answer",
            Action::Plan(_) => "plan",
            Action::Generate(..) => "generate",
        }
    }
    fn session(&self) -> Option<String> {
        match self {
            Action::Start(_) => None,
            Action::Answer(s, _) | Action::Plan(s) | Action::Generate(s, _) => Some(s.clone()),
        }
    }
}

pub struct Host {
    app: App,
    engine: Option<Engine>,
    job: Arc<Mutex<JobState>>,
    /// Tempo massimo per ogni comando `claude plugin`.
    pub plugin_timeout: Duration,
    /// Solo per le prove: limiti al posto di quelli predefiniti.
    pub limits: Option<Limits>,
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn model_setting(conn: &Connection) -> Result<String> {
    let v: Option<String> = conn
        .query_row("SELECT value FROM builder_setting WHERE key = 'model'", [], |r| r.get(0))
        .optional()
        .map_err(AppError::storage)?;
    Ok(v.unwrap_or_else(|| Limits::default().model))
}

fn json_col(text: Option<String>) -> Value {
    text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

impl Host {
    pub fn new(app: App, engine: Option<Engine>) -> Host {
        Host { app, engine, job: Default::default(), plugin_timeout: Duration::from_secs(120), limits: None }
    }

    pub fn app(&self) -> &App {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut App {
        &mut self.app
    }

    /// Claude Code per i comandi `claude plugin` (Fase 5: lo usa l'installatore).
    pub fn plugin_cli(&self) -> Option<Arc<dyn PluginCli + Send + Sync>> {
        self.engine.as_ref().and_then(|e| e.cli.clone())
    }

    /// Vero se il Builder sta lavorando: l'installatore aspetta.
    pub fn busy(&self) -> bool {
        self.job.lock().expect("stato del lavoro").running
    }

    /// Esegue una richiesta dell'interfaccia.
    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let command = request.get("command").and_then(Value::as_str).unwrap_or("");
        if !command.starts_with("builder_") {
            return self.app.handle(request);
        }
        let result = validate_request(request).and_then(|_| self.builder(command, &request["args"]));
        if let Err(e) = &result {
            self.app.log("WARN", &format!("{command}: {e} {}", e.details));
        }
        result
    }

    fn limits(&self) -> Result<Limits> {
        let mut l = self.limits.clone().unwrap_or_default();
        l.model = model_setting(self.app.store().conn())?;
        Ok(l)
    }

    fn builder(&mut self, command: &str, args: &Value) -> Result<Value> {
        match command {
            "builder_runtime" => Ok(self.runtime()),
            "builder_settings_get" => {
                let conn = self.app.store().conn();
                Ok(json!({"consent": has_consent(conn)?, "model": model_setting(conn)?, "models": ["sonnet", "opus", "haiku"]}))
            }
            "builder_settings_set" => {
                let conn = self.app.store().conn();
                if let Some(c) = args.get("consent").and_then(Value::as_bool) {
                    set_consent(conn, c)?;
                }
                if let Some(m) = args.get("model").and_then(Value::as_str) {
                    let now = now_utc(conn)?;
                    conn.execute(
                        "INSERT INTO builder_setting (key, value, updated_at) VALUES ('model', ?1, ?2)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                        params![m, now],
                    )
                    .map_err(AppError::storage)?;
                }
                Ok(json!({"consent": has_consent(conn)?, "model": model_setting(conn)?}))
            }
            "builder_start" => self.spawn(Action::Start(arg(args, "request").to_string())),
            "builder_answer" => {
                let answer = if args.get("choose_for_me").is_some() { Answer::ChooseForMe } else { Answer::Text(arg(args, "text").to_string()) };
                self.spawn(Action::Answer(arg(args, "session_id").to_string(), answer))
            }
            "builder_plan" => self.spawn(Action::Plan(arg(args, "session_id").to_string())),
            "builder_confirm" => {
                self.ensure_idle()?;
                let engine = self.engine.as_ref().ok_or_else(not_available)?;
                let b = Builder::new(self.app.store().conn(), &*engine.model, self.limits()?);
                b.confirm_plan(arg(args, "session_id"), arg(args, "plan_id"))?;
                Ok(json!({"confirmed": true}))
            }
            "builder_generate" => self.spawn(Action::Generate(arg(args, "session_id").to_string(), arg(args, "plan_id").to_string())),
            "builder_job" => {
                let j = self.job.lock().expect("stato del lavoro");
                Ok(json!({"running": j.running, "action": j.action, "session_id": j.session_id, "result": j.result, "error": j.error}))
            }
            "builder_cancel" => {
                let running = self.job.lock().expect("stato del lavoro").running;
                if let (true, Some(e)) = (running, self.engine.as_ref()) {
                    e.cancel.store(true, Ordering::SeqCst);
                }
                Ok(json!({"cancelling": running}))
            }
            "builder_session_list" => self.session_list(args.get("limit").and_then(Value::as_u64).unwrap_or(50)),
            "builder_session_get" => self.session_get(arg(args, "session_id")),
            "builder_package_file" => self.package_file(arg(args, "package_id"), arg(args, "path")),
            "builder_package_save" => {
                self.ensure_idle()?;
                package::save_to_catalog(self.app.store_mut(), arg(args, "package_id"))
            }
            "builder_package_export" => {
                let id = arg(args, "package_id");
                let name: String = self
                    .app
                    .store()
                    .conn()
                    .query_row("SELECT plugin_name FROM generated_package WHERE id = ?1", [id], |r| r.get(0))
                    .optional()
                    .map_err(AppError::storage)?
                    .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Pacchetto non trovato."))?;
                let parent = PathBuf::from(arg(args, "parent_dir"));
                if !parent.is_dir() {
                    return Err(AppError::new(ErrorCode::IoDenied, "La cartella scelta non esiste."));
                }
                // Dentro la cartella scelta si crea una cartella nuova con il nome del plugin.
                package::export(self.app.store(), id, &parent.join(name))
            }
            other => Err(AppError::new(ErrorCode::ValidationFailed, "Plutonio non conosce questo comando.").with_details(json!({"command": other}))),
        }
    }

    fn runtime(&self) -> Value {
        let Some(engine) = &self.engine else {
            return json!({"found": false, "ready": false, "outcome": "not_installed", "message": "Claude Code non è installato su questo computer, oppure non è nel percorso dei programmi. Il Builder non può funzionare senza."});
        };
        let path = engine.claude_path.as_ref().map(|p| p.display().to_string());
        match engine.model.preflight() {
            Ok(info) => json!({"found": true, "ready": true, "path": path, "version": info.version, "auth_method": info.auth_method, "outcome": "ok", "message": "Claude Code è pronto e usa il tuo abbonamento."}),
            Err(e) => json!({"found": e.outcome != plutonio_model::Outcome::NotInstalled, "ready": false, "path": path, "outcome": e.outcome, "message": e.message}),
        }
    }

    fn ensure_idle(&self) -> Result<()> {
        if self.job.lock().expect("stato del lavoro").running {
            return Err(AppError::new(ErrorCode::Conflict, "«Crea» sta già lavorando: aspetta che finisca oppure fermalo."));
        }
        Ok(())
    }

    fn spawn(&mut self, action: Action) -> Result<Value> {
        self.ensure_idle()?;
        let engine = self.engine.as_ref().ok_or_else(not_available)?;
        let model = engine.model.clone();
        let cli = engine.cli.clone();
        let cancel = engine.cancel.clone();
        cancel.store(false, Ordering::SeqCst);
        let conn = self.app.store().open_worker_connection()?;
        let masker = self.app.store().masker().clone();
        let data_dir = self.app.store().data_dir().to_path_buf();
        let limits = self.limits()?;
        let timeout = self.plugin_timeout;
        let name = action.name();
        {
            let mut j = self.job.lock().expect("stato del lavoro");
            *j = JobState { running: true, action: name.into(), session_id: action.session(), result: None, error: None };
        }
        let shared = self.job.clone();
        std::thread::spawn(move || {
            let started_at = now_utc(&conn).unwrap_or_default();
            let b = Builder::new(&conn, &*model, limits).with_masker(masker);
            let session_of = |v: &Value| v["session_id"].as_str().map(str::to_string);
            let outcome: Result<Value> = match &action {
                Action::Start(text) => b.start(text).and_then(|v| serde_json::to_value(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))),
                Action::Answer(s, a) => b.answer(s, a.clone()).and_then(|v| serde_json::to_value(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))),
                Action::Plan(s) => b.plan(s).and_then(|v| serde_json::to_value(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))),
                Action::Generate(s, p) => {
                    let verifier = Verifier { cli: cli.as_deref().map(|c| c as &dyn PluginCli), timeout };
                    b.generate(s, p, &data_dir, &verifier).and_then(|v| serde_json::to_value(v).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string())))
                }
            };
            let cancelled = cancel.load(Ordering::SeqCst);
            let mut j = shared.lock().expect("stato del lavoro");
            if let Ok(v) = &outcome {
                j.session_id = session_of(v).or(j.session_id.take());
            }
            if cancelled {
                if j.session_id.is_none() {
                    // Fermato durante la prima chiamata: la sessione è quella appena creata.
                    j.session_id = conn
                        .query_row("SELECT id FROM builder_session WHERE created_at >= ?1 ORDER BY created_at DESC, id DESC LIMIT 1", [&started_at], |r| r.get(0))
                        .optional()
                        .ok()
                        .flatten();
                }
                if let Some(s) = &j.session_id {
                    let _ = conn.execute(
                        "UPDATE builder_session SET status = 'cancelled', updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1 AND status NOT IN ('done')",
                        [s],
                    );
                }
                j.error = Some(AppError::new(ErrorCode::Cancelled, "Fermato da te. La conversazione è salvata."));
            } else {
                match outcome {
                    Ok(v) => j.result = Some(v),
                    Err(e) => j.error = Some(e),
                }
            }
            // L'interruttore vale solo per questo lavoro: i controlli successivi devono poter partire.
            cancel.store(false, Ordering::SeqCst);
            j.running = false;
        });
        Ok(json!({"started": name}))
    }

    fn session_list(&self, limit: u64) -> Result<Value> {
        let conn = self.app.store().conn();
        let mut st = conn
            .prepare("SELECT id, status, request_text, model, created_at, updated_at FROM builder_session ORDER BY created_at DESC, id DESC LIMIT ?1")
            .map_err(AppError::storage)?;
        let items: Vec<Value> = st
            .query_map([limit as i64], |r| {
                Ok(json!({"id": r.get::<_, String>(0)?, "status": r.get::<_, String>(1)?, "request": r.get::<_, String>(2)?, "model": r.get::<_, String>(3)?, "created_at": r.get::<_, String>(4)?, "updated_at": r.get::<_, String>(5)?}))
            })
            .map_err(AppError::storage)?
            .collect::<std::result::Result<_, _>>()
            .map_err(AppError::storage)?;
        Ok(json!({"items": items}))
    }

    fn session_get(&self, id: &str) -> Result<Value> {
        let conn = self.app.store().conn();
        let session = conn
            .query_row(
                "SELECT id, status, request_text, model, provider, cli_version, questions_asked, error_json, created_at, updated_at FROM builder_session WHERE id = ?1",
                [id],
                |r| {
                    Ok(json!({"id": r.get::<_, String>(0)?, "status": r.get::<_, String>(1)?, "request": r.get::<_, String>(2)?, "model": r.get::<_, String>(3)?,
                        "provider": r.get::<_, String>(4)?, "cli_version": r.get::<_, Option<String>>(5)?, "questions_asked": r.get::<_, i64>(6)?,
                        "error": json_col(r.get(7)?), "created_at": r.get::<_, String>(8)?, "updated_at": r.get::<_, String>(9)?}))
                },
            )
            .optional()
            .map_err(AppError::storage)?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Conversazione non trovata."))?;
        let mut st = conn
            .prepare("SELECT seq, question_json, answer_text, answered_by FROM builder_turn WHERE session_id = ?1 ORDER BY seq")
            .map_err(AppError::storage)?;
        let turns: Vec<Value> = st
            .query_map([id], |r| Ok(json!({"seq": r.get::<_, i64>(0)?, "question": json_col(r.get(1)?), "answer": r.get::<_, Option<String>>(2)?, "answered_by": r.get::<_, Option<String>>(3)?})))
            .map_err(AppError::storage)?
            .collect::<std::result::Result<_, _>>()
            .map_err(AppError::storage)?;
        let spec: Option<(String, String)> = conn
            .query_row("SELECT id, spec_json FROM build_spec WHERE session_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(AppError::storage)?;
        let plan: Option<(String, String, Option<String>)> = match &spec {
            Some((spec_id, _)) => conn
                .query_row("SELECT id, plan_json, confirmed_at FROM build_plan WHERE spec_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1", [spec_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()
                .map_err(AppError::storage)?,
            None => None,
        };
        let package: Option<Value> = match &plan {
            Some((plan_id, _, _)) => conn
                .query_row(
                    "SELECT id, plugin_name, plugin_version, content_hash, verify_status, verify_json, files_json, version_id, created_at FROM generated_package WHERE plan_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1",
                    [plan_id],
                    |r| {
                        Ok(json!({"id": r.get::<_, String>(0)?, "plugin_name": r.get::<_, String>(1)?, "plugin_version": r.get::<_, String>(2)?, "content_hash": r.get::<_, String>(3)?,
                            "verify_status": r.get::<_, String>(4)?, "verify": json_col(r.get(5)?), "files": json_col(r.get(6)?), "version_id": r.get::<_, Option<String>>(7)?, "created_at": r.get::<_, String>(8)?}))
                    },
                )
                .optional()
                .map_err(AppError::storage)?,
            None => None,
        };
        let calls: (i64, Option<f64>) = conn
            .query_row("SELECT count(*), sum(cost_usd_estimate) FROM model_call WHERE session_id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(AppError::storage)?;
        Ok(json!({
            "session": session,
            "turns": turns,
            "spec": spec.map(|(sid, s)| json!({"id": sid, "spec": json_col(Some(s))})),
            "plan": plan.map(|(pid, p, c)| json!({"id": pid, "plan": json_col(Some(p)), "confirmed_at": c})),
            "package": package,
            "model_calls": calls.0,
            "cost_usd_estimate": calls.1,
        }))
    }

    fn package_file(&self, package_id: &str, path: &str) -> Result<Value> {
        let conn = self.app.store().conn();
        let row: Option<(String, String)> = conn
            .query_row("SELECT staging_path, files_json FROM generated_package WHERE id = ?1", [package_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(AppError::storage)?;
        let (staging, files) = row.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Pacchetto non trovato."))?;
        // Solo i file elencati nel pacchetto: nessun percorso arbitrario.
        let files: Value = serde_json::from_str(&files).unwrap_or_default();
        if !files.as_array().into_iter().flatten().any(|f| f["path"] == path) {
            return Err(AppError::new(ErrorCode::NotFound, "Il file non fa parte del pacchetto."));
        }
        let bytes = std::fs::read(self.app.store().data_dir().join(staging).join(path)).map_err(AppError::io)?;
        let text = String::from_utf8_lossy(&bytes[..bytes.len().min(200_000)]).into_owned();
        // Si mostra il file com'è; solo se contiene un segreto vero (pacchetto bloccato) lo si maschera.
        let masker = self.app.store().masker();
        let text = if masker.contains_secret(&text) { masker.mask_text(&text) } else { text };
        Ok(json!({"path": path, "text": text, "bytes": bytes.len()}))
    }
}

fn not_available() -> AppError {
    AppError::new(ErrorCode::ModelUnavailable, "Claude Code non è installato su questo computer, oppure non è nel percorso dei programmi.")
}
