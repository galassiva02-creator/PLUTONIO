//! Impostazioni dell'app. Poche chiavi, tutte note: niente valori liberi.
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::policy::Profile;
use crate::store::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Settings {
    pub default_autonomy_profile: Profile,
    pub ui_language: String,
}

fn raw(conn: &Connection, key: &str) -> Result<Option<Value>> {
    let text: Option<String> =
        conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
}

pub fn get(conn: &Connection) -> Result<Settings> {
    // Predefinito scelto da Valerio il 2026-12-07 (D-07).
    let profile = raw(conn, "default_autonomy_profile")?
        .and_then(|v| v.as_str().and_then(Profile::parse))
        .unwrap_or(Profile::ControlledAutonomy);
    let ui_language =
        raw(conn, "ui_language")?.and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "it".to_string());
    Ok(Settings { default_autonomy_profile: profile, ui_language })
}

/// Riferimento del contatore dello spazio in token: 200.000 (predefinito, approvazione 9) o 1.000.000.
pub fn space_reference(conn: &Connection) -> u64 {
    raw(conn, "space_reference_tokens").ok().flatten().and_then(|v| v.as_u64()).filter(|v| *v == 1_000_000).unwrap_or(200_000)
}

pub fn set(store: &mut Store, key: &str, value: &Value) -> Result<Settings> {
    let invalid = || AppError::new(ErrorCode::ValidationFailed, "Questo valore non è ammesso per questa impostazione.");
    match key {
        "default_autonomy_profile" => {
            value.as_str().and_then(Profile::parse).ok_or_else(invalid)?;
        }
        "ui_language" => {
            if !matches!(value.as_str(), Some("it") | Some("en")) {
                return Err(invalid());
            }
        }
        // Riferimento del contatore dello spazio (blueprint 1.3.0 §3): 200.000 token finché Valerio non sceglie 1 milione.
        "space_reference_tokens" => {
            if !matches!(value.as_u64(), Some(200_000) | Some(1_000_000)) {
                return Err(invalid());
            }
        }
        _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Plutonio non conosce questa impostazione.")),
    }
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let before = raw(&tx, key)?;
    tx.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value.to_string()],
    )?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "settings.changed",
        subject_type: Some("setting"),
        subject_id: Some(key),
        outcome: Outcome::Ok,
        details: json!({ "from": before, "to": value }),
    })?;
    let out = get(&tx)?;
    tx.commit()?;
    Ok(out)
}
