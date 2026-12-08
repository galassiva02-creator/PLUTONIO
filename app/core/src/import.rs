//! Importazione nel catalogo (Fase 2, `specs/phase-2-blueprint.md`).
//!
//! Il lavoro pesante (lettura, impronte, riconoscimento) avviene in un filo
//! separato che non tocca il database. Il salvataggio avviene tutto insieme,
//! in una sola transazione, quando l'interfaccia chiede lo stato: se qualcosa
//! va storto o l'utente annulla, nel catalogo non resta nulla a metà.
//!
//! Questo modulo non contiene codice di rete: chi apre l'app gli consegna, se
//! vuole, un `RemoteSource` (il modulo `plutonio-fetch`).
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::catalog;
use crate::error::{AppError, ErrorCode, Result};
use crate::store::Store;
use plutonio_import::blobs::BlobStore;
use plutonio_import::inventory::{self, EntryKind, Inventory};
use plutonio_import::parse::{self, Parsed, SourceMeta};
use plutonio_import::{gitmeta, rules, ImportError, Limits};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Dati di un repository letti dal servizio che lo ospita.
#[derive(Debug, Clone, Default)]
pub struct RepoInfo {
    pub full_name: String,
    pub html_url: String,
    pub default_branch: String,
    /// Identificatore SPDX dichiarato dal servizio, se c'è.
    pub license_spdx: Option<String>,
    pub stars: Option<u64>,
    pub forks: Option<u64>,
    pub pushed_at: Option<String>,
    pub archived: Option<bool>,
    /// Nome della fonte dei dati, per esempio `github_rest_api`.
    pub source: String,
}

/// L'unico punto da cui passa la rete. Implementato fuori dal core.
pub trait RemoteSource: Send + Sync {
    fn repo_info(&self, repo: &str) -> Result<RepoInfo>;
    /// Trasforma un ramo o un tag nel commit esatto (40 caratteri esadecimali).
    fn resolve_commit(&self, repo: &str, reference: &str) -> Result<String>;
    /// Scarica l'archivio zip del commit in `dest`; restituisce i byte scritti.
    fn download_archive(&self, repo: &str, commit_sha: &str, dest: &Path, max_bytes: u64, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<u64>;
    /// Numero di richieste di rete fatte finora (per mostrarlo e misurarlo).
    fn requests_made(&self) -> u64;
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Github {
        repo: String,
        #[serde(default, rename = "ref")]
        reference: Option<String>,
    },
    LocalDir {
        path: String,
        #[serde(default)]
        declared_url: Option<String>,
    },
    Archive {
        path: String,
        #[serde(default)]
        declared_url: Option<String>,
    },
}

impl Source {
    fn kind(&self) -> &'static str {
        match self {
            Source::Github { .. } => "github",
            Source::LocalDir { .. } => "local_dir",
            Source::Archive { .. } => "archive",
        }
    }
    fn reference(&self) -> String {
        match self {
            Source::Github { repo, .. } => repo.clone(),
            Source::LocalDir { path, .. } | Source::Archive { path, .. } => path.clone(),
        }
    }
}

struct Shared {
    phase: &'static str,
    done: u64,
    total: u64,
    outcome: Option<std::result::Result<Prepared, AppError>>,
}

struct Job {
    cancel: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
}

pub(crate) struct Prepared {
    pub(crate) inv: Inventory,
    pub(crate) parsed: Parsed,
    pub(crate) meta: SourceMeta,
    pub(crate) locator: String,
    pub(crate) url_origin: Option<&'static str>,
    pub(crate) resolved_ref: Option<String>,
    pub(crate) metrics: Option<RepoInfo>,
    pub(crate) started: Instant,
}

#[derive(Default)]
pub struct Importer {
    remote: Option<Arc<dyn RemoteSource>>,
    jobs: HashMap<String, Job>,
    limits: Limits,
    backed_up: bool,
}

fn from_import(e: ImportError) -> AppError {
    let code = match e.code {
        "archive_invalid" => ErrorCode::ArchiveInvalid,
        "limit_exceeded" => ErrorCode::LimitExceeded,
        "cancelled" => ErrorCode::Cancelled,
        _ => ErrorCode::SourceUnreadable,
    };
    AppError::new(code, e.message)
}

fn not_found(what: &str) -> AppError {
    AppError::new(ErrorCode::NotFound, format!("{what} non trovato."))
}

