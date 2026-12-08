//! Archivio documentale per progetto (blueprint Fase 7 §3 «Archivio», §5 «Aggiungere un documento»).
//!
//! L'originale va nell'archivio per contenuto (nome = impronta), la voce e la versione nel database,
//! i pezzi con sezione e righe. Un file con lo stesso nome e contenuto diverso diventa una versione
//! nuova; con lo stesso contenuto non cambia nulla.
use crate::chunk;
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_import::blobs::{looks_like_text, BlobStore};
use plutonio_import::Limits;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};

/// Dimensione massima di un documento (testo).
pub const MAX_DOC_BYTES: u64 = 5 * 1024 * 1024;

/// Estensioni ammesse in Fase 7: testo semplice, Markdown e file di testo comuni.
const TEXT_EXT: &[&str] = &[
    "md", "markdown", "txt", "text", "rst", "adoc", "html", "htm", "json", "jsonl", "yaml", "yml", "toml", "csv", "tsv", "xml", "ini", "cfg",
    "log", "rs", "py", "js", "mjs", "ts", "tsx", "jsx", "css", "scss", "sql", "sh", "ps1", "bat", "go", "java", "kt", "c", "h", "cpp", "hpp",
    "cs", "rb", "php", "swift", "vue", "svelte",
];
/// Nomi che di solito contengono segreti: mai nell'archivio (blueprint §3 «Segreti»).
const SECRET_NAMES: &[&str] = &[".env", ".npmrc", ".pypirc", ".netrc", "id_rsa", "id_ed25519", "credentials", "credentials.json", ".git-credentials"];
const SECRET_EXT: &[&str] = &["pem", "key", "p12", "pfx", "keystore", "jks", "kdbx"];

pub fn blob_store(store: &Store) -> BlobStore {
    BlobStore::new(&store.data_dir().join("brain").join("originals"))
}

fn invalid(msg: impl Into<String>, details: serde_json::Value) -> AppError {
    AppError::new(ErrorCode::ValidationFailed, msg).with_details(details)
}

/// Che cosa è successo aggiungendo un documento.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddOutcome {
    New,
    NewVersion,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Added {
    pub item_id: String,
    pub version: i64,
    pub outcome: AddOutcome,
    pub chunks: usize,
    pub sha256: String,
    /// Vero se nel testo è stato riconosciuto un segreto: la voce resta «in revisione» e i pezzi
    /// sono indicizzati già mascherati.
    pub held_for_secret: bool,
}

/// Normalizza il nome del documento: separatori «/», senza «.» e «..», minuscole per l'identità.
fn doc_key(name: &str) -> Result<String> {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
    if parts.is_empty() || parts.iter().any(|p| *p == "..") || name.len() > 400 {
        return Err(invalid("Nome del documento non valido.", json!({"name": name})));
    }
    Ok(parts.join("/"))
}

fn ext_of(name: &str) -> String {
    Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

pub fn media_type(name: &str) -> &'static str {
    match ext_of(name).as_str() {
        "md" | "markdown" => "text/markdown",
        "html" | "htm" => "text/html",
        "json" | "jsonl" => "application/json",
        "yaml" | "yml" => "application/yaml",
        "csv" => "text/csv",
        _ => "text/plain",
    }
}

/// Controlli prima di toccare l'archivio: nome, estensione, dimensione, testo.
pub fn check_admissible(name: &str, bytes: &[u8]) -> Result<()> {
    let base = Path::new(name).file_name().and_then(|b| b.to_str()).unwrap_or("").to_ascii_lowercase();
    let ext = ext_of(name);
    if SECRET_NAMES.contains(&base.as_str()) || base.starts_with(".env.") || SECRET_EXT.contains(&ext.as_str()) {
        return Err(invalid("Questo file di solito contiene segreti (chiavi, password): non viene aggiunto.", json!({"name": name, "reason": "secret_file"})));
    }
    if !TEXT_EXT.contains(&ext.as_str()) {
        return Err(invalid(
            "Formato non ammesso: in questa versione il Second Brain accetta testo, Markdown e file di testo comuni.",
            json!({"name": name, "reason": "format", "extension": ext}),
        ));
    }
    if bytes.len() as u64 > MAX_DOC_BYTES {
        return Err(AppError::new(ErrorCode::LimitExceeded, "Il documento è troppo grande (massimo 5 MB).").with_details(json!({"name": name, "bytes": bytes.len()})));
    }
    if !looks_like_text(&bytes[..bytes.len().min(8192)]) || std::str::from_utf8(bytes).is_err() {
        return Err(invalid("Il file non è testo leggibile (UTF-8).", json!({"name": name, "reason": "binary"})));
    }
    Ok(())
}

