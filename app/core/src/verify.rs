//! Verifica dei componenti (Fase 3, blueprint §5, §11, §12).
//! Il lavoro gira in un thread separato e non tocca la base dati; i risultati si salvano
//! in una sola transazione quando l'interfaccia chiede lo stato. Annullare non lascia dati a metà.
//! La verifica non esegue nulla, non usa la rete e non cambia mai la fiducia.
use crate::audit_log::{self, Actor, NewEvent, Outcome as LogOutcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::store::Store;
use plutonio_audit::relations::{self, Item, Relation};
use plutonio_audit::{FileIn, FindingIn, Input, Report, Source, ANALYZER_VERSION, RULES, RULES_VERSION, SOURCES_CHECKED_AT};
use plutonio_import::blobs::BlobStore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const OUTCOMES: [&str; 6] = ["compatible", "compatible_with_conditions", "redundant", "conflicting", "not_verifiable", "blocked"];
const TEXT_TYPES: &[&str] = &["skill", "agent", "command", "rule_context", "output_style"];
const MAX_TEXT: u64 = 1 << 20;

#[derive(Debug, Clone, Deserialize)]
pub struct Scope {
    pub kind: String,
    pub r#ref: Option<String>,
}

/// Una versione da verificare, letta dalla base dati prima di avviare il lavoro.
struct VersionData {
    version_id: String,
    component_id: String,
    content_hash: String,
    record: Value,
    import_id: Option<String>,
    plugin_root: Option<String>,
    repository_license: Option<String>,
    files: Vec<FileIn>,
    findings: Vec<FindingIn>,
    in_scope: bool,
}

/// File di un'importazione: percorso → (impronta, testo, conservato).
type FileMap = BTreeMap<String, (Option<String>, bool, bool)>;

struct ImportFiles<'a> {
    files: Option<&'a FileMap>,
    blobs: &'a BlobStore,
}

impl Source for ImportFiles<'_> {
    fn exists(&self, path: &str) -> bool {
        let Some(files) = self.files else { return false };
        match path.strip_suffix('/') {
            Some(dir) => {
                let prefix = format!("{dir}/");
                files.range(prefix.clone()..).next().is_some_and(|(p, _)| p.starts_with(&prefix))
            }
            None => files.contains_key(path),
        }
    }
    fn text(&self, path: &str) -> Option<String> {
        let (hash, is_text, stored) = self.files?.get(path)?;
        if !is_text || !stored {
            return None;
        }
        self.blobs.read_text(hash.as_deref()?, MAX_TEXT).ok()
    }
}

struct Done {
    reports: Vec<(String, String, String, Report)>,
    relations: Vec<Relation>,
}

struct Shared {
    phase: &'static str,
    done: u64,
    total: u64,
    outcome: Option<std::result::Result<Done, AppError>>,
}

struct Job {
    cancel: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
}

#[derive(Default)]
pub struct Verifier {
    jobs: HashMap<String, Job>,
    pub similarity: Option<f64>,
    /// Solo per le prove di annullamento e arresto: pausa per componente.
    pub delay_per_item: std::time::Duration,
}

fn now(conn: &Connection) -> Result<String> {
    audit_log::now_utc(conn)
}

/// Segna «da rifare» gli esiti calcolati con regole o analizzatore diversi (P3-06).
pub fn mark_stale(conn: &Connection) -> Result<usize> {
    mark_stale_with(conn, RULES_VERSION, ANALYZER_VERSION)
}

/// Come `mark_stale`, rispetto a regole e analizzatore dati (le prove simulano un aggiornamento).
pub fn mark_stale_with(conn: &Connection, rules_version: &str, analyzer_version: &str) -> Result<usize> {
    Ok(conn.execute(
        "UPDATE audit_result SET stale = 1 WHERE stale = 0 AND (rules_version <> ?1 OR analyzer_version <> ?2)",
        params![rules_version, analyzer_version],
    )?)
}

impl Verifier {
    pub fn is_busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// All'avvio: le verifiche rimaste «in corso» da una chiusura improvvisa sono fallite.
    pub fn recover(store: &Store) -> Result<()> {
        let now = now(store.conn())?;
        let error = json!({"code": "cancelled", "message": "Verifica interrotta dalla chiusura del programma. Nessun esito è stato salvato.", "details": {}, "retryable": true});
        store.conn().execute(
            "UPDATE audit_run SET status = 'failed', error_json = ?1, finished_at = ?2 WHERE status = 'running'",
            params![error.to_string(), now],
        )?;
        mark_stale(store.conn())?;
        Ok(())
    }

