//! Controllo in sola lettura di una **copia** di `plutonio.db` (blueprint 1.1.0 §6.3 punto 4, script
//! `r11_windows.ps1`). Sul PC `sqlite3` potrebbe non esserci: per questo un esempio Rust.
//!
//!   cargo run -p plutonio-core --example db_inspect -- <percorso della copia di plutonio.db>
//!
//! Stampa una riga JSON: `integrity_check`, versione dei dati, `journal_mode`, conteggi, catena del registro,
//! voci dell'incidente del 2026-12-12 (solo nomi e numeri). Apre il file in sola lettura e non scrive nulla.
use rusqlite::{Connection, OpenFlags};
use serde_json::json;

const INCIDENT_PLUGINS: [&str; 5] = ["formatter", "pdf-helper-pro", "pdf-tools", "agentsec-guard", "agentsec-kit"];

fn main() {
    let path = std::env::args().nth(1).expect("uso: db_inspect <copia di plutonio.db>");
    let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).expect("apertura in sola lettura");
    let one = |sql: &str| -> serde_json::Value {
        match conn.query_row(sql, [], |r| r.get::<_, rusqlite::types::Value>(0)) {
            Ok(rusqlite::types::Value::Integer(i)) => json!(i),
            Ok(rusqlite::types::Value::Text(t)) => json!(t),
            Ok(rusqlite::types::Value::Null) => json!(null),
            Ok(other) => json!(format!("{other:?}")),
            Err(e) => json!(format!("errore: {e}")),
        }
    };
    let mut plugins = serde_json::Map::new();
    for name in INCIDENT_PLUGINS {
        let q = |sql: &str| conn.query_row(sql, [name], |r| r.get::<_, i64>(0)).unwrap_or(-1);
        plugins.insert(name.to_string(), json!({
            "components": q("SELECT count(*) FROM component WHERE name = ?1"),
            "standing_grants": q("SELECT count(*) FROM standing_grant g JOIN component_version v ON v.id = g.version_id JOIN component c ON c.id = v.component_id WHERE c.name = ?1"),
            "installations_live": q("SELECT count(*) FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE p.plugin_name = ?1 AND i.state IN ('installed','disabled')"),
        }));
    }
    let audit_intact = plutonio_core::audit_log::verify(&conn).map(|r| json!(r.intact)).unwrap_or_else(|e| json!(format!("errore: {e}")));
    let out = json!({
        "file": path,
        "integrity_check": one("PRAGMA integrity_check"),
        "schema_version": one("SELECT coalesce(max(version),0) FROM schema_migrations"),
        "supported_version": plutonio_core::store::supported_version(),
        "journal_mode": one("PRAGMA journal_mode"),
        "components": one("SELECT count(*) FROM component WHERE archived_at IS NULL"),
        "projects": one("SELECT count(*) FROM project WHERE archived_at IS NULL"),
        "audit_events": one("SELECT count(*) FROM audit_event"),
        "audit_intact": audit_intact,
        "incident_events": one("SELECT count(*) FROM audit_event WHERE action = 'security.incident'"),
        "howardhsieh_expected": one("SELECT count(*) FROM expected_component WHERE entry_json LIKE '%howardhsieh/agent-security-skills%'"),
        "standing_grants": one("SELECT count(*) FROM standing_grant"),
        "incident_plugins": plugins,
        // 1.7.0 (r17): ecosistema, base aggiornata, pulizia in blocco. Solo conteggi.
        "ecosystems": one("SELECT count(*) FROM ecosystem"),
        "devices": one("SELECT count(*) FROM device"),
        "members_accepted": one("SELECT count(*) FROM ecosystem_member WHERE state = 'accepted'"),
        "changes_published": one("SELECT count(*) FROM ecosystem_change WHERE kind IN ('base.published','inventory.published','module.user')"),
        "base_updates": one("SELECT count(*) FROM audit_event WHERE action = 'base.updated' AND outcome = 'ok'"),
        "existing_removed": one("SELECT count(*) FROM audit_event WHERE action = 'existing.removed' AND outcome = 'ok'"),
    });
    println!("{out}");
}
