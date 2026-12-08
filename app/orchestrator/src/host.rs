//! Comandi `task_*` per l'interfaccia (blueprint Fase 6 §5–§7, tappa 6.5).
//!
//! `TaskHost` sta sopra l'host dell'installatore: i comandi dei compiti li esegue qui, gli altri li passa
//! sotto. Ogni richiesta è controllata con lo schema `ipc-request`. Pianificazione ed esecuzione parlano
//! con Claude Code e durano: partono in un lavoro in sottofondo (uno alla volta), si seguono con `task_job`
//! e si fermano con `task_cancel`.
use crate::exec::Executor;
use crate::plan::{self, Limits, Planner};
use crate::verify::ModelVerifier;
use crate::{changes, profile};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::ipc::validate_request;
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_installer::host::InstallHost;
use plutonio_model::{ClaudeCodeProvider, ModelProvider, StepRunner};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Result<T> = std::result::Result<T, AppError>;

/// Motore dei compiti: Claude Code (o, nelle prove, un finto con le stesse regole).
pub struct TaskEngine {
    pub model: Arc<dyn ModelProvider + Send + Sync>,
    pub runner: Arc<dyn StepRunner + Send + Sync>,
    /// «Ferma»: lo stesso interruttore di chi avvia Claude Code.
    pub cancel: Arc<AtomicBool>,
}

impl TaskEngine {
    /// Claude Code all'indirizzo indicato; le cartelle vuote delle chiamate stanno in `<dati>/tasks/calls`.
    pub fn claude(exe: PathBuf, data_dir: &Path) -> TaskEngine {
        let work = data_dir.join("tasks").join("calls");
        let _ = std::fs::create_dir_all(&work);
        let p = Arc::new(ClaudeCodeProvider::new(exe, work));
        TaskEngine { cancel: p.cancel_flag(), model: p.clone(), runner: p }
    }
}

#[derive(Default)]
struct Job {
    running: bool,
    action: String,
    run_id: Option<String>,
    result: Option<Value>,
    error: Option<AppError>,
}

pub struct TaskHost {
    inner: InstallHost,
    engine: Option<TaskEngine>,
    job: Arc<Mutex<Job>>,
    pub timeout: Duration,
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn not_available() -> AppError {
    AppError::new(ErrorCode::ModelUnavailable, "Claude Code non è disponibile su questo computer: i compiti non possono partire.")
}

pub fn get_setting(conn: &Connection) -> Result<(Limits, String)> {
    let get = |k: &str| -> Result<Option<String>> { Ok(conn.query_row("SELECT value FROM task_setting WHERE key = ?1", [k], |r| r.get(0)).optional()?) };
    let limits = get("limits")?.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    let model = get("model")?.unwrap_or_else(|| "sonnet".into());
    Ok((limits, model))
}

fn put_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO task_setting (key, value, updated_at) VALUES (?1, ?2, ?3) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value, now_utc(conn)?],
    )?;
    Ok(())
}

fn audit(store: &Store, actor: Actor, action: &str, subject_type: &str, id: &str, details: Value) -> Result<()> {
    audit_log::append(store.conn(), store.masker(), NewEvent { actor, action, subject_type: Some(subject_type), subject_id: Some(id), outcome: Outcome::Ok, details })?;
    Ok(())
}

