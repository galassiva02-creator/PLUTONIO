//! Regola generale delle autorizzazioni (D-40, blueprint della Fase 9 §5-quinquies).
//!
//! La persona dà **una volta** il consenso permanente («Prepara tutto»): da lì i componenti previsti
//! (base ed ecosistema, non esclusi) si approvano e si installano senza altre conferme, ma solo se la
//! verifica della Fase 3 non li blocca. Il consenso è un'approvazione dell'utente (`decided_by = 'user'`),
//! si può ritirare, e non copre mai componenti nuovi (caso A) né rimozioni (caso B).
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::store::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// `https://github.com/Owner/Repo(.git)(/…)` oppure `owner/repo` → `owner/repo` in minuscolo.
pub fn repo_key(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/');
    let u = u.strip_prefix("https://github.com/").or_else(|| u.strip_prefix("http://github.com/")).unwrap_or(u);
    let u = u.strip_suffix(".git").unwrap_or(u);
    let mut parts = u.split('/');
    let (o, r) = (parts.next()?, parts.next()?);
    if o.is_empty() || r.is_empty() || o.contains(':') {
        return None;
    }
    Some(format!("{}/{}", o.to_ascii_lowercase(), r.to_ascii_lowercase()))
}

/// Per le schede che indicano una sottocartella (`…/tree/<ramo>/<percorso>`), il percorso.
fn subpath(url: &str) -> Option<String> {
    let i = url.find("/tree/")?;
    let rest = &url[i + "/tree/".len()..];
    let (_, path) = rest.split_once('/')?;
    let p = path.trim_matches('/');
    (!p.is_empty()).then(|| p.to_string())
}

/// Il consenso permanente attivo, se c'è.
pub fn active(conn: &Connection) -> Result<Option<Value>> {
    Ok(conn
        .query_row(
            "SELECT id, approval_id, granted_at FROM standing_consent WHERE revoked_at IS NULL ORDER BY granted_at DESC LIMIT 1",
            [],
            |r| Ok(json!({"id": r.get::<_, String>(0)?, "approval_id": r.get::<_, String>(1)?, "granted_at": r.get::<_, String>(2)?})),
        )
        .optional()?)
}

/// La persona avvia la configurazione standard: registra il consenso permanente (una sola volta).
pub fn grant(store: &mut Store) -> Result<Value> {
    if let Some(c) = active(store.conn())? {
        return Ok(c);
    }
    let approval_id = ulid::Ulid::generate().to_string();
    let id = ulid::Ulid::generate().to_string();
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let now: String = tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0))?;
    // L'impronta descrive che cosa si approva: la regola D-40, non un contenuto preciso.
    let hash = crate::store::sha256_hex(b"plutonio:D-40:standing-consent:v1");
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at)
         VALUES (?1, 'standing_consent', ?2, ?3, 'approved', 'D-40: configurazione standard in automatico', 'user', ?4)",
        params![approval_id, id, hash, now],
    )?;
    tx.execute("INSERT INTO standing_consent (id, approval_id, granted_at) VALUES (?1, ?2, ?3)", params![id, approval_id, now])?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "consent.standing_granted",
        subject_type: Some("standing_consent"),
        subject_id: Some(&id),
        outcome: Outcome::Ok,
        details: json!({"rule": "D-40", "approval_id": approval_id}),
    })?;
    tx.commit()?;
    Ok(json!({"id": id, "approval_id": approval_id, "granted_at": now}))
}

/// Ritira il consenso: da qui in poi ogni installazione torna a chiedere conferma.
pub fn revoke(store: &mut Store) -> Result<bool> {
    let Some(c) = active(store.conn())? else { return Ok(false) };
    let id = c["id"].as_str().unwrap_or_default().to_string();
    store.conn().execute("UPDATE standing_consent SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1", [&id])?;
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent {
        actor: Actor::User,
        action: "consent.standing_revoked",
        subject_type: Some("standing_consent"),
        subject_id: Some(&id),
        outcome: Outcome::Ok,
        details: json!({"rule": "D-40"}),
    })?;
    Ok(true)
}

/// Voce prevista del ponte con Claude Code (D-38): il plugin `plutonio` che Plutonio genera da sé.
pub const BRIDGE_ID: &str = "plutonio/ponte";

/// Voce prevista del connettore locale `plutonio-brain` verso il Second Brain (D-38).
pub const BRAIN_ID: &str = "plutonio/second-brain";

/// Cartella in cui Plutonio genera il plugin del ponte, dentro i propri dati.
pub fn bridge_dir(data_dir: &std::path::Path) -> std::path::PathBuf {
    data_dir.join("bridge").join("plutonio")
}