    pub fn start(&mut self, store: &mut Store, scope: Scope) -> Result<Value> {
        if self.is_busy() {
            return Err(AppError::new(ErrorCode::Conflict, "C'è già una verifica in corso: aspetta che finisca o annullala."));
        }
        check_scope(store.conn(), &scope)?;
        let (versions, files) = load(store.conn(), &scope)?;
        let run_id = ulid::Ulid::generate().to_string();
        let now = now(store.conn())?;
        store.conn().execute(
            "INSERT INTO audit_run (id, scope_kind, scope_ref, analyzer_version, rules_version, status, phase, total_units, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'running', 'avvio', ?6, ?7)",
            params![run_id, scope.kind, scope.r#ref, ANALYZER_VERSION, RULES_VERSION, versions.iter().filter(|v| v.in_scope).count() as i64, now],
        )?;
        audit_log::append(store.conn(), store.masker(), NewEvent {
            actor: Actor::User,
            action: "verification.started",
            subject_type: Some("audit_run"),
            subject_id: Some(&run_id),
            outcome: LogOutcome::Ok,
            details: json!({"scope": scope.kind, "ref": scope.r#ref, "rules_version": RULES_VERSION, "executes_code": false}),
        })?;
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(Shared { phase: "regole", done: 0, total: versions.len() as u64, outcome: None }));
        let (c2, s2) = (cancel.clone(), shared.clone());
        let blobs = BlobStore::new(&store.data_dir().join("blobs"));
        let delay = self.delay_per_item;
        let config = relations::Config { similarity: self.similarity.unwrap_or(relations::Config::default().similarity), ..Default::default() };
        std::thread::Builder::new()
            .name("plutonio-verify".into())
            .spawn(move || {
                let outcome = run(&versions, &files, &blobs, &config, &c2, &s2, delay);
                s2.lock().expect("stato della verifica").outcome = Some(outcome);
            })
            .map_err(|e| AppError::new(ErrorCode::Internal, "Non sono riuscito ad avviare la verifica. Riprova.").with_details(json!({"cause": e.to_string()})))?;
        self.jobs.insert(run_id.clone(), Job { cancel, shared });
        self.status(store, &run_id)
    }

    pub fn cancel(&mut self, store: &mut Store, run_id: &str) -> Result<Value> {
        if let Some(job) = self.jobs.get(run_id) {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.status(store, run_id)
    }

    pub fn status(&mut self, store: &mut Store, run_id: &str) -> Result<Value> {
        let finished = self.jobs.get(run_id).and_then(|j| j.shared.lock().expect("stato della verifica").outcome.take());
        if let Some(outcome) = finished {
            self.jobs.remove(run_id);
            let now = now(store.conn())?;
            match outcome.and_then(|done| save(store, run_id, done)) {
                Ok(()) => {}
                Err(e) => {
                    let cancelled = e.code == ErrorCode::Cancelled;
                    let error = serde_json::to_value(&e).unwrap_or(json!({}));
                    store.conn().execute(
                        "UPDATE audit_run SET status = ?2, error_json = ?3, finished_at = ?4 WHERE id = ?1",
                        params![run_id, if cancelled { "cancelled" } else { "failed" }, error.to_string(), now],
                    )?;
                    audit_log::append(store.conn(), store.masker(), NewEvent {
                        actor: Actor::User,
                        action: if cancelled { "verification.cancelled" } else { "verification.failed" },
                        subject_type: Some("audit_run"),
                        subject_id: Some(run_id),
                        outcome: if cancelled { LogOutcome::Ok } else { LogOutcome::Failed },
                        details: json!({"code": e.code, "saved": false}),
                    })?;
                }
            }
        }
        let mut status = run_json(store.conn(), run_id)?;
        if let Some(job) = self.jobs.get(run_id) {
            let s = job.shared.lock().expect("stato della verifica");
            status["phase"] = json!(s.phase);
            status["done_units"] = json!(s.done);
            status["total_units"] = json!(s.total);
            status["cancel_requested"] = json!(job.cancel.load(Ordering::Relaxed));
        }
        Ok(status)
    }
}

fn check_scope(conn: &Connection, scope: &Scope) -> Result<()> {
    let exists = match (scope.kind.as_str(), scope.r#ref.as_deref()) {
        ("component", Some(id)) => conn.query_row("SELECT 1 FROM component WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some(),
        ("source", Some(id)) => conn.query_row("SELECT 1 FROM source_repository WHERE id = ?1", [id], |_| Ok(())).optional()?.is_some(),
        ("all" | "unverified", None) => true,
        _ => false,
    };
    if exists {
        Ok(())
    } else {
        Err(AppError::new(ErrorCode::NotFound, "Non trovo che cosa verificare: scegline di nuovo."))
    }
}

fn run_json(conn: &Connection, run_id: &str) -> Result<Value> {
    conn.query_row(
        "SELECT id, scope_kind, scope_ref, analyzer_version, rules_version, status, phase, done_units, total_units, started_at, finished_at, summary_json, error_json
         FROM audit_run WHERE id = ?1",
        [run_id],
        |r| {
            let parse = |s: Option<String>| s.and_then(|t| serde_json::from_str::<Value>(&t).ok());
            let mut scope = json!({"kind": r.get::<_, String>(1)?});
            if let Some(x) = r.get::<_, Option<String>>(2)? {
                scope["ref"] = json!(x);
            }
            let mut v = json!({
                "id": r.get::<_, String>(0)?,
                "scope": scope,
                "analyzer_version": r.get::<_, String>(3)?,
                "rules_version": r.get::<_, String>(4)?,
                "status": r.get::<_, String>(5)?,
                "phase": r.get::<_, String>(6)?,
                "done_units": r.get::<_, i64>(7)?,
                "total_units": r.get::<_, i64>(8)?,
                "started_at": r.get::<_, String>(9)?,
                "finished_at": r.get::<_, Option<String>>(10)?,
            });
            if let Some(s) = parse(r.get(11)?) {
                v["summary"] = s;
            }
            if let Some(e) = parse(r.get(12)?) {
                v["error"] = e;
            }
            Ok(v)
        },
    )
    .optional()?
    .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Verifica non trovata."))
}

/// Ultima versione di ogni componente non archiviato.
const LATEST: &str = "FROM component c JOIN component_version v ON v.id = (
    SELECT id FROM component_version WHERE component_id = c.id ORDER BY created_at DESC, id DESC LIMIT 1)
    WHERE c.archived_at IS NULL";

fn load(conn: &Connection, scope: &Scope) -> Result<(Vec<VersionData>, HashMap<String, FileMap>)> {
    let mut stmt = conn.prepare(&format!(
        "SELECT v.id, c.id, v.content_hash, v.record_json, v.import_id, c.parent_component_id, c.source_repository_id,
                (SELECT r.declared_license FROM source_repository r WHERE r.id = c.source_repository_id),
                (SELECT l.value FROM license_evidence l WHERE l.import_id = v.import_id AND l.scope = 'repository' LIMIT 1),
                COALESCE((SELECT 1 - a.stale FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1), 0)
         {LATEST} ORDER BY v.id"
    ))?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, bool)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let records: HashMap<String, Value> = rows.iter().map(|r| (r.1.clone(), serde_json::from_str(&r.3).unwrap_or(Value::Null))).collect();
    let mut files_of = conn.prepare("SELECT path, role FROM component_file WHERE version_id = ?1 ORDER BY path")?;
    let mut findings_of = conn.prepare("SELECT id, rule, severity, path, line, excerpt, status, message FROM finding WHERE version_id = ?1 ORDER BY id")?;
    let mut out = Vec::new();
    for (vid, cid, hash, _, import_id, parent, repo, declared, evidence, audited) in rows {
        let in_scope = match (scope.kind.as_str(), scope.r#ref.as_deref()) {
            ("component", Some(id)) => cid == id,
            ("source", Some(id)) => repo.as_deref() == Some(id),
            ("unverified", _) => !audited,
            _ => true,
        };
        let record = records[&cid].clone();
        let plugin_root = if record["component_type"] == "plugin" {
            Some(plutonio_audit::plugin_dir(&record))
        } else {
            parent.as_ref().and_then(|p| records.get(p)).map(plutonio_audit::plugin_dir)
        };
        let files = files_of
            .query_map([&vid], |r| Ok(FileIn { path: r.get(0)?, role: r.get(1)? }))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let findings = findings_of
            .query_map([&vid], |r| {
                Ok(FindingIn {
                    id: r.get(0)?,
                    rule: r.get(1)?,
                    severity: r.get(2)?,
                    path: r.get(3)?,
                    line: r.get::<_, Option<i64>>(4)?.map(|l| l as u32),
                    excerpt: r.get(5)?,
                    status: r.get(6)?,
                    message: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let repository_license = evidence.or(declared).filter(|l| l != "unknown");
        out.push(VersionData { version_id: vid, component_id: cid, content_hash: hash, record, import_id, plugin_root, repository_license, files, findings, in_scope });
    }
    // File delle importazioni coinvolte.
    let mut imports: Vec<&String> = out.iter().filter_map(|v| v.import_id.as_ref()).collect();
    imports.sort();
    imports.dedup();
    let mut file_maps: HashMap<String, FileMap> = HashMap::new();
    let mut sf = conn.prepare(
        "SELECT s.path, s.blob_hash, COALESCE(b.is_text, 0), COALESCE(b.stored, 0) FROM source_file s LEFT JOIN blob b ON b.hash = s.blob_hash
         WHERE s.import_id = ?1 AND s.entry_kind = 'file'",
    )?;
    for imp in imports {
        let map: FileMap = sf
            .query_map([imp], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)? == 1, r.get::<_, i64>(3)? == 1))))?
            .collect::<std::result::Result<_, _>>()?;
        file_maps.insert(imp.clone(), map);
    }
    Ok((out, file_maps))
}

fn body_text(source: &dyn Source, record: &Value) -> String {
    let path = record["source"]["path"].as_str().unwrap_or("");
    let Some(text) = source.text(path) else { return String::new() };
    if path.ends_with(".md") {
        plutonio_import::text::split_frontmatter(&text).1.to_string()
    } else {
        text
    }
}

fn hook_key(record: &Value) -> Option<String> {
    if record["component_type"] != "hook" {
        return None;
    }
    let event = record["version"]["executable_surfaces"][0]["event"].as_str()?;
    let matcher = record["version"]["host_extras"]["matcher"].as_str().unwrap_or("*");
    Some(format!("{event}:{matcher}"))
}

fn run(
    versions: &[VersionData],
    files: &HashMap<String, FileMap>,
    blobs: &BlobStore,
    config: &relations::Config,
    cancel: &AtomicBool,
    shared: &Mutex<Shared>,
    delay: std::time::Duration,
) -> std::result::Result<Done, AppError> {
    let cancelled = || AppError::new(ErrorCode::Cancelled, "Verifica annullata. Non è stato salvato nessun risultato.");
    let mut reports = Vec::new();
    let mut items = Vec::new();
    for (n, v) in versions.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        let source = ImportFiles { files: v.import_id.as_ref().and_then(|i| files.get(i)), blobs };
        let ctype = v.record["component_type"].as_str().unwrap_or("unknown").to_string();
        items.push(Item {
            version_id: v.version_id.clone(),
            component_type: ctype.clone(),
            name: v.record["name"].as_str().unwrap_or("").to_string(),
            content_hash: v.content_hash.clone(),
            namespaced: v.plugin_root.is_some() && ctype != "plugin",
            text: if TEXT_TYPES.contains(&ctype.as_str()) { body_text(&source, &v.record) } else { String::new() },
            description: v.record["version"]["description"]["value"].as_str().unwrap_or("").to_string(),
            hook_key: hook_key(&v.record),
            path: v.record["source"]["path"].as_str().unwrap_or("").to_string(),
        });
        if v.in_scope {
            let report = plutonio_audit::audit(&Input {
                version_id: &v.version_id,
                content_hash: &v.content_hash,
                record: &v.record,
                plugin_root: v.plugin_root.as_deref(),
                repository_license: v.repository_license.as_deref(),
                findings: &v.findings,
                files: &v.files,
                source: &source,
            });
            reports.push((v.version_id.clone(), v.component_id.clone(), v.content_hash.clone(), report));
        }
        shared.lock().expect("stato della verifica").done = n as u64 + 1;
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
    }
    shared.lock().expect("stato della verifica").phase = "doppioni e conflitti";
    if cancel.load(Ordering::Relaxed) {
        return Err(cancelled());
    }
    let found = relations::find(&items, config);
    if cancel.load(Ordering::Relaxed) {
        return Err(cancelled());
    }
    for (vid, _, _, report) in reports.iter_mut() {
        for reason in found.reasons.get(vid).into_iter().flatten() {
            report.push_reason(reason.clone());
        }
    }
    let scope: std::collections::HashSet<&String> = reports.iter().map(|r| &r.0).collect();
    let relations = found.relations.into_iter().filter(|r| scope.contains(&r.from_version_id) || scope.contains(&r.to_version_id)).collect();
    shared.lock().expect("stato della verifica").phase = "salvataggio";
    Ok(Done { reports, relations })
}

/// Passi della macchina degli stati fino ad «analizzato».
fn step_to_reviewed(state: &str) -> &'static [&'static str] {
    match state {
        "discovered" => &["imported", "parsed", "analyzing", "reviewed"],
        "imported" => &["parsed", "analyzing", "reviewed"],
        "parsed" => &["analyzing", "reviewed"],
        "analyzing" => &["reviewed"],
        _ => &[],
    }
}

