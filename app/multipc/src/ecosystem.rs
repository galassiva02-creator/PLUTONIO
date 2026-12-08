//! Ecosistema condiviso tra più PC (blueprint §3). Struttura del repository:
//! - `ecosystem.json` — firmato dal PC fondatore;
//! - `members/<impronta>.json` — un file per PC, scritto solo da quel PC;
//! - `changes/<impronta>/<numero a 6 cifre>.json` — cambi numerati, scritti solo dal PC che li fa.
//! Ogni PC scrive solo i propri file: nessuna sovrascrittura incrociata, nessun conflitto (§3.3).
//! Ogni file si legge **prima** controllando firma e impronta; il resto si ignora e si segnala (T-30).
use crate::remote::EcoRemote;
use crate::signed::{check, sign};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

pub const ECOSYSTEM_FILE: &str = "ecosystem.json";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn audit(store: &Store, action: &str, id: &str, outcome: Outcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor: Actor::User, action, subject_type: Some("ecosystem"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

/// Impronta abbreviata da mostrare a Valerio per il confronto a vista (primi 16 caratteri, a gruppi di 4).
pub fn short_fp(fp: &str) -> String {
    fp.chars().take(16).collect::<Vec<_>>().chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------- identità del PC

/// Identità di questo PC. Senza chiave di firma la crea, ma solo con la conferma (come in Fase 8).
pub fn ensure_device(store: &Store, name: &str, confirmed: bool) -> Result<Value> {
    if let Some(d) = device(store)? {
        return Ok(d);
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Dai un nome a questo computer (al massimo 80 caratteri)."));
    }
    let key = plutonio_dist::ensure_key(store, confirmed)?;
    let fp = key["fingerprint"].as_str().unwrap_or_default().to_string();
    let id = ulid::Ulid::generate().to_string();
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute("INSERT INTO device (id, device_id, name, key_fingerprint, created_at) VALUES ('this', ?1, ?2, ?3, ?4)", params![id, name, fp, now])
        .map_err(st)?;
    audit(store, "device.created", &id, Outcome::Ok, json!({"name": name, "fingerprint": fp}))?;
    Ok(device(store)?.unwrap())
}

pub fn device(store: &Store) -> Result<Option<Value>> {
    store
        .conn()
        .query_row("SELECT device_id, name, key_fingerprint, created_at FROM device WHERE id = 'this'", [], |r| {
            Ok(json!({"device_id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "fingerprint": r.get::<_, String>(2)?, "created_at": r.get::<_, String>(3)?}))
        })
        .optional()
        .map_err(st)
}

fn require_device(store: &Store) -> Result<(String, String)> {
    let d = device(store)?.ok_or_else(|| AppError::new(ErrorCode::ApprovalRequired, "Questo computer non ha ancora un'identità: completa il primo passo del primo avvio.").with_details(json!({"action": "create_device"})))?;
    Ok((d["fingerprint"].as_str().unwrap().to_string(), d["name"].as_str().unwrap().to_string()))
}

/// Ecosistema a cui appartiene questo PC, se c'è.
pub fn current(store: &Store) -> Result<Option<Value>> {
    store
        .conn()
        .query_row("SELECT id, name, transport, location, founder_fingerprint, joined_at, last_pull_at, token_path IS NOT NULL FROM ecosystem", [], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "transport": r.get::<_, String>(2)?,
                "location": r.get::<_, String>(3)?, "founder_fingerprint": r.get::<_, String>(4)?, "joined_at": r.get::<_, String>(5)?,
                "last_pull_at": r.get::<_, Option<String>>(6)?, "has_token": r.get::<_, bool>(7)?,
            }))
        })
        .optional()
        .map_err(st)
}

fn member_doc(eco_id: &str, name: &str, now: &str) -> Value {
    json!({"schema_version": "0.1", "kind": "member", "ecosystem_id": eco_id, "device_name": name, "plutonio_version": VERSION, "joined_at": now})
}

fn upsert_member(store: &Store, fp: &str, public_key: &str, name: &str, state: &str, is_self: bool, now: &str) -> Result<()> {
    store
        .conn()
        .execute(
            "INSERT INTO ecosystem_member (fingerprint, public_key, device_name, state, is_self, first_seen_at, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, CASE WHEN ?4 = 'pending' THEN NULL ELSE ?6 END)
             ON CONFLICT(fingerprint) DO UPDATE SET device_name = excluded.device_name",
            params![fp, public_key, name, state, is_self as i64, now],
        )
        .map_err(st)?;
    Ok(())
}

// ---------------------------------------------------------------- creare, guardare, collegarsi

/// Crea un ecosistema nuovo nel repository (che deve essere vuoto di Plutonio).
pub fn create(store: &Store, remote: &dyn EcoRemote, transport: &str, location: &str, name: &str) -> Result<Value> {
    if current(store)?.is_some() {
        return Err(AppError::new(ErrorCode::Conflict, "Questo computer fa già parte di un ecosistema."));
    }
    let (fp, dev_name) = require_device(store)?;
    if remote.get(ECOSYSTEM_FILE)?.is_some() {
        return Err(AppError::new(ErrorCode::Conflict, "In questo repository c'è già un ecosistema: scegli «Collegati a un ecosistema esistente».").with_details(json!({"action": "join"})));
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Dai un nome all'ecosistema (al massimo 80 caratteri)."));
    }
    let (key, public_b64, _) = plutonio_dist::key::load_signing(store)?;
    let id = ulid::Ulid::generate().to_string();
    let now = now_utc(store.conn())?;
    let eco = sign(json!({"schema_version": "0.1", "kind": "ecosystem", "id": id, "name": name, "created_at": now, "founder_device_name": dev_name}), &key);
    remote.put(ECOSYSTEM_FILE, &eco, None, "Plutonio: nuovo ecosistema")?;
    remote.put(&format!("members/{}.json", file_id(&fp)), &sign(member_doc(&id, &dev_name, &now), &key), None, "Plutonio: primo computer")?;
    store
        .conn()
        .execute("INSERT INTO ecosystem (id, name, transport, location, founder_fingerprint, joined_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, name, transport, location, fp, now])
        .map_err(st)?;
    upsert_member(store, &fp, &public_b64, &dev_name, "accepted", true, &now)?;
    audit(store, "ecosystem.created", &id, Outcome::Ok, json!({"name": name, "where": remote.describe()}))?;
    Ok(current(store)?.unwrap())
}

/// Legge `ecosystem.json` e lo controlla, senza scrivere nulla: serve a mostrare a Valerio nome e
/// impronta del PC fondatore prima di collegarsi.
pub fn inspect(remote: &dyn EcoRemote) -> Result<Value> {
    let (bytes, _) = remote.get(ECOSYSTEM_FILE)?.ok_or_else(|| AppError::new(ErrorCode::SourceNotFound, "In questo repository non c'è ancora un ecosistema: scegli «Crea un ecosistema nuovo».").with_details(json!({"action": "create"})))?;
    let c = check(&bytes).map_err(|why| AppError::new(ErrorCode::ValidationFailed, format!("Il file dell'ecosistema non è valido ({why}): Plutonio non si collega.")))?;
    if c.doc["kind"] != "ecosystem" || c.doc["id"].as_str().is_none() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il file dell'ecosistema non è quello che Plutonio si aspetta."));
    }
    Ok(json!({
        "id": c.doc["id"], "name": c.doc["name"], "created_at": c.doc["created_at"],
        "founder_device_name": c.doc["founder_device_name"], "founder_fingerprint": c.signer,
        "founder_fingerprint_short": short_fp(&c.signer), "founder_public_key": c.public_key,
    }))
}

/// Si collega a un ecosistema esistente. `confirmed_founder` è l'impronta che Valerio ha visto e
/// confermato con `inspect`: se nel frattempo il file è cambiato, ci si ferma.
pub fn join(store: &Store, remote: &dyn EcoRemote, transport: &str, location: &str, confirmed_founder: &str) -> Result<Value> {
    if current(store)?.is_some() {
        return Err(AppError::new(ErrorCode::Conflict, "Questo computer fa già parte di un ecosistema."));
    }
    let (fp, dev_name) = require_device(store)?;
    let info = inspect(remote)?;
    let founder = info["founder_fingerprint"].as_str().unwrap().to_string();
    if founder != confirmed_founder {
        return Err(AppError::new(ErrorCode::ApprovalMismatch, "Il computer fondatore non è quello che hai confermato: Plutonio non si collega.").with_details(json!({"seen": short_fp(&founder)})));
    }
    let id = info["id"].as_str().unwrap().to_string();
    let (key, public_b64, _) = plutonio_dist::key::load_signing(store)?;
    let now = now_utc(store.conn())?;
    let path = format!("members/{}.json", file_id(&fp));
    let existing = remote.get(&path)?.map(|(_, v)| v);
    remote.put(&path, &sign(member_doc(&id, &dev_name, &now), &key), existing.as_deref(), "Plutonio: nuovo computer")?;
    store
        .conn()
        .execute(
            "INSERT INTO ecosystem (id, name, transport, location, founder_fingerprint, joined_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, info["name"].as_str().unwrap_or(""), transport, location, founder, now],
        )
        .map_err(st)?;
    upsert_member(store, &founder, info["founder_public_key"].as_str().unwrap(), info["founder_device_name"].as_str().unwrap_or("?"), "accepted", false, &now)?;
    upsert_member(store, &fp, &public_b64, &dev_name, "accepted", true, &now)?;
    audit(store, "ecosystem.joined", &id, Outcome::Ok, json!({"name": info["name"], "founder": short_fp(&founder), "where": remote.describe()}))?;
    Ok(current(store)?.unwrap())
}

// ---------------------------------------------------------------- membri

pub fn members(store: &Store) -> Result<Vec<Value>> {
    let mut stmt = store.conn().prepare("SELECT fingerprint, device_name, state, is_self, first_seen_at, decided_at FROM ecosystem_member ORDER BY first_seen_at, fingerprint").map_err(st)?;
    let rows = stmt
        .query_map([], |r| {
            let fp: String = r.get(0)?;
            Ok(json!({"fingerprint": fp, "fingerprint_short": short_fp(&fp), "device_name": r.get::<_, String>(1)?, "state": r.get::<_, String>(2)?, "is_self": r.get::<_, bool>(3)?, "first_seen_at": r.get::<_, String>(4)?, "decided_at": r.get::<_, Option<String>>(5)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}

/// Accetta (`accept` = true) o toglie un PC. Solo Valerio, solo con conferma; il proprio PC non si tocca.
pub fn decide_member(store: &Store, fingerprint: &str, accept: bool, confirmed: bool) -> Result<Value> {
    let row: Option<(String, bool, String)> = store
        .conn()
        .query_row("SELECT state, is_self, device_name FROM ecosystem_member WHERE fingerprint = ?1", [fingerprint], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(st)?;
    let (state, is_self, name) = row.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Computer non trovato nell'ecosistema."))?;
    if is_self {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Questo computer non può accettare o togliere sé stesso."));
    }
    let target = if accept { "accepted" } else { "revoked" };
    if state == target {
        return Ok(json!({"fingerprint": fingerprint, "state": state}));
    }
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, if accept { format!("Accetti il computer «{name}» nell'ecosistema?") } else { format!("Togli il computer «{name}» dall'ecosistema?") })
            .with_details(json!({"action": if accept { "accept_member" } else { "revoke_member" }, "fingerprint_short": short_fp(fingerprint)})));
    }
    let now = now_utc(store.conn())?;
    store.conn().execute("UPDATE ecosystem_member SET state = ?1, decided_at = ?2 WHERE fingerprint = ?3", params![target, now, fingerprint]).map_err(st)?;
    if accept {
        // I cambi che aspettavano questo PC si possono applicare.
        store.conn().execute("UPDATE ecosystem_change SET state = 'applied', applied_at = ?1 WHERE device_fingerprint = ?2 AND state = 'waiting_member'", params![now, fingerprint]).map_err(st)?;
    }
    let eco = current(store)?.map(|e| e["id"].as_str().unwrap().to_string()).unwrap_or_default();
    audit(store, if accept { "ecosystem.member_accepted" } else { "ecosystem.member_revoked" }, &eco, Outcome::Ok, json!({"device_name": name, "fingerprint": short_fp(fingerprint)}))?;
    Ok(json!({"fingerprint": fingerprint, "state": target}))
}

// ---------------------------------------------------------------- cambi

/// Registra un cambio di configurazione di questo PC: firmato subito, inviato con `sync`.
pub fn record_change(store: &Store, kind: &str, payload: Value) -> Result<Value> {
    let eco = current(store)?.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Questo computer non fa parte di un ecosistema."))?;
    if kind.is_empty() || kind.len() > 60 || !kind.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'.') {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Tipo di modifica dell'ecosistema non valido."));
    }
    let (fp, _) = require_device(store)?;
    let (key, _, _) = plutonio_dist::key::load_signing(store)?;
    let seq: i64 = store.conn().query_row("SELECT COALESCE(MAX(seq), 0) + 1 FROM ecosystem_change WHERE device_fingerprint = ?1", [&fp], |r| r.get(0)).map_err(st)?;
    let now = now_utc(store.conn())?;
    let doc = json!({"schema_version": "0.1", "kind": "change", "ecosystem_id": eco["id"], "seq": seq, "change_kind": kind, "payload": payload, "created_at": now});
    let bytes = sign(doc, &key);
    store
        .conn()
        .execute(
            "INSERT INTO ecosystem_change (device_fingerprint, seq, kind, payload_json, signed_json, created_at, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'outbox')",
            params![fp, seq, kind, payload.to_string(), String::from_utf8(bytes).unwrap(), now],
        )
        .map_err(st)?;
    Ok(json!({"seq": seq, "kind": kind, "state": "outbox"}))
}

fn problem(store: &Store, path: &str, reason: &str) -> Result<()> {
    let now = now_utc(store.conn())?;
    store.conn().execute("INSERT OR IGNORE INTO ecosystem_problem (path, reason, seen_at) VALUES (?1, ?2, ?3)", params![path, reason, now]).map_err(st)?;
    Ok(())
}

pub fn problems(store: &Store) -> Result<Vec<Value>> {
    let mut stmt = store.conn().prepare("SELECT path, reason, seen_at FROM ecosystem_problem ORDER BY id").map_err(st)?;
    let rows = stmt
        .query_map([], |r| Ok(json!({"path": r.get::<_, String>(0)?, "reason": r.get::<_, String>(1)?, "seen_at": r.get::<_, String>(2)?})))
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}

/// Nei nomi dei file l'impronta va senza il prefisso `sha256:` (i due punti non sono ammessi).
pub fn file_id(fp: &str) -> &str {
    fp.strip_prefix("sha256:").unwrap_or(fp)
}

fn full_fp(id: &str) -> String {
    format!("sha256:{id}")
}

fn is_fp(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Invia i cambi di questo PC e legge quelli degli altri. Ogni file è controllato prima di contare.
/// Senza rete restituisce l'errore e i cambi restano in coda («da inviare»).
pub fn sync(store: &Store, remote: &dyn EcoRemote) -> Result<Value> {
    let eco = current(store)?.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Questo computer non fa parte di un ecosistema."))?;
    let eco_id = eco["id"].as_str().unwrap().to_string();
    let (self_fp, _) = require_device(store)?;
    let mut report = json!({"sent": 0, "applied": 0, "waiting_member": 0, "ignored": 0, "new_members": [], "problems": 0});

    // 0. Il file dell'ecosistema deve essere ancora quello giusto.
    let info = inspect(remote)?;
    if info["id"] != eco_id.as_str() || info["founder_fingerprint"] != eco["founder_fingerprint"] {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il file dell'ecosistema nel repository è cambiato (altro fondatore o altro ecosistema): Plutonio si ferma e non applica nulla."));
    }

    // 1. Invio dei miei cambi, uno alla volta (l'API va usata in serie).
    let outbox: Vec<(i64, String)> = {
        let mut stmt = store.conn().prepare("SELECT seq, signed_json FROM ecosystem_change WHERE device_fingerprint = ?1 AND state = 'outbox' ORDER BY seq").map_err(st)?;
        let rows = stmt.query_map([&self_fp], |r| Ok((r.get(0)?, r.get(1)?))).map_err(st)?.collect::<std::result::Result<Vec<_>, _>>().map_err(st)?;
        rows
    };
    for (seq, signed) in outbox {
        let path = format!("changes/{}/{seq:06}.json", file_id(&self_fp));
        match remote.get(&path)? {
            Some((bytes, _)) if bytes == signed.as_bytes() => {}
            Some(_) => return Err(AppError::new(ErrorCode::Conflict, "Nel repository c'è già un cambio con lo stesso numero ma diverso: Plutonio si ferma.").with_details(json!({"path": path}))),
            None => {
                remote.put(&path, signed.as_bytes(), None, "Plutonio: cambio di configurazione")?;
            }
        }
        let now = now_utc(store.conn())?;
        store.conn().execute("UPDATE ecosystem_change SET state = 'applied', applied_at = ?1 WHERE device_fingerprint = ?2 AND seq = ?3", params![now, self_fp, seq]).map_err(st)?;
        report["sent"] = json!(report["sent"].as_i64().unwrap() + 1);
    }

    // 2. Cartella principale: solo i nomi attesi.
    for (name, is_dir) in remote.list("")? {
        let expected = (name == ECOSYSTEM_FILE && !is_dir) || ((name == "members" || name == "changes" || name == "files") && is_dir) || name == "README.md";
        if !expected {
            problem(store, &name, "file o cartella non previsti: ignorati")?;
        }
    }

    // 3. Membri: un file per PC, firmato da quel PC, per questo ecosistema.
    let now = now_utc(store.conn())?;
    for (name, is_dir) in remote.list("members")? {
        let path = format!("members/{name}");
        let Some(fp) = name.strip_suffix(".json").filter(|f| is_fp(f) && !is_dir).map(full_fp) else {
            problem(store, &path, "nome non previsto: ignorato")?;
            continue;
        };
        let Some((bytes, _)) = remote.get(&path)? else { continue };
        let c = match check(&bytes) {
            Ok(c) => c,
            Err(why) => {
                problem(store, &path, &why)?;
                continue;
            }
        };
        if c.signer != fp || c.doc["kind"] != "member" || c.doc["ecosystem_id"] != eco_id.as_str() {
            problem(store, &path, "firmato da un altro computer o per un altro ecosistema: ignorato")?;
            continue;
        }
        let fp = fp.as_str();
        let known: Option<String> = store.conn().query_row("SELECT state FROM ecosystem_member WHERE fingerprint = ?1", [fp], |r| r.get(0)).optional().map_err(st)?;
        let dev = c.doc["device_name"].as_str().unwrap_or("?").chars().take(80).collect::<String>();
        if known.is_none() {
            upsert_member(store, fp, &c.public_key, &dev, "pending", false, &now)?;
            report["new_members"].as_array_mut().unwrap().push(json!({"fingerprint": fp, "fingerprint_short": short_fp(fp), "device_name": dev}));
        }
    }

    // 4. Cambi degli altri PC.
    for (dir, is_dir) in remote.list("changes")? {
        if !is_dir || !is_fp(&dir) {
            problem(store, &format!("changes/{dir}"), "nome non previsto: ignorato")?;
            continue;
        }
        let path_dir = dir.clone();
        let dir = full_fp(&dir);
        if dir == self_fp {
            continue;
        }
        let state: Option<String> = store.conn().query_row("SELECT state FROM ecosystem_member WHERE fingerprint = ?1", [&dir], |r| r.get(0)).optional().map_err(st)?;
        for (file, is_dir2) in remote.list(&format!("changes/{path_dir}"))? {
            let path = format!("changes/{path_dir}/{file}");
            let seq = file.strip_suffix(".json").filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_digit())).and_then(|s| s.parse::<i64>().ok()).filter(|n| *n >= 1);
            let Some(seq) = seq.filter(|_| !is_dir2) else {
                problem(store, &path, "nome non previsto: ignorato")?;
                continue;
            };
            let seen: Option<String> = store.conn().query_row("SELECT state FROM ecosystem_change WHERE device_fingerprint = ?1 AND seq = ?2", params![dir, seq], |r| r.get(0)).optional().map_err(st)?;
            if seen.is_some() {
                continue;
            }
            let Some((bytes, _)) = remote.get(&path)? else { continue };
            let c = match check(&bytes) {
                Ok(c) => c,
                Err(why) => {
                    problem(store, &path, &why)?;
                    continue;
                }
            };
            if c.signer != dir || c.doc["kind"] != "change" || c.doc["ecosystem_id"] != eco_id.as_str() || c.doc["seq"] != seq {
                problem(store, &path, "firmato da un altro computer, per un altro ecosistema o con un numero diverso: ignorato")?;
                continue;
            }
            let new_state = match state.as_deref() {
                Some("accepted") => "applied",
                Some("pending") => "waiting_member",
                _ => "ignored",
            };
            if new_state == "ignored" {
                problem(store, &path, "computer non accettato o tolto: cambio ignorato")?;
            }
            store
                .conn()
                .execute(
                    "INSERT INTO ecosystem_change (device_fingerprint, seq, kind, payload_json, signed_json, created_at, state, applied_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CASE WHEN ?7 = 'applied' THEN ?8 END)",
                    params![dir, seq, c.doc["change_kind"].as_str().unwrap_or("?"), c.doc["payload"].to_string(), String::from_utf8_lossy(&bytes), c.doc["created_at"].as_str().unwrap_or(""), new_state, now],
                )
                .map_err(st)?;
            report[new_state] = json!(report[new_state].as_i64().unwrap() + 1);
        }
    }

    store.conn().execute("UPDATE ecosystem SET last_pull_at = ?1", [&now]).map_err(st)?;
    report["problems"] = json!(problems(store)?.len());
    audit(store, "ecosystem.synced", &eco_id, Outcome::Ok, report.clone())?;
    Ok(report)
}

/// Cambi applicati (di tutti i PC accettati), in ordine di orario: lo stato dell'ecosistema.
pub fn applied_changes(store: &Store) -> Result<Vec<Value>> {
    let mut stmt = store
        .conn()
        .prepare("SELECT device_fingerprint, seq, kind, payload_json, created_at FROM ecosystem_change WHERE state = 'applied' ORDER BY created_at, device_fingerprint, seq")
        .map_err(st)?;
    let rows = stmt
        .query_map([], |r| {
            let payload: String = r.get(3)?;
            Ok(json!({"device": r.get::<_, String>(0)?, "seq": r.get::<_, i64>(1)?, "kind": r.get::<_, String>(2)?, "payload": serde_json::from_str::<Value>(&payload).unwrap_or(Value::Null), "created_at": r.get::<_, String>(4)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}

/// Cambi di questo PC non ancora inviati.
pub fn outbox_count(store: &Store) -> Result<i64> {
    store.conn().query_row("SELECT COUNT(*) FROM ecosystem_change WHERE state = 'outbox'", [], |r| r.get(0)).map_err(st)
}