pub(crate) fn blob_store(data_dir: &Path) -> BlobStore {
    BlobStore::new(&data_dir.join("blobs"))
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Importer {
    pub fn set_remote(&mut self, remote: Arc<dyn RemoteSource>) {
        self.remote = Some(remote);
    }

    /// Vero se un'importazione è in corso (il ripristino di un backup va rimandato).
    pub fn is_busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }

    fn remote(&self) -> Result<Arc<dyn RemoteSource>> {
        self.remote.clone().ok_or_else(|| {
            AppError::new(ErrorCode::NetworkUnavailable, "Questa versione di Plutonio non può usare Internet: puoi importare solo cartelle e file .zip.")
        })
    }

    /// All'avvio: i lavori rimasti «in corso» da una chiusura improvvisa sono falliti.
    pub fn recover(store: &Store) -> Result<()> {
        let now = audit_log::now_utc(store.conn())?;
        let error = json!({"code": "cancelled", "message": "Importazione interrotta dalla chiusura del programma. Nessun dato è stato salvato.", "details": {}, "retryable": true});
        store.conn().execute(
            "UPDATE import_job SET status = 'failed', error_json = ?1, finished_at = ?2 WHERE status = 'running'",
            params![error.to_string(), now],
        )?;
        let _ = std::fs::remove_dir_all(store.data_dir().join("staging"));
        Ok(())
    }

    // ------------------------------------------------------------ anteprima

    pub fn preview(&mut self, store: &mut Store, source: Source) -> Result<Value> {
        let job_id = ulid::Ulid::generate().to_string();
        let now = audit_log::now_utc(store.conn())?;
        let mut preview = match &source {
            Source::Github { repo, reference } => {
                let remote = self.remote()?;
                let before = remote.requests_made();
                let info = remote.repo_info(repo)?;
                let wanted = reference.clone().unwrap_or_else(|| info.default_branch.clone());
                let commit = if is_sha(&wanted) { wanted.clone() } else { remote.resolve_commit(repo, &wanted)? };
                if !is_sha(&commit) {
                    return Err(AppError::new(ErrorCode::SourceNotFound, "GitHub non ha trovato una versione valida per questo ramo o tag."));
                }
                let license = match info.license_spdx.as_deref() {
                    Some(spdx) => json!({"value": spdx, "evidence": format!("GitHub REST API, campo license.spdx_id, letto il {now}"), "scope": "repository", "origin": "declared"}),
                    None => json!({"value": "unknown", "evidence": null, "scope": "unknown", "origin": "extracted"}),
                };
                let mut metrics = Map::new();
                metrics.insert("observed_at".into(), json!(now));
                metrics.insert("source".into(), json!(info.source));
                if let Some(v) = info.stars {
                    metrics.insert("stars".into(), json!(v));
                }
                if let Some(v) = info.forks {
                    metrics.insert("forks".into(), json!(v));
                }
                if let Some(v) = &info.pushed_at {
                    metrics.insert("pushed_at".into(), json!(v));
                }
                if let Some(v) = info.archived {
                    metrics.insert("archived".into(), json!(v));
                }
                let mut warnings = Vec::new();
                if info.archived == Some(true) {
                    warnings.push("Il repository è archiviato: non riceve più aggiornamenti.".to_string());
                }
                if info.license_spdx.is_none() {
                    warnings.push("GitHub non dichiara una licenza per questo repository.".to_string());
                }
                json!({
                    "source": {"kind": "github", "repo": info.full_name, "ref": wanted},
                    "display_name": info.full_name,
                    "commit_sha": commit,
                    "resolved_ref": wanted,
                    "file_count": "unknown",
                    "total_bytes": "unknown",
                    "declared_license": license,
                    "metrics": metrics,
                    "warnings": warnings,
                    "network_requests": remote.requests_made() - before,
                })
            }
            Source::LocalDir { path, .. } => {
                let root = PathBuf::from(path);
                let (files, bytes, license, mut warnings) = quick_dir_summary(&root, &self.limits)?;
                let git = gitmeta::read(&root);
                if git.commit_sha.is_none() {
                    warnings.push("La cartella non è un clone Git leggibile: la versione sarà identificata solo dall'impronta del contenuto.".to_string());
                }
                json!({
                    "source": source_json(&source),
                    "display_name": root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone()),
                    "commit_sha": git.commit_sha.unwrap_or_else(|| "unknown".to_string()),
                    "resolved_ref": git.branch,
                    "file_count": files,
                    "total_bytes": bytes,
                    "declared_license": license,
                    "warnings": warnings,
                    "network_requests": 0,
                })
            }
            Source::Archive { path, .. } => {
                let file_path = PathBuf::from(path);
                let (files, bytes, warnings) = quick_zip_summary(&file_path, &self.limits)?;
                json!({
                    "source": source_json(&source),
                    "display_name": file_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone()),
                    "commit_sha": "unknown",
                    "resolved_ref": null,
                    "file_count": files,
                    "total_bytes": bytes,
                    "declared_license": {"value": "unknown", "evidence": null, "scope": "unknown", "origin": "extracted"},
                    "warnings": warnings,
                    "network_requests": 0,
                })
            }
        };
        preview["job_id"] = json!(job_id);
        if let Some(commit) = preview["commit_sha"].as_str().filter(|c| is_sha(c)) {
            let (kind, locator) = locator_of(&source, preview["display_name"].as_str().unwrap_or(""));
            let seen: Option<String> = store
                .conn()
                .query_row(
                    "SELECT i.id FROM import i JOIN source_repository r ON r.id = i.repository_id WHERE r.kind = ?1 AND r.url = ?2 AND i.commit_sha = ?3 LIMIT 1",
                    params![kind, locator, commit],
                    |r| r.get(0),
                )
                .optional()?;
            preview["already_imported"] = json!(seen.is_some());
        }
        let masker = store.masker().clone();
        let tx = store.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO import_job (id, source_kind, source_ref, status, preview_json, created_at) VALUES (?1, ?2, ?3, 'previewed', ?4, ?5)",
            params![job_id, source.kind(), source.reference(), preview.to_string(), now],
        )?;
        audit_log::append(&tx, &masker, NewEvent {
            actor: Actor::User,
            action: "import.previewed",
            subject_type: Some("import_job"),
            subject_id: Some(&job_id),
            outcome: Outcome::Ok,
            details: json!({"source_kind": source.kind(), "source": source.reference(), "commit_sha": preview["commit_sha"], "network_requests": preview["network_requests"]}),
        })?;
        tx.commit()?;
        Ok(preview)
    }

    // ------------------------------------------------------------ avvio

    pub fn start(&mut self, store: &mut Store, job_id: &str) -> Result<Value> {
        let row: Option<(String, String)> =
            store.conn().query_row("SELECT status, preview_json FROM import_job WHERE id = ?1", [job_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let (status, preview) = row.ok_or_else(|| not_found("Lavoro di importazione"))?;
        if status != "previewed" {
            return Err(AppError::new(ErrorCode::Conflict, "Questa importazione è già stata avviata o conclusa: chiedi una nuova anteprima."));
        }
        let preview: Value = serde_json::from_str(&preview).map_err(AppError::storage)?;
        let source: Source = serde_json::from_value(preview["source"].clone()).map_err(AppError::storage)?;
        let remote = match source {
            Source::Github { .. } => Some(self.remote()?),
            _ => None,
        };
        // Un backup automatico prima della prima importazione di ogni sessione.
        if !self.backed_up {
            store.snapshot("auto", "prima-di-importare")?;
            self.backed_up = true;
        }
        let now = audit_log::now_utc(store.conn())?;
        store.conn().execute("UPDATE import_job SET status = 'running', phase = 'avvio' WHERE id = ?1", [job_id])?;
        audit_log::append(store.conn(), store.masker(), NewEvent {
            actor: Actor::User,
            action: "import.started",
            subject_type: Some("import_job"),
            subject_id: Some(job_id),
            outcome: Outcome::Ok,
            details: json!({"source_kind": source.kind(), "source": source.reference(), "commit_sha": preview["commit_sha"]}),
        })?;

        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(Shared { phase: "avvio", done: 0, total: 0, outcome: None }));
        let ctx = WorkerCtx {
            job_id: job_id.to_string(),
            source,
            commit: preview["commit_sha"].as_str().filter(|c| is_sha(c)).map(str::to_string),
            display_name: preview["display_name"].as_str().unwrap_or("").to_string(),
            resolved_ref: preview["resolved_ref"].as_str().map(str::to_string),
            hosted_license: preview["declared_license"]["value"].as_str().filter(|v| *v != "unknown").and_then(|v| {
                (preview["declared_license"]["origin"] == "declared").then(|| (v.to_string(), preview["declared_license"]["evidence"].as_str().unwrap_or("").to_string()))
            }),
            metrics: preview.get("metrics").cloned(),
            data_dir: store.data_dir().to_path_buf(),
            remote,
            limits: self.limits,
            now,
        };
        let (c2, s2) = (cancel.clone(), shared.clone());
        std::thread::Builder::new()
            .name("plutonio-import".into())
            .spawn(move || {
                let outcome = run(&ctx, &c2, &s2);
                s2.lock().expect("stato del lavoro").outcome = Some(outcome);
            })
            .map_err(|e| AppError::new(ErrorCode::Internal, "Non sono riuscito ad avviare l'importazione. Riprova.").with_details(json!({"cause": e.to_string()})))?;
        self.jobs.insert(job_id.to_string(), Job { cancel, shared });
        self.status(store, job_id)
    }

    pub fn cancel(&mut self, store: &mut Store, job_id: &str) -> Result<Value> {
        match self.jobs.get(job_id) {
            Some(job) => job.cancel.store(true, Ordering::Relaxed),
            None => {
                // Un'anteprima mai avviata si può semplicemente scartare.
                let now = audit_log::now_utc(store.conn())?;
                store.conn().execute("UPDATE import_job SET status = 'cancelled', finished_at = ?2 WHERE id = ?1 AND status = 'previewed'", params![job_id, now])?;
            }
        }
        self.status(store, job_id)
    }

    // ------------------------------------------------------------ stato e salvataggio

    pub fn status(&mut self, store: &mut Store, job_id: &str) -> Result<Value> {
        let finished = match self.jobs.get(job_id) {
            Some(job) => job.shared.lock().expect("stato del lavoro").outcome.take(),
            None => None,
        };
        if let Some(outcome) = finished {
            self.jobs.remove(job_id);
            let saved = outcome.and_then(|prepared| {
                let new_blobs = prepared.inv.new_blobs.clone();
                save(store, job_id, prepared).inspect_err(|_| {
                    let blobs = blob_store(store.data_dir());
                    for hash in &new_blobs {
                        blobs.remove(hash);
                    }
                })
            });
            let now = audit_log::now_utc(store.conn())?;
            match saved {
                Ok(result) => {
                    store.conn().execute(
                        "UPDATE import_job SET status = 'completed', phase = 'concluso', result_json = ?2, import_id = ?3, finished_at = ?4 WHERE id = ?1",
                        params![job_id, result.to_string(), result["import_id"].as_str(), now],
                    )?;
                }
                Err(e) => {
                    let cancelled = e.code == ErrorCode::Cancelled;
                    let error = serde_json::to_value(&e).unwrap_or(json!({}));
                    store.conn().execute(
                        "UPDATE import_job SET status = ?2, error_json = ?3, finished_at = ?4 WHERE id = ?1",
                        params![job_id, if cancelled { "cancelled" } else { "failed" }, error.to_string(), now],
                    )?;
                    audit_log::append(store.conn(), store.masker(), NewEvent {
                        actor: Actor::User,
                        action: if cancelled { "import.cancelled" } else { "import.failed" },
                        subject_type: Some("import_job"),
                        subject_id: Some(job_id),
                        outcome: if cancelled { Outcome::Ok } else { Outcome::Failed },
                        details: json!({"code": e.code, "message": e.message, "scripts_executed": false, "saved": false}),
                    })?;
                }
            }
        }
        let row = store
            .conn()
            .query_row(
                "SELECT status, phase, done_units, total_units, preview_json, result_json, error_json FROM import_job WHERE id = ?1",
                [job_id],
                |r| {
                    let parse = |s: Option<String>| s.and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
                    Ok(json!({
                        "job_id": job_id,
                        "status": r.get::<_, String>(0)?,
                        "phase": r.get::<_, String>(1)?,
                        "done": r.get::<_, i64>(2)?,
                        "total": r.get::<_, i64>(3)?,
                        "preview": parse(r.get(4)?),
                        "result": parse(r.get(5)?),
                        "error": parse(r.get(6)?),
                    }))
                },
            )
            .optional()?;
        let mut status = row.ok_or_else(|| not_found("Lavoro di importazione"))?;
        if let Some(job) = self.jobs.get(job_id) {
            let s = job.shared.lock().expect("stato del lavoro");
            status["phase"] = json!(s.phase);
            status["done"] = json!(s.done);
            status["total"] = json!(s.total);
            status["cancel_requested"] = json!(job.cancel.load(Ordering::Relaxed));
        }
        Ok(status)
    }

    // ------------------------------------------------------------ aggiornamenti

    pub fn check_update(&mut self, store: &mut Store, repository_id: &str) -> Result<Value> {
        let (kind, url, last): (String, Option<String>, Option<String>) = store
            .conn()
            .query_row(
                "SELECT r.kind, r.url, (SELECT commit_sha FROM import WHERE repository_id = r.id ORDER BY imported_at DESC, id DESC LIMIT 1) FROM source_repository r WHERE r.id = ?1",
                [repository_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| not_found("Sorgente"))?;
        let repo = url.as_deref().and_then(|u| u.strip_prefix("https://github.com/")).filter(|_| kind == "github");
        let Some(repo) = repo else {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Il controllo degli aggiornamenti c'è solo per le fonti di GitHub: per cartelle e file .zip basta importarle di nuovo."));
        };
        let remote = self.remote()?;
        let info = remote.repo_info(repo)?;
        let current = remote.resolve_commit(repo, &info.default_branch)?;
        let now = audit_log::now_utc(store.conn())?;
        store.conn().execute("UPDATE source_repository SET last_checked_at = ?2 WHERE id = ?1", params![repository_id, now])?;
        insert_metric(store.conn(), repository_id, &now, &info)?;
        audit_log::append(store.conn(), store.masker(), NewEvent {
            actor: Actor::User,
            action: "source.checked",
            subject_type: Some("source_repository"),
            subject_id: Some(repository_id),
            outcome: Outcome::Ok,
            details: json!({"imported_commit": last, "current_commit": current}),
        })?;
        Ok(json!({"repository_id": repository_id, "repo": repo, "branch": info.default_branch, "imported_commit": last, "current_commit": current, "update_available": last.as_deref() != Some(current.as_str()), "checked_at": now}))
    }
}

fn source_json(source: &Source) -> Value {
    match source {
        Source::Github { repo, reference } => match reference {
            Some(r) => json!({"kind": "github", "repo": repo, "ref": r}),
            None => json!({"kind": "github", "repo": repo}),
        },
        Source::LocalDir { path, declared_url } | Source::Archive { path, declared_url } => {
            let mut v = json!({"kind": source.kind(), "path": path});
            if let Some(u) = declared_url {
                v["declared_url"] = json!(u);
            }
            v
        }
    }
}

/// (tipo, indirizzo o percorso) con cui la sorgente è registrata.
fn locator_of(source: &Source, display_name: &str) -> (&'static str, String) {
    match source {
        Source::Github { repo, .. } => {
            let name = if display_name.contains('/') { display_name } else { repo };
            ("github", format!("https://github.com/{name}"))
        }
        Source::LocalDir { path, .. } => ("local_dir", normalize_path(path)),
        Source::Archive { path, .. } => ("archive", normalize_path(path)),
    }
}

fn normalize_path(path: &str) -> String {
    std::fs::canonicalize(path).map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or_else(|_| path.to_string())
}

/// Conteggio veloce di una cartella per l'anteprima: nessun file viene letto per intero.
fn quick_dir_summary(root: &Path, limits: &Limits) -> Result<(u64, u64, Value, Vec<String>)> {
    let meta = std::fs::symlink_metadata(root).map_err(|_| AppError::new(ErrorCode::SourceUnreadable, "La cartella indicata non esiste o non è leggibile."))?;
    if !meta.is_dir() {
        return Err(AppError::new(ErrorCode::SourceUnreadable, "Il percorso indicato non è una cartella."));
    }
    let (mut files, mut bytes) = (0u64, 0u64);
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.filter_map(|e| e.ok()) {
            let Ok(m) = std::fs::symlink_metadata(entry.path()) else { continue };
            let name = entry.file_name();
            if m.file_type().is_dir() {
                if name != ".git" && name != "node_modules" {
                    stack.push(entry.path());
                }
            } else if m.file_type().is_file() {
                files += 1;
                bytes += m.len();
            }
        }
        if files > limits.max_files {
            break;
        }
    }
    let mut warnings = Vec::new();
    if files > limits.max_files {
        warnings.push(format!("La cartella contiene più di {} file: l'importazione verrà fermata.", limits.max_files));
    }
    if bytes > limits.max_total_bytes {
        warnings.push("La cartella supera la dimensione massima: l'importazione verrà fermata.".to_string());
    }
    let mut license = json!({"value": "unknown", "evidence": null, "scope": "unknown", "origin": "extracted"});
    let mut found = false;
    if let Ok(rd) = std::fs::read_dir(root) {
        let mut names: Vec<String> = rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| rules::is_license_file(n)).collect();
        names.sort();
        if let Some(name) = names.first() {
            found = true;
            let path = root.join(name);
            let is_file = std::fs::symlink_metadata(&path).map(|m| m.is_file() && m.len() < 1024 * 1024).unwrap_or(false);
            let detected = if is_file { std::fs::read(&path).ok().and_then(|b| rules::detect_license(&String::from_utf8_lossy(&b))) } else { None };
            license = json!({"value": detected.unwrap_or("unknown"), "evidence": name, "scope": "repository", "origin": if detected.is_some() { "inferred" } else { "extracted" }});
        }
    }
    if !found {
        warnings.push("Nessun file di licenza alla radice.".to_string());
    }
    Ok((files, bytes, license, warnings))
}