fn json_col(t: Option<String>) -> Value {
    t.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

impl TaskHost {
    pub fn new(inner: InstallHost, engine: Option<TaskEngine>) -> TaskHost {
        TaskHost { inner, engine, job: Default::default(), timeout: Duration::from_secs(300) }
    }

    pub fn inner(&self) -> &InstallHost {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut InstallHost {
        &mut self.inner
    }

    fn store(&self) -> &Store {
        self.inner.inner().app().store()
    }

    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let command = request.get("command").and_then(Value::as_str).unwrap_or("");
        if !command.starts_with("task_") {
            return self.inner.handle(request);
        }
        let result = validate_request(request).and_then(|_| self.task(command, &request["args"]));
        if let Err(e) = &result {
            self.inner.inner().app().log("WARN", &format!("{command}: {e} {}", e.details));
        }
        result
    }

    fn busy(&self) -> bool {
        self.job.lock().expect("lavoro").running
    }

    fn task(&mut self, command: &str, args: &Value) -> Result<Value> {
        let store = self.store();
        let conn = store.conn();
        match command {
            "task_runtime" => Ok(json!({"available": self.engine.is_some(), "busy": self.busy()})),
            "task_settings_get" => {
                let (limits, model) = get_setting(conn)?;
                Ok(json!({"limits": limits, "defaults": Limits::default(), "model": model, "models": ["sonnet", "opus", "haiku"]}))
            }
            "task_settings_set" => {
                let (mut limits, _) = get_setting(conn)?;
                if let Some(l) = args.get("limits").and_then(Value::as_object) {
                    let mut cur = serde_json::to_value(&limits).unwrap_or_default();
                    for (k, v) in l {
                        cur[k] = v.clone();
                    }
                    limits = serde_json::from_value(cur).map_err(|_| AppError::new(ErrorCode::ValidationFailed, "Uno dei limiti non è valido: controlla i numeri."))?;
                    put_setting(conn, "limits", &serde_json::to_string(&limits).unwrap_or_default())?;
                }
                if let Some(m) = args.get("model").and_then(Value::as_str) {
                    put_setting(conn, "model", m)?;
                }
                audit(store, Actor::User, "task.settings", "task_setting", "limits", json!({"limits": limits}))?;
                let (limits, model) = get_setting(conn)?;
                Ok(json!({"limits": limits, "model": model}))
            }
            "task_consent_get" => {
                let row: Option<(String, Option<String>, String)> = conn
                    .query_row("SELECT granted_at, revoked_at, excluded_json FROM project_consent WHERE project_id = ?1", [arg(args, "project_id")], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?;
                Ok(match row {
                    Some((g, r, ex)) => json!({"granted": r.is_none(), "granted_at": g, "revoked_at": r, "excluded": json_col(Some(ex)), "default_excluded": crate::workdir::DEFAULT_EXCLUDED}),
                    None => json!({"granted": false, "excluded": [], "default_excluded": crate::workdir::DEFAULT_EXCLUDED}),
                })
            }
            "task_consent_set" => {
                let pid = arg(args, "project_id");
                plutonio_core::projects::get(conn, pid)?;
                let now = now_utc(conn)?;
                let excluded = args.get("excluded").cloned().unwrap_or(json!([]));
                if args["granted"] == true {
                    conn.execute(
                        "INSERT INTO project_consent (project_id, granted_at, excluded_json) VALUES (?1, ?2, ?3)
                         ON CONFLICT (project_id) DO UPDATE SET granted_at = excluded.granted_at, revoked_at = NULL, excluded_json = excluded.excluded_json",
                        params![pid, now, excluded.to_string()],
                    )?;
                    audit(store, Actor::User, "task.consent_granted", "project", pid, json!({"excluded": excluded}))?;
                } else {
                    conn.execute("UPDATE project_consent SET revoked_at = ?1 WHERE project_id = ?2 AND revoked_at IS NULL", params![now, pid])?;
                    audit(store, Actor::User, "task.consent_revoked", "project", pid, json!({}))?;
                }
                self.task("task_consent_get", &json!({"project_id": pid}))
            }
            "task_plan" => {
                let pid = arg(args, "project_id").to_string();
                let request = arg(args, "request").to_string();
                let answers: Vec<String> = args.get("answers").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
                self.spawn("plan", None, move |w, e, timeout| {
                    let (limits, model) = get_setting(w.conn())?;
                    profile::refresh_all(w.conn())?;
                    let knowledge = plutonio_brain::lessons::for_tasks(w, &pid)?;
                    let p = Planner { conn: w.conn(), provider: &*e.model, masker: w.masker(), model, timeout, limits, knowledge };
                    Ok(serde_json::to_value(p.propose(&pid, &request, &answers)?).unwrap_or_default())
                })
            }
            "task_approve" => {
                let id = plan::approve(conn, store.masker(), arg(args, "run_id"), arg(args, "plan_hash"), args["explicit"] == true)?;
                Ok(json!({"approval_id": id}))
            }
            "task_start" => {
                let run = arg(args, "run_id").to_string();
                let r2 = run.clone();
                self.spawn("start", Some(run), move |w, e, timeout| {
                    let (_, model) = get_setting(w.conn())?;
                    let verifier = ModelVerifier { provider: &*e.model, masker: w.masker(), model: model.clone(), timeout };
                    let out = Executor { store: w, runner: &*e.runner, verifier: &verifier, model, cancel: e.cancel.clone() }.run(&r2)?;
                    Ok(serde_json::to_value(out).unwrap_or_default())
                })
            }
            "task_job" => {
                let j = self.job.lock().expect("lavoro");
                Ok(json!({"running": j.running, "action": j.action, "run_id": j.run_id, "result": j.result,
                          "error": j.error.as_ref().map(|e| json!({"code": e.code, "message": e.message}))}))
            }
            "task_cancel" => {
                let running = self.busy();
                if let Some(e) = &self.engine {
                    if running {
                        e.cancel.store(true, Ordering::SeqCst);
                    }
                }
                Ok(json!({"cancelling": running}))
            }
            "task_list" => {
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50) as i64;
                let pid = args.get("project_id").and_then(Value::as_str);
                let mut st = conn.prepare(
                    "SELECT r.id, r.project_id, r.state, r.changes_state, r.cost_usd_total, r.created_at, r.finished_at, json_extract(p.plan_json, '$.request'), json_extract(r.result_json, '$.outcome')
                     FROM task_run r JOIN task_plan p ON p.id = r.plan_id WHERE (?1 IS NULL OR r.project_id = ?1) ORDER BY r.created_at DESC, r.id DESC LIMIT ?2",
                )?;
                let rows = st
                    .query_map(params![pid, limit], |r| {
                        Ok(json!({"run_id": r.get::<_, String>(0)?, "project_id": r.get::<_, String>(1)?, "state": r.get::<_, String>(2)?, "changes_state": r.get::<_, String>(3)?,
                                  "cost_usd": r.get::<_, f64>(4)?, "created_at": r.get::<_, String>(5)?, "finished_at": r.get::<_, Option<String>>(6)?,
                                  "request": r.get::<_, Option<String>>(7)?, "outcome": r.get::<_, Option<String>>(8)?}))
                    })?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                Ok(json!({"runs": rows}))
            }
            "task_get" => self.get(arg(args, "run_id")),
            "task_apply" => {
                if self.busy() {
                    return Err(AppError::new(ErrorCode::Conflict, "Un compito sta lavorando: aspetta che finisca."));
                }
                let run = arg(args, "run_id");
                changes::confirm_apply(store, run)?;
                let n = changes::apply(store, run)?;
                Ok(json!({"applied": n}))
            }
            "task_revert" => Ok(json!({"reverted": changes::revert(store, arg(args, "run_id"))?})),
            "task_discard" => {
                changes::discard(store, arg(args, "run_id"))?;
                Ok(json!({"discarded": true}))
            }
            "task_change_diff" => self.diff(arg(args, "run_id"), arg(args, "path")),
            _ => Err(AppError::new(ErrorCode::ValidationFailed, "Plutonio non conosce questo comando.")),
        }
    }

    fn get(&self, run: &str) -> Result<Value> {
        let conn = self.store().conn();
        let row = conn
            .query_row(
                "SELECT r.project_id, r.state, r.changes_state, r.cost_usd_total, r.result_json, r.error_json, r.created_at, r.started_at, r.finished_at,
                        p.plan_json, p.needs_confirmation, r.approval_id IS NOT NULL
                 FROM task_run r JOIN task_plan p ON p.id = r.plan_id WHERE r.id = ?1",
                [run],
                |r| {
                    Ok(json!({"run_id": run, "project_id": r.get::<_, String>(0)?, "state": r.get::<_, String>(1)?, "changes_state": r.get::<_, String>(2)?,
                              "cost_usd": r.get::<_, f64>(3)?, "result": json_col(r.get(4)?), "error": json_col(r.get(5)?), "created_at": r.get::<_, String>(6)?,
                              "started_at": r.get::<_, Option<String>>(7)?, "finished_at": r.get::<_, Option<String>>(8)?, "plan": json_col(r.get(9)?),
                              "needs_confirmation": r.get::<_, i64>(10)? == 1, "approved": r.get::<_, bool>(11)?}))
                },
            )
            .optional()?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Compito non trovato."))?;
        let mut v = row;
        let mut st = conn.prepare("SELECT step_id, state, attempts, cost_usd, turns, duration_ms, error, output_text FROM task_step WHERE run_id = ?1 ORDER BY CAST(substr(step_id, 2) AS INTEGER)")?;
        v["steps"] = json!(st
            .query_map([run], |r| Ok(json!({"step_id": r.get::<_, String>(0)?, "state": r.get::<_, String>(1)?, "attempts": r.get::<_, i64>(2)?, "cost_usd": r.get::<_, Option<f64>>(3)?,
                                             "turns": r.get::<_, Option<i64>>(4)?, "duration_ms": r.get::<_, Option<i64>>(5)?, "error": r.get::<_, Option<String>>(6)?, "output": r.get::<_, Option<String>>(7)?})))?
            .collect::<std::result::Result<Vec<_>, _>>()?);
        let mut st = conn.prepare("SELECT event_json FROM task_event WHERE run_id = ?1 ORDER BY at, step_id, seq LIMIT 1000")?;
        v["events"] = json!(st.query_map([run], |r| r.get::<_, String>(0))?.filter_map(|x| x.ok()).map(|x| json_col(Some(x))).collect::<Vec<_>>());
        let mut st = conn.prepare("SELECT path, change, backup_verified FROM task_change WHERE run_id = ?1 ORDER BY path")?;
        v["changes"] = json!(st.query_map([run], |r| Ok(json!({"path": r.get::<_, String>(0)?, "change": r.get::<_, String>(1)?, "backup_verified": r.get::<_, i64>(2)? == 1})))?
            .collect::<std::result::Result<Vec<_>, _>>()?);
        Ok(v)
    }

    /// Testo prima e dopo di un file cambiato (solo file registrati fra le modifiche del compito).
    fn diff(&self, run: &str, path: &str) -> Result<Value> {
        let store = self.store();
        let (change, work, root): (String, String, String) = store
            .conn()
            .query_row(
                "SELECT c.change, r.workdir_path, p.root_path FROM task_change c JOIN task_run r ON r.id = c.run_id JOIN project p ON p.id = r.project_id WHERE c.run_id = ?1 AND c.path = ?2",
                params![run, path],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Questo file non è tra quelli cambiati dal compito."))?;
        let read = |p: PathBuf| std::fs::read(p).ok().map(|b| store.masker().mask_text(&String::from_utf8_lossy(&b).chars().take(200_000).collect::<String>()));
        let backup = store.data_dir().join(format!("tasks/{run}/backup/{path}"));
        let before = if change == "added" { None } else { read(PathBuf::from(&root).join(path)).or_else(|| read(backup)) };
        let after = if change == "deleted" { None } else { read(store.data_dir().join(work).join(path)) };
        Ok(json!({"path": path, "change": change, "before": before, "after": after}))
    }

    fn spawn<F>(&mut self, action: &str, run_id: Option<String>, f: F) -> Result<Value>
    where
        F: FnOnce(&Store, &TaskEngine, Duration) -> Result<Value> + Send + 'static,
    {
        if self.busy() {
            return Err(AppError::new(ErrorCode::Conflict, "Un compito sta già lavorando: aspetta che finisca o fermalo."));
        }
        if self.inner.inner().busy() {
            return Err(AppError::new(ErrorCode::Conflict, "«Crea» sta lavorando con Claude Code: aspetta che finisca."));
        }
        let engine = self.engine.as_ref().ok_or_else(not_available)?;
        let e = TaskEngine { model: engine.model.clone(), runner: engine.runner.clone(), cancel: engine.cancel.clone() };
        e.cancel.store(false, Ordering::SeqCst);
        let worker = self.store().worker()?;
        let timeout = self.timeout;
        *self.job.lock().expect("lavoro") = Job { running: true, action: action.into(), run_id: run_id.clone(), result: None, error: None };
        let shared = self.job.clone();
        std::thread::spawn(move || {
            let out = f(&worker, &e, timeout);
            let mut j = shared.lock().expect("lavoro");
            match out {
                Ok(v) => {
                    if j.run_id.is_none() {
                        j.run_id = v["run_id"].as_str().map(String::from);
                    }
                    j.result = Some(v);
                }
                Err(err) => j.error = Some(err),
            }
            e.cancel.store(false, Ordering::SeqCst);
            j.running = false;
        });
        Ok(json!({"started": action}))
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

/// Il Second Brain (Fase 7) sta sopra i compiti.
impl plutonio_brain::host::Inner for TaskHost {
    fn handle(&mut self, request: &Value) -> Result<Value> {
        TaskHost::handle(self, request)
    }
    fn store(&self) -> &Store {
        TaskHost::store(self)
    }
    fn store_mut(&mut self) -> &mut Store {
        self.inner.inner_mut().app_mut().store_mut()
    }
    fn log(&self, level: &str, message: &str) {
        self.inner.inner().app().log(level, message)
    }
}

impl TaskHost {
    /// Modello per le domande al Second Brain: lo stesso Claude Code dei compiti.
    pub fn model(&self) -> Option<Arc<dyn ModelProvider + Send + Sync>> {
        self.engine.as_ref().map(|e| e.model.clone())
    }
}