fn now(store: &Store) -> Result<String> {
    audit_log::now_utc(store.conn())
}

/// Aggiunge un documento a un progetto. `name` è il nome mostrato (anche con cartelle relative).
pub fn add_document(store: &mut Store, project_id: &str, name: &str, bytes: &[u8]) -> Result<Added> {
    let key = doc_key(name)?;
    check_admissible(&key, bytes)?;
    let exists: Option<String> = store.conn().query_row("SELECT archived_at FROM project WHERE id = ?1", [project_id], |r| r.get(0)).optional()?.map(|a: Option<String>| a.unwrap_or_default());
    match exists {
        None => return Err(AppError::new(ErrorCode::NotFound, "Progetto non trovato.").with_details(json!({"project_id": project_id}))),
        Some(a) if !a.is_empty() => return Err(AppError::new(ErrorCode::InvalidTransition, "Il progetto è archiviato.")),
        _ => {}
    }
    let text = std::str::from_utf8(bytes).expect("controllato sopra");
    let held = store.masker().contains_secret(text);

    // 1. Originale nell'archivio (anche se contiene un segreto: è il file di Valerio, sul suo PC).
    let blobs = blob_store(store);
    let limits = Limits { max_stored_file_bytes: MAX_DOC_BYTES, ..Limits::default() };
    let stored = blobs
        .put_stream(&mut &bytes[..], &limits, MAX_DOC_BYTES)
        .map_err(|e| AppError::new(ErrorCode::StorageError, format!("Problema nell'archivio dei documenti: {}", e.message)))?;
    let sha = stored.hash.clone();

    let origin_ref = format!("doc:{}", key.to_lowercase());
    let at = now(store)?;
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let current: Option<(String, i64, String)> = tx
        .query_row(
            "SELECT ki.id, kv.version, kv.sha256 FROM knowledge_item ki JOIN knowledge_version kv ON kv.item_id = ki.id
             WHERE ki.project_id = ?1 AND ki.origin_ref = ?2 ORDER BY kv.version DESC LIMIT 1",
            params![project_id, origin_ref],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((id, v, s)) = &current {
        if *s == sha {
            return Ok(Added { item_id: id.clone(), version: *v, outcome: AddOutcome::Unchanged, chunks: 0, sha256: sha, held_for_secret: held });
        }
    }
    let (item_id, version, outcome, supersedes) = match current {
        None => {
            let id = ulid::Ulid::generate().to_string();
            tx.execute(
                "INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, source_ref, state, origin, origin_ref, media_type, created_at, updated_at)
                 VALUES (?1, ?2, 'document', ?3, 'source_claim', ?4, ?5, 'user', ?6, ?7, ?8, ?8)",
                params![id, project_id, key, key, if held { "under_review" } else { "approved" }, origin_ref, media_type(&key), at],
            )?;
            (id, 1i64, AddOutcome::New, None)
        }
        Some((id, v, _)) => {
            let prev: String = tx.query_row("SELECT id FROM knowledge_version WHERE item_id = ?1 AND version = ?2", params![id, v], |r| r.get(0))?;
            tx.execute(
                "UPDATE knowledge_item SET updated_at = ?2, state = CASE WHEN ?3 THEN 'under_review' WHEN state = 'archived' THEN state ELSE state END WHERE id = ?1",
                params![id, at, held],
            )?;
            (id, v + 1, AddOutcome::NewVersion, Some(prev))
        }
    };
    let version_id = ulid::Ulid::generate().to_string();
    tx.execute(
        "INSERT INTO knowledge_version (id, item_id, version, content_ref, sha256, author, created_at, supersedes) VALUES (?1, ?2, ?3, ?4, ?4, 'user', ?5, ?6)",
        params![version_id, item_id, version, sha, at, supersedes],
    )?;
    let pieces = chunk::split(text, media_type(&key) == "text/markdown");
    for (i, p) in pieces.iter().enumerate() {
        tx.execute(
            "INSERT INTO chunk (id, version_id, project_id, ordinal, section, line_start, line_end, text) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                ulid::Ulid::generate().to_string(),
                version_id,
                project_id,
                i as i64,
                p.section.as_deref().map(|s| masker.mask_text(s)),
                p.line_start as i64,
                p.line_end as i64,
                masker.mask_text(&p.text)
            ],
        )?;
    }
    audit_log::append(
        &tx,
        &masker,
        NewEvent {
            actor: Actor::User,
            action: "brain.document.add",
            subject_type: Some("knowledge_item"),
            subject_id: Some(&item_id),
            outcome: Outcome::Ok,
            details: json!({"project_id": project_id, "name": key, "version": version, "sha256": sha, "chunks": pieces.len(), "held_for_secret": held}),
        },
    )?;
    tx.commit()?;
    crate::sources::link_mentions(store, &item_id)?;
    Ok(Added { item_id, version, outcome, chunks: pieces.len(), sha256: sha, held_for_secret: held })
}