fn quick_zip_summary(path: &Path, limits: &Limits) -> Result<(u64, u64, Vec<String>)> {
    let meta = std::fs::metadata(path).map_err(|_| AppError::new(ErrorCode::SourceUnreadable, "Il file indicato non esiste o non è leggibile."))?;
    if !meta.is_file() {
        return Err(AppError::new(ErrorCode::SourceUnreadable, "Il percorso indicato non è un file."));
    }
    if meta.len() > limits.max_archive_bytes {
        return Err(AppError::new(ErrorCode::LimitExceeded, format!("L'archivio supera la dimensione massima di {} MB.", limits.max_archive_bytes / (1024 * 1024))));
    }
    let file = std::fs::File::open(path).map_err(AppError::io)?;
    let (files, bytes) = inventory::zip_summary(file).map_err(from_import)?;
    let mut warnings = Vec::new();
    if files > limits.max_files || bytes > limits.max_total_bytes {
        warnings.push("L'archivio supera i limiti consentiti: l'importazione verrà fermata.".to_string());
    }
    warnings.push("Un archivio non dice da dove viene: la provenienza registrata sarà il percorso del file e la sua impronta.".to_string());
    Ok((files, bytes, warnings))
}

// ---------------------------------------------------------------- lavoro in secondo piano

