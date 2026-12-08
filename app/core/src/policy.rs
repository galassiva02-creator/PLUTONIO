//! Profili di autonomia e approvazioni (architecture/security-model.md §5–6).
//!
//! In Fase 1 le sole azioni «mai silenziose» dell'app sono quelle distruttive sui propri dati.
//! Un'approvazione vale per un piano preciso (il suo hash), una volta sola e per poco tempo.
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::store::{sha256_hex, Store};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Assisted,
    Balanced,
    ControlledAutonomy,
}

impl Profile {
    pub fn parse(s: &str) -> Option<Profile> {
        match s {
            "assisted" => Some(Profile::Assisted),
            "balanced" => Some(Profile::Balanced),
            "controlled_autonomy" => Some(Profile::ControlledAutonomy),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Profile::Assisted => "assisted",
            Profile::Balanced => "balanced",
            Profile::ControlledAutonomy => "controlled_autonomy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Allow,
    Ask,
}

/// Azioni che chiedono sempre conferma, con qualunque profilo.
pub const NEVER_SILENT: &[&str] = &["backup.restore", "backup.delete", "data.reset", "install.remove", "install.rollback_version"];
/// Azioni dell'installatore che procedono dopo il gesto dell'utente solo con «Autonomo controllato»
/// (blueprint della Fase 5, §6): per gli altri profili serve una conferma in più.
pub const CONTROLLED_ONLY: &[&str] = &["install.install", "install.enable", "install.update"];
/// Azioni che Plutonio può fare da solo perché non cambiano i dati dell'utente.
const READ_ONLY: &[&str] = &["catalog.search", "component.get", "audit.list", "audit.verify", "backup.create"];

/// Che cosa può fare Plutonio di propria iniziativa con un dato profilo.
/// Le azioni compiute direttamente dall'utente nell'interfaccia sono sue, non di Plutonio.
pub fn effect_for(profile: Profile, action: &str) -> Effect {
    if NEVER_SILENT.contains(&action) {
        return Effect::Ask;
    }
    if READ_ONLY.contains(&action) {
        return Effect::Allow;
    }
    if CONTROLLED_ONLY.contains(&action) {
        return if profile == Profile::ControlledAutonomy { Effect::Allow } else { Effect::Ask };
    }
    match profile {
        Profile::Assisted => Effect::Ask,
        Profile::Balanced | Profile::ControlledAutonomy => Effect::Allow,
    }
}

/// Profilo in vigore per un progetto: non supera mai quello generale.
pub fn effective_profile(conn: &Connection, project_id: Option<&str>) -> Result<Profile> {
    let global = crate::settings::get(conn)?.default_autonomy_profile;
    let Some(id) = project_id else { return Ok(global) };
    let own = crate::projects::get(conn, id)?.autonomy_profile;
    Ok(own.map_or(global, |p| p.min(global)))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanPreview {
    pub subject_type: String,
    pub subject_id: String,
    pub action: String,
    /// Che cosa succederà, in forma leggibile dall'interfaccia.
    pub plan: Value,
    pub plan_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Approval {
    pub id: String,
    pub subject_type: String,
    pub subject_id: String,
    pub plan_hash: String,
    pub decision: String,
    pub decided_at: String,
    pub expires_at: Option<String>,
}

pub const APPROVAL_VALIDITY_MINUTES: u32 = 10;

pub fn plan_hash(plan: &Value) -> String {
    // serde_json ordina le chiavi: la stessa struttura dà sempre lo stesso testo.
    sha256_hex(serde_json::to_string(plan).expect("JSON").as_bytes())
}

/// Costruisce il piano dell'azione che richiede approvazione, senza modificare nulla.
pub fn request(store: &Store, subject_type: &str, subject_id: &str) -> Result<PlanPreview> {
    let (action, plan) = match subject_type {
        "backup" => ("backup.restore", crate::backup::restore_plan(store, subject_id)?),
        _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Questa azione non ha bisogno di approvazione.")),
    };
    Ok(PlanPreview {
        subject_type: subject_type.to_string(),
        subject_id: subject_id.to_string(),
        action: action.to_string(),
        plan_hash: plan_hash(&plan),
        plan,
    })
}

/// Registra la decisione dell'utente su un piano che ha visto. Solo l'utente decide.
pub fn decide(store: &mut Store, subject_type: &str, subject_id: &str, seen_plan_hash: &str, decision: &str) -> Result<Approval> {
    if !matches!(decision, "approved" | "rejected") {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questa decisione non è tra quelle possibili."));
    }
    let current = request(store, subject_type, subject_id)?;
    let masker = store.masker().clone();
    if current.plan_hash != seen_plan_hash {
        audit_log::append(store.conn(), &masker, NewEvent {
            actor: Actor::User,
            action: "approval.decided",
            subject_type: Some(subject_type),
            subject_id: Some(subject_id),
            outcome: Outcome::Denied,
            details: json!({ "reason": "approval_mismatch" }),
        })?;
        return Err(AppError::new(
            ErrorCode::ApprovalMismatch,
            "Il piano è cambiato da quando è stato mostrato. Va rivisto prima di decidere.",
        ));
    }
    let id = ulid::Ulid::generate().to_string();
    let tx = store.conn_mut().transaction()?;
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'user', strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                 strftime('%Y-%m-%dT%H:%M:%fZ','now', ?6))",
        params![id, subject_type, subject_id, seen_plan_hash, decision, format!("+{APPROVAL_VALIDITY_MINUTES} minutes")],
    )?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "approval.decided",
        subject_type: Some(subject_type),
        subject_id: Some(subject_id),
        outcome: Outcome::Ok,
        details: json!({ "approval_id": id, "decision": decision, "plan_hash": seen_plan_hash }),
    })?;
    let out = load(&tx, &id)?.expect("appena inserita");
    tx.commit()?;
    Ok(out)
}

