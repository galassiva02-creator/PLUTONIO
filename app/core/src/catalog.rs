//! Catalogo: caricamento di record canonici da JSON, ricerca, scheda, archiviazione.
//! I record caricati sono dati: vengono validati con lo schema e mai interpretati o eseguiti.
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::store::Store;
use rusqlite::{params, params_from_iter, types::Value as SqlValue, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::OnceLock;

/// Fonte unica: lo stesso schema usato dai documenti e dal validatore.
const COMPONENT_SCHEMA: &str = include_str!("../../../architecture/schemas/component.schema.json");
const FIXTURES: &str = include_str!("../fixtures/catalog-30.json");
/// Limite di sicurezza sulla dimensione del file caricato.
pub const MAX_FILE_BYTES: u64 = 128 * 1024 * 1024;

fn validator() -> &'static jsonschema::Validator {
    static V: OnceLock<jsonschema::Validator> = OnceLock::new();
    V.get_or_init(|| {
        let schema: Value = serde_json::from_str(COMPONENT_SCHEMA).expect("schema JSON valido");
        jsonschema::options()
            .should_validate_formats(true)
            .build(&schema)
            .expect("schema del componente valido")
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rejected {
    pub index: usize,
    pub id: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct LoadReport {
    pub total: usize,
    pub accepted: usize,
    /// Già presenti con lo stesso contenuto: non reinseriti.
    pub unchanged: usize,
    /// Nuove versioni di componenti già presenti.
    pub new_versions: usize,
    /// Record che dichiaravano uno stato o una fiducia che un file non può attribuirsi.
    pub downgraded: usize,
    pub rejected: Vec<Rejected>,
}

/// Carica un file JSON: un elenco di record oppure `{ "components": [...] }`.
pub fn load_file(store: &mut Store, path: &Path) -> Result<LoadReport> {
    let meta = std::fs::metadata(path).map_err(AppError::io)?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il file è troppo grande per essere caricato.")
            .with_details(json!({ "bytes": meta.len(), "max": MAX_FILE_BYTES })));
    }
    let text = std::fs::read_to_string(path).map_err(AppError::io)?;
    let label = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    load_text(store, &text, &label)
}

/// Carica i 30 componenti di prova inclusi nell'app.
pub fn load_fixtures(store: &mut Store) -> Result<LoadReport> {
    load_text(store, FIXTURES, "fixtures:catalog-30")
}

pub fn load_text(store: &mut Store, text: &str, label: &str) -> Result<LoadReport> {
    let doc: Value = serde_json::from_str(text).map_err(|e| {
        AppError::new(ErrorCode::ValidationFailed, "Il file non è scritto nel formato JSON corretto.")
            .with_details(json!({ "cause": e.to_string() }))
    })?;
    let records = match doc {
        Value::Array(a) => a,
        Value::Object(mut o) => match o.remove("components") {
            Some(Value::Array(a)) => a,
            _ => {
                return Err(AppError::new(
                    ErrorCode::ValidationFailed,
                    "Il file deve contenere un elenco di componenti, e questo non lo contiene.",
                ))
            }
        },
        _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Il file deve contenere un elenco di componenti, e questo non lo contiene.")),
    };

    let masker = store.masker().clone();
    let mut report = LoadReport { total: records.len(), ..Default::default() };
    let mut tx = store.conn_mut().transaction()?;
    for (index, record) in records.iter().enumerate() {
        let id = record.get("id").and_then(Value::as_str).map(str::to_string);
        if let Some(err) = validator().iter_errors(record).next() {
            let reason = masker.mask_text(&format!("{} (in {})", err, err.instance_path()));
            report.rejected.push(Rejected { index, id, reason: truncate(&reason, 300) });
            continue;
        }
        // Ogni record entra per intero o non entra.
        let sp = tx.savepoint()?;
        match insert_record(&sp, record) {
            Ok(Inserted::New { downgraded }) => {
                sp.commit()?;
                report.accepted += 1;
                report.downgraded += downgraded as usize;
            }
            Ok(Inserted::NewVersion { downgraded }) => {
                sp.commit()?;
                report.accepted += 1;
                report.new_versions += 1;
                report.downgraded += downgraded as usize;
            }
            Ok(Inserted::Unchanged) => {
                sp.commit()?;
                report.unchanged += 1;
            }
            Err(e) => {
                drop(sp);
                report.rejected.push(Rejected { index, id, reason: truncate(&masker.mask_text(&e.to_string()), 300) });
            }
        }
    }
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "catalog.loaded",
        subject_type: Some("file"),
        subject_id: Some(label),
        outcome: Outcome::Ok,
        details: json!({
            "total": report.total, "accepted": report.accepted, "unchanged": report.unchanged,
            "new_versions": report.new_versions, "downgraded": report.downgraded,
            "rejected": report.rejected.len(), "scripts_executed": false
        }),
    })?;
    tx.commit()?;
    Ok(report)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max).collect::<String>() + "…" }
}