struct WorkerCtx {
    job_id: String,
    source: Source,
    commit: Option<String>,
    display_name: String,
    resolved_ref: Option<String>,
    hosted_license: Option<(String, String)>,
    metrics: Option<Value>,
    data_dir: PathBuf,
    remote: Option<Arc<dyn RemoteSource>>,
    limits: Limits,
    now: String,
}

fn set_phase(shared: &Mutex<Shared>, phase: &'static str, total: u64) {
    let mut s = shared.lock().expect("stato del lavoro");
    s.phase = phase;
    s.done = 0;
    s.total = total;
}

/// Legge, calcola le impronte e riconosce i componenti. Non tocca il database.
fn run(ctx: &WorkerCtx, cancel: &AtomicBool, shared: &Mutex<Shared>) -> std::result::Result<Prepared, AppError> {
    let started = Instant::now();
    let blobs = blob_store(&ctx.data_dir);
    let progress = |n: u64| {
        shared.lock().expect("stato del lavoro").done = n;
    };
    let (locator_kind, locator) = locator_of(&ctx.source, &ctx.display_name);
    let (inv, repository_url, url_origin, commit, identity) = match &ctx.source {
        Source::Github { repo, .. } => {
            let remote = ctx.remote.as_ref().ok_or_else(|| AppError::new(ErrorCode::NetworkUnavailable, "Questa versione di Plutonio non può usare Internet."))?;
            let commit = ctx.commit.clone().ok_or_else(|| AppError::new(ErrorCode::Internal, "Anteprima senza commit."))?;
            let staging = ctx.data_dir.join("staging");
            std::fs::create_dir_all(&staging).map_err(AppError::io)?;
            let zip_path = staging.join(format!("{}.zip", ctx.job_id));
            set_phase(shared, "scaricamento", ctx.limits.max_archive_bytes);
            let downloaded = remote.download_archive(repo, &commit, &zip_path, ctx.limits.max_archive_bytes, cancel, &progress);
            let result = downloaded.and_then(|_| {
                set_phase(shared, "inventario", 0);
                let file = std::fs::File::open(&zip_path).map_err(AppError::io)?;
                inventory::scan_zip(file, &blobs, &ctx.limits, cancel, &progress).map_err(from_import)
            });
            let _ = std::fs::remove_file(&zip_path);
            (result?, Some(locator.clone()), Some("extracted"), Some(commit), format!("github:{}", locator.to_ascii_lowercase()))
        }
        Source::LocalDir { path, declared_url } => {
            set_phase(shared, "inventario", 0);
            let root = PathBuf::from(path);
            let git = gitmeta::read(&root);
            let inv = inventory::scan_dir(&root, &blobs, &ctx.limits, cancel, &progress).map_err(from_import)?;
            let (url, origin) = match (declared_url, git.origin_url) {
                (Some(u), _) => (Some(u.clone()), Some("user")),
                (None, Some(u)) => (Some(u), Some("extracted")),
                (None, None) => (None, None),
            };
            (inv, url, origin, git.commit_sha, format!("local_dir:{locator}"))
        }
        Source::Archive { path, declared_url } => {
            set_phase(shared, "inventario", 0);
            let file = std::fs::File::open(path).map_err(|_| AppError::new(ErrorCode::SourceUnreadable, "Il file indicato non esiste o non è leggibile."))?;
            let inv = inventory::scan_zip(file, &blobs, &ctx.limits, cancel, &progress).map_err(from_import)?;
            (inv, declared_url.clone(), declared_url.as_ref().map(|_| "user"), None, format!("archive:{locator}"))
        }
    };
    let cleanup = |e: AppError| {
        for hash in &inv.new_blobs {
            blobs.remove(hash);
        }
        e
    };
    if cancel.load(Ordering::Relaxed) {
        return Err(cleanup(AppError::new(ErrorCode::Cancelled, "Importazione annullata.")));
    }
    set_phase(shared, "riconoscimento", inv.file_count());
    let meta = SourceMeta {
        kind: locator_kind,
        repository_url,
        commit_sha: commit,
        identity,
        display_name: ctx.display_name.clone(),
        imported_at: ctx.now.clone(),
        hosted_license: ctx.hosted_license.clone(),
    };
    let parsed = parse::parse(&inv, &blobs, &meta);
    if cancel.load(Ordering::Relaxed) {
        return Err(cleanup(AppError::new(ErrorCode::Cancelled, "Importazione annullata.")));
    }
    set_phase(shared, "salvataggio", parsed.records.len() as u64);
    let metrics = ctx.metrics.as_ref().map(|m| RepoInfo {
        stars: m["stars"].as_u64(),
        forks: m["forks"].as_u64(),
        pushed_at: m["pushed_at"].as_str().map(str::to_string),
        archived: m["archived"].as_bool(),
        source: m["source"].as_str().unwrap_or("").to_string(),
        ..Default::default()
    });
    Ok(Prepared { inv, parsed, meta, locator, url_origin, resolved_ref: ctx.resolved_ref.clone(), metrics, started })
}