fn save(store: &mut Store, run_id: &str, done: Done) -> Result<()> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let now = now(&tx)?;
    for r in RULES {
        tx.execute(
            "INSERT OR IGNORE INTO audit_rule (rule_id, rule_version, rules_version, title, source, source_checked_at) VALUES (?1,?2,?3,?4,?5,?6)",
            params![r.id, r.version, RULES_VERSION, r.title, r.source, SOURCES_CHECKED_AT],
        )?;
    }
    let mut by_outcome: BTreeMap<&str, i64> = OUTCOMES.iter().map(|o| (*o, 0)).collect();
    let mut revoked = Vec::new();
    for (vid, cid, hash, report) in &done.reports {
        let id = ulid::Ulid::generate().to_string();
        let doc = report.to_json(&id, run_id, vid, cid, hash, &now);
        // Le prove sono già mascherate; una seconda passata con le regole dell'archivio non costa nulla.
        let text = masker.mask_text(&doc.to_string());
        tx.execute(
            "INSERT INTO audit_result (id, audit_run_id, version_id, content_hash, analyzer_version, rules_version, outcome, redistribution, report_json, report_hash, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![id, run_id, vid, hash, ANALYZER_VERSION, RULES_VERSION, report.outcome.as_str(), report.redistribution.status, text, doc["report_hash"].as_str(), now],
        )?;
        *by_outcome.entry(report.outcome.as_str()).or_default() += 1;
        let state: String = tx.query_row("SELECT state FROM component_version WHERE id = ?1", [vid], |r| r.get(0))?;
        for next in step_to_reviewed(&state) {
            tx.execute("UPDATE component_version SET state = ?2 WHERE id = ?1", params![vid, next])?;
        }
        // Un componente approvato che ora risulta bloccato torna da decidere.
        if report.outcome == plutonio_audit::Outcome::Blocked && matches!(state.as_str(), "approved" | "restricted") {
            tx.execute("UPDATE component_version SET state = 'reviewed' WHERE id = ?1", [vid])?;
            revoked.push(vid.clone());
        }
    }
    // Relazioni della verifica: si sostituiscono quelle calcolate prima per le stesse versioni.
    let scope: Vec<&String> = done.reports.iter().map(|r| &r.0).collect();
    {
        let mut del = tx.prepare("DELETE FROM edge WHERE origin <> 'user' AND rule GLOB '[RC]-[0-9][0-9]' AND (from_ref = ?1 OR to_ref = ?1)")?;
        for v in &scope {
            del.execute([v])?;
        }
    }
    let (mut dups, mut conflicts) = (0i64, 0i64);
    for rel in &done.relations {
        if rel.kind == "duplicates" {
            dups += 1;
        } else {
            conflicts += 1;
        }
        tx.execute(
            "INSERT INTO edge (id, type, from_ref, to_ref, origin, confidence, method, created_at, rule, score, explanation, consequence, evidence_json, audit_run_id)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![
                ulid::Ulid::generate().to_string(),
                rel.kind,
                rel.from_version_id,
                rel.to_version_id,
                rel.origin,
                rel.confidence,
                rel.method,
                now,
                rel.rule,
                rel.score,
                masker.mask_text(&rel.explanation),
                rel.consequence,
                masker.mask_text(&serde_json::to_string(&rel.evidence).unwrap_or_default()),
                run_id
            ],
        )?;
    }
    let summary = json!({"by_outcome": by_outcome, "duplicates": dups, "conflicts": conflicts});
    tx.execute(
        "UPDATE audit_run SET status = 'completed', phase = 'concluso', done_units = total_units, summary_json = ?2, finished_at = ?3 WHERE id = ?1",
        params![run_id, summary.to_string(), now],
    )?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "verification.completed",
        subject_type: Some("audit_run"),
        subject_id: Some(run_id),
        outcome: LogOutcome::Ok,
        details: json!({"summary": summary, "revoked": revoked, "executes_code": false}),
    })?;
    tx.commit()?;
    Ok(())
}

