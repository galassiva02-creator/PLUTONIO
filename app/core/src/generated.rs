//! Pacchetti generati dal Builder (blueprint della Fase 4, §4 passo 8 e §7).
//!
//! Il pacchetto passa dagli stessi passi di un'importazione: inventario, riconoscimento, regole
//! della Fase 2 e della Fase 3. La verifica a secco non scrive nel database; il salvataggio crea
//! componenti con provenienza «generato» che restano da decidere finché Valerio non sceglie.
use crate::error::{AppError, ErrorCode, Result};
use crate::import::{save, Prepared};
use crate::store::Store;
use plutonio_audit::{FileIn, FindingIn, Input, Source};
use plutonio_import::blobs::BlobStore;
use plutonio_import::inventory::{self, Inventory};
use plutonio_import::parse::{self, Parsed, SourceMeta};
use plutonio_import::Limits;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

const MAX_TEXT: u64 = 1 << 20;

/// Sorgente dei file per le regole della Fase 3: l'inventario appena letto.
struct InvFiles<'a> {
    inv: &'a Inventory,
    blobs: &'a BlobStore,
}

impl Source for InvFiles<'_> {
    fn exists(&self, path: &str) -> bool {
        match path.strip_suffix('/') {
            Some(dir) => {
                let prefix = format!("{dir}/");
                self.inv.entries.keys().any(|p| p.starts_with(&prefix))
            }
            None => self.inv.entries.contains_key(path),
        }
    }
    fn text(&self, path: &str) -> Option<String> {
        let e = self.inv.file(path)?;
        if !e.is_text || !e.stored {
            return None;
        }
        self.blobs.read_text(e.hash.as_deref()?, MAX_TEXT).ok()
    }
}

/// Identità stabile: rigenerare un pacchetto con lo stesso nome crea versioni nuove degli stessi componenti.
fn meta(plugin_name: &str, now: &str) -> SourceMeta {
    SourceMeta {
        kind: "generated",
        repository_url: None,
        commit_sha: None,
        identity: format!("generated:{plugin_name}"),
        display_name: plugin_name.to_string(),
        imported_at: now.to_string(),
        hosted_license: None,
    }
}

fn read(dir: &Path, blobs: &BlobStore, plugin_name: &str, now: &str) -> Result<(Inventory, Parsed, SourceMeta)> {
    let inv = inventory::scan_dir(dir, blobs, &Limits::default(), &AtomicBool::new(false), &|_| {})
        .map_err(|e| AppError::new(ErrorCode::SourceUnreadable, format!("Il pacchetto non si legge: {}", e.message)))?;
    let m = meta(plugin_name, now);
    let mut parsed = parse::parse(&inv, blobs, &m);
    for r in parsed.records.iter_mut() {
        r["origin_kind"] = json!("generated");
    }
    Ok((inv, parsed, m))
}

/// Regole della Fase 2 e della Fase 3 sul pacchetto, senza database (prova P4-13).
/// `scratch` è una cartella di Plutonio che si può svuotare dopo.
pub fn audit_dir(dir: &Path, scratch: &Path, plugin_name: &str, now: &str) -> Result<Value> {
    let blobs = BlobStore::new(&scratch.join("blobs"));
    let (inv, parsed, _) = read(dir, &blobs, plugin_name, now)?;
    let records: HashMap<&str, &Value> = parsed.records.iter().map(|r| (r["id"].as_str().unwrap_or(""), r)).collect();
    let mut components = Vec::new();
    let source = InvFiles { inv: &inv, blobs: &blobs };
    for r in &parsed.records {
        let id = r["id"].as_str().unwrap_or("");
        let plugin_root = if r["component_type"] == "plugin" {
            Some(plutonio_audit::plugin_dir(r))
        } else {
            r["parent_component_id"].as_str().and_then(|p| records.get(p)).map(|p| plutonio_audit::plugin_dir(p))
        };
        let files: Vec<FileIn> = parsed.files.get(id).into_iter().flatten().map(|f| FileIn { path: f.path.clone(), role: f.role.to_string() }).collect();
        let findings: Vec<FindingIn> = parsed
            .findings
            .iter()
            .filter(|f| f.component_id.as_deref() == Some(id))
            .enumerate()
            .map(|(n, f)| FindingIn {
                id: format!("dry-{n}"),
                rule: f.rule.to_string(),
                severity: f.severity.to_string(),
                path: f.path.clone(),
                line: f.line,
                excerpt: f.excerpt.clone(),
                status: "open".into(),
                message: f.message.clone(),
            })
            .collect();
        let hash = r["version"]["content_hash"].as_str().unwrap_or("");
        let report = plutonio_audit::audit(&Input {
            version_id: id,
            content_hash: hash,
            record: r,
            plugin_root: plugin_root.as_deref(),
            repository_license: None,
            findings: &findings,
            files: &files,
            source: &source,
        });
        components.push(json!({
            "name": r["name"],
            "component_type": r["component_type"],
            "path": r["source"]["path"],
            "outcome": report.outcome.as_str(),
            "reasons": report.reasons.iter().map(|x| json!({"rule": x.rule, "effect": x.effect, "message": x.message})).collect::<Vec<_>>(),
        }));
    }
    let findings: Vec<Value> = parsed
        .findings
        .iter()
        .map(|f| json!({"rule": f.rule, "severity": f.severity, "path": f.path, "line": f.line, "message": f.message}))
        .collect();
    let _ = std::fs::remove_dir_all(scratch.join("blobs"));
    Ok(json!({"components": components, "findings": findings}))
}

/// Salva il pacchetto nel catalogo come importazione di tipo «generated» (prova P4-16).
/// Restituisce il risultato dell'importazione e la versione del plugin.
pub fn save_dir(store: &mut Store, dir: &Path, package_id: &str, plugin_name: &str) -> Result<Value> {
    let started = Instant::now();
    let now = crate::audit_log::now_utc(store.conn())?;
    let blobs = crate::import::blob_store(store.data_dir());
    let (inv, parsed, meta) = read(dir, &blobs, plugin_name, &now)?;
    let prepared = Prepared {
        inv,
        parsed,
        meta,
        locator: format!("plutonio:generated/{plugin_name}"),
        url_origin: None,
        resolved_ref: None,
        metrics: None,
        started,
    };
    let mut result = save(store, package_id, prepared)?;
    let import_id = result["import_id"].as_str().unwrap_or("").to_string();
    let plugin_version: Option<String> = store
        .conn()
        .query_row(
            "SELECT v.id FROM component_version v JOIN component c ON c.id = v.component_id
             WHERE c.component_type = 'plugin' AND c.source_repository_id = (SELECT repository_id FROM import WHERE id = ?1)
             ORDER BY v.created_at DESC, v.id DESC LIMIT 1",
            params![import_id],
            |r| r.get(0),
        )
        .ok();
    result["plugin_version_id"] = json!(plugin_version);
    Ok(result)
}