fn insert_metric(conn: &Connection, repository_id: &str, now: &str, info: &RepoInfo) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO repository_metric (repository_id, observed_at, source, stars, forks, pushed_at, archived) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![repository_id, now, info.source, info.stars.map(|v| v as i64), info.forks.map(|v| v as i64), info.pushed_at, info.archived],
    )?;
    Ok(())
}

/// Salva tutto in una sola transazione: o entra tutto, o non entra nulla.
pub(crate) fn save(store: &mut Store, job_id: &str, p: Prepared) -> Result<Value> {
    let masker = store.masker().clone();
    let now = audit_log::now_utc(store.conn())?;
    let tx = store.conn_mut().transaction()?;

    // Sorgente.
    let kind = p.meta.kind;
    let hosted = p.meta.hosted_license.as_ref().map(|(v, _)| v.as_str()).unwrap_or("unknown");
    let existing: Option<String> = tx.query_row("SELECT id FROM source_repository WHERE kind = ?1 AND url = ?2", params![kind, p.locator], |r| r.get(0)).optional()?;
    let repository_id = match existing {
        Some(id) => {
            tx.execute(
                "UPDATE source_repository SET declared_license = ?2, last_checked_at = ?3, display_name = ?4 WHERE id = ?1",
                params![id, hosted, now, p.meta.display_name],
            )?;
            id
        }
        None => {
            let id = ulid::Ulid::generate().to_string();
            tx.execute(
                "INSERT INTO source_repository (id, kind, url, declared_license, first_seen_at, last_checked_at, display_name, url_origin) VALUES (?1,?2,?3,?4,?5,?5,?6,?7)",
                params![id, kind, p.locator, hosted, now, p.meta.display_name, p.url_origin],
            )?;
            id
        }
    };

    // Importazione.
    let import_id = ulid::Ulid::generate().to_string();
    let content_hash = p.inv.content_hash();
    tx.execute(
        "INSERT INTO import (id, repository_id, commit_sha, imported_at, importer_version, scripts_executed, file_count, total_bytes, content_hash, resolved_ref)
         VALUES (?1,?2,?3,?4,?5,0,?6,?7,?8,?9)",
        params![import_id, repository_id, p.meta.commit_sha, now, plutonio_import::IMPORTER_VERSION, p.inv.file_count() as i64, p.inv.total_bytes as i64, content_hash, p.resolved_ref],
    )?;

    // Inventario e file.
    let mut skipped: Vec<Value> = Vec::new();
    {
        let mut blob = tx.prepare(
            "INSERT INTO blob (hash, size_bytes, is_text, stored, created_at) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(hash) DO UPDATE SET stored = max(stored, excluded.stored)",
        )?;
        let mut file = tx.prepare("INSERT INTO source_file (import_id, path, entry_kind, blob_hash, size_bytes, skip_reason) VALUES (?1,?2,?3,?4,?5,?6)")?;
        for (path, e) in &p.inv.entries {
            if let Some(hash) = &e.hash {
                blob.execute(params![hash, e.size as i64, e.is_text, e.stored, now])?;
            }
            file.execute(params![import_id, path, e.kind.as_str(), e.hash, (e.kind == EntryKind::File).then_some(e.size as i64), e.skip_reason])?;
            match e.kind {
                EntryKind::Skipped => skipped.push(json!({"path": path, "reason": e.skip_reason.clone().unwrap_or_default()})),
                EntryKind::Symlink => skipped.push(json!({"path": path, "reason": "collegamento simbolico: non seguito"})),
                EntryKind::File if !e.stored => skipped.push(json!({"path": path, "reason": "oltre il limite di dimensione: conservata solo l'impronta"})),
                EntryKind::File => {}
            }
        }
    }

    // Componenti.
    let mut by_type: BTreeMap<String, u64> = BTreeMap::new();
    let mut version_of: HashMap<String, String> = HashMap::new();
    let (mut created, mut unchanged, mut surfaces) = (0u64, 0u64, 0u64);
    {
        let mut cfile = tx.prepare("INSERT OR IGNORE INTO component_file (version_id, path, blob_hash, role) VALUES (?1,?2,?3,?4)")?;
        for record in &p.parsed.records {
            if let Some(why) = catalog::validate_record(record) {
                return Err(AppError::new(ErrorCode::Internal, "Un componente trovato non ha il formato previsto: per sicurezza l'importazione è stata annullata.")
                    .with_details(json!({"cause": why, "path": record["source"]["path"]})));
            }
            let id = record["id"].as_str().unwrap_or_default();
            let (inserted, version_id) = catalog::insert_record_from(&tx, record, Some((&repository_id, &import_id)))?;
            *by_type.entry(record["component_type"].as_str().unwrap_or("unknown").to_string()).or_default() += 1;
            surfaces += record["version"]["executable_surfaces"].as_array().map(|a| a.len() as u64).unwrap_or(0);
            if catalog::is_unchanged(&inserted) {
                unchanged += 1;
            } else {
                created += 1;
                for f in p.parsed.files.get(id).into_iter().flatten() {
                    cfile.execute(params![version_id, f.path, f.hash, f.role])?;
                }
            }
            version_of.insert(id.to_string(), version_id);
        }
    }

    // Segnalazioni (senza ripetere quelle già note per la stessa sorgente).
    let mut by_rule: BTreeMap<String, u64> = BTreeMap::new();
    {
        let mut exists = tx.prepare(
            "SELECT 1 FROM finding f JOIN import i ON i.id = f.import_id
             WHERE i.repository_id = ?1 AND f.rule = ?2 AND f.path IS ?3 AND f.line IS ?4 AND f.message = ?5 AND f.version_id IS ?6 LIMIT 1",
        )?;
        let mut insert = tx.prepare(
            "INSERT INTO finding (id, import_id, version_id, rule, severity, path, line, excerpt, message, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )?;
        for f in &p.parsed.findings {
            *by_rule.entry(f.rule.to_string()).or_default() += 1;
            let version_id = f.component_id.as_ref().and_then(|id| version_of.get(id));
            let message = masker.mask_text(&f.message);
            if exists.exists(params![repository_id, f.rule, f.path, f.line, message, version_id])? {
                continue;
            }
            insert.execute(params![ulid::Ulid::generate().to_string(), import_id, version_id, f.rule, f.severity, f.path, f.line, masker.mask_text(&f.excerpt), message, now])?;
        }
    }

    // Appartenenza dichiarata dal marketplace (più plugin nella stessa cartella).
    {
        let mut exists = tx.prepare("SELECT 1 FROM edge WHERE type = 'contains' AND from_ref = ?1 AND to_ref = ?2 AND origin = 'declared' LIMIT 1")?;
        let mut insert = tx.prepare(
            "INSERT INTO edge (id, type, from_ref, to_ref, origin, created_at, rule, explanation) VALUES (?1, 'contains', ?2, ?3, 'declared', ?4, 'import', ?5)",
        )?;
        for (plugin, member) in &p.parsed.contains {
            let (Some(from), Some(to)) = (version_of.get(plugin), version_of.get(member)) else { continue };
            if exists.exists(params![from, to])? {
                continue;
            }
            insert.execute(params![ulid::Ulid::generate().to_string(), from, to, now, "L'elenco di plugin della fonte mette questa skill dentro questo plugin."])?;
        }
    }

    // Evidenze di licenza, voci di marketplace, metriche.
    for l in &p.parsed.licenses {
        tx.execute(
            "INSERT INTO license_evidence (import_id, scope, scope_path, value, evidence, origin, confidence, method) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![import_id, l.scope, l.scope_path, l.value, l.evidence, l.origin, l.confidence, l.method],
        )?;
    }
    for m in &p.parsed.marketplace {
        tx.execute(
            "INSERT OR REPLACE INTO marketplace_entry (import_id, marketplace_name, plugin_name, source_type, source_json, fetched) VALUES (?1,?2,?3,?4,?5,?6)",
            params![import_id, m.marketplace, m.plugin, m.source_type, m.source.to_string(), m.fetched],
        )?;
    }
    if let Some(info) = &p.metrics {
        insert_metric(&tx, &repository_id, &now, info)?;
    }
    // Pacchetto del Builder (Fase 4): la fiducia la dà Plutonio, non il file; l'approvazione resta a Valerio.
    if kind == "generated" {
        tx.execute("UPDATE component_version SET trust_level = 'generated_by_plutonio' WHERE import_id = ?1", [&import_id])?;
    }

    let result = json!({
        "job_id": job_id,
        "import_id": import_id,
        "repository_id": repository_id,
        "content_hash": content_hash,
        "file_count": p.inv.file_count(),
        "total_bytes": p.inv.total_bytes,
        "skipped": skipped,
        "components": by_type,
        "versions_created": created,
        "versions_unchanged": unchanged,
        "findings": by_rule,
        "executable_surfaces": surfaces,
        "scripts_executed": 0,
        "duration_ms": p.started.elapsed().as_millis() as u64,
    });
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "import.completed",
        subject_type: Some("import"),
        subject_id: Some(&import_id),
        outcome: Outcome::Ok,
        details: json!({
            "job_id": job_id, "source_kind": kind, "source": p.locator, "commit_sha": p.meta.commit_sha, "content_hash": content_hash,
            "files": p.inv.file_count(), "components": result["components"], "versions_created": created, "versions_unchanged": unchanged,
            "findings": result["findings"], "executable_surfaces": surfaces, "scripts_executed": false
        }),
    })?;
    tx.commit()?;
    Ok(result)
}

