//! Base aggiornabile senza nuova versione dell'app (1.7.0, D-67, FR-077, T-123, T-124).
//!
//! La base (`ecosystem-base.json`) e i moduli (`modules.json`) si prendono **solo** da una cartella che sceglie la
//! persona (di norma la cartella `app` del repository sul PC, dopo `git pull`) oppure dall'ecosistema, se firmati da
//! un PC membro accettato. Prima di usarli: controlli (schema, commit interi, indirizzi dei connettori, elenchi
//! fissi dell'installatore), anteprima «N voci cambiate», firma con la chiave del PC (manifesto della 1.2.0).
//! La base in uso sta in `data/base/`, quella di prima in `data/base-previous/`. Mai da hook, componenti o web.
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use plutonio_dist::base_manifest;
use plutonio_installer::modules_plugin::{FOREIGN_PER_PROJECT, MODULE_CONNECTORS, MODULE_REMOTE_CONNECTORS};
use plutonio_multipc::align;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const BASE_FILE: &str = "ecosystem-base.json";
pub const MODULES_FILE: &str = "modules.json";
const DIR: &str = "base";
const PREVIOUS: &str = "base-previous";

fn bad(m: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationFailed, m)
}

fn audit(store: &Store, action: &str, outcome: Outcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor: Actor::User, action, subject_type: Some("ecosystem_base"), subject_id: None, outcome, details })?;
    Ok(())
}

/// Dove stanno i due file nella cartella scelta: la cartella `app` del repository, la radice del repository, o una
/// cartella che li contiene direttamente.
pub fn locate(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    for root in [folder.to_path_buf(), folder.join("app")] {
        let b = root.join("core").join("seed").join(BASE_FILE);
        let m = root.join("ecosystem").join("seed").join(MODULES_FILE);
        if b.is_file() && m.is_file() {
            return Some((b, m));
        }
    }
    let (b, m) = (folder.join(BASE_FILE), folder.join(MODULES_FILE));
    (b.is_file() && m.is_file()).then_some((b, m))
}

fn entries_by_id(doc: &Value) -> BTreeMap<String, Value> {
    doc["entries"].as_array().into_iter().flatten().filter_map(|e| e["id"].as_str().map(|id| (id.to_string(), e.clone()))).collect()
}

