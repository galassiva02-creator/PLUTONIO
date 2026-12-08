//! Lezioni e procedure (blueprint Fase 7 §3 «Apprendimento controllato», §5, T-24, NFR-12) e loro uso nei
//! compiti (§3 «Uso nei compiti»).
//!
//! Una lezione segue `proposta → controllo di ripetibilità → in revisione → approvata → pubblicata`. La
//! ripetibilità chiede almeno due incidenti collegati o la conferma esplicita di Valerio. Plutonio non
//! approva né pubblica nulla da solo: `approve` e `publish` sono solo azioni di Valerio (attore `user`), e il
//! database rifiuta comunque una lezione pubblicata senza approvazione.
use crate::sources::{self, NewItem};
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// Procedure e lezioni passate al pianificatore, al massimo.
pub const MAX_FOR_TASKS: usize = 10;
pub const MAX_TEXT_FOR_TASKS: usize = 3_000;

fn bad(code: &str, msg: &str) -> AppError {
    AppError::new(ErrorCode::ValidationFailed, msg).with_details(json!({"reason": code}))
}

fn audit(store: &mut Store, actor: Actor, action: &str, item_id: &str, details: Value, f: impl FnOnce(&Connection) -> Result<()>) -> Result<()> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    f(&tx)?;
    audit_log::append(&tx, &masker, NewEvent { actor, action, subject_type: Some("knowledge_item"), subject_id: Some(item_id), outcome: Outcome::Ok, details })?;
    tx.commit()?;
    Ok(())
}

