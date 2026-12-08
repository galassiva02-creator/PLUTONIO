//! Ricerca per significato (blueprint Fase 7 §2, §3; tappa 7.2).
//!
//! Il modello locale si scarica una volta sola, solo dopo il sì di Valerio (consenso registrato
//! in `embedding_model.consented_at`). I vettori stanno in `chunk_vector`; il confronto si fa in
//! Rust sui soli pezzi visibili dal progetto scelto, quindi il filtro per progetto avviene prima
//! della ricerca per costruzione (NFR-09). Senza modello la ricerca per parole funziona e la
//! risposta dice che quella per significato non è attiva.
use crate::search::{self, Hit, VISIBLE_CHUNKS};
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_embed::{from_blob, sha256_file, similarity, to_blob, EmbeddingProvider, ModelSpec, ProviderInfo, E5_SMALL};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};

/// Dimensione massima ammessa per ogni file del modello (margine sulle dimensioni vere della P7-00).
fn max_bytes(path: &str) -> u64 {
    match path {
        "onnx/model.onnx" => 520 * 1024 * 1024,
        "onnx/tokenizer.json" => 32 * 1024 * 1024,
        _ => 1024 * 1024,
    }
}

pub fn model_id(spec: &ModelSpec) -> String {
    format!("local-onnx:{}@{}", spec.repo, spec.revision)
}

