//! Prove della tappa 1.1 del blueprint di Fase 1: archivio, migrazioni, registro attività.
use plutonio_core::audit_log::{self, Actor, ListFilter, NewEvent, Outcome};
use plutonio_core::mask::{Masker, REDACTED};
use plutonio_core::store::{Migration, Store, DB_FILE, MIGRATIONS};
use plutonio_core::ErrorCode;
use rusqlite::Connection;
use serde_json::json;

fn ev<'a>(action: &'a str, details: serde_json::Value) -> NewEvent<'a> {
    NewEvent { actor: Actor::Plutonio, action, subject_type: None, subject_id: None, outcome: Outcome::Ok, details }
}

fn v1() -> Migration {
    Migration { version: 1, name: "init", sql: MIGRATIONS[0].sql }
}

/// L'archivio vuole un elenco di migrazioni che viva quanto il programma.
fn leak(list: Vec<Migration>) -> &'static [Migration] {
    Box::leak(list.into_boxed_slice())
}

fn backups(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir.join("backups"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".db"))
        .collect();
    v.sort();
    v
}

/// P1-01 — Primo avvio su un PC senza dati.
#[test]
fn p1_01_first_start_creates_database() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), 9);
    assert!(dir.path().join(DB_FILE).exists());
    for sub in ["blobs", "backups", "logs"] {
        assert!(dir.path().join(sub).is_dir());
    }
    let events = audit_log::list(store.conn(), &ListFilter::default()).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].action, "store.created");
    let status = store.status().unwrap();
    assert_eq!((status.components, status.projects, status.audit_events), (0, 0, 1));
    assert!(status.warnings.iter().any(|w| w.contains("copia di sicurezza")));
    // Riaprire non cambia nulla.
    let before = store.content_fingerprint().unwrap();
    drop(store);
    let again = Store::open(dir.path()).unwrap();
    assert_eq!(again.content_fingerprint().unwrap(), before);
    assert!(backups(dir.path()).is_empty(), "nessun backup senza migrazioni da applicare");
}

/// P1-02 — Migrazione da uno schema precedente: backup verificato, dati conservati.
#[test]
fn p1_02_migration_keeps_data_and_makes_backup() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open_with(dir.path(), leak(vec![v1()])).unwrap();
        store.conn().execute(
            "INSERT INTO project (id, name, created_at) VALUES ('01TESTPROJECT0000000000000', 'Progetto A', '2026-12-07T00:00:00.000Z')", []).unwrap();
    }
    let v2 = Migration { version: 2, name: "add_note", sql: "ALTER TABLE project ADD COLUMN note TEXT;" };
    let store = Store::open_with(dir.path(), leak(vec![v1(), v2])).unwrap();
    assert_eq!(store.schema_version().unwrap(), 2);
    let name: String = store.conn().query_row("SELECT name FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(name, "Progetto A");
    let files = backups(dir.path());
    assert_eq!(files.len(), 1);
    assert!(files[0].contains("pre-migration-v1"));
    // La copia è un database integro con i dati di prima e senza la colonna nuova.
    let copy = Connection::open(dir.path().join("backups").join(&files[0])).unwrap();
    let ok: String = copy.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ok, "ok");
    assert!(copy.prepare("SELECT note FROM project").is_err());
    let n: i64 = copy.query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let last = &audit_log::list(store.conn(), &ListFilter::default()).unwrap()[0];
    assert_eq!((last.action.as_str(), last.outcome.as_str()), ("store.migration", "ok"));
    assert!(audit_log::verify(store.conn()).unwrap().intact);
}

