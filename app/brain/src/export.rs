//! Esportazione e ripristino del Second Brain di un progetto (blueprint Fase 7 §3, master §24; P7-15).
//!
//! Cartella esportata, leggibile senza Plutonio:
//! - `brain-export.json` — indice (schema `brain-export`): voci, versioni con impronte, collegamenti;
//! - `items/<id>.md` — una scheda Markdown per voce, con i metadati e il testo dell'ultima versione (mascherato);
//! - `originals/<sha256>` — gli originali così come sono, uno per versione.
//!
//! Il ripristino (sempre con conferma) controlla **prima** ogni impronta: un file mancante o alterato fa
//! rifiutare tutto, senza scrivere nulla. Le voci tornano con id nuovi nel progetto scelto (rilanciarlo non
//! crea doppioni); lezioni e procedure tornano «proposte» e vanno riapprovate.
use crate::{chunk, docs};
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_import::Limits;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

pub const INDEX: &str = "brain-export.json";
const MAX_ITEMS: usize = 20_000;

fn io(what: &str) -> impl Fn(std::io::Error) -> AppError + '_ {
    move |e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a {what}.")).with_details(json!({"cause": e.to_string()}))
}

fn is_ulid(s: &str) -> bool {
    s.len() == 26 && s.bytes().all(|b| b.is_ascii_digit() || (b.is_ascii_uppercase() && !b"ILOU".contains(&b)))
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ExportReport {
    pub items: usize,
    pub originals: usize,
    pub links: usize,
}

/// Esporta il progetto in `dest` (cartella nuova o vuota).
pub fn export(store: &mut Store, project_id: &str, dest: &Path) -> Result<ExportReport> {
    let project = plutonio_core::projects::get(store.conn(), project_id)?;
    if dest.exists() && std::fs::read_dir(dest).map_err(io("leggere la cartella scelta"))?.next().is_some() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Scegli una cartella vuota per l'esportazione."));
    }
    std::fs::create_dir_all(dest.join("items")).map_err(io("creare la cartella dell'esportazione"))?;
    std::fs::create_dir_all(dest.join("originals")).map_err(io("creare la cartella dell'esportazione"))?;
    let conn = store.conn();
    let masker = store.masker();
    let blobs = docs::blob_store(store);
    type Row = (String, String, String, String, String, String, Option<String>);
    let items: Vec<Row> = conn
        .prepare("SELECT id, kind, title, epistemic_status, state, created_at, origin_ref FROM knowledge_item WHERE project_id = ?1 ORDER BY created_at, id")?
        .query_map([project_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out_items = vec![];
    let mut originals = 0;
    for (id, kind, title, status, state, created, origin_ref) in &items {
        let versions: Vec<(i64, String, String)> = conn
            .prepare("SELECT version, sha256, created_at FROM knowledge_version WHERE item_id = ?1 ORDER BY version")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut origs = vec![];
        let mut last_text = String::new();
        for (v, sha, _) in &versions {
            let bytes = blobs
                .read(sha, docs::MAX_DOC_BYTES * 4)
                .map_err(|_| AppError::new(ErrorCode::StorageError, format!("Manca l'originale della versione {v} di «{}».", masker.mask_text(title))))?;
            let hex = sha.trim_start_matches("sha256:").to_string();
            let path = format!("originals/{hex}");
            if !dest.join(&path).exists() {
                std::fs::write(dest.join(&path), &bytes).map_err(io("scrivere un originale"))?;
                originals += 1;
            }
            last_text = String::from_utf8_lossy(&bytes).into_owned();
            origs.push(json!({"version": v, "path": path, "sha256": sha}));
        }
        let links: Vec<(String, String)> = conn
            .prepare("SELECT type, to_ref FROM knowledge_link WHERE project_id = ?1 AND from_ref = ?2 AND verification_state <> 'rejected' ORDER BY type, to_ref")?
            .query_map(params![project_id, format!("item:{id}")], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut card = format!(
            "---\nid: {id}\ntipo: {kind}\nstato: {state}\nstato_di_verita: {status}\ncreata: {created}\nversioni: {}\nprovenienza: {}\n---\n\n# {}\n\n",
            versions.len(),
            origin_ref.as_deref().unwrap_or("aggiunta a mano"),
            masker.mask_text(title)
        );
        if !links.is_empty() {
            card += "Collegamenti:\n";
            for (t, to) in &links {
                card += &format!("- {t} → {to}\n");
            }
            card += "\n";
        }
        card += &masker.mask_text(&last_text);
        let card_path = format!("items/{id}.md");
        std::fs::write(dest.join(&card_path), card).map_err(io("scrivere una scheda"))?;
        out_items.push(json!({"id": id, "kind": kind, "title": masker.mask_text(title), "epistemic_status": status, "state": state, "card": card_path, "originals": origs}));
    }
    let links: Vec<Value> = conn
        .prepare("SELECT type, from_ref, to_ref, origin, confidence FROM knowledge_link WHERE project_id = ?1 AND verification_state <> 'rejected' ORDER BY created_at, id")?
        .query_map([project_id], |r| {
            Ok(json!({"type": r.get::<_, String>(0)?, "from": r.get::<_, String>(1)?, "to": r.get::<_, String>(2)?, "origin": r.get::<_, String>(3)?, "confidence": r.get::<_, Option<f64>>(4)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let at = audit_log::now_utc(conn)?;
    let index = json!({"schema_version": "0.1", "project": {"id": project.id, "name": project.name}, "exported_at": at, "items": out_items, "links": links});
    std::fs::write(dest.join(INDEX), serde_json::to_string_pretty(&index).expect("JSON")).map_err(io("scrivere l'indice"))?;
    let report = ExportReport { items: items.len(), originals, links: index["links"].as_array().map_or(0, Vec::len) };
    let masker = masker.clone();
    audit_log::append(
        store.conn(),
        &masker,
        NewEvent { actor: Actor::User, action: "brain.export", subject_type: Some("project"), subject_id: Some(project_id), outcome: Outcome::Ok, details: json!(report) },
    )?;
    Ok(report)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RestoreReport {
    pub restored: usize,
    pub already_present: usize,
    pub links: usize,
    /// Lezioni e procedure tornate «proposte»: vanno riapprovate.
    pub lessons_to_review: usize,
}

/// Ripristina in `project_id` una cartella esportata. Senza `confirmed` non fa nulla.
pub fn restore(store: &mut Store, project_id: &str, src: &Path, confirmed: bool) -> Result<RestoreReport> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Il ripristino aggiunge voci al progetto: serve la tua conferma."));
    }
    plutonio_core::projects::get(store.conn(), project_id)?;
    let bad = |m: String| AppError::new(ErrorCode::ArchiveInvalid, m);
    let raw = std::fs::read(src.join(INDEX)).map_err(|_| bad("Nella cartella manca brain-export.json: non è un'esportazione di Plutonio.".into()))?;
    let index: Value = serde_json::from_slice(&raw).map_err(|_| bad("brain-export.json non è leggibile.".into()))?;
    if index["schema_version"] != "0.1" {
        return Err(bad("Esportazione di una versione di Plutonio non riconosciuta.".into()));
    }
    let items = index["items"].as_array().cloned().unwrap_or_default();
    if items.len() > MAX_ITEMS {
        return Err(bad("L'esportazione ha troppe voci.".into()));
    }
    // 1. Controllo di tutto prima di scrivere: forme, percorsi, impronte.
    let kinds = ["document", "decision", "sop", "incident", "lesson", "note", "task_result"];
    let statuses = ["verified_fact", "source_claim", "inference", "hypothesis", "preference", "approved_decision"];
    let states = ["proposed", "under_review", "approved", "published", "archived"];
    let mut texts: BTreeMap<String, Vec<(i64, String, String)>> = BTreeMap::new(); // id → (versione, sha, testo)
    for it in &items {
        let id = it["id"].as_str().unwrap_or("");
        let ok = is_ulid(id)
            && kinds.contains(&it["kind"].as_str().unwrap_or(""))
            && statuses.contains(&it["epistemic_status"].as_str().unwrap_or(""))
            && states.contains(&it["state"].as_str().unwrap_or(""))
            && !it["title"].as_str().unwrap_or("").is_empty();
        if !ok {
            return Err(bad("Una voce dell'esportazione non è valida.".into()));
        }
        let mut vs = vec![];
        for o in it["originals"].as_array().into_iter().flatten() {
            let (Some(v), Some(path), Some(sha)) = (o["version"].as_i64(), o["path"].as_str(), o["sha256"].as_str()) else {
                return Err(bad("Una versione dell'esportazione non è valida.".into()));
            };
            let hex = sha.strip_prefix("sha256:").unwrap_or("");
            if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) || path != format!("originals/{hex}") || v < 1 {
                return Err(bad("Una versione dell'esportazione non è valida.".into()));
            }
            let bytes = std::fs::read(src.join("originals").join(hex)).map_err(|_| bad(format!("Manca il file {path}: ripristino annullato, nulla è cambiato.")))?;
            if sha_hex(&bytes) != hex {
                return Err(bad(format!("Il file {path} è stato modificato (impronta diversa): ripristino annullato, nulla è cambiato.")));
            }
            if bytes.len() as u64 > docs::MAX_DOC_BYTES * 4 {
                return Err(bad(format!("Il file {path} è troppo grande.")));
            }
            let text = String::from_utf8(bytes).map_err(|_| bad(format!("Il file {path} non è testo.")))?;
            vs.push((v, sha.to_string(), text));
        }
        vs.sort_by_key(|x| x.0);
        if vs.is_empty() || vs.iter().enumerate().any(|(i, x)| x.0 != i as i64 + 1) {
            return Err(bad("Le versioni di una voce non sono complete.".into()));
        }
        texts.insert(id.to_string(), vs);
    }
    // 2. Scrittura, tutta in una transazione.
    let masker = store.masker().clone();
    let blobs = docs::blob_store(store);
    for vs in texts.values() {
        for (_, sha, text) in vs {
            let stored = blobs.put_stream(&mut text.as_bytes(), &Limits::default(), 64 * 1024 * 1024).map_err(|e| AppError::new(ErrorCode::StorageError, e.message))?;
            if &stored.hash != sha {
                return Err(AppError::new(ErrorCode::StorageError, "Durante il ripristino l'archivio dei file non tornava: non è stato cambiato nulla."));
            }
        }
    }
    let tx = store.conn_mut().transaction()?;
    let at = audit_log::now_utc(&tx)?;
    let mut new_ids: BTreeMap<String, String> = BTreeMap::new();
    let (mut restored, mut present, mut lessons) = (0, 0, 0);
    for it in &items {
        let old = it["id"].as_str().unwrap_or("").to_string();
        let origin_ref = format!("restore:{old}");
        if let Some(existing) = tx
            .query_row("SELECT id FROM knowledge_item WHERE project_id = ?1 AND origin_ref = ?2", params![project_id, origin_ref], |r| r.get::<_, String>(0))
            .optional()?
        {
            new_ids.insert(old, existing);
            present += 1;
            continue;
        }
        let kind = it["kind"].as_str().unwrap_or("note");
        let title = masker.mask_text(it["title"].as_str().unwrap_or(""));
        let vs = &texts[&old];
        let held = vs.iter().any(|(_, _, t)| masker.contains_secret(t));
        let is_lesson = matches!(kind, "lesson" | "sop");
        let state = if is_lesson {
            "proposed"
        } else if held {
            "under_review"
        } else {
            it["state"].as_str().unwrap_or("proposed")
        };
        let id = ulid::Ulid::generate().to_string();
        tx.execute(
            "INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, source_ref, state, origin, origin_ref, media_type, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'user', ?6, ?8, ?9, ?9)",
            params![id, project_id, kind, title, it["epistemic_status"].as_str(), origin_ref, state, docs::media_type(&title), at],
        )?;
        let markdown = kind != "document" || docs::media_type(&title) == "text/markdown";
        let mut prev: Option<String> = None;
        for (v, sha, text) in vs {
            let vid = ulid::Ulid::generate().to_string();
            tx.execute(
                "INSERT INTO knowledge_version (id, item_id, version, content_ref, sha256, author, created_at, supersedes) VALUES (?1, ?2, ?3, ?4, ?4, 'restore', ?5, ?6)",
                params![vid, id, v, sha, at, prev],
            )?;
            for (i, p) in chunk::split(text, markdown).iter().enumerate() {
                tx.execute(
                    "INSERT INTO chunk (id, version_id, project_id, ordinal, section, line_start, line_end, text) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![ulid::Ulid::generate().to_string(), vid, project_id, i as i64, p.section.as_deref().map(|s| masker.mask_text(s)), p.line_start as i64, p.line_end as i64, masker.mask_text(&p.text)],
                )?;
            }
            prev = Some(vid);
        }
        if is_lesson {
            lessons += 1;
        }
        new_ids.insert(old, id);
        restored += 1;
    }
    // Collegamenti: i riferimenti alle voci passano agli id nuovi; quelli dedotti tornano «non verificati».
    let remap = |r: &str| -> Option<String> {
        match r.strip_prefix("item:") {
            Some(old) => new_ids.get(old).map(|n| format!("item:{n}")),
            None => Some(r.chars().take(200).collect()),
        }
    };
    let mut links = 0;
    for l in index["links"].as_array().into_iter().flatten() {
        let (Some(from), Some(to)) = (l["from"].as_str().and_then(remap), l["to"].as_str().and_then(remap)) else { continue };
        let origin = l["origin"].as_str().unwrap_or("declared");
        let conf = l["confidence"].as_f64().filter(|c| (0.0..=1.0).contains(c));
        let (conf, method) = if origin == "inferred" { (Some(conf.unwrap_or(0.5)), Some("restored")) } else { (conf, None) };
        links += tx.execute(
            "INSERT OR IGNORE INTO knowledge_link (id, project_id, type, from_ref, to_ref, origin, confidence, method, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![ulid::Ulid::generate().to_string(), project_id, l["type"].as_str(), from, to, origin, conf, method, at],
        )?;
    }
    // Lezioni: di nuovo in revisione dall'inizio, con gli incidenti ripristinati.
    for (old, new) in &new_ids {
        let is_new_lesson: bool = tx.query_row(
            "SELECT kind IN ('lesson','sop') AND origin_ref = ?2 AND NOT EXISTS (SELECT 1 FROM lesson_review WHERE item_id = ?1) FROM knowledge_item WHERE id = ?1",
            params![new, format!("restore:{old}")],
            |r| r.get(0),
        )?;
        if is_new_lesson {
            let refs: Vec<String> = tx
                .prepare("SELECT to_ref FROM knowledge_link WHERE project_id = ?1 AND from_ref = ?2 AND type = 'learned_from' AND to_ref LIKE 'item:%'")?
                .query_map(params![project_id, format!("item:{new}")], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            tx.execute("INSERT INTO lesson_review (item_id, stage, incident_refs_json) VALUES (?1, 'proposed', ?2)", params![new, Value::from(refs).to_string()])?;
        }
    }
    let report = RestoreReport { restored, already_present: present, links, lessons_to_review: lessons };
    audit_log::append(
        &tx,
        &masker,
        NewEvent { actor: Actor::User, action: "brain.restore", subject_type: Some("project"), subject_id: Some(project_id), outcome: Outcome::Ok, details: json!(report) },
    )?;
    tx.commit()?;
    Ok(report)
}