/// Cartella del modello nei dati di Plutonio (stessa struttura del repository di origine).
pub fn model_dir(store: &Store, spec: &ModelSpec) -> PathBuf {
    store.data_dir().join("brain").join("models").join(spec.repo.replace('/', "__")).join(spec.revision)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelStatus {
    /// absent, downloading, ready, failed, removed
    pub state: String,
    pub model: String,
    pub revision: String,
    pub license: String,
    pub dim: usize,
    pub leaves_device: bool,
    /// Byte da scaricare (somma dei file, misurata alla P7-00).
    pub download_bytes: u64,
    pub consented_at: Option<String>,
}

/// Byte dei file del modello misurati alla P7-00 (2026-12-07).
pub const E5_SMALL_BYTES: u64 = 470_268_510 + 17_082_730 + 653 + 167 + 443;

pub fn status(conn: &Connection) -> Result<ModelStatus> {
    let row: Option<(String, Option<String>)> = conn
        .query_row("SELECT state, consented_at FROM embedding_model WHERE id = ?1", [model_id(&E5_SMALL)], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let (state, consented_at) = row.unwrap_or(("absent".into(), None));
    Ok(ModelStatus {
        state,
        model: E5_SMALL.repo.into(),
        revision: E5_SMALL.revision.into(),
        license: E5_SMALL.license.into(),
        dim: E5_SMALL.dim,
        leaves_device: false,
        download_bytes: E5_SMALL_BYTES,
        consented_at,
    })
}

/// Esito dello scaricamento di un file: byte e host da cui sono arrivati.
pub struct FileGot {
    pub bytes: u64,
    pub final_host: String,
}

/// Scarica il modello. `confirmed` deve venire da un gesto di Valerio (sempre con conferma,
/// blueprint §6). `get(path, sha256, max_bytes, dest)` è lo scaricamento vero (`plutonio-fetch`).
pub fn download_model(store: &mut Store, confirmed: bool, get: &dyn Fn(&str, &str, u64, &Path) -> Result<FileGot>) -> Result<ModelStatus> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Per scaricare il modello serve la tua conferma."));
    }
    let spec = E5_SMALL;
    let id = model_id(&spec);
    let at = audit_log::now_utc(store.conn())?;
    store.conn().execute(
        "INSERT INTO embedding_model (id, provider, model, revision, license, dim, leaves_device, files_json, state, consented_at, created_at)
         VALUES (?1, 'local-onnx', ?2, ?3, ?4, ?5, 0, '[]', 'downloading', ?6, ?6)
         ON CONFLICT(id) DO UPDATE SET state = 'downloading', consented_at = excluded.consented_at",
        params![id, spec.repo, spec.revision, spec.license, spec.dim as i64, at],
    )?;
    let dir = model_dir(store, &spec);
    let mut files = Vec::new();
    let mut failure: Option<AppError> = None;
    for f in spec.files {
        let sha = f.sha256.expect("impronte fissate alla P7-00");
        let dest = dir.join(f.path);
        // già presente e integro: non si riscarica
        if dest.is_file() && sha256_file(&dest).ok().as_deref() == Some(sha) {
            files.push(json!({"path": f.path, "bytes": std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0), "sha256": sha, "host": null}));
            continue;
        }
        match get(f.path, sha, max_bytes(f.path), &dest) {
            Ok(g) => files.push(json!({"path": f.path, "bytes": g.bytes, "sha256": sha, "host": g.final_host})),
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    // Ricontrollo finale delle impronte sul disco.
    if failure.is_none() {
        for f in spec.files {
            if sha256_file(&dir.join(f.path)).ok().as_deref() != f.sha256 {
                failure = Some(AppError::new(ErrorCode::ValidationFailed, format!("{}: il file non è quello atteso (impronta diversa).", f.path)));
                break;
            }
        }
    }
    let masker = store.masker().clone();
    let (state, outcome) = if failure.is_none() { ("ready", Outcome::Ok) } else { ("failed", Outcome::Failed) };
    store.conn().execute("UPDATE embedding_model SET state = ?2, files_json = ?3 WHERE id = ?1", params![id, state, json!(files).to_string()])?;
    audit_log::append(
        store.conn(),
        &masker,
        NewEvent {
            actor: Actor::User,
            action: "brain.model.download",
            subject_type: Some("embedding_model"),
            subject_id: Some(&id),
            outcome,
            details: json!({"files": files, "error": failure.as_ref().map(|e| e.message.clone())}),
        },
    )?;
    match failure {
        Some(e) => Err(e),
        None => status(store.conn()),
    }
}

/// Registra un fornitore finto per le prove (nessun consenso richiesto: non esce nulla e non si
/// scarica nulla). Restituisce l'id del modello.
pub fn register_test_provider(conn: &Connection, info: &ProviderInfo) -> Result<String> {
    if info.provider != "test-hashing" {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Solo il fornitore di prova si registra senza scaricamento."));
    }
    let id = format!("{}:{}@{}", info.provider, info.model, info.model_revision);
    conn.execute(
        "INSERT OR IGNORE INTO embedding_model (id, provider, model, revision, license, dim, leaves_device, files_json, state, created_at)
         VALUES (?1, ?2, ?3, ?4, 'test', ?5, 0, '[]', 'ready', strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![id, info.provider, info.model, info.model_revision, info.dim as i64],
    )?;
    Ok(id)
}

/// Id del modello pronto che corrisponde al fornitore, se c'è.
pub fn ready_model_id(conn: &Connection, info: &ProviderInfo) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT id FROM embedding_model WHERE provider = ?1 AND model = ?2 AND revision = ?3 AND dim = ?4 AND state = 'ready'",
            params![info.provider, info.model, info.model_revision, info.dim as i64],
            |r| r.get(0),
        )
        .optional()?)
}