fn full_commit(c: &str) -> bool {
    c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Controlli su una base e sui moduli. Un elenco vuoto vuol dire «si può usare».
pub fn check(base_text: &str, modules_text: &str) -> Vec<String> {
    let mut p = vec![];
    let base: Value = match serde_json::from_str(base_text) {
        Ok(v) => v,
        Err(e) => return vec![format!("{BASE_FILE} non è un JSON valido: {e}")],
    };
    let modules: Value = match serde_json::from_str(modules_text) {
        Ok(v) => v,
        Err(e) => return vec![format!("{MODULES_FILE} non è un JSON valido: {e}")],
    };
    let major = |v: &Value| v["schema_version"].as_str().and_then(|s| s.split('.').next()).map(str::to_string);
    if major(&base).as_deref() != Some("2") {
        p.push(format!("la base ha lo schema {}: questa versione di Plutonio legge solo lo schema 2", base["schema_version"]));
    }
    let Some(list) = base["entries"].as_array().filter(|a| !a.is_empty()) else {
        p.push("la base non ha voci".into());
        return p;
    };
    let embedded: Value = serde_json::from_str(align::BASE_JSON).unwrap_or(Value::Null);
    let old = entries_by_id(&embedded);
    let mut ids = BTreeSet::new();
    for e in list {
        let Some(id) = e["id"].as_str().filter(|s| !s.is_empty()) else {
            p.push("una voce non ha l'identificativo".into());
            continue;
        };
        if !ids.insert(id.to_string()) {
            p.push(format!("{id}: voce doppia"));
        }
        let url = e["source"]["url"].as_str().unwrap_or("");
        if !url.starts_with("https://") {
            p.push(format!("{id}: la fonte non è un indirizzo https"));
        }
        let commit = e["source"]["commit"].as_str().unwrap_or("");
        if commit != "unknown" && !full_commit(commit) {
            p.push(format!("{id}: commit «{commit}» non intero (regola S-08)"));
        }
        if e["license"].as_str().is_none_or(|l| l.trim().is_empty()) {
            p.push(format!("{id}: licenza vuota (si scrive «unknown» se non è nota)"));
        }
        if matches!(e["readiness"].as_str(), Some("pronto") | Some("da_configurare")) {
            p.push(format!("{id}: una scheda della base non può dirsi «{}»", e["readiness"].as_str().unwrap_or("")));
        }
        // Indirizzo di un connettore: quello già noto non cambia; uno nuovo dev'essere https o fornito da te.
        if let Some(c) = e["connector"]["url"].as_str() {
            let known = old.get(id).and_then(|o| o["connector"]["url"].as_str());
            match known {
                Some(k) if k != c => p.push(format!("{id}: l'indirizzo del connettore cambia ({k} → {c}): non ammesso in un aggiornamento della base")),
                None if c != "user_supplied" && !c.starts_with("https://") => p.push(format!("{id}: indirizzo del connettore non https")),
                _ => {}
            }
        }
    }
    if major(&modules).as_deref().is_none() {
        p.push(format!("{MODULES_FILE}: manca schema_version"));
    }
    for m in modules["modules"].as_array().into_iter().flatten() {
        let mid = m["id"].as_str().unwrap_or("?");
        for c in m["connectors"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            if !MODULE_CONNECTORS.iter().any(|(n, _)| *n == name) && !MODULE_REMOTE_CONNECTORS.iter().any(|(n, _)| *n == name) {
                p.push(format!("modulo {mid}: connettore «{name}» non previsto dall'installatore"));
            }
        }
        for f in m["per_project"].as_array().into_iter().flatten() {
            let name = f["plugin"].as_str().unwrap_or("");
            if !FOREIGN_PER_PROJECT.contains(&name) {
                p.push(format!("modulo {mid}: plugin per progetto «{name}» non previsto dall'installatore"));
            }
        }
    }
    p
}

/// Che cosa cambia fra due basi: voci aggiunte, tolte e cambiate (per nome), e moduli cambiati.
pub fn diff(old_base: &str, new_base: &str, old_modules: &str, new_modules: &str) -> Value {
    let (o, n) = (entries_by_id(&serde_json::from_str(old_base).unwrap_or(Value::Null)), entries_by_id(&serde_json::from_str(new_base).unwrap_or(Value::Null)));
    let name = |e: &Value, id: &str| e["name"].as_str().unwrap_or(id).to_string();
    let added: Vec<Value> = n.iter().filter(|(k, _)| !o.contains_key(*k)).map(|(k, e)| json!({"id": k, "name": name(e, k), "level": e["level"]})).collect();
    let removed: Vec<Value> = o.iter().filter(|(k, _)| !n.contains_key(*k)).map(|(k, e)| json!({"id": k, "name": name(e, k)})).collect();
    let changed: Vec<Value> = n
        .iter()
        .filter_map(|(k, e)| {
            let before = o.get(k)?;
            if before == e {
                return None;
            }
            let fields: Vec<&str> = e.as_object().into_iter().flatten().filter(|(f, v)| before.get(f.as_str()) != Some(v)).map(|(f, _)| f.as_str()).chain(before.as_object().into_iter().flatten().filter(|(f, _)| e.get(f.as_str()).is_none()).map(|(f, _)| f.as_str())).collect();
            Some(json!({"id": k, "name": name(e, k), "fields": fields}))
        })
        .collect();
    let mods = |t: &str| -> BTreeMap<String, Value> {
        serde_json::from_str::<Value>(t).ok().and_then(|v| v["modules"].as_array().cloned()).unwrap_or_default().into_iter().filter_map(|m| m["id"].as_str().map(|id| (id.to_string(), m.clone()))).collect()
    };
    let (om, nm) = (mods(old_modules), mods(new_modules));
    let modules_changed: Vec<String> = nm.iter().filter(|(k, m)| om.get(*k) != Some(*m)).map(|(k, _)| k.clone()).chain(om.keys().filter(|k| !nm.contains_key(*k)).cloned()).collect();
    let total = added.len() + removed.len() + changed.len() + modules_changed.len();
    json!({"added": added, "removed": removed, "changed": changed, "modules_changed": modules_changed, "total": total})
}

fn files_hash(base: &str, modules: &str) -> String {
    sha256_hex(format!("{}\n{}", sha256_hex(base.as_bytes()), sha256_hex(modules.as_bytes())).as_bytes()).trim_start_matches("sha256:").to_string()
}

/// Impronte delle chiavi di cui ci si fida per una base: la propria e quelle dei PC membri accettati.
fn trusted(store: &Store) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let mut q = store.conn().prepare("SELECT fingerprint FROM signing_key WHERE state = 'active' UNION SELECT fingerprint FROM ecosystem_member WHERE state = 'accepted'").map_err(AppError::storage)?;
    for r in q.query_map([], |r| r.get::<_, String>(0)).map_err(AppError::storage)? {
        out.insert(r.map_err(AppError::storage)?);
    }
    Ok(out)
}