pub(crate) fn is_unchanged(i: &Inserted) -> bool {
    matches!(i, Inserted::Unchanged)
}

pub(crate) enum Inserted {
    New { downgraded: bool },
    NewVersion { downgraded: bool },
    Unchanged,
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |acc, k| acc.get(k)).and_then(Value::as_str)
}

fn insert_record(conn: &Connection, rec: &Value) -> rusqlite::Result<Inserted> {
    insert_record_from(conn, rec, None).map(|(inserted, _)| inserted)
}

/// Convalida un record contro lo schema canonico del componente.
pub(crate) fn validate_record(rec: &Value) -> Option<String> {
    validator().iter_errors(rec).next().map(|e| format!("{} (in {})", e, e.instance_path()))
}

/// Inserisce un record. `import` = (sorgente, importazione) quando il record nasce da
/// un'importazione; restituisce anche l'identificatore della versione (nuova o già presente).
pub(crate) fn insert_record_from(conn: &Connection, rec: &Value, import: Option<(&str, &str)>) -> rusqlite::Result<(Inserted, String)> {
    let now: String = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0))?;
    let id = str_at(rec, &["id"]).unwrap_or_default();
    let version = &rec["version"];
    let content_hash = str_at(version, &["content_hash"]).unwrap_or_default();

    // Fonte.
    let kind = str_at(rec, &["source", "kind"]).unwrap_or("generated");
    let url = str_at(rec, &["source", "repository_url"]);
    let known_repo: Option<String> = match import {
        Some((repo, _)) => Some(repo.to_string()),
        None => conn
            .query_row("SELECT id FROM source_repository WHERE kind = ?1 AND url IS ?2", params![kind, url], |r| r.get(0))
            .optional()?,
    };
    let repo_id: String = match known_repo {
        Some(existing) => existing,
        None => {
            let new_id = ulid::Ulid::generate().to_string();
            conn.execute(
                "INSERT INTO source_repository (id, kind, url, first_seen_at) VALUES (?1, ?2, ?3, ?4)",
                params![new_id, kind, url, now],
            )?;
            new_id
        }
    };

    let existing: Option<String> =
        conn.query_row("SELECT id FROM component WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    if existing.is_some() {
        let same: Option<String> = conn
            .query_row(
                "SELECT id FROM component_version WHERE component_id = ?1 AND content_hash = ?2",
                params![id, content_hash],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(version_id) = same {
            return Ok((Inserted::Unchanged, version_id));
        }
        // Nuova versione di un componente noto: nome e classificazione seguono l'ultima
        // versione, tranne i ruoli che l'utente ha corretto a mano.
        conn.execute(
            "UPDATE component SET slug = ?2, name = ?3, domain_tags = ?4, portability = ?5,
                    functional_roles = CASE WHEN roles_origin = 'user' THEN functional_roles ELSE ?6 END
             WHERE id = ?1",
            params![
                id,
                str_at(rec, &["slug"]),
                str_at(rec, &["name"]),
                rec.get("domain_tags").cloned().unwrap_or(json!([])).to_string(),
                str_at(rec, &["portability"]),
                rec["functional_roles"].to_string()
            ],
        )?;
    } else {
        conn.execute(
            "INSERT INTO component (id, slug, name, component_type, functional_roles, domain_tags, portability,
                                    origin_kind, source_repository_id, path_in_source, parent_component_id, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                id,
                str_at(rec, &["slug"]),
                str_at(rec, &["name"]),
                str_at(rec, &["component_type"]),
                rec["functional_roles"].to_string(),
                rec.get("domain_tags").cloned().unwrap_or(json!([])).to_string(),
                str_at(rec, &["portability"]),
                str_at(rec, &["origin_kind"]),
                repo_id,
                str_at(rec, &["source", "path"]),
                str_at(rec, &["parent_component_id"]),
                now
            ],
        )?;
    }

    // Un file non può attribuirsi uno stato di approvazione né un livello di fiducia.
    let declared_state = str_at(rec, &["state"]).unwrap_or("imported");
    let state = match declared_state {
        "discovered" | "imported" | "parsed" => declared_state,
        _ => "parsed",
    };
    let downgraded = state != declared_state || str_at(rec, &["trust_level"]) != Some("untrusted");

    let surfaces = version["executable_surfaces"].as_array().cloned().unwrap_or_default();
    let version_id = ulid::Ulid::generate().to_string();
    let description = str_at(version, &["description", "value"]).unwrap_or("");
    let license = str_at(version, &["license", "value"]).unwrap_or("unknown");
    conn.execute(
        "INSERT INTO component_version (id, component_id, content_hash, description, license_value, license_evidence,
                                        license_scope, supported_hosts, has_executable_surface, state, trust_level,
                                        record_json, created_at, import_id)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,'untrusted',?11,?12,?13)",
        params![
            version_id,
            id,
            content_hash,
            description,
            license,
            str_at(version, &["license", "evidence"]),
            str_at(version, &["license", "scope"]).unwrap_or("unknown"),
            version.get("supported_hosts").cloned().unwrap_or(json!("unknown")).to_string(),
            !surfaces.is_empty(),
            state,
            rec.to_string(),
            now,
            import.map(|(_, import_id)| import_id)
        ],
    )?;

    let hosts: Vec<String> = match version.get("supported_hosts") {
        Some(Value::Array(a)) if !a.is_empty() => {
            a.iter().filter_map(|h| h.get("value").and_then(Value::as_str)).map(str::to_string).collect()
        }
        _ => vec!["unknown".to_string()],
    };
    for host in &hosts {
        conn.execute(
            "INSERT OR IGNORE INTO component_version_host (version_id, host) VALUES (?1, ?2)",
            params![version_id, host],
        )?;
    }
    for p in version["permissions"].as_array().into_iter().flatten() {
        conn.execute(
            "INSERT INTO permission_requirement (version_id, scope, action, required, reason, evidence, origin)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![version_id, str_at(p, &["scope"]), str_at(p, &["action"]), p["required"].as_bool().unwrap_or(true),
                    str_at(p, &["reason"]), str_at(p, &["evidence"]), str_at(p, &["origin"])],
        )?;
    }
    for s in &surfaces {
        let tri = |v: &Value| match v {
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            _ => "unknown".to_string(),
        };
        conn.execute(
            "INSERT INTO executable_surface (version_id, kind, event, command, file_path, pinned, fetches_from_network)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![version_id, str_at(s, &["kind"]), str_at(s, &["event"]), str_at(s, &["command"]),
                    str_at(s, &["file_path"]), tri(&s["pinned"]), tri(&s["fetches_from_network"])],
        )?;
    }

    // Indice di ricerca: una riga per componente, sempre sull'ultima versione.
    conn.execute(
        "DELETE FROM component_fts WHERE version_id IN (SELECT id FROM component_version WHERE component_id = ?1)",
        [id],
    )?;
    let mut tags: Vec<String> = Vec::new();
    for key in ["domain_tags", "functional_roles"] {
        tags.extend(rec[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string));
    }
    tags.extend(version["triggers"].as_array().into_iter().flatten().filter_map(|t| t["value"].as_str()).map(str::to_string));
    tags.push(str_at(rec, &["component_type"]).unwrap_or_default().to_string());
    tags.extend(hosts);
    conn.execute(
        "INSERT INTO component_fts (version_id, name, slug, description, tags) VALUES (?1,?2,?3,?4,?5)",
        params![version_id, str_at(rec, &["name"]), str_at(rec, &["slug"]), description, tags.join(" ")],
    )?;

    Ok((if existing.is_some() { Inserted::NewVersion { downgraded } } else { Inserted::New { downgraded } }, version_id))
}