/// Calcola i vettori dei pezzi che non li hanno ancora (di un progetto o di tutti), al massimo
/// `max` per chiamata. Restituisce quanti ne ha calcolati.
pub fn index_pending(store: &Store, provider: &mut dyn EmbeddingProvider, project_id: Option<&str>, max: usize) -> Result<usize> {
    let conn = store.conn();
    let Some(mid) = ready_model_id(conn, provider.info())? else {
        return Err(AppError::new(ErrorCode::ModelUnavailable, "Il modello per la ricerca per significato non è pronto."));
    };
    let mut stmt = conn.prepare(
        "SELECT c.id, c.project_id, coalesce(c.section || char(10), '') || c.text FROM chunk c
         WHERE (?2 IS NULL OR c.project_id = ?2)
           AND NOT EXISTS (SELECT 1 FROM chunk_vector v WHERE v.chunk_id = c.id AND v.model_id = ?1)
         ORDER BY c.rowid LIMIT ?3",
    )?;
    let rows: Vec<(String, String, String)> = stmt
        .query_map(params![mid, project_id, max as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let mut done = 0;
    for batch in rows.chunks(16) {
        let texts: Vec<&str> = batch.iter().map(|r| r.2.as_str()).collect();
        let vecs = provider.embed_passages(&texts).map_err(|e| AppError::new(ErrorCode::ModelFailed, format!("Non sono riuscito a preparare i documenti per la ricerca per significato: {e}")))?;
        for ((id, project, _), v) in batch.iter().zip(vecs) {
            conn.execute(
                "INSERT INTO chunk_vector (chunk_id, model_id, project_id, vector, created_at) VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                params![id, mid, project, to_blob(&v)],
            )?;
            done += 1;
        }
    }
    Ok(done)
}

/// Pezzi visibili dal progetto ancora senza vettore per questo modello.
pub fn pending_count(conn: &Connection, info: &ProviderInfo, project_id: &str) -> Result<i64> {
    let mid = ready_model_id(conn, info)?.unwrap_or_default();
    Ok(conn.query_row(
        &format!("SELECT count(*) FROM chunk c WHERE c.id IN ({VISIBLE_CHUNKS}) AND NOT EXISTS (SELECT 1 FROM chunk_vector v WHERE v.chunk_id = c.id AND v.model_id = ?2)"),
        params![project_id, mid],
        |r| r.get(0),
    )?)
}

/// Ricerca per significato sui soli pezzi visibili dal progetto.
pub fn search_meaning(conn: &Connection, provider: &mut dyn EmbeddingProvider, project_id: &str, query: &str, limit: usize) -> Result<Vec<Hit>> {
    let Some(mid) = ready_model_id(conn, provider.info())? else {
        return Err(AppError::new(ErrorCode::ModelUnavailable, "Il modello per la ricerca per significato non è pronto."));
    };
    let ok: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM project WHERE id = ?1)", [project_id], |r| r.get(0))?;
    if !ok {
        return Err(AppError::new(ErrorCode::NotFound, "Progetto non trovato: ogni ricerca richiede un progetto."));
    }
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let qv = provider.embed_query(q).map_err(|e| AppError::new(ErrorCode::ModelFailed, format!("Non sono riuscito a preparare la domanda per la ricerca per significato: {e}")))?;
    let mut stmt = conn.prepare(&format!("SELECT v.chunk_id, v.vector FROM chunk_vector v WHERE v.model_id = ?2 AND v.chunk_id IN ({VISIBLE_CHUNKS})"))?;
    let mut scored: Vec<(String, f64)> = stmt
        .query_map(params![project_id, mid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))?
        .filter_map(|r| r.ok())
        .filter_map(|(id, b)| from_blob(&b).map(|v| (id, similarity(&qv, &v) as f64)))
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
    scored.truncate(limit.clamp(1, 100));
    search::hydrate(conn, project_id, &scored, "meaning")
}

#[derive(Debug, Clone, Serialize)]
pub struct SemanticState {
    pub active: bool,
    pub model: Option<String>,
    pub reason: Option<String>,
}

/// Risultato completo (schema `search-result`).
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub schema_version: &'static str,
    pub project_id: String,
    pub query: String,
    pub semantic: SemanticState,
    pub results: Vec<Hit>,
}

/// Ricerca ibrida: parole e, se il modello è pronto, significato; fusione per posizione.
pub fn search(conn: &Connection, provider: Option<&mut dyn EmbeddingProvider>, project_id: &str, query: &str, limit: usize) -> Result<SearchResult> {
    let words = search::search_words(conn, project_id, query, limit)?;
    let (semantic, results) = match provider {
        None => (SemanticState { active: false, model: None, reason: Some("Ricerca per significato non attiva: il modello non è scaricato.".into()) }, words),
        Some(p) => match search_meaning(conn, p, project_id, query, limit) {
            Ok(meaning) => {
                let model = p.info().model.clone();
                (SemanticState { active: true, model: Some(model), reason: None }, search::fuse(vec![words, meaning], limit))
            }
            Err(e) if e.code == ErrorCode::ModelUnavailable || e.code == ErrorCode::ModelFailed => {
                (SemanticState { active: false, model: None, reason: Some(e.message) }, words)
            }
            Err(e) => return Err(e),
        },
    };
    Ok(SearchResult { schema_version: "0.1", project_id: project_id.into(), query: query.chars().take(1000).collect(), semantic, results })
}