fn read_dir_files(dir: &Path) -> Option<(String, String, Value)> {
    let b = std::fs::read_to_string(dir.join(BASE_FILE)).ok()?;
    let m = std::fs::read_to_string(dir.join(MODULES_FILE)).ok()?;
    let man: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(base_manifest::FILE)).ok()?).ok()?;
    Some((b, m, man))
}

fn verify_set(store: &Store, base: &str, modules: &str, manifest: &Value) -> std::result::Result<(), Vec<String>> {
    base_manifest::verify(manifest, &[(BASE_FILE, base.as_bytes()), (MODULES_FILE, modules.as_bytes())], None)?;
    let fp = manifest["key"]["fingerprint"].as_str().unwrap_or("");
    if !trusted(store).map_err(|e| vec![e.message])?.contains(fp) {
        return Err(vec!["firmata da una chiave che non è di questo PC né di un PC accettato dell'ecosistema".into()]);
    }
    let p = check(base, modules);
    if p.is_empty() {
        Ok(())
    } else {
        Err(p)
    }
}

/// All'apertura: mette in uso la base aggiornata se c'è ed è ancora valida; altrimenti resta quella interna.
pub fn load_active(store: &Store) -> Value {
    let dir = store.data_dir().join(DIR);
    let Some((b, m, man)) = read_dir_files(&dir) else {
        align::set_active_base(None);
        crate::modules::set_active_seed(None);
        return json!({"active": "embedded"});
    };
    match verify_set(store, &b, &m, &man) {
        Ok(()) => {
            align::set_active_base(Some(b));
            crate::modules::set_active_seed(Some(m));
            json!({"active": "updated"})
        }
        Err(p) => {
            align::set_active_base(None);
            crate::modules::set_active_seed(None);
            json!({"active": "embedded", "problems": p})
        }
    }
}

fn current_texts() -> (String, String) {
    (align::base_json().to_string(), crate::modules::seed_text().to_string())
}

/// Lo stato per l'interfaccia: base in uso, chi l'ha firmata, base di prima, aggiornamento arrivato dall'ecosistema.
pub fn status(store: &Store) -> Result<Value> {
    let dir = store.data_dir().join(DIR);
    let man = read_dir_files(&dir).map(|(_, _, m)| m);
    let (b, _) = current_texts();
    let count = serde_json::from_str::<Value>(&b).ok().and_then(|v| v["entries"].as_array().map(|a| a.len())).unwrap_or(0);
    let pending = pending_from_ecosystem(store)?.map(|p| json!({"device": p.device, "created_at": p.created_at, "changes": p.diff["total"]}));
    Ok(json!({
        "active": if man.is_some() && b != align::BASE_JSON { "updated" } else { "embedded" },
        "entries": count,
        "signed_by": man.as_ref().map(|m| m["key"]["fingerprint"].clone()),
        "created_at": man.as_ref().map(|m| m["created_at"].clone()),
        "previous": store.data_dir().join(PREVIOUS).join(BASE_FILE).is_file() || man.is_some(),
        "from_ecosystem": pending,
    }))
}

/// Anteprima da una cartella: controlli e differenze con la base in uso. Non scrive nulla.
pub fn preview(folder: &Path) -> Result<Value> {
    let Some((bp, mp)) = locate(folder) else {
        return Err(bad("In questa cartella non trovo la base: scegli la cartella del repository di Plutonio (quella con «app»), dopo «git pull»."));
    };
    let b = std::fs::read_to_string(&bp).map_err(AppError::io)?;
    let m = std::fs::read_to_string(&mp).map_err(AppError::io)?;
    let (cb, cm) = current_texts();
    let problems = check(&b, &m);
    Ok(json!({"folder": folder.display().to_string(), "problems": problems, "diff": diff(&cb, &b, &cm, &m), "hash": files_hash(&b, &m), "same": cb == b && cm == m}))
}

fn write_set(dir: &Path, b: &str, m: &str, manifest: &Value) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(AppError::io)?;
    std::fs::write(dir.join(BASE_FILE), b).map_err(AppError::io)?;
    std::fs::write(dir.join(MODULES_FILE), m).map_err(AppError::io)?;
    std::fs::write(dir.join(base_manifest::FILE), serde_json::to_vec_pretty(manifest).unwrap_or_default()).map_err(AppError::io)?;
    Ok(())
}