// ---------------------------------------------------------------- consultazione

pub fn source_list(store: &Store) -> Result<Value> {
    let mut stmt = store.conn().prepare(
        "SELECT r.id, r.kind, r.url, r.display_name, r.declared_license, r.first_seen_at, r.last_checked_at, r.url_origin,
                (SELECT count(*) FROM component c WHERE c.source_repository_id = r.id AND c.archived_at IS NULL),
                (SELECT count(*) FROM import i WHERE i.repository_id = r.id)
         FROM source_repository r ORDER BY coalesce(r.last_checked_at, r.first_seen_at) DESC, r.id",
    )?;
    let ids: Vec<Value> = stmt
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "url": r.get::<_, Option<String>>(2)?,
                "display_name": r.get::<_, Option<String>>(3)?, "declared_license": r.get::<_, String>(4)?,
                "first_seen_at": r.get::<_, String>(5)?, "last_checked_at": r.get::<_, Option<String>>(6)?,
                "url_origin": r.get::<_, Option<String>>(7)?, "component_count": r.get::<_, i64>(8)?, "import_count": r.get::<_, i64>(9)?,
            }))
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = Vec::new();
    for mut item in ids {
        let id = item["id"].as_str().unwrap_or_default().to_string();
        item["last_import"] = last_import(store.conn(), &id)?;
        item["metrics"] = last_metric(store.conn(), &id)?;
        out.push(item);
    }
    Ok(json!({"items": out}))
}