/// P1-03 — Migrazione che fallisce a metà: dati identici a prima, errore `migration_failed`.
#[test]
fn p1_03_failed_migration_leaves_database_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let before = {
        let store = Store::open_with(dir.path(), leak(vec![v1()])).unwrap();
        store.conn().execute(
            "INSERT INTO project (id, name, created_at) VALUES ('01TESTPROJECT0000000000000', 'Progetto A', '2026-12-07T00:00:00.000Z')", []).unwrap();
        store.content_fingerprint().unwrap()
    };
    let bad = Migration {
        version: 2,
        name: "broken",
        sql: "ALTER TABLE project ADD COLUMN note TEXT; DELETE FROM project; INSERT INTO tabella_inesistente VALUES (1);",
    };
    let err = Store::open_with(dir.path(), leak(vec![v1(), bad])).err().expect("deve fallire");
    assert_eq!(err.code, ErrorCode::MigrationFailed);

    let store = Store::open_with(dir.path(), leak(vec![v1()])).unwrap();
    assert_eq!(store.schema_version().unwrap(), 1);
    let n: i64 = store.conn().query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1, "i dati non sono stati cancellati");
    assert!(store.conn().prepare("SELECT note FROM project").is_err(), "la colonna non è stata aggiunta");
    // L'unica differenza ammessa è l'evento che registra il fallimento.
    let events = audit_log::list(store.conn(), &ListFilter::default()).unwrap();
    assert_eq!((events[0].action.as_str(), events[0].outcome.as_str()), ("store.migration", "failed"));
    assert_eq!(events.len(), 2);
    assert_ne!(store.content_fingerprint().unwrap(), before);
    let untouched: i64 = store.conn().query_row(
        "SELECT count(*) FROM sqlite_master WHERE name = 'project' AND sql LIKE '%note%'", [], |r| r.get(0)).unwrap();
    assert_eq!(untouched, 0);
    assert_eq!(backups(dir.path()).len(), 1, "il backup precedente la migrazione resta disponibile");
}

/// P1-04 — Database di una versione futura: non aperto in scrittura.
#[test]
fn p1_04_newer_schema_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    drop(Store::open(dir.path()).unwrap());
    let db = dir.path().join(DB_FILE);
    {
        let raw = Connection::open(&db).unwrap();
        raw.execute("INSERT INTO schema_migrations VALUES (99, 'futuro', 'sha256:x', '2027-01-01T00:00:00.000Z')", []).unwrap();
        raw.pragma_update(None, "wal_checkpoint", "TRUNCATE").ok();
    }
    let bytes_before = std::fs::read(&db).unwrap();
    let err = Store::open(dir.path()).err().expect("deve rifiutare");
    assert_eq!(err.code, ErrorCode::SchemaTooNew);
    assert_eq!(std::fs::read(&db).unwrap(), bytes_before, "il file non è stato toccato");
}

/// Una migrazione già applicata non può essere cambiata di nascosto.
#[test]
fn applied_migration_checksum_is_enforced() {
    let dir = tempfile::tempdir().unwrap();
    drop(Store::open_with(dir.path(), leak(vec![v1()])).unwrap());
    let altered = Migration { version: 1, name: "init", sql: "CREATE TABLE altra (x TEXT);" };
    let err = Store::open_with(dir.path(), leak(vec![altered])).err().expect("deve fallire");
    assert_eq!(err.code, ErrorCode::MigrationFailed);
}

/// P1-08 — Il registro non si modifica né si cancella; una manomissione sul file viene scoperta.
#[test]
fn p1_08_audit_log_is_append_only_and_tamper_evident() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for i in 0..5 {
        audit_log::append(store.conn(), store.masker(), ev("test.event", json!({ "i": i }))).unwrap();
    }
    assert!(store.conn().execute("UPDATE audit_event SET action = 'altro' WHERE seq = 2", []).is_err());
    assert!(store.conn().execute("DELETE FROM audit_event WHERE seq = 2", []).is_err());
    // Un evento con l'hash precedente sbagliato non entra.
    assert!(store.conn().execute(
        "INSERT INTO audit_event (id, at, actor, action, outcome, details, prev_event_hash, event_hash)
         VALUES ('X', '2026-12-07T00:00:00.000Z', 'user', 'falso', 'ok', '{}', 'sha256:sbagliato', 'sha256:y')", []).is_err());
    let report = audit_log::verify(store.conn()).unwrap();
    assert_eq!((report.intact, report.checked, report.first_broken_seq), (true, 6, None));
    drop(store);

    // Manomissione "a file": qualcuno toglie i trigger e cambia una riga.
    {
        let raw = Connection::open(dir.path().join(DB_FILE)).unwrap();
        raw.execute_batch("DROP TRIGGER audit_event_no_update; UPDATE audit_event SET details = '{\"i\":99}' WHERE seq = 3;").unwrap();
    }
    let raw = Connection::open(dir.path().join(DB_FILE)).unwrap();
    let report = audit_log::verify(&raw).unwrap();
    assert!(!report.intact);
    assert_eq!(report.first_broken_seq, Some(3));

    // Cancellazione di una riga in mezzo.
    raw.execute_batch("DROP TRIGGER audit_event_no_delete; DELETE FROM audit_event WHERE seq = 2;").unwrap();
    assert_eq!(audit_log::verify(&raw).unwrap().first_broken_seq, Some(3));
}

/// P1-11 — Scrittura interrotta: alla riapertura nessun dato corrotto né scritture a metà.
#[test]
fn p1_11_interrupted_write_leaves_consistent_database() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    audit_log::append(store.conn(), store.masker(), ev("test.committed", json!({}))).unwrap();
    {
        let raw = Connection::open(dir.path().join(DB_FILE)).unwrap();
        raw.execute_batch("BEGIN IMMEDIATE;").unwrap();
        raw.execute("INSERT INTO project (id, name, created_at) VALUES ('P1', 'A metà', '2026-12-07T00:00:00.000Z')", []).unwrap();
        // Il processo "muore" qui: la connessione non viene chiusa né confermata.
        std::mem::forget(raw);
    }
    std::mem::forget(store);
    let reopened = Connection::open(dir.path().join(DB_FILE)).unwrap();
    reopened.busy_timeout(std::time::Duration::from_millis(200)).unwrap();
    let ok: String = reopened.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ok, "ok");
    let n: i64 = reopened.query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0, "la scrittura non confermata non è visibile");
    assert!(audit_log::verify(&reopened).unwrap().intact);
    let committed: i64 = reopened.query_row("SELECT count(*) FROM audit_event WHERE action = 'test.committed'", [], |r| r.get(0)).unwrap();
    assert_eq!(committed, 1, "la scrittura confermata è rimasta");
}