fn item_kind(conn: &Connection, project_id: &str, item_id: &str) -> Result<String> {
    conn.query_row("SELECT kind FROM knowledge_item WHERE id = ?1 AND project_id = ?2", params![item_id, project_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Voce non trovata in questo progetto."))
}

fn stage(conn: &Connection, item_id: &str) -> Result<String> {
    conn.query_row("SELECT stage FROM lesson_review WHERE item_id = ?1", [item_id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Questa voce non è una lezione o una procedura da controllare."))
}

/// Propone una lezione (`lesson`) o una procedura (`sop`). `by_model`: proposta nata da un compito (resta
/// un'ipotesi). Gli incidenti devono essere del progetto.
pub fn propose(store: &mut Store, project_id: &str, kind: &str, title: &str, text: &str, incidents: &[String], by_model: bool) -> Result<String> {
    if !matches!(kind, "lesson" | "sop") {
        return Err(bad("kind", "Si possono proporre solo lezioni o procedure."));
    }
    if title.trim().is_empty() || text.trim().is_empty() {
        return Err(bad("empty", "Servono un titolo e un testo."));
    }
    for i in incidents {
        if item_kind(store.conn(), project_id, i)? != "incident" {
            return Err(bad("not_incident", "Una lezione può nascere solo da incidenti di questo progetto."));
        }
    }
    let refs: Vec<String> = incidents.iter().map(|i| format!("item:{i}")).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let origin_ref = format!("{kind}:{}", ulid::Ulid::generate());
    let it = NewItem {
        project_id,
        kind,
        title: title.trim().to_string(),
        text: format!("# {}\n\n{}", title.trim(), text.trim()),
        epistemic_status: if by_model { "hypothesis" } else { "inference" },
        state: "proposed",
        origin: if by_model { "model" } else { "user" },
        origin_ref,
        author: if by_model { "model" } else { "user" },
    };
    let actor = if by_model { Actor::Plutonio } else { Actor::User };
    let masker = store.masker().clone();
    // Voce, revisione, collegamenti e registro insieme, o niente.
    store.conn().execute_batch("SAVEPOINT lesson_propose")?;
    let run = || -> Result<String> {
        let id = sources::insert_item(store, &it)?.expect("origin_ref nuovo");
        let c = store.conn();
        c.execute("INSERT INTO lesson_review (item_id, stage, incident_refs_json) VALUES (?1, 'proposed', ?2)", params![id, Value::from(refs.clone()).to_string()])?;
        for r in &refs {
            sources::link(c, project_id, "learned_from", &format!("item:{id}"), r, "extracted", None, None)?;
        }
        audit_log::append(c, &masker, NewEvent { actor, action: "brain.lesson.propose", subject_type: Some("knowledge_item"), subject_id: Some(&id), outcome: Outcome::Ok,
            details: json!({"project_id": project_id, "kind": kind, "incidents": refs.len(), "by_model": by_model}) })?;
        Ok(id)
    };
    let id = match run() {
        Ok(id) => {
            store.conn().execute_batch("RELEASE lesson_propose")?;
            id
        }
        Err(e) => {
            let _ = store.conn().execute_batch("ROLLBACK TO lesson_propose; RELEASE lesson_propose");
            return Err(e);
        }
    };
    Ok(id)
}

/// Controllo di ripetibilità. `single_case_confirmed`: Valerio dice «è successo una volta sola, ma vale lo
/// stesso». Restituisce `true` se la lezione passa in revisione; altrimenti resta al controllo.
pub fn check_repeatability(store: &mut Store, project_id: &str, item_id: &str, single_case_confirmed: bool) -> Result<bool> {
    item_kind(store.conn(), project_id, item_id)?;
    let st = stage(store.conn(), item_id)?;
    if !matches!(st.as_str(), "proposed" | "repeatability_check") {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Per questa lezione hai già confermato che vale."));
    }
    let n: i64 = store.conn().query_row("SELECT json_array_length(incident_refs_json) FROM lesson_review WHERE item_id = ?1", [item_id], |r| r.get(0))?;
    let ok = n >= 2 || single_case_confirmed;
    audit(store, Actor::User, "brain.lesson.repeatability", item_id, json!({"incidents": n, "single_case_confirmed": single_case_confirmed, "passed": ok}), |c| {
        c.execute("UPDATE lesson_review SET stage = 'repeatability_check', single_case_confirmed = ?2 WHERE item_id = ?1", params![item_id, single_case_confirmed as i64])?;
        if ok {
            c.execute("UPDATE lesson_review SET stage = 'under_review', reviewed_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE item_id = ?1", [item_id])?;
            c.execute("UPDATE knowledge_item SET state = 'under_review' WHERE id = ?1", [item_id])?;
        }
        Ok(())
    })?;
    Ok(ok)
}

/// Approvazione di Valerio (solo dall'interfaccia, con conferma).
pub fn approve(store: &mut Store, project_id: &str, item_id: &str) -> Result<()> {
    item_kind(store.conn(), project_id, item_id)?;
    if stage(store.conn(), item_id)? != "under_review" {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Si può approvare solo una lezione che è nello stato «Da controllare»."));
    }
    audit(store, Actor::User, "brain.lesson.approve", item_id, json!({"project_id": project_id}), |c| {
        c.execute("UPDATE lesson_review SET stage = 'approved', approved_by = 'user', approved_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE item_id = ?1", [item_id])?;
        c.execute("UPDATE knowledge_item SET state = 'approved' WHERE id = ?1", [item_id])?;
        Ok(())
    })
}

/// Pubblicazione (Valerio, con conferma): da qui la lezione può andare ai compiti del progetto.
pub fn publish(store: &mut Store, project_id: &str, item_id: &str) -> Result<()> {
    item_kind(store.conn(), project_id, item_id)?;
    if stage(store.conn(), item_id)? != "approved" {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Si può pubblicare solo una lezione approvata."));
    }
    audit(store, Actor::User, "brain.lesson.publish", item_id, json!({"project_id": project_id}), |c| {
        c.execute("UPDATE lesson_review SET stage = 'published' WHERE item_id = ?1", [item_id])?;
        c.execute("UPDATE knowledge_item SET state = 'published' WHERE id = ?1", [item_id])?;
        Ok(())
    })
}

pub fn reject(store: &mut Store, project_id: &str, item_id: &str) -> Result<()> {
    item_kind(store.conn(), project_id, item_id)?;
    stage(store.conn(), item_id)?;
    audit(store, Actor::User, "brain.lesson.reject", item_id, json!({"project_id": project_id}), |c| {
        c.execute("UPDATE lesson_review SET stage = 'rejected' WHERE item_id = ?1", [item_id])?;
        c.execute("UPDATE knowledge_item SET state = 'archived' WHERE id = ?1", [item_id])?;
        Ok(())
    })
}

/// Stato della lezione (schema `lesson`).
pub fn view(conn: &Connection, project_id: &str, item_id: &str) -> Result<Value> {
    item_kind(conn, project_id, item_id)?;
    let (stage, refs, single, by, at): (String, String, i64, Option<String>, Option<String>) = conn.query_row(
        "SELECT stage, incident_refs_json, single_case_confirmed, approved_by, approved_at FROM lesson_review WHERE item_id = ?1",
        [item_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )?;
    Ok(json!({"schema_version": "0.1", "item_id": item_id, "stage": stage, "incident_refs": serde_json::from_str::<Value>(&refs).unwrap_or(json!([])),
              "single_case_confirmed": single == 1, "approved_by": by, "approved_at": at}))
}

/// Attiva o disattiva l'uso delle procedure pubblicate nei compiti del progetto (con conferma).
pub fn set_use_in_tasks(store: &mut Store, project_id: &str, on: bool) -> Result<()> {
    plutonio_core::projects::get(store.conn(), project_id)?;
    audit(store, Actor::User, "brain.settings.use_in_tasks", project_id, json!({"project_id": project_id, "on": on}), |c| {
        c.execute(
            "INSERT INTO brain_project_settings (project_id, use_in_tasks, updated_at) VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
             ON CONFLICT(project_id) DO UPDATE SET use_in_tasks = excluded.use_in_tasks, updated_at = excluded.updated_at",
            params![project_id, on as i64],
        )?;
        Ok(())
    })
}

pub fn use_in_tasks(conn: &Connection, project_id: &str) -> Result<bool> {
    Ok(conn.query_row("SELECT use_in_tasks FROM brain_project_settings WHERE project_id = ?1", [project_id], |r| r.get::<_, i64>(0)).optional()? == Some(1))
}

/// Procedure e lezioni per il pianificatore: solo se attivato per il progetto, solo pubblicate e approvate da
/// Valerio, solo del progetto (non quelle condivise da altri), ultima versione, testo mascherato.
/// Ogni voce: `{item_id, kind, title, text}`.
pub fn for_tasks(store: &Store, project_id: &str) -> Result<Vec<Value>> {
    let conn = store.conn();
    if !use_in_tasks(conn, project_id)? {
        return Ok(vec![]);
    }
    let mut st = conn.prepare(
        "SELECT ki.id, ki.kind, ki.title, (SELECT group_concat(c.text, char(10)) FROM (SELECT text FROM chunk WHERE version_id = kv.id ORDER BY ordinal) c)
         FROM knowledge_item ki JOIN lesson_review r ON r.item_id = ki.id AND r.stage = 'published' AND r.approved_by = 'user'
         JOIN knowledge_version kv ON kv.item_id = ki.id AND kv.version = (SELECT max(version) FROM knowledge_version WHERE item_id = ki.id)
         WHERE ki.project_id = ?1 AND ki.kind IN ('lesson','sop') AND ki.state = 'published'
         ORDER BY ki.created_at LIMIT ?2",
    )?;
    let rows = st
        .query_map(params![project_id, MAX_FOR_TASKS as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let m = store.masker();
    Ok(rows
        .into_iter()
        .map(|(id, kind, title, text)| {
            json!({"item_id": id, "kind": kind, "title": m.mask_text(&title),
                   "text": m.mask_text(&text.unwrap_or_default()).chars().take(MAX_TEXT_FOR_TASKS).collect::<String>()})
        })
        .collect())
}