/// Sposta la base in uso in `base-previous` (quella di prima ancora si perde: se ne tiene una sola).
fn keep_previous(store: &Store) -> Result<()> {
    let (dir, prev) = (store.data_dir().join(DIR), store.data_dir().join(PREVIOUS));
    if dir.is_dir() {
        if prev.exists() {
            std::fs::remove_dir_all(&prev).map_err(AppError::io)?;
        }
        std::fs::rename(&dir, &prev).map_err(AppError::io)?;
    } else if !prev.exists() {
        // La base di prima era quella interna: si annota, così «Rimetti la base di prima» torna a quella.
        std::fs::create_dir_all(&prev).map_err(AppError::io)?;
        std::fs::write(prev.join("EMBEDDED"), "base interna di Plutonio\n").map_err(AppError::io)?;
    } else {
        std::fs::remove_dir_all(&prev).map_err(AppError::io)?;
        std::fs::create_dir_all(&prev).map_err(AppError::io)?;
        std::fs::write(prev.join("EMBEDDED"), "base interna di Plutonio\n").map_err(AppError::io)?;
    }
    Ok(())
}

fn activate(store: &Store, b: String, m: String) -> Result<Value> {
    align::set_active_base(Some(b));
    crate::modules::set_active_seed(Some(m));
    let n = align::seed_base(store)?;
    let base: Value = serde_json::from_str(&align::base_json()).unwrap_or(Value::Null);
    align::retire_removed(store, &base)?;
    Ok(json!({"entries": n}))
}

/// «Aggiorna la base» dalla cartella: solo con l'impronta dell'anteprima vista (`confirmed_hash`), firma con la
/// chiave del PC (la crea se manca: la persona ha premuto il pulsante sapendolo), conserva quella di prima.
pub fn apply(store: &Store, folder: &Path, confirmed_hash: &str) -> Result<Value> {
    let p = preview(folder)?;
    if p["hash"] != confirmed_hash {
        return Err(AppError::new(ErrorCode::Conflict, "La base nella cartella è cambiata dopo l'anteprima: guardala di nuovo."));
    }
    if let Some(list) = p["problems"].as_array().filter(|a| !a.is_empty()) {
        audit(store, "base.update_refused", Outcome::Denied, json!({"problems": list}))?;
        return Err(bad("La base non passa i controlli: non la uso.").with_details(json!({"problems": list})));
    }
    let (bp, mp) = locate(folder).ok_or_else(|| bad("Base non trovata."))?;
    let b = std::fs::read_to_string(bp).map_err(AppError::io)?;
    let m = std::fs::read_to_string(mp).map_err(AppError::io)?;
    plutonio_dist::ensure_key(store, true)?;
    let (key, _, fp) = plutonio_dist::key::load_signing(store)?;
    let now = now_utc(store.conn())?;
    let manifest = base_manifest::create(&[(BASE_FILE, b.as_bytes()), (MODULES_FILE, m.as_bytes())], &key, crate::VERSION, &now);
    keep_previous(store)?;
    write_set(&store.data_dir().join(DIR), &b, &m, &manifest)?;
    let r = activate(store, b.clone(), m.clone())?;
    audit(store, "base.updated", Outcome::Ok, json!({"rule": "D-67", "source": "folder", "signed_by": fp, "diff": p["diff"]["total"], "entries": r["entries"]}))?;
    // Nell'ecosistema: la base firmata va agli altri PC con il prossimo «Sincronizza».
    let shared = if plutonio_multipc::ecosystem::current(store)?.is_some() {
        plutonio_multipc::ecosystem::record_change(store, "base.published", json!({"manifest": manifest, "base": b, "modules": m}))?;
        true
    } else {
        false
    };
    Ok(json!({"updated": true, "diff": p["diff"], "entries": r["entries"], "signed_by": fp, "shared": shared}))
}

pub struct Pending {
    pub device: String,
    pub created_at: String,
    pub base: String,
    pub modules: String,
    pub manifest: Value,
    pub diff: Value,
}