fn last_import(conn: &Connection, repository_id: &str) -> Result<Value> {
    Ok(conn
        .query_row(
            "SELECT id, commit_sha, imported_at, file_count, total_bytes, content_hash, resolved_ref, importer_version FROM import WHERE repository_id = ?1 ORDER BY imported_at DESC, id DESC LIMIT 1",
            [repository_id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?, "commit_sha": r.get::<_, Option<String>>(1)?, "imported_at": r.get::<_, String>(2)?,
                    "file_count": r.get::<_, Option<i64>>(3)?, "total_bytes": r.get::<_, Option<i64>>(4)?, "content_hash": r.get::<_, Option<String>>(5)?,
                    "resolved_ref": r.get::<_, Option<String>>(6)?, "importer_version": r.get::<_, String>(7)?, "scripts_executed": 0,
                }))
            },
        )
        .optional()?
        .unwrap_or(Value::Null))
}

fn last_metric(conn: &Connection, repository_id: &str) -> Result<Value> {
    Ok(conn
        .query_row(
            "SELECT observed_at, source, stars, forks, pushed_at, archived FROM repository_metric WHERE repository_id = ?1 ORDER BY observed_at DESC LIMIT 1",
            [repository_id],
            |r| {
                Ok(json!({
                    "observed_at": r.get::<_, String>(0)?, "source": r.get::<_, String>(1)?, "stars": r.get::<_, Option<i64>>(2)?,
                    "forks": r.get::<_, Option<i64>>(3)?, "pushed_at": r.get::<_, Option<String>>(4)?, "archived": r.get::<_, Option<bool>>(5)?,
                }))
            },
        )
        .optional()?
        .unwrap_or(Value::Null))
}

pub fn source_get(store: &Store, id: &str) -> Result<Value> {
    let conn = store.conn();
    let list = source_list(store)?;
    let mut item = list["items"].as_array().and_then(|a| a.iter().find(|s| s["id"] == id)).cloned().ok_or_else(|| not_found("Sorgente"))?;
    let rows = |sql: &str, map: &dyn Fn(&rusqlite::Row<'_>) -> rusqlite::Result<Value>| -> Result<Vec<Value>> {
        let mut stmt = conn.prepare(sql)?;
        let v = stmt.query_map([id], |r| map(r))?.collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(v)
    };
    item["imports"] = json!(rows(
        "SELECT id, commit_sha, imported_at, file_count, total_bytes, resolved_ref FROM import WHERE repository_id = ?1 ORDER BY imported_at DESC, id DESC LIMIT 50",
        &|r| Ok(json!({"id": r.get::<_, String>(0)?, "commit_sha": r.get::<_, Option<String>>(1)?, "imported_at": r.get::<_, String>(2)?,
                       "file_count": r.get::<_, Option<i64>>(3)?, "total_bytes": r.get::<_, Option<i64>>(4)?, "resolved_ref": r.get::<_, Option<String>>(5)?})),
    )?);
    item["metric_history"] = json!(rows(
        "SELECT observed_at, source, stars, forks, pushed_at FROM repository_metric WHERE repository_id = ?1 ORDER BY observed_at DESC LIMIT 50",
        &|r| Ok(json!({"observed_at": r.get::<_, String>(0)?, "source": r.get::<_, String>(1)?, "stars": r.get::<_, Option<i64>>(2)?,
                       "forks": r.get::<_, Option<i64>>(3)?, "pushed_at": r.get::<_, Option<String>>(4)?})),
    )?);
    item["licenses"] = json!(rows(
        "SELECT scope, scope_path, value, evidence, origin, confidence, method FROM license_evidence
         WHERE import_id = (SELECT id FROM import WHERE repository_id = ?1 ORDER BY imported_at DESC, id DESC LIMIT 1) ORDER BY scope_path LIMIT 200",
        &|r| Ok(json!({"scope": r.get::<_, String>(0)?, "scope_path": r.get::<_, String>(1)?, "value": r.get::<_, String>(2)?, "evidence": r.get::<_, String>(3)?,
                       "origin": r.get::<_, String>(4)?, "confidence": r.get::<_, Option<f64>>(5)?, "method": r.get::<_, Option<String>>(6)?})),
    )?);
    item["marketplace"] = json!(rows(
        "SELECT marketplace_name, plugin_name, source_type, source_json, fetched FROM marketplace_entry
         WHERE import_id = (SELECT id FROM import WHERE repository_id = ?1 ORDER BY imported_at DESC, id DESC LIMIT 1) ORDER BY marketplace_name, plugin_name LIMIT 500",
        &|r| {
            let source: String = r.get(3)?;
            Ok(json!({"marketplace": r.get::<_, String>(0)?, "plugin": r.get::<_, String>(1)?, "source_type": r.get::<_, String>(2)?,
                      "source": serde_json::from_str::<Value>(&source).unwrap_or(Value::Null), "fetched": r.get::<_, bool>(4)?}))
        },
    )?);
    item["component_types"] = json!(rows(
        "SELECT component_type, count(*) FROM component WHERE source_repository_id = ?1 AND archived_at IS NULL GROUP BY component_type ORDER BY 2 DESC",
        &|r| Ok(json!({"component_type": r.get::<_, String>(0)?, "count": r.get::<_, i64>(1)?})),
    )?);
    Ok(item)
}