// ---------------------------------------------------------------- ricerca

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Filters {
    pub component_type: Vec<String>,
    pub state: Vec<String>,
    pub portability: Vec<String>,
    pub functional_role: Vec<String>,
    pub host: Vec<String>,
    pub license: Vec<String>,
    pub has_executable_surface: Option<bool>,
    pub include_archived: bool,
    pub source_repository_id: Option<String>,
    /// Esito dell'ultima verifica: un esito, `not_audited` o `stale`.
    pub audit_outcome: Vec<String>,
    /// Decisione: `approved`, `restricted`, `rejected` o `none`.
    pub decision: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SearchQuery {
    pub text: String,
    pub filters: Filters,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentSummary {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub component_type: String,
    pub portability: String,
    pub functional_roles: Value,
    pub description: String,
    pub license: String,
    pub hosts: Vec<String>,
    pub state: String,
    pub trust_level: String,
    pub has_executable_surface: bool,
    pub archived: bool,
    /// Esito dell'ultima verifica, se c'è.
    pub audit_outcome: Option<String>,
    pub audit_stale: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchResult {
    pub total: i64,
    pub items: Vec<ComponentSummary>,
}

/// Trasforma il testo dell'utente in una ricerca FTS5 senza lasciargli usare la sintassi FTS.
pub fn fts_query(text: &str) -> Option<String> {
    let tokens: Vec<String> = text
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .take(12)
        .map(|t| format!("\"{t}\""))
        .collect();
    if tokens.is_empty() {
        return None;
    }
    // L'ultima parola vale anche come inizio di parola: si trova mentre si scrive.
    Some(format!("{}*", tokens.join(" ")))
}

fn in_clause(sql: &mut String, args: &mut Vec<SqlValue>, expr: &str, values: &[String]) {
    if values.is_empty() {
        return;
    }
    let marks = vec!["?"; values.len()].join(",");
    sql.push_str(&format!(" AND {expr} IN ({marks})"));
    args.extend(values.iter().cloned().map(SqlValue::Text));
}

pub fn search(store: &Store, q: &SearchQuery) -> Result<SearchResult> {
    let conn = store.conn();
    let mut args: Vec<SqlValue> = Vec::new();
    let fts = fts_query(&q.text);
    let mut where_ = String::from(" WHERE 1=1");
    let from = if let Some(match_expr) = &fts {
        // Con il testo si parte dall'indice di ricerca, che contiene solo l'ultima versione di ogni componente.
        where_.push_str(" AND component_fts MATCH ?");
        args.push(SqlValue::Text(match_expr.clone()));
        " FROM component_fts f CROSS JOIN component_version v ON v.id = f.version_id
          CROSS JOIN component c ON c.id = v.component_id"
    } else {
        " FROM component c JOIN component_version v ON v.id = (
             SELECT id FROM component_version WHERE component_id = c.id ORDER BY created_at DESC, id DESC LIMIT 1)"
    };
    let f = &q.filters;
    if !f.include_archived {
        where_.push_str(" AND c.archived_at IS NULL");
    }
    in_clause(&mut where_, &mut args, "c.component_type", &f.component_type);
    in_clause(&mut where_, &mut args, "c.portability", &f.portability);
    in_clause(&mut where_, &mut args, "v.state", &f.state);
    in_clause(&mut where_, &mut args, "v.license_value", &f.license);
    if let Some(repo) = &f.source_repository_id {
        where_.push_str(" AND c.source_repository_id = ?");
        args.push(SqlValue::Text(repo.clone()));
    }
    if !f.audit_outcome.is_empty() {
        let latest = "(SELECT a.outcome FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1)";
        let latest_stale = "(SELECT a.stale FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1)";
        let mut parts: Vec<String> = Vec::new();
        let outcomes: Vec<&String> = f.audit_outcome.iter().filter(|o| *o != "not_audited" && *o != "stale").collect();
        if !outcomes.is_empty() {
            parts.push(format!("{latest} IN ({})", vec!["?"; outcomes.len()].join(",")));
            args.extend(outcomes.iter().map(|o| SqlValue::Text((*o).clone())));
        }
        if f.audit_outcome.iter().any(|o| o == "not_audited") {
            parts.push(format!("{latest} IS NULL"));
        }
        if f.audit_outcome.iter().any(|o| o == "stale") {
            parts.push(format!("{latest_stale} = 1"));
        }
        where_.push_str(&format!(" AND ({})", parts.join(" OR ")));
    }
    if !f.decision.is_empty() {
        let mut states: Vec<String> = f.decision.iter().filter(|d| *d != "none").cloned().collect();
        let none = f.decision.iter().any(|d| d == "none");
        let mut parts = Vec::new();
        if !states.is_empty() {
            parts.push(format!("v.state IN ({})", vec!["?"; states.len()].join(",")));
            args.extend(states.drain(..).map(SqlValue::Text));
        }
        if none {
            parts.push("v.state NOT IN ('approved','restricted','rejected')".to_string());
        }
        where_.push_str(&format!(" AND ({})", parts.join(" OR ")));
    }
    if let Some(flag) = f.has_executable_surface {
        where_.push_str(" AND v.has_executable_surface = ?");
        args.push(SqlValue::Integer(flag as i64));
    }
    if !f.host.is_empty() {
        let marks = vec!["?"; f.host.len()].join(",");
        where_.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM component_version_host h WHERE h.version_id = v.id AND h.host IN ({marks}))"
        ));
        args.extend(f.host.iter().cloned().map(SqlValue::Text));
    }
    if !f.functional_role.is_empty() {
        let marks = vec!["?"; f.functional_role.len()].join(",");
        where_.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM json_each(c.functional_roles) r WHERE r.value IN ({marks}))"
        ));
        args.extend(f.functional_role.iter().cloned().map(SqlValue::Text));
    }

    let total: i64 =
        conn.query_row(&format!("SELECT count(*){from}{where_}"), params_from_iter(args.iter()), |r| r.get(0))?;

    let order = if fts.is_some() { " ORDER BY bm25(component_fts, 0.0, 10.0, 6.0, 3.0, 2.0), c.name, c.id" } else { " ORDER BY c.name COLLATE NOCASE, c.id" };
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    let offset = q.offset.unwrap_or(0);
    let sql = format!(
        "SELECT c.id, c.slug, c.name, c.component_type, c.portability, c.functional_roles, v.description,
                v.license_value, v.state, v.trust_level, v.has_executable_surface, c.archived_at IS NOT NULL,
                (SELECT group_concat(host, ',') FROM component_version_host WHERE version_id = v.id),
                (SELECT a.outcome FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1),
                (SELECT a.stale FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1)
         {from}{where_}{order} LIMIT {limit} OFFSET {offset}"
    );
    let mut stmt = conn.prepare(&sql)?;
    let items = stmt
        .query_map(params_from_iter(args.iter()), |r| {
            let roles: String = r.get(5)?;
            let hosts: Option<String> = r.get(12)?;
            Ok(ComponentSummary {
                id: r.get(0)?,
                slug: r.get(1)?,
                name: r.get(2)?,
                component_type: r.get(3)?,
                portability: r.get(4)?,
                functional_roles: serde_json::from_str(&roles).unwrap_or(json!([])),
                description: r.get(6)?,
                license: r.get(7)?,
                hosts: hosts.map(|h| h.split(',').map(str::to_string).collect()).unwrap_or_default(),
                state: r.get(8)?,
                trust_level: r.get(9)?,
                has_executable_surface: r.get(10)?,
                archived: r.get(11)?,
                audit_outcome: r.get(13)?,
                audit_stale: r.get::<_, Option<i64>>(14)?.map(|s| s == 1).unwrap_or(false),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(SearchResult { total, items })
}

// ---------------------------------------------------------------- scheda

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentDetail {
    pub id: String,
    pub version_id: String,
    /// Stato e fiducia attribuiti da Plutonio (non quelli dichiarati dal file).
    pub state: String,
    pub trust_level: String,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub version_count: i64,
    /// Ruoli attuali (quelli del record, oppure corretti a mano dall'utente).
    pub functional_roles: Value,
    /// `imported` oppure `user`.
    pub roles_origin: String,
    pub source_repository_id: Option<String>,
    /// Record canonico così come è stato caricato, con le origini di ogni dato.
    pub record: Value,
}

pub fn get(store: &Store, id: &str) -> Result<ComponentDetail> {
    store
        .conn()
        .query_row(
            "SELECT c.id, v.id, v.state, v.trust_level, c.archived_at, v.created_at,
                    (SELECT count(*) FROM component_version WHERE component_id = c.id), v.record_json,
                    c.functional_roles, c.roles_origin, c.source_repository_id
             FROM component c JOIN component_version v ON v.component_id = c.id
             WHERE c.id = ?1 ORDER BY v.created_at DESC, v.id DESC LIMIT 1",
            [id],
            |r| {
                let record: String = r.get(7)?;
                let roles: String = r.get(8)?;
                Ok(ComponentDetail {
                    functional_roles: serde_json::from_str(&roles).unwrap_or(json!([])),
                    roles_origin: r.get(9)?,
                    source_repository_id: r.get(10)?,
                    id: r.get(0)?,
                    version_id: r.get(1)?,
                    state: r.get(2)?,
                    trust_level: r.get(3)?,
                    archived_at: r.get(4)?,
                    created_at: r.get(5)?,
                    version_count: r.get(6)?,
                    record: serde_json::from_str(&record).unwrap_or(Value::Null),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Componente non trovato."))
}

/// Cancellazione logica: il componente sparisce dagli elenchi ma resta nei dati.
pub fn archive(store: &mut Store, id: &str) -> Result<()> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let changed = tx.execute(
        "UPDATE component SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1 AND archived_at IS NULL",
        [id],
    )?;
    if changed == 0 {
        let exists: Option<i64> = tx.query_row("SELECT 1 FROM component WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        return Err(match exists {
            Some(_) => AppError::new(ErrorCode::Conflict, "Il componente è già archiviato."),
            None => AppError::new(ErrorCode::NotFound, "Componente non trovato."),
        });
    }
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "component.archived",
        subject_type: Some("component"),
        subject_id: Some(id),
        outcome: Outcome::Ok,
        details: json!({}),
    })?;
    tx.commit()?;
    Ok(())
}