/// P1-12 (parte 1) — Un token non finisce in chiaro nel registro né negli errori.
#[test]
fn p1_12_secrets_are_masked_in_audit_and_errors() {
    // I token finti sono composti a pezzi: nel repository non compare nulla che sembri un segreto.
    let gh = format!("{}{}", "ghp_", "a1B2".repeat(9));
    let ant = format!("{}{}", "sk-ant-", "x9Y8".repeat(8));
    let aws = format!("{}{}", "AKIA", "ABCDEFGH12345678");
    let custom = "valore-molto-riservato-42";

    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.masker_mut().register(custom);
    let event = audit_log::append(store.conn(), store.masker(), ev("test.secret", json!({
        "note": format!("clonato con {gh} e poi {ant}"),
        "env": format!("AWS_KEY={aws} API_TOKEN=abcdef123456"),
        "api_key": "qualunque-cosa",
        "nested": { "password": "hunter2hunter2", "header": format!("Authorization: Bearer {}", "t0k3n".repeat(5)) },
        "free": format!("usa {custom} qui"),
        "innocuo": "testo normale con la parola token dentro"
    }))).unwrap();
    let stored: String = store.conn().query_row("SELECT details FROM audit_event WHERE id = ?1", [&event.id], |r| r.get(0)).unwrap();
    for secret in [gh.as_str(), ant.as_str(), aws.as_str(), custom, "abcdef123456", "qualunque-cosa", "hunter2hunter2", &"t0k3n".repeat(5)] {
        assert!(!stored.contains(secret), "segreto in chiaro nel registro: {secret}");
    }
    assert!(stored.contains(REDACTED));
    assert!(stored.contains("testo normale con la parola token dentro"), "il testo innocuo resta leggibile");
    assert!(audit_log::verify(store.conn()).unwrap().intact);

    let err = plutonio_core::AppError::storage(format!("connessione fallita con password={custom}XYZ e {gh}"));
    let text = serde_json::to_string(&err).unwrap();
    assert!(!text.contains(&gh) && !text.contains("XYZ"));

    let plain = Masker::default();
    assert_eq!(plain.mask_text("nessun segreto qui"), "nessun segreto qui");
}

/// Filtri e ordine dell'elenco del registro.
#[test]
fn audit_list_filters() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    audit_log::append(store.conn(), store.masker(), ev("catalog.loaded", json!({}))).unwrap();
    audit_log::append(store.conn(), store.masker(), NewEvent {
        actor: Actor::User, action: "backup.restore", subject_type: Some("backup"), subject_id: Some("B1"),
        outcome: Outcome::Denied, details: json!({}),
    }).unwrap();
    let all = audit_log::list(store.conn(), &ListFilter::default()).unwrap();
    assert_eq!(all.iter().map(|e| e.action.as_str()).collect::<Vec<_>>(), ["backup.restore", "catalog.loaded", "store.created"]);
    let only = audit_log::list(store.conn(), &ListFilter { action_prefix: Some("backup.".into()), ..Default::default() }).unwrap();
    assert_eq!(only.len(), 1);
    let denied = audit_log::list(store.conn(), &ListFilter { outcome: Some("denied".into()), ..Default::default() }).unwrap();
    assert_eq!(denied[0].subject_id.as_deref(), Some("B1"));
}