pub fn component_files(store: &Store, version_id: &str) -> Result<Value> {
    let mut stmt = store.conn().prepare(
        "SELECT f.path, f.role, f.blob_hash, b.size_bytes, b.is_text, b.stored FROM component_file f JOIN blob b ON b.hash = f.blob_hash
         WHERE f.version_id = ?1 ORDER BY CASE f.role WHEN 'definition' THEN 0 WHEN 'manifest' THEN 1 ELSE 2 END, f.path LIMIT 2000",
    )?;
    let items: Vec<Value> = stmt
        .query_map([version_id], |r| {
            Ok(json!({"path": r.get::<_, String>(0)?, "role": r.get::<_, String>(1)?, "hash": r.get::<_, String>(2)?,
                      "size_bytes": r.get::<_, i64>(3)?, "is_text": r.get::<_, bool>(4)?, "stored": r.get::<_, bool>(5)?}))
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(json!({"items": items}))
}

/// Testo di un file importato. Sempre e solo testo: mai interpretato, mai aperto con altri programmi.
pub fn file_text(store: &Store, hash: &str, max_bytes: Option<u64>) -> Result<Value> {
    let row: Option<(i64, bool, bool)> =
        store.conn().query_row("SELECT size_bytes, is_text, stored FROM blob WHERE hash = ?1", [hash], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let (size, is_text, stored) = row.ok_or_else(|| not_found("File"))?;
    if !is_text || !stored {
        return Ok(json!({"hash": hash, "size_bytes": size, "is_text": is_text, "stored": stored, "text": null, "truncated": false}));
    }
    let max = max_bytes.unwrap_or(262_144).min(1_048_576);
    let bytes = blob_store(store.data_dir()).read(hash, max).map_err(from_import)?;
    let text = store.masker().mask_text(&rules::mask(&String::from_utf8_lossy(&bytes)));
    Ok(json!({"hash": hash, "size_bytes": size, "is_text": true, "stored": true, "text": text, "truncated": (size as u64) > max}))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FindingQuery {
    pub version_id: Option<String>,
    pub import_id: Option<String>,
    pub rule: Vec<String>,
    pub status: Vec<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub fn finding_list(store: &Store, q: &FindingQuery) -> Result<Value> {
    let mut where_ = String::from(" WHERE 1=1");
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(v) = &q.version_id {
        // Le segnalazioni seguono il componente: valgono quelle di tutte le sue versioni ancora attuali.
        where_.push_str(" AND f.version_id = ?");
        args.push(v.clone().into());
    }
    if let Some(v) = &q.import_id {
        where_.push_str(" AND f.import_id = ?");
        args.push(v.clone().into());
    }
    for (column, values) in [("f.rule", &q.rule), ("f.status", &q.status)] {
        if !values.is_empty() {
            where_.push_str(&format!(" AND {column} IN ({})", vec!["?"; values.len()].join(",")));
            args.extend(values.iter().cloned().map(rusqlite::types::Value::from));
        }
    }
    let total: i64 = store.conn().query_row(&format!("SELECT count(*) FROM finding f{where_}"), rusqlite::params_from_iter(args.iter()), |r| r.get(0))?;
    let sql = format!(
        "SELECT f.id, f.import_id, f.version_id, f.rule, f.severity, f.path, f.line, f.excerpt, f.message, f.status, f.created_at,
                (SELECT c.name FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = f.version_id),
                (SELECT v.component_id FROM component_version v WHERE v.id = f.version_id)
         FROM finding f{where_}
         ORDER BY CASE f.severity WHEN 'high' THEN 0 WHEN 'medium' THEN 1 WHEN 'low' THEN 2 ELSE 3 END, f.created_at DESC, f.path, f.line, f.rule, f.id
         LIMIT {} OFFSET {}",
        q.limit.unwrap_or(100).clamp(1, 500),
        q.offset.unwrap_or(0).max(0)
    );
    let mut stmt = store.conn().prepare(&sql)?;
    let items: Vec<Value> = stmt
        .query_map(rusqlite::params_from_iter(args.iter()), |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?, "import_id": r.get::<_, String>(1)?, "version_id": r.get::<_, Option<String>>(2)?,
                "rule": r.get::<_, String>(3)?, "severity": r.get::<_, String>(4)?, "path": r.get::<_, Option<String>>(5)?,
                "line": r.get::<_, Option<i64>>(6)?, "excerpt": r.get::<_, String>(7)?, "message": r.get::<_, String>(8)?,
                "status": r.get::<_, String>(9)?, "created_at": r.get::<_, String>(10)?,
                "component_name": r.get::<_, Option<String>>(11)?, "component_id": r.get::<_, Option<String>>(12)?,
            }))
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(json!({"total": total, "items": items}))
}

pub fn finding_set_status(store: &mut Store, id: &str, status: &str) -> Result<Value> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let previous: Option<String> = tx.query_row("SELECT status FROM finding WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    let previous = previous.ok_or_else(|| not_found("Segnalazione"))?;
    tx.execute("UPDATE finding SET status = ?2 WHERE id = ?1", params![id, status])?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "finding.status_changed",
        subject_type: Some("finding"),
        subject_id: Some(id),
        outcome: Outcome::Ok,
        details: json!({"from": previous, "to": status}),
    })?;
    tx.commit()?;
    Ok(json!({"id": id, "status": status}))
}

/// Correzione manuale dei ruoli: registrata, e non più sovrascritta dalle reimportazioni.
pub fn component_set_roles(store: &mut Store, id: &str, roles: &Value) -> Result<Value> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let previous: Option<String> = tx.query_row("SELECT functional_roles FROM component WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    let previous = previous.ok_or_else(|| not_found("Componente"))?;
    tx.execute("UPDATE component SET functional_roles = ?2, roles_origin = 'user' WHERE id = ?1", params![id, roles.to_string()])?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "component.roles_changed",
        subject_type: Some("component"),
        subject_id: Some(id),
        outcome: Outcome::Ok,
        details: json!({"from": serde_json::from_str::<Value>(&previous).unwrap_or(Value::Null), "to": roles, "origin": "user"}),
    })?;
    tx.commit()?;
    Ok(json!({"id": id, "functional_roles": roles, "roles_origin": "user"}))
}