/// La scheda prevista (non esclusa) a cui appartiene questa versione, se c'è.
pub fn expected_for(conn: &Connection, version_id: &str) -> Result<Option<String>> {
    let row: Option<(Option<String>, String)> = conn
        .query_row(
            "SELECT s.url, COALESCE(c.path_in_source, '') FROM component_version v JOIN component c ON c.id = v.component_id
             LEFT JOIN source_repository s ON s.id = c.source_repository_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((Some(url), path)) = row else { return Ok(None) };
    // Il plugin del ponte: viene solo dalla cartella dei dati di Plutonio (scritta da Plutonio stesso).
    if let Some(db) = conn.path().filter(|p| !p.is_empty()) {
        if let Some(data) = std::path::Path::new(db).parent() {
            let same = |a: &std::path::Path, b: &std::path::Path| match (a.canonicalize(), b.canonicalize()) {
                (Ok(x), Ok(y)) => x == y,
                _ => false,
            };
            if same(std::path::Path::new(&url), &bridge_dir(data)) {
                let ok: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM expected_component WHERE id = ?1 AND excluded = 0)", [BRIDGE_ID], |r| r.get(0))?;
                return Ok(ok.then(|| BRIDGE_ID.to_string()));
            }
        }
    }
    let Some(key) = repo_key(&url) else { return Ok(None) };
    let mut stmt = conn.prepare("SELECT id, entry_json FROM expected_component WHERE excluded = 0 ORDER BY id")?;
    let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
    // La scheda più precisa vince: una scheda su una sottocartella (`…/plugins/plugin-dev`) prima di quella
    // sull'intero repository. Una scheda di tipo «marketplace» non copre i suoi plugin: sono un elenco da
    // cui si sceglie uno per uno (caso A), non componenti previsti.
    let mut best: Option<(usize, String, bool)> = None;
    for (id, entry) in rows {
        let entry: Value = serde_json::from_str(&entry).unwrap_or(Value::Null);
        let Some(u) = entry["source"]["url"].as_str() else { continue };
        if repo_key(u).as_deref() != Some(key.as_str()) {
            continue;
        }
        let depth = match subpath(u) {
            Some(sp) if !(path == sp || path.starts_with(&format!("{sp}/"))) => continue,
            Some(sp) => sp.len() + 1,
            None => 0,
        };
        // Una scheda solo di riferimento (anche tolta dal pacchetto standard, D-48) non copre nulla.
        let catalog_only = entry["technical_type"] == "marketplace" || entry["install_mode"] == "reference_only";
        if best.as_ref().is_none_or(|(d, _, _)| depth > *d) {
            best = Some((depth, id, catalog_only));
        }
    }
    if let Some((_, id, catalog_only)) = best {
        return Ok((!catalog_only).then_some(id));
    }
    Ok(None)
}

/// Vero se la versione ha un'approvazione da consenso permanente ancora attivo.
pub fn granted(conn: &Connection, version_id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM standing_grant g JOIN standing_consent c ON c.id = g.consent_id WHERE g.version_id = ?1 AND c.revoked_at IS NULL",
            [version_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Approva senza altre conferme una versione prevista, se il consenso permanente è attivo e la verifica
/// non la blocca. Restituisce l'esito: `approved`, oppure il motivo per cui non lo è (nulla cambia).
pub fn auto_approve(store: &mut Store, version_id: &str) -> Result<Value> {
    let Some(consent) = active(store.conn())? else {
        return Ok(json!({"approved": false, "reason": "no_consent"}));
    };
    let Some(expected) = expected_for(store.conn(), version_id)? else {
        // Caso A: un componente nuovo, fuori dalla base, chiede sempre il sì.
        return Ok(json!({"approved": false, "reason": "not_expected"}));
    };
    let preview = crate::verify::decide_preview(store, version_id)?;
    let state = preview["state"].as_str().unwrap_or("").to_string();
    if matches!(state.as_str(), "approved" | "restricted") {
        record_grant(store, version_id, &consent, &expected, None)?;
        return Ok(json!({"approved": true, "already": true, "expected_id": expected}));
    }
    if state == "rejected" {
        return Ok(json!({"approved": false, "reason": "rejected_by_user", "expected_id": expected}));
    }
    if let Some(code) = preview["blocked_reason"]["code"].as_str() {
        let masker = store.masker().clone();
        audit_log::append(store.conn(), &masker, NewEvent {
            actor: Actor::Plutonio,
            action: "component.auto_decided",
            subject_type: Some("component_version"),
            subject_id: Some(version_id),
            outcome: Outcome::Denied,
            details: json!({"rule": "D-40", "reason": code, "expected_id": expected}),
        })?;
        return Ok(json!({"approved": false, "reason": code, "expected_id": expected,
            "message": preview["blocked_reason"]["message"].clone()}));
    }
    let hash = preview["plan_hash"].as_str().unwrap_or_default().to_string();
    let r = crate::verify::decide(store, version_id, &hash, "approved", None)?;
    let approval_id = r["approval_id"].as_str().map(str::to_string);
    record_grant(store, version_id, &consent, &expected, approval_id)?;
    Ok(json!({"approved": true, "expected_id": expected, "approval_id": r["approval_id"]}))
}

fn record_grant(store: &mut Store, version_id: &str, consent: &Value, expected: &str, approval_id: Option<String>) -> Result<()> {
    let approval_id = match approval_id {
        Some(a) => a,
        None => store
            .conn()
            .query_row(
                "SELECT id FROM approval WHERE subject_type = 'component_version' AND subject_id = ?1 AND decision IN ('approved','restricted') ORDER BY decided_at DESC LIMIT 1",
                [version_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::new(ErrorCode::ApprovalRequired, "Approvazione non trovata."))?,
    };
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let n = tx.execute(
        "INSERT OR IGNORE INTO standing_grant (version_id, consent_id, expected_id, approval_id, granted_at)
         VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![version_id, consent["id"].as_str(), expected, approval_id],
    )?;
    if n == 0 {
        tx.execute(
            "UPDATE standing_grant SET consent_id = ?2, expected_id = ?3, approval_id = ?4 WHERE version_id = ?1",
            params![version_id, consent["id"].as_str(), expected, approval_id],
        )?;
    }
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::Plutonio,
        action: "component.auto_decided",
        subject_type: Some("component_version"),
        subject_id: Some(version_id),
        outcome: Outcome::Ok,
        details: json!({"rule": "D-40", "consent_id": consent["id"], "expected_id": expected, "approval_id": approval_id}),
    })?;
    tx.commit()?;
    Ok(())
}
