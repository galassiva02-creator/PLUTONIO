//! Creare e importare raccolte (blueprint della Fase 8 §3).
//!
//! Una raccolta è una cartella con:
//! - `plugins/<nome>/`: ogni componente come plugin di Claude Code (lo stesso pacchetto della Fase 5);
//! - `skills/<nome>/`: le skill anche nel formato aperto, per Gemini CLI e Codex, quando rispettano le regole P;
//! - `.claude-plugin/marketplace.json`: l'indice che Claude Code legge (e Codex accetta come formato compatibile);
//! - `plutonio-collection.json`: il manifesto con le impronte di ogni file e la firma.
use crate::key::{audit, load_signing, st};
use crate::manifest::{self, verify_folder, MANIFEST_FILE};
use plutonio_adapter_skills::export as skill_export;
use plutonio_core::audit_log::{now_utc, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::Path;

pub const MAX_ITEMS: usize = 50;

#[derive(Debug, Clone)]
pub struct CreateRequest {
    pub name: String,
    pub description: String,
    pub version_ids: Vec<String>,
}

fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && !n.starts_with('-') && !n.ends_with('-') && !n.contains("--") && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn io(e: std::io::Error) -> AppError {
    AppError::new(ErrorCode::IoDenied, format!("Non sono riuscito a scrivere la raccolta: {e}"))
}

fn pretty(v: &Value) -> Vec<u8> {
    let mut b = serde_json::to_vec_pretty(v).unwrap_or_default();
    b.push(b'\n');
    b
}

fn set_hash(files: &[(String, Vec<u8>)]) -> String {
    let mut lines: Vec<String> = files.iter().map(|(p, b)| format!("{p}\0{}\n", sha256_hex(b))).collect();
    lines.sort();
    sha256_hex(lines.concat().as_bytes())
}

struct Item {
    version_id: String,
    name: String,
    format: &'static str,
    path: String,
    license: String,
    description: String,
    files: Vec<(String, Vec<u8>)>,
}

/// Raccoglie i pacchetti dei componenti scelti; rifiuta ciò che non è approvato, ha parti eseguibili o
/// non ha una licenza nota (L-01: niente licenza, niente ridistribuzione).
fn gather(store: &Store, version_ids: &[String]) -> Result<(Vec<Item>, Vec<Value>)> {
    if version_ids.is_empty() || version_ids.len() > MAX_ITEMS {
        return Err(AppError::new(ErrorCode::ValidationFailed, format!("Scegli da 1 a {MAX_ITEMS} componenti.")));
    }
    let mut items = vec![];
    let mut notes = vec![];
    for vid in version_ids {
        let (kind, license, description): (String, String, String) = store
            .conn()
            .query_row(
                "SELECT c.component_type, COALESCE(v.license_value, 'unknown'), COALESCE(v.description, '') FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1",
                [vid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(st)?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Un componente scelto non è più nel catalogo."))?;
        let wrapped = plutonio_installer::wrap_component(store, vid)?;
        if license == "unknown" {
            return Err(AppError::new(ErrorCode::DecisionBlocked, "Un componente scelto ha una licenza non nota: non si può mettere in una raccolta, perché non sappiamo se si può condividere.")
                .with_details(json!({"version_id": vid, "rule": "L-01"})));
        }
        let (plugin_name, staging, files_json): (String, String, String) = store
            .conn()
            .query_row("SELECT plugin_name, staging_path, files_json FROM wrapped_package WHERE id = ?1", [&wrapped], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(st)?;
        let list: Vec<Value> = serde_json::from_str(&files_json).unwrap_or_default();
        let root = store.data_dir().join(&staging);
        let mut files = vec![];
        for f in &list {
            let p = f["path"].as_str().unwrap_or_default().to_string();
            let b = std::fs::read(root.join(&p)).map_err(|_| AppError::new(ErrorCode::StorageError, "Un file del pacchetto non è più nell'archivio di Plutonio."))?;
            if Some(sha256_hex(&b).as_str()) != f["sha256"].as_str() {
                return Err(AppError::new(ErrorCode::StorageError, "Un file del pacchetto è cambiato nell'archivio di Plutonio."));
            }
            files.push((p, b));
        }
        items.push(Item { version_id: vid.clone(), path: format!("plugins/{plugin_name}"), name: plugin_name, format: "claude_plugin", license: license.clone(), description: description.clone(), files });
        if kind == "skill" {
            let (loaded, checked, _) = skill_export::check_version(store, vid)?;
            if checked.errors() == 0 {
                let name = checked.skill_name.clone();
                items.push(Item { version_id: vid.clone(), path: format!("skills/{name}"), name, format: "agent_skill", license, description, files: skill_export::skill_files(&loaded, &checked) });
            } else {
                notes.push(json!({"version_id": vid, "note": "La skill non rispetta il formato aperto: nella raccolta c'è solo come plugin di Claude Code."}));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for it in &items {
        if !seen.insert(it.path.clone()) {
            return Err(AppError::new(ErrorCode::Conflict, format!("Due componenti scelti hanno lo stesso nome ({}): togline uno.", it.name)));
        }
    }
    Ok((items, notes))
}

/// Crea una raccolta firmata. Serve sempre la conferma di Valerio (qualunque profilo, blueprint §5); senza,
/// restituisce l'anteprima di cosa entrerebbe.
pub fn create(store: &Store, req: &CreateRequest, confirmed: bool) -> Result<Value> {
    if !valid_name(&req.name) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il nome della raccolta può avere solo lettere minuscole, numeri e trattini singoli (al massimo 64)."));
    }
    let (items, notes) = gather(store, &req.version_ids)?;
    let preview: Vec<Value> = items.iter().map(|i| json!({"name": i.name, "format": i.format, "license": i.license, "files": i.files.len()})).collect();
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Controlla cosa entra nella raccolta e conferma.").with_details(json!({"items": preview, "notes": notes})));
    }
    let (signing, public_b64, fp) = load_signing(store)?;
    let id = ulid::Ulid::generate().to_string();
    let rel = format!("collections/{}-{}", req.name, id[id.len() - 6..].to_ascii_lowercase());
    let dest = store.data_dir().join(&rel);
    let staging = store.data_dir().join(format!("collections/.plutonio-{id}"));
    let _ = std::fs::remove_dir_all(&staging);

    let mut files: Vec<(String, Vec<u8>)> = vec![];
    for it in &items {
        files.extend(it.files.iter().map(|(p, b)| (format!("{}/{p}", it.path), b.clone())));
    }
    let plugins: Vec<Value> = items
        .iter()
        .filter(|i| i.format == "claude_plugin")
        .map(|i| json!({"name": i.name, "source": format!("./{}", i.path), "description": i.description.chars().take(1024).collect::<String>()}))
        .collect();
    // Stesso indice del marketplace locale della Fase 5 (`installer::write_marketplace_index`).
    let index = json!({"name": req.name, "description": req.description, "owner": {"name": "Plutonio"}, "plugins": plugins});
    files.push((".claude-plugin/marketplace.json".into(), pretty(&index)));
    let readme = format!(
        "# {}\n\n{}\n\nRaccolta creata e firmata da Plutonio. Prima di usarla, importala in Plutonio: controlla la firma e le impronte di ogni file.\n\n- `plugins/`: componenti per Claude Code\n- `skills/`: skill nel formato aperto (Gemini CLI, Codex)\n- `{MANIFEST_FILE}`: elenco dei file con le impronte e la firma\n\nImpronta della chiave: `{fp}`\n",
        req.name, req.description
    );
    files.push(("README.md".into(), readme.into_bytes()));
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let created_at = now_utc(store.conn())?;
    let mut m = json!({
        "schema_version": "0.1",
        "name": req.name,
        "created_at": created_at,
        "key": {"algorithm": "ed25519", "public_key": public_b64, "fingerprint": fp},
        "items": items.iter().map(|i| json!({"name": i.name, "format": i.format, "path": i.path, "license": i.license, "content_hash": set_hash(&i.files)})).collect::<Vec<_>>(),
        "files": files.iter().map(|(p, b)| json!({"path": p, "sha256": sha256_hex(b)})).collect::<Vec<_>>(),
        "signature": ""
    });
    if !req.description.is_empty() {
        m["description"] = json!(req.description.chars().take(1024).collect::<String>());
    }
    manifest::sign(&mut m, &signing);
    drop(signing);

    let write_all = || -> Result<()> {
        for (p, b) in &files {
            let path = staging.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(io)?;
            std::fs::write(&path, b).map_err(io)?;
        }
        std::fs::write(staging.join(MANIFEST_FILE), pretty(&m)).map_err(io)?;
        let check = verify_folder(&staging);
        if !check.valid {
            return Err(AppError::new(ErrorCode::Internal, "La raccolta appena creata non ha superato il controllo: non è stata salvata.").with_details(json!({"problems": check.problems})));
        }
        std::fs::rename(&staging, &dest).map_err(io)
    };
    if let Err(e) = write_all() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    let raw = std::fs::read(dest.join(MANIFEST_FILE)).map_err(io)?;
    let conn = store.conn();
    let res = conn
        .execute(
            "INSERT INTO collection (id, direction, name, path, manifest_json, manifest_sha256, key_fingerprint, signature_state, created_at) VALUES (?1, 'created', ?2, ?3, ?4, ?5, ?6, 'signed_by_me', ?7)",
            params![id, req.name, rel, m.to_string(), sha256_hex(&raw), fp, created_at],
        )
        .map_err(st)
        .and_then(|_| {
            for i in &items {
                conn.execute(
                    "INSERT INTO collection_item (collection_id, version_id, name, format, content_hash) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, i.version_id, i.path, i.format, set_hash(&i.files)],
                )
                .map_err(st)?;
            }
            Ok(())
        });
    if let Err(e) = res {
        let _ = std::fs::remove_dir_all(&dest);
        return Err(e);
    }
    audit(store, "collection.created", "collection", &id, Outcome::Ok, json!({"name": req.name, "items": items.len(), "files": files.len() + 1, "fingerprint": fp}))?;
    Ok(json!({"collection_id": id, "path": dest.display().to_string(), "fingerprint": fp, "items": preview, "notes": notes, "signature_state": "signed_by_me"}))
}

fn key_state(store: &Store, fp: &str) -> Result<&'static str> {
    let own: i64 = store.conn().query_row("SELECT count(*) FROM signing_key WHERE fingerprint = ?1", [fp], |r| r.get(0)).map_err(st)?;
    if own > 0 {
        return Ok("signed_by_me");
    }
    let trusted: i64 = store.conn().query_row("SELECT count(*) FROM trusted_key WHERE fingerprint = ?1 AND revoked_at IS NULL", [fp], |r| r.get(0)).map_err(st)?;
    Ok(if trusted > 0 { "trusted" } else { "unknown_key" })
}

fn copy_declared(src: &Path, dst: &Path, manifest: &Value) -> Result<()> {
    for f in manifest["files"].as_array().into_iter().flatten() {
        let p = f["path"].as_str().unwrap_or_default();
        let to = dst.join(p);
        std::fs::create_dir_all(to.parent().unwrap()).map_err(io)?;
        std::fs::copy(src.join(p), &to).map_err(io)?;
    }
    std::fs::copy(src.join(MANIFEST_FILE), dst.join(MANIFEST_FILE)).map_err(io)?;
    Ok(())
}

/// Importa una raccolta da una cartella. Firma e impronte si controllano prima di tutto: con firma non valida
/// la raccolta è rifiutata; con una chiave sconosciuta serve che Valerio decida di fidarsene (`trust_new_key`).
/// Se passa, Plutonio ne tiene una copia controllata nei propri dati e restituisce il percorso da cui
/// importare i componenti con l'importazione normale (sola lettura, verifica della Fase 3).
pub fn import(store: &Store, folder: &Path, confirmed: bool, trust_new_key: bool) -> Result<Value> {
    let checked = verify_folder(folder);
    let name = checked.manifest["name"].as_str().unwrap_or("").chars().take(64).collect::<String>();
    if !checked.valid {
        let id = ulid::Ulid::generate().to_string();
        if let Some(fp) = &checked.fingerprint {
            store
                .conn()
                .execute(
                    "INSERT INTO collection (id, direction, name, path, manifest_json, manifest_sha256, key_fingerprint, signature_state, created_at) VALUES (?1, 'imported', ?2, ?3, ?4, ?5, ?6, 'invalid', ?7)",
                    params![id, if name.is_empty() { "?" } else { &name }, folder.display().to_string(), checked.manifest.to_string(), checked.manifest_sha256, fp, now_utc(store.conn())?],
                )
                .map_err(st)?;
        }
        audit(store, "collection.rejected", "collection", &id, Outcome::Denied, json!({"problems": checked.problems.iter().take(20).collect::<Vec<_>>()}))?;
        return Err(AppError::new(ErrorCode::DecisionBlocked, "Firma non valida: la raccolta è stata rifiutata e non entra nel catalogo.")
            .with_details(json!({"signature_state": "invalid", "problems": checked.problems})));
    }
    let fp = checked.fingerprint.clone().unwrap_or_default();
    let mut state = key_state(store, &fp)?;
    let items: Vec<Value> = checked.manifest["items"].as_array().cloned().unwrap_or_default();
    let preview = json!({"name": name, "signature_state": state, "fingerprint": fp, "items": items.iter().map(|i| json!({"name": i["name"], "format": i["format"], "license": i["license"]})).collect::<Vec<_>>()});
    if state == "unknown_key" && !trust_new_key {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "La raccolta è firmata da una chiave che non conosci: decidi se fidarti di questa fonte.").with_details(json!({"preview": preview, "action": "trust_key"})));
    }
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Controlla la raccolta e conferma l'importazione.").with_details(json!({"preview": preview})));
    }
    let id = ulid::Ulid::generate().to_string();
    let rel = format!("collections-in/{id}");
    let dest = store.data_dir().join(&rel);
    if let Err(e) = copy_declared(folder, &dest, &checked.manifest) {
        let _ = std::fs::remove_dir_all(&dest);
        return Err(e);
    }
    // La copia si ricontrolla: la cartella originale potrebbe essere cambiata durante la lettura.
    let again = verify_folder(&dest);
    if !again.valid || again.manifest_sha256 != checked.manifest_sha256 {
        let _ = std::fs::remove_dir_all(&dest);
        return Err(AppError::new(ErrorCode::DecisionBlocked, "La raccolta è cambiata mentre la leggevo: per sicurezza l'ho rifiutata.").with_details(json!({"signature_state": "invalid", "problems": again.problems})));
    }
    let conn = store.conn();
    let now = now_utc(conn)?;
    if state == "unknown_key" {
        let approval = ulid::Ulid::generate().to_string();
        conn.execute(
            "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at, consumed_at) VALUES (?1, 'trusted_key', ?2, ?3, 'approved', 'user', ?4, ?4)",
            params![approval, fp, checked.manifest_sha256, now],
        )
        .map_err(st)?;
        conn.execute(
            "INSERT INTO trusted_key (fingerprint, public_key, label, origin, approval_id, trusted_at) VALUES (?1, ?2, ?3, 'user_trusted', ?4, ?5)",
            params![fp, checked.public_key.clone().unwrap_or_default(), format!("Raccolta «{name}»"), approval, now],
        )
        .map_err(st)?;
        audit(store, "trusted_key.added", "trusted_key", &fp, Outcome::Ok, json!({"collection": name}))?;
        state = "trusted";
    }
    conn.execute(
        "INSERT INTO collection (id, direction, name, path, manifest_json, manifest_sha256, key_fingerprint, signature_state, created_at) VALUES (?1, 'imported', ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, name, rel, checked.manifest.to_string(), checked.manifest_sha256, fp, state, now],
    )
    .map_err(st)?;
    for i in &items {
        conn.execute(
            "INSERT INTO collection_item (collection_id, version_id, name, format, content_hash) VALUES (?1, NULL, ?2, ?3, ?4)",
            params![id, i["path"].as_str().unwrap_or_default(), i["format"].as_str().unwrap_or_default(), i["content_hash"].as_str().unwrap_or_default()],
        )
        .map_err(st)?;
    }
    audit(store, "collection.imported", "collection", &id, Outcome::Ok, json!({"name": name, "signature_state": state, "fingerprint": fp, "items": items.len()}))?;
    Ok(json!({"collection_id": id, "signature_state": state, "fingerprint": fp, "import_path": dest.display().to_string(), "items": preview["items"]}))
}

/// Raccolte create e importate, per la schermata «Raccolte».
pub fn list(store: &Store) -> Result<Value> {
    let mut s = store
        .conn()
        .prepare("SELECT c.id, c.direction, c.name, c.path, c.key_fingerprint, c.signature_state, c.created_at, (SELECT count(*) FROM collection_item i WHERE i.collection_id = c.id) FROM collection c ORDER BY c.created_at DESC")
        .map_err(st)?;
    let rows: Vec<Value> = s
        .query_map([], |r| {
            Ok(json!({"collection_id": r.get::<_, String>(0)?, "direction": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "path": r.get::<_, String>(3)?,
                "fingerprint": r.get::<_, String>(4)?, "signature_state": r.get::<_, String>(5)?, "created_at": r.get::<_, String>(6)?, "items": r.get::<_, i64>(7)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<_, _>>()
        .map_err(st)?;
    Ok(json!({"collections": rows}))
}

