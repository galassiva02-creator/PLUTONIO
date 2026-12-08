//! Strumento di prova per T-19 (installazione reale): lavora sulla cartella dati indicata, senza interfaccia.
//! Non fa parte dell'app distribuita.
//!
//!   cargo run -p plutonio-core --example t19 -- seed <cartella-dati>      carica dati di prova e crea un backup
//!   cargo run -p plutonio-core --example t19 -- inspect <cartella-dati>   stampa lo stato, senza modificare nulla
//!   cargo run -p plutonio-core --example t19 -- restore <cartella-dati>   modifica i dati, ripristina il backup, verifica
use plutonio_core::ipc::App;
use plutonio_core::store::{verify_database_file, DB_FILE};
use serde_json::{json, Value};
use std::path::Path;

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args }))
        .unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, dir) = match args.as_slice() {
        [m, d] => (m.as_str(), Path::new(d)),
        _ => panic!("uso: t19 <seed|inspect|restore> <cartella-dati>"),
    };
    if mode == "inspect" {
        // Sola lettura: non apre l'archivio in scrittura.
        let db = dir.join(DB_FILE);
        let fingerprint = verify_database_file(&db).expect("database integro");
        let conn = rusqlite::Connection::open_with_flags(&db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        let out = json!({
            "integrity": "ok",
            "schema_version": count("SELECT coalesce(max(version),0) FROM schema_migrations"),
            "content_fingerprint": fingerprint,
            "components": count("SELECT count(*) FROM component WHERE archived_at IS NULL"),
            "projects": count("SELECT count(*) FROM project WHERE archived_at IS NULL"),
            "audit_events": count("SELECT count(*) FROM audit_event"),
            "audit_intact": plutonio_core::audit_log::verify(&conn).unwrap().intact,
            "backups": std::fs::read_dir(dir.join("backups")).map(|d| d.flatten().filter(|e| e.path().extension().map(|x| x == "db").unwrap_or(false)).count()).unwrap_or(0),
        });
        println!("{out}");
        return;
    }
    let mut app = App::open(dir).expect("apertura dell'archivio");
    match mode {
        "seed" => {
            let loaded = call(&mut app, "catalog_load_fixtures", json!({}));
            let project = call(&mut app, "project_create", json!({ "name": "Prova di installazione" }));
            let backup = call(&mut app, "backup_create", json!({}));
            println!("{}", json!({ "loaded": loaded["accepted"], "project": project["name"], "backup": backup["id"], "status": call(&mut app, "app_status", json!({})) }));
        }
        "restore" => {
            let backups = call(&mut app, "backup_list", json!({}));
            let backup = backups.as_array().unwrap().iter().find(|b| b["kind"] == "manual").expect("un backup manuale").clone();
            let before = call(&mut app, "app_status", json!({}));
            call(&mut app, "project_create", json!({ "name": "Creato dopo il backup" }));
            let without = app.handle(&json!({ "command": "backup_restore", "args": { "id": backup["id"], "approval_id": "01JEK3Z8Q0R5T7V9X1B3D5F7H9" } }));
            let refused = without.as_ref().err().map(|e| format!("{:?}", e.code));
            // La decisione qui è presa dallo script di prova al posto dell'utente: vale solo per dati di prova.
            let preview = call(&mut app, "approval_request", json!({ "subject_type": "backup", "subject_id": backup["id"] }));
            let approval = call(&mut app, "approval_decide", json!({
                "subject_type": "backup", "subject_id": backup["id"], "plan_hash": preview["plan_hash"], "decision": "approved" }));
            call(&mut app, "backup_restore", json!({ "id": backup["id"], "approval_id": approval["id"] }));
            let after = call(&mut app, "app_status", json!({}));
            println!("{}", json!({
                "refused_without_valid_approval": refused,
                "projects_before": before["projects"], "projects_after_restore": after["projects"],
                "components_after_restore": after["components"],
                "audit_intact": call(&mut app, "audit_verify", json!({}))["intact"],
                "restored": before["projects"] == after["projects"]
            }));
        }
        other => panic!("modo sconosciuto: {other}"),
    }
}
