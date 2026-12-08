//! Progetti: contesti di lavoro con un proprio profilo di autonomia.
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::policy::Profile;
use crate::store::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub root_path: Option<String>,
    /// `None` = eredita il profilo predefinito.
    pub autonomy_profile: Option<Profile>,
    pub created_at: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectInput {
    pub name: Option<String>,
    /// `Some(None)` azzera il valore; assente = non toccare.
    #[serde(deserialize_with = "double_option")]
    pub root_path: Option<Option<String>>,
    #[serde(deserialize_with = "double_option")]
    pub autonomy_profile: Option<Option<String>>,
}

fn double_option<'de, D, T>(d: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Project> {
    let profile: Option<String> = r.get(3)?;
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        root_path: r.get(2)?,
        autonomy_profile: profile.as_deref().and_then(Profile::parse),
        created_at: r.get(4)?,
        archived_at: r.get(5)?,
    })
}

const COLS: &str = "id, name, root_path, autonomy_profile, created_at, archived_at";

pub fn list(conn: &Connection, include_archived: bool) -> Result<Vec<Project>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM project WHERE (?1 OR archived_at IS NULL) ORDER BY name COLLATE NOCASE, id"
    ))?;
    let rows = stmt.query_map([include_archived], row)?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}

pub fn get(conn: &Connection, id: &str) -> Result<Project> {
    conn.query_row(&format!("SELECT {COLS} FROM project WHERE id = ?1"), [id], row)
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Progetto non trovato."))
}

fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 200 {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il nome del progetto è obbligatorio (massimo 200 caratteri)."));
    }
    Ok(n.to_string())
}

fn clean_profile(p: &Option<String>) -> Result<Option<Profile>> {
    match p {
        None => Ok(None),
        Some(s) => Profile::parse(s)
            .map(Some)
            .ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, "Questo livello di autonomia non esiste.")),
    }
}

pub fn create(store: &mut Store, input: &ProjectInput) -> Result<Project> {
    let name = clean_name(input.name.as_deref().unwrap_or(""))?;
    let profile = clean_profile(&input.autonomy_profile.clone().flatten())?;
    let root = input.root_path.clone().flatten();
    let id = ulid::Ulid::generate().to_string();
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    tx.execute(
        "INSERT INTO project (id, name, root_path, autonomy_profile, created_at)
         VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![id, name, root, profile.map(Profile::as_str)],
    )?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "project.created",
        subject_type: Some("project"),
        subject_id: Some(&id),
        outcome: Outcome::Ok,
        details: json!({ "name": name }),
    })?;
    let out = get(&tx, &id)?;
    tx.commit()?;
    Ok(out)
}

pub fn update(store: &mut Store, id: &str, input: &ProjectInput) -> Result<Project> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let current = get(&tx, id)?;
    if current.archived_at.is_some() {
        return Err(AppError::new(ErrorCode::Conflict, "Il progetto è archiviato."));
    }
    let name = match &input.name {
        Some(n) => clean_name(n)?,
        None => current.name.clone(),
    };
    let root = match &input.root_path {
        Some(v) => v.clone(),
        None => current.root_path.clone(),
    };
    let profile = match &input.autonomy_profile {
        Some(v) => clean_profile(v)?,
        None => current.autonomy_profile,
    };
    tx.execute(
        "UPDATE project SET name = ?2, root_path = ?3, autonomy_profile = ?4 WHERE id = ?1",
        params![id, name, root, profile.map(Profile::as_str)],
    )?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "project.updated",
        subject_type: Some("project"),
        subject_id: Some(id),
        outcome: Outcome::Ok,
        details: json!({ "name": name, "autonomy_profile": profile.map(Profile::as_str) }),
    })?;
    let out = get(&tx, id)?;
    tx.commit()?;
    Ok(out)
}

pub fn archive(store: &mut Store, id: &str) -> Result<Project> {
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let current = get(&tx, id)?;
    if current.archived_at.is_some() {
        return Err(AppError::new(ErrorCode::Conflict, "Il progetto è già archiviato."));
    }
    tx.execute("UPDATE project SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1", [id])?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "project.archived",
        subject_type: Some("project"),
        subject_id: Some(id),
        outcome: Outcome::Ok,
        details: json!({}),
    })?;
    let out = get(&tx, id)?;
    tx.commit()?;
    Ok(out)
}
