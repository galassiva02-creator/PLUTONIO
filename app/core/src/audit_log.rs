//! Registro delle attività: solo in aggiunta, con catena di hash.
//! Il database rifiuta modifiche e cancellazioni (trigger); `verify` scopre anche
//! le manomissioni fatte direttamente sul file.
use crate::error::Result;
use crate::mask::Masker;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;

pub const GENESIS_HASH: &str =
    "sha256:0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    User,
    Plutonio,
    Adapter,
}

impl Actor {
    pub fn as_str(self) -> &'static str {
        match self {
            Actor::User => "user",
            Actor::Plutonio => "plutonio",
            Actor::Adapter => "adapter",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    Denied,
    Failed,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Ok => "ok",
            Outcome::Denied => "denied",
            Outcome::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone)]
pub struct NewEvent<'a> {
    pub actor: Actor,
    pub action: &'a str,
    pub subject_type: Option<&'a str>,
    pub subject_id: Option<&'a str>,
    pub outcome: Outcome,
    pub details: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditEvent {
    pub seq: i64,
    pub id: String,
    pub at: String,
    pub actor: String,
    pub action: String,
    pub subject_type: Option<String>,
    pub subject_id: Option<String>,
    pub outcome: String,
    pub details: Value,
    pub prev_event_hash: String,
    pub event_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VerifyReport {
    pub intact: bool,
    pub checked: i64,
    /// Numero progressivo del primo evento che non torna, se la catena è rotta.
    pub first_broken_seq: Option<i64>,
}

#[allow(clippy::too_many_arguments)]
fn compute_hash(
    prev: &str,
    id: &str,
    at: &str,
    actor: &str,
    action: &str,
    subject_type: Option<&str>,
    subject_id: Option<&str>,
    outcome: &str,
    details_json: &str,
) -> String {
    // Serializzazione JSON di un elenco: nessuna ambiguità sui separatori.
    let canonical = serde_json::to_string(&(
        prev, id, at, actor, action, subject_type, subject_id, outcome, details_json,
    ))
    .expect("serializzazione di stringhe");
    crate::store::sha256_hex(canonical.as_bytes())
}

pub fn now_utc(conn: &Connection) -> Result<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0))?)
}

/// Aggiunge un evento. Va chiamata nella stessa transazione della modifica che descrive.
pub fn append(conn: &Connection, masker: &Masker, ev: NewEvent<'_>) -> Result<AuditEvent> {
    let prev: String = conn
        .query_row("SELECT event_hash FROM audit_event ORDER BY seq DESC LIMIT 1", [], |r| r.get(0))
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(GENESIS_HASH.to_string()),
            other => Err(other),
        })?;
    let id = ulid::Ulid::generate().to_string();
    let at = now_utc(conn)?;
    let details = masker.mask_value(&ev.details);
    let details_json = serde_json::to_string(&details).expect("JSON");
    let hash = compute_hash(
        &prev, &id, &at, ev.actor.as_str(), ev.action, ev.subject_type, ev.subject_id,
        ev.outcome.as_str(), &details_json,
    );
    conn.execute(
        "INSERT INTO audit_event (id, at, actor, action, subject_type, subject_id, outcome, details, prev_event_hash, event_hash)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![id, at, ev.actor.as_str(), ev.action, ev.subject_type, ev.subject_id,
                ev.outcome.as_str(), details_json, prev, hash],
    )?;
    Ok(AuditEvent {
        seq: conn.last_insert_rowid(),
        id,
        at,
        actor: ev.actor.as_str().into(),
        action: ev.action.into(),
        subject_type: ev.subject_type.map(Into::into),
        subject_id: ev.subject_id.map(Into::into),
        outcome: ev.outcome.as_str().into(),
        details,
        prev_event_hash: prev,
        event_hash: hash,
    })
}

#[derive(Debug, Clone, Default)]
pub struct ListFilter {
    pub action_prefix: Option<String>,
    pub outcome: Option<String>,
    pub limit: u32,
    pub offset: u32,
}

/// Eventi dal più recente.
pub fn list(conn: &Connection, f: &ListFilter) -> Result<Vec<AuditEvent>> {
    let limit = if f.limit == 0 { 100 } else { f.limit.min(500) };
    let mut stmt = conn.prepare(
        "SELECT seq,id,at,actor,action,subject_type,subject_id,outcome,details,prev_event_hash,event_hash
         FROM audit_event
         WHERE (?1 IS NULL OR substr(action,1,length(?1)) = ?1) AND (?2 IS NULL OR outcome = ?2)
         ORDER BY seq DESC LIMIT ?3 OFFSET ?4",
    )?;
    let rows = stmt.query_map(params![f.action_prefix, f.outcome, limit, f.offset], row_to_event)?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}

fn row_to_event(r: &rusqlite::Row<'_>) -> rusqlite::Result<AuditEvent> {
    let details: String = r.get(8)?;
    Ok(AuditEvent {
        seq: r.get(0)?,
        id: r.get(1)?,
        at: r.get(2)?,
        actor: r.get(3)?,
        action: r.get(4)?,
        subject_type: r.get(5)?,
        subject_id: r.get(6)?,
        outcome: r.get(7)?,
        details: serde_json::from_str(&details).unwrap_or(Value::String(details)),
        prev_event_hash: r.get(9)?,
        event_hash: r.get(10)?,
    })
}

/// Ricalcola tutta la catena.
pub fn verify(conn: &Connection) -> Result<VerifyReport> {
    let mut stmt = conn.prepare(
        "SELECT seq,id,at,actor,action,subject_type,subject_id,outcome,details,prev_event_hash,event_hash
         FROM audit_event ORDER BY seq ASC",
    )?;
    let mut rows = stmt.query([])?;
    let mut expected_prev = GENESIS_HASH.to_string();
    let mut checked = 0;
    while let Some(r) = rows.next()? {
        let seq: i64 = r.get(0)?;
        let (id, at, actor, action): (String, String, String, String) =
            (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
        let (st, sid): (Option<String>, Option<String>) = (r.get(5)?, r.get(6)?);
        let (outcome, details, prev, hash): (String, String, String, String) =
            (r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?);
        let recomputed = compute_hash(
            &prev, &id, &at, &actor, &action, st.as_deref(), sid.as_deref(), &outcome, &details,
        );
        if prev != expected_prev || recomputed != hash {
            return Ok(VerifyReport { intact: false, checked, first_broken_seq: Some(seq) });
        }
        expected_prev = hash;
        checked += 1;
    }
    Ok(VerifyReport { intact: true, checked, first_broken_seq: None })
}