fn load(conn: &Connection, id: &str) -> Result<Option<Approval>> {
    Ok(conn
        .query_row(
            "SELECT id, subject_type, subject_id, plan_hash, decision, decided_at, expires_at FROM approval WHERE id = ?1",
            [id],
            |r| {
                Ok(Approval {
                    id: r.get(0)?,
                    subject_type: r.get(1)?,
                    subject_id: r.get(2)?,
                    plan_hash: r.get(3)?,
                    decision: r.get(4)?,
                    decided_at: r.get(5)?,
                    expires_at: r.get(6)?,
                })
            },
        )
        .optional()?)
}

/// Controlla che un'approvazione autorizzi davvero questa azione, adesso, su questo piano.
/// In caso contrario registra il rifiuto e restituisce l'errore.
pub fn require(store: &Store, action: &str, subject_type: &str, subject_id: &str, approval_id: Option<&str>, current_plan: &Value) -> Result<Approval> {
    let deny = |code: ErrorCode, message: &str, reason: &str| -> AppError {
        let _ = audit_log::append(store.conn(), store.masker(), NewEvent {
            actor: Actor::User,
            action,
            subject_type: Some(subject_type),
            subject_id: Some(subject_id),
            outcome: Outcome::Denied,
            details: json!({ "reason": reason, "approval_id": approval_id }),
        });
        AppError::new(code, message)
    };
    let required = "Questa azione richiede la tua conferma esplicita.";
    let Some(id) = approval_id else { return Err(deny(ErrorCode::ApprovalRequired, required, "missing")) };
    let Some(approval) = load(store.conn(), id)? else { return Err(deny(ErrorCode::ApprovalRequired, required, "unknown")) };
    if approval.subject_type != subject_type || approval.subject_id != subject_id {
        return Err(deny(ErrorCode::ApprovalMismatch, "L'approvazione riguarda un'altra azione.", "other_subject"));
    }
    if approval.decision != "approved" {
        return Err(deny(ErrorCode::ApprovalRequired, "L'azione era stata rifiutata.", "rejected"));
    }
    let (consumed, expired): (bool, bool) = store.conn().query_row(
        "SELECT consumed_at IS NOT NULL, expires_at IS NOT NULL AND expires_at < strftime('%Y-%m-%dT%H:%M:%fZ','now')
         FROM approval WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if consumed {
        return Err(deny(ErrorCode::ApprovalRequired, "Questa approvazione è già stata usata.", "consumed"));
    }
    if expired {
        return Err(deny(ErrorCode::ApprovalRequired, "L'approvazione è scaduta. Va chiesta di nuovo.", "expired"));
    }
    if approval.plan_hash != plan_hash(current_plan) {
        return Err(deny(
            ErrorCode::ApprovalMismatch,
            "Il piano è cambiato dopo l'approvazione. Va rivisto e approvato di nuovo.",
            "plan_changed",
        ));
    }
    Ok(approval)
}

/// Un'approvazione si usa una volta sola.
pub fn consume(conn: &Connection, approval_id: &str) -> Result<()> {
    conn.execute(
        "UPDATE approval SET consumed_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
        [approval_id],
    )?;
    Ok(())
}