/// Aggiunge un file dal disco, con il nome relativo dato.
pub fn add_file(store: &mut Store, project_id: &str, path: &Path, name: &str) -> Result<Added> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| AppError::new(ErrorCode::SourceUnreadable, format!("File non leggibile: {e}")))?;
    if !meta.is_file() {
        return Err(invalid("Si possono aggiungere solo file normali (non collegamenti o cartelle).", json!({"name": name})));
    }
    if meta.len() > MAX_DOC_BYTES {
        return Err(AppError::new(ErrorCode::LimitExceeded, "Il documento è troppo grande (massimo 5 MB).").with_details(json!({"name": name, "bytes": meta.len()})));
    }
    let bytes = std::fs::read(path).map_err(|e| AppError::new(ErrorCode::SourceUnreadable, format!("File non leggibile: {e}")))?;
    add_document(store, project_id, name, &bytes)
}

/// Esito per ogni file di una cartella: aggiunti e rifiutati con il motivo.
#[derive(Debug, Clone, Serialize)]
pub struct FolderReport {
    pub added: Vec<(String, Added)>,
    pub refused: Vec<(String, String)>,
}

/// Aggiunge i file di una cartella (al massimo 2.000), senza seguire collegamenti; salta `.git`,
/// `node_modules`, `target` e simili.
pub fn add_folder(store: &mut Store, project_id: &str, root: &Path) -> Result<FolderReport> {
    const SKIP: &[&str] = &[".git", "node_modules", "target", ".venv", "venv", "__pycache__", "dist", "build", ".tmp"];
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(|e| AppError::new(ErrorCode::SourceUnreadable, format!("Cartella non leggibile: {e}")))?;
        for e in rd.flatten() {
            let ft = match e.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            let name = e.file_name().to_string_lossy().to_string();
            if ft.is_dir() && !SKIP.contains(&name.as_str()) {
                stack.push(e.path());
            } else if ft.is_file() {
                files.push(e.path());
            }
            if files.len() > 2000 {
                return Err(AppError::new(ErrorCode::LimitExceeded, "La cartella ha troppi file (massimo 2.000)."));
            }
        }
    }
    files.sort();
    let mut rep = FolderReport { added: Vec::new(), refused: Vec::new() };
    for f in files {
        let rel = f.strip_prefix(root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
        match add_file(store, project_id, &f, &rel) {
            Ok(a) => rep.added.push((rel, a)),
            Err(e) => rep.refused.push((rel, e.message)),
        }
    }
    Ok(rep)
}

/// Testo originale di una versione (per «Apri l'originale»), con il progetto controllato.
pub fn original_text(store: &Store, project_id: &str, version_id: &str) -> Result<String> {
    let sha: Option<String> = store
        .conn()
        .query_row(
            "SELECT kv.sha256 FROM knowledge_version kv JOIN knowledge_item ki ON ki.id = kv.item_id
             WHERE kv.id = ?1 AND (ki.project_id = ?2 OR EXISTS (SELECT 1 FROM knowledge_share s WHERE s.item_id = ki.id AND s.to_project_id = ?2 AND s.revoked_at IS NULL))",
            params![version_id, project_id],
            |r| r.get(0),
        )
        .optional()?;
    let sha = sha.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Versione non trovata in questo progetto."))?;
    let text = blob_store(store)
        .read_text(&sha, MAX_DOC_BYTES)
        .map_err(|_| AppError::new(ErrorCode::StorageError, "Il documento originale manca dall'archivio: questa voce è rovinata."))?;
    Ok(store.masker().mask_text(&text))
}