/// L'ultima base arrivata dall'ecosistema da un altro PC, se diversa da quella in uso.
pub fn pending_from_ecosystem(store: &Store) -> Result<Option<Pending>> {
    let row: Option<(String, String, String)> = store
        .conn()
        .query_row(
            "SELECT c.device_fingerprint, c.payload_json, c.created_at FROM ecosystem_change c JOIN ecosystem_member m ON m.fingerprint = c.device_fingerprint
             WHERE c.kind = 'base.published' AND c.state = 'applied' AND m.state = 'accepted' AND m.is_self = 0 ORDER BY c.created_at DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map(Some)
        .or_else(|e| if matches!(e, rusqlite::Error::QueryReturnedNoRows) { Ok(None) } else { Err(e) })
        .map_err(AppError::storage)?;
    let Some((device, payload, created_at)) = row else { return Ok(None) };
    let v: Value = serde_json::from_str(&payload).unwrap_or(Value::Null);
    let (b, m) = (v["base"].as_str().unwrap_or("").to_string(), v["modules"].as_str().unwrap_or("").to_string());
    let (cb, cm) = current_texts();
    if b.is_empty() || (b == cb && m == cm) {
        return Ok(None);
    }
    let d = diff(&cb, &b, &cm, &m);
    Ok(Some(Pending { device, created_at, base: b, modules: m, manifest: v["manifest"].clone(), diff: d }))
}

/// Anteprima della base arrivata dall'ecosistema.
pub fn preview_ecosystem(store: &Store) -> Result<Value> {
    let p = pending_from_ecosystem(store)?.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Nessuna base nuova arrivata dagli altri computer."))?;
    let problems = match verify_set(store, &p.base, &p.modules, &p.manifest) {
        Ok(()) => vec![],
        Err(v) => v,
    };
    Ok(json!({"device": p.device, "created_at": p.created_at, "problems": problems, "diff": p.diff, "hash": files_hash(&p.base, &p.modules)}))
}

/// «Usa la base degli altri computer»: tiene la firma del PC che l'ha pubblicata.
pub fn apply_ecosystem(store: &Store, confirmed_hash: &str) -> Result<Value> {
    let p = pending_from_ecosystem(store)?.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Nessuna base nuova arrivata dagli altri computer."))?;
    if files_hash(&p.base, &p.modules) != confirmed_hash {
        return Err(AppError::new(ErrorCode::Conflict, "La base arrivata è cambiata dopo l'anteprima: guardala di nuovo."));
    }
    if let Err(problems) = verify_set(store, &p.base, &p.modules, &p.manifest) {
        audit(store, "base.update_refused", Outcome::Denied, json!({"source": "ecosystem", "problems": problems}))?;
        return Err(bad("La base arrivata non passa i controlli: non la uso.").with_details(json!({"problems": problems})));
    }
    keep_previous(store)?;
    write_set(&store.data_dir().join(DIR), &p.base, &p.modules, &p.manifest)?;
    let r = activate(store, p.base.clone(), p.modules.clone())?;
    audit(store, "base.updated", Outcome::Ok, json!({"rule": "D-67", "source": "ecosystem", "signed_by": p.manifest["key"]["fingerprint"], "diff": p.diff["total"], "entries": r["entries"]}))?;
    Ok(json!({"updated": true, "diff": p.diff, "entries": r["entries"]}))
}

/// «Rimetti la base di prima»: la base conservata torna in uso (o quella interna, se prima c'era quella).
pub fn restore(store: &Store, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Per rimettere la base di prima serve la tua conferma."));
    }
    let (dir, prev) = (store.data_dir().join(DIR), store.data_dir().join(PREVIOUS));
    if !prev.is_dir() && !dir.is_dir() {
        return Err(AppError::new(ErrorCode::NotFound, "Plutonio usa già la base interna: non c'è una base di prima."));
    }
    let back_to_embedded = !prev.is_dir() || prev.join("EMBEDDED").is_file();
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).map_err(AppError::io)?;
    }
    let r = if back_to_embedded {
        if prev.is_dir() {
            std::fs::remove_dir_all(&prev).map_err(AppError::io)?;
        }
        activate(store, align::BASE_JSON.to_string(), crate::modules::SEED.to_string())?;
        align::set_active_base(None);
        crate::modules::set_active_seed(None);
        json!({"active": "embedded"})
    } else {
        std::fs::rename(&prev, &dir).map_err(AppError::io)?;
        let (b, m, man) = read_dir_files(&dir).ok_or_else(|| bad("La base di prima è incompleta."))?;
        if let Err(p) = verify_set(store, &b, &m, &man) {
            std::fs::remove_dir_all(&dir).map_err(AppError::io)?;
            activate(store, align::BASE_JSON.to_string(), crate::modules::SEED.to_string())?;
            align::set_active_base(None);
            crate::modules::set_active_seed(None);
            return Err(bad("La base di prima non passa più i controlli: torno a quella interna.").with_details(json!({"problems": p})));
        }
        activate(store, b, m)?;
        json!({"active": "updated"})
    };
    audit(store, "base.restored", Outcome::Ok, json!({"rule": "D-67", "active": r["active"]}))?;
    Ok(r)
}