// ------------------------------------------------------------------ letture

/// Ultimo esito di una versione, con le relazioni.
pub fn get(store: &Store, version_id: &str) -> Result<Value> {
    let conn = store.conn();
    conn.query_row("SELECT 1 FROM component_version WHERE id = ?1", [version_id], |_| Ok(())).optional()?.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Versione non trovata."))?;
    let result: Option<(String, bool)> = conn
        .query_row("SELECT report_json, stale FROM audit_result WHERE version_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1", [version_id], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? == 1)))
        .optional()?;
    let result = result.map(|(j, stale)| {
        let mut v: Value = serde_json::from_str(&j).unwrap_or(Value::Null);
        v["stale"] = json!(stale);
        v
    });
    let relations = relation_list(store, &RelationQuery { version_id: Some(version_id.to_string()), r#type: vec![], limit: Some(200), offset: None })?;
    Ok(json!({"version_id": version_id, "result": result, "relations": relations["items"]}))
}

#[derive(Debug, Default, Deserialize)]
pub struct RelationQuery {
    pub version_id: Option<String>,
    #[serde(default)]
    pub r#type: Vec<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

pub fn relation_list(store: &Store, q: &RelationQuery) -> Result<Value> {
    let types: Vec<String> = if q.r#type.is_empty() { vec!["duplicates".into(), "conflicts_with".into(), "contains".into()] } else { q.r#type.clone() };
    let marks = vec!["?"; types.len()].join(",");
    let mut args: Vec<rusqlite::types::Value> = types.iter().cloned().map(rusqlite::types::Value::Text).collect();
    let mut where_ = format!(" WHERE e.type IN ({marks}) AND e.rule IS NOT NULL");
    if let Some(v) = &q.version_id {
        where_.push_str(" AND (e.from_ref = ? OR e.to_ref = ?)");
        args.push(rusqlite::types::Value::Text(v.clone()));
        args.push(rusqlite::types::Value::Text(v.clone()));
    }
    let conn = store.conn();
    let total: i64 = conn.query_row(&format!("SELECT count(*) FROM edge e{where_}"), rusqlite::params_from_iter(args.iter()), |r| r.get(0))?;
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let offset = q.offset.unwrap_or(0);
    let sql = format!(
        "SELECT e.id, e.type, e.from_ref, e.to_ref, e.origin, e.confidence, e.score, e.method, e.rule, e.explanation, e.consequence, e.evidence_json, e.created_at,
                cf.id, cf.name, cf.component_type, ct.id, ct.name, ct.component_type
         FROM edge e
         LEFT JOIN component_version vf ON vf.id = e.from_ref LEFT JOIN component cf ON cf.id = vf.component_id
         LEFT JOIN component_version vt ON vt.id = e.to_ref LEFT JOIN component ct ON ct.id = vt.component_id
         {where_} ORDER BY e.type, e.rule, e.from_ref, e.to_ref LIMIT {limit} OFFSET {offset}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let items: Vec<Value> = stmt
        .query_map(rusqlite::params_from_iter(args.iter()), |r| {
            let evidence: Option<String> = r.get(11)?;
            Ok(json!({
                "id": r.get::<_, String>(0)?, "type": r.get::<_, String>(1)?,
                "from_version_id": r.get::<_, String>(2)?, "to_version_id": r.get::<_, String>(3)?,
                "origin": r.get::<_, String>(4)?, "confidence": r.get::<_, Option<f64>>(5)?, "score": r.get::<_, Option<f64>>(6)?,
                "method": r.get::<_, Option<String>>(7)?, "rule": r.get::<_, String>(8)?, "explanation": r.get::<_, Option<String>>(9)?,
                "consequence": r.get::<_, Option<String>>(10)?,
                "evidence": evidence.and_then(|e| serde_json::from_str::<Value>(&e).ok()).unwrap_or(json!([])),
                "created_at": r.get::<_, String>(12)?,
                "from": {"component_id": r.get::<_, Option<String>>(13)?, "name": r.get::<_, Option<String>>(14)?, "component_type": r.get::<_, Option<String>>(15)?},
                "to": {"component_id": r.get::<_, Option<String>>(16)?, "name": r.get::<_, Option<String>>(17)?, "component_type": r.get::<_, Option<String>>(18)?},
            }))
        })?
        .collect::<std::result::Result<_, _>>()?;
    // I campi assenti non si mandano come null (schema `relation`).
    let items: Vec<Value> = items
        .into_iter()
        .map(|mut v| {
            if let Some(o) = v.as_object_mut() {
                o.retain(|_, x| !x.is_null());
            }
            v
        })
        .collect();
    Ok(json!({"total": total, "items": items}))
}

/// Conteggi per esito sull'ultima versione dei componenti dell'ambito.
pub fn summary(store: &Store, scope: &Scope) -> Result<Value> {
    let conn = store.conn();
    check_scope(conn, scope)?;
    let (filter, arg) = match (scope.kind.as_str(), scope.r#ref.clone()) {
        ("component", Some(id)) => (" AND c.id = ?1", Some(id)),
        ("source", Some(id)) => (" AND c.source_repository_id = ?1", Some(id)),
        _ => ("", None),
    };
    let sql = format!(
        "SELECT v.id, (SELECT a.outcome FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1),
                (SELECT a.stale FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1)
         {LATEST}{filter}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows: Vec<(String, Option<String>, Option<i64>)> = match &arg {
        Some(a) => stmt.query_map([a], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?,
        None => stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?,
    };
    let mut by_outcome: BTreeMap<&str, i64> = OUTCOMES.iter().map(|o| (*o, 0)).collect();
    let (mut not_audited, mut stale) = (0, 0);
    let mut ids = Vec::new();
    for (vid, outcome, st) in &rows {
        match outcome {
            Some(o) => *by_outcome.entry(OUTCOMES.iter().find(|x| *x == o).copied().unwrap_or("not_verifiable")).or_default() += 1,
            None => not_audited += 1,
        }
        if *st == Some(1) {
            stale += 1;
        }
        ids.push(vid.clone());
    }
    let count_edges = |t: &str| -> Result<i64> {
        let mut n = 0;
        if scope.kind == "all" || scope.kind == "unverified" {
            n = conn.query_row("SELECT count(*) FROM edge WHERE type = ?1 AND rule GLOB '[RC]-[0-9][0-9]'", [t], |r| r.get(0))?;
        } else {
            let mut s = conn.prepare("SELECT count(*) FROM edge WHERE type = ?1 AND rule GLOB '[RC]-[0-9][0-9]' AND (from_ref = ?2 OR to_ref = ?2)")?;
            for id in &ids {
                n += s.query_row(params![t, id], |r| r.get::<_, i64>(0))?;
            }
        }
        Ok(n)
    };
    let last_run: Option<String> = conn.query_row("SELECT id FROM audit_run ORDER BY started_at DESC, id DESC LIMIT 1", [], |r| r.get(0)).optional()?;
    Ok(json!({
        "total": rows.len(),
        "by_outcome": by_outcome,
        "not_audited": not_audited,
        "stale": stale,
        "duplicates": count_edges("duplicates")?,
        "conflicts": count_edges("conflicts_with")?,
        "rules_version": RULES_VERSION,
        "analyzer_version": ANALYZER_VERSION,
        "last_run": last_run.map(|id| run_json(conn, &id)).transpose()?,
    }))
}

// ------------------------------------------------------------------ decisione

fn latest_result(conn: &Connection, version_id: &str) -> Result<Option<(String, bool, Value)>> {
    Ok(conn
        .query_row(
            "SELECT outcome, stale, report_json FROM audit_result WHERE version_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1",
            [version_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? == 1, serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or(Value::Null))),
        )
        .optional()?)
}

/// Che cosa si approva: l'impronta da confermare, l'esito e le decisioni ammesse.
pub fn decide_preview(store: &Store, version_id: &str) -> Result<Value> {
    let conn = store.conn();
    let (name, ctype, hash, state, trust): (String, String, String, String, String) = conn
        .query_row(
            "SELECT c.name, c.component_type, v.content_hash, v.state, v.trust_level FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Versione non trovata."))?;
    let latest = latest_result(conn, version_id)?;
    let (outcome, stale, report) = match &latest {
        Some((o, s, r)) => (Some(o.as_str()), *s, r.clone()),
        None => (None, false, Value::Null),
    };
    let can_approve = outcome.is_some() && !stale && outcome != Some("blocked");
    let allowed = if can_approve { vec!["approved", "restricted", "rejected"] } else { vec!["rejected"] };
    let blocker = match (outcome, stale) {
        (None, _) => Some(("audit_missing", "Il componente non è ancora stato verificato.")),
        (_, true) => Some(("audit_stale", "Le regole sono cambiate dopo l'ultima verifica: va rifatta.")),
        (Some("blocked"), _) => Some(("decision_blocked", "La verifica ha bloccato il componente: si può solo rifiutare.")),
        _ => None,
    };
    Ok(json!({
        "version_id": version_id,
        "name": name,
        "component_type": ctype,
        "plan_hash": hash,
        "state": state,
        "trust_level": trust,
        "outcome": outcome,
        "stale": stale,
        "conditions": report["conditions"],
        "redistribution": report["redistribution"],
        "checks_not_performed": report["checks_not_performed"],
        "allowed_decisions": allowed,
        "blocked_reason": blocker.map(|(code, msg)| json!({"code": code, "message": msg})),
        "note": "Approvare non installa nulla e non cambia il livello di fiducia: registra la tua decisione su questo contenuto esatto.",
    }))
}

pub fn decide(store: &mut Store, version_id: &str, plan_hash: &str, decision: &str, conditions: Option<&str>) -> Result<Value> {
    let preview = decide_preview(store, version_id)?;
    let masker = store.masker().clone();
    let deny = |store: &Store, reason: &str| -> Result<()> {
        audit_log::append(store.conn(), &masker, NewEvent {
            actor: Actor::User,
            action: "component.decided",
            subject_type: Some("component_version"),
            subject_id: Some(version_id),
            outcome: LogOutcome::Denied,
            details: json!({"decision": decision, "reason": reason}),
        })?;
        Ok(())
    };
    if preview["plan_hash"] != plan_hash {
        deny(store, "approval_mismatch")?;
        return Err(AppError::new(ErrorCode::ApprovalMismatch, "Il contenuto è cambiato da quando è stato mostrato: rivedilo prima di decidere."));
    }
    if decision != "rejected" {
        if let Some(code) = preview["blocked_reason"]["code"].as_str() {
            deny(store, code)?;
            let (c, msg) = match code {
                "audit_missing" => (ErrorCode::AuditMissing, "Prima di approvare serve una verifica."),
                "audit_stale" => (ErrorCode::AuditStale, "Le regole sono cambiate: rifai la verifica prima di approvare."),
                _ => (ErrorCode::DecisionBlocked, "La verifica ha bloccato questo componente: non si può approvare."),
            };
            return Err(AppError::new(c, msg).with_details(json!({"version_id": version_id})));
        }
    }
    if decision == "restricted" && conditions.is_none_or(|c| c.trim().is_empty()) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Per «approvato con limiti» scrivi i limiti."));
    }
    let state = preview["state"].as_str().unwrap_or("");
    if !matches!(state, "reviewed" | "approved" | "restricted" | "rejected") {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Prima di decidere, il componente va verificato."));
    }
    let id = ulid::Ulid::generate().to_string();
    let tx = store.conn_mut().transaction()?;
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at)
         VALUES (?1, 'component_version', ?2, ?3, ?4, ?5, 'user', strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![id, version_id, plan_hash, decision, conditions.map(|c| masker.mask_text(c))],
    )?;
    if state != "reviewed" && state != decision {
        tx.execute("UPDATE component_version SET state = 'reviewed' WHERE id = ?1", [version_id])?;
    }
    if state != decision {
        tx.execute("UPDATE component_version SET state = ?2 WHERE id = ?1", params![version_id, decision])?;
    }
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "component.decided",
        subject_type: Some("component_version"),
        subject_id: Some(version_id),
        outcome: LogOutcome::Ok,
        details: json!({"approval_id": id, "decision": decision, "plan_hash": plan_hash, "outcome": preview["outcome"], "installs": false}),
    })?;
    tx.commit()?;
    Ok(json!({"approval_id": id, "version_id": version_id, "decision": decision, "state": decision}))
}
