//! Note proposte da Claude Code con il connettore `plutonio-brain` (D-38, blueprint Fase 9 §5-ter, tappa 9.9).
//!
//! Il connettore scrive solo nella tabella `brain_proposal`; qui la persona le vede e decide.
//! «Salva» aggiunge la nota al progetto come un documento normale (archivio, pezzi, indice);
//! «Scarta» la lascia fuori. Ogni decisione va nel registro.
use crate::docs;
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

/// Elenco delle proposte: `pending` (predefinito), `approved`, `rejected` o `all`.
pub fn list(store: &Store, state: &str) -> Result<Vec<Value>> {
    let filter = match state {
        "" | "pending" => "p.decision IS NULL",
        "approved" => "p.decision = 'approved'",
        "rejected" => "p.decision = 'rejected'",
        "all" => "1 = 1",
        _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Stato delle proposte non valido.")),
    };
    let sql = format!(
        "SELECT p.id, p.project_id, pr.name, p.title, p.body, p.created_at, p.decision, p.decided_at, p.item_id
         FROM brain_proposal p JOIN project pr ON pr.id = p.project_id WHERE {filter} ORDER BY p.created_at DESC LIMIT 200"
    );
    let mut q = store.conn().prepare(&sql)?;
    let rows = q
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?, "project_id": r.get::<_, String>(1)?, "project_name": r.get::<_, String>(2)?,
                "title": r.get::<_, String>(3)?, "body": r.get::<_, String>(4)?, "created_at": r.get::<_, String>(5)?,
                "decision": r.get::<_, Option<String>>(6)?, "decided_at": r.get::<_, Option<String>>(7)?, "item_id": r.get::<_, Option<String>>(8)?,
            }))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Nome del documento per una nota approvata: cartella fissa, titolo semplificato e coda dell'id (mai due uguali).
pub fn note_name(title: &str, id: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
        if slug.len() >= 60 {
            break;
        }
    }
    let slug = slug.trim_matches('-');
    let tail = &id[id.len().saturating_sub(6)..].to_lowercase();
    if slug.is_empty() {
        format!("note-da-claude-code/nota-{tail}.md")
    } else {
        format!("note-da-claude-code/{slug}-{tail}.md")
    }
}

/// Decide una proposta: `approve` la salva nel Second Brain del suo progetto, `reject` la scarta.
pub fn decide(store: &mut Store, id: &str, decision: &str) -> Result<Value> {
    let row: Option<(String, String, String, Option<String>)> = store
        .conn()
        .query_row("SELECT project_id, title, body, decision FROM brain_proposal WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let Some((project_id, title, body, done)) = row else {
        return Err(AppError::new(ErrorCode::NotFound, "Proposta non trovata."));
    };
    if done.is_some() {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Hai già deciso su questa proposta."));
    }
    let (state, item_id) = match decision {
        "approve" => {
            let text = format!("# {title}\n\n{body}\n\n---\nProposta da Claude Code con il connettore plutonio-brain, salvata col tuo sì.\n");
            let added = docs::add_document(store, &project_id, &note_name(&title, id), text.as_bytes())?;
            ("approved", Some(added.item_id))
        }
        "reject" => ("rejected", None),
        _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Decisione non valida.")),
    };
    let now = now_utc(store.conn())?;
    store.conn().execute(
        "UPDATE brain_proposal SET decision = ?2, decided_at = ?3, item_id = ?4 WHERE id = ?1",
        params![id, state, now, item_id],
    )?;
    let masker = store.masker().clone();
    audit_log::append(
        store.conn(),
        &masker,
        NewEvent { actor: Actor::User, action: "brain.proposal_decided", subject_type: Some("brain_proposal"), subject_id: Some(id), outcome: Outcome::Ok,
            details: json!({"decision": state, "project_id": project_id, "item_id": item_id}) },
    )?;
    Ok(json!({"id": id, "decision": state, "item_id": item_id}))
}
