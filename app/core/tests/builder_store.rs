//! Tappa 4.0 del blueprint di Fase 4: migrazione 0004 (tabelle del Builder).
use plutonio_core::store::{Migration, Store, MIGRATIONS};

fn leak(list: Vec<Migration>) -> &'static [Migration] {
    Box::leak(list.into_boxed_slice())
}

const T: &str = "2026-12-07T15:00:00Z";

fn session(store: &Store) {
    store.conn().execute(
        "INSERT INTO builder_session (id, status, request_text, model, provider, created_at, updated_at)
         VALUES ('S1', 'asking', 'mi serve qualcosa', 'sonnet', 'scripted', ?1, ?1)", [T]).unwrap();
}

/// I dati della Fase 3 restano dopo il passaggio dallo schema 3 allo schema 4.
#[test]
fn p4_00_migration_from_v3_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open_with(dir.path(), leak(MIGRATIONS[..3].iter().map(|m| Migration { version: m.version, name: m.name, sql: m.sql }).collect())).unwrap();
        assert_eq!(store.schema_version().unwrap(), 3);
        store.conn().execute(
            "INSERT INTO project (id, name, created_at) VALUES ('01TESTPROJECT0000000000000', 'Progetto A', ?1)", [T]).unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), 8);
    let n: i64 = store.conn().query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}

/// Specifica immutabile; risposta e autore della risposta vanno insieme; massimo 5 domande.
#[test]
fn p4_00_builder_tables_enforce_their_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    session(&store);
    c.execute("INSERT INTO build_spec (id, session_id, spec_json, created_at) VALUES ('P1','S1','{}',?1)", [T]).unwrap();
    assert!(c.execute("UPDATE build_spec SET spec_json = '{\"x\":1}'", []).is_err(), "specifica immutabile");
    assert!(c.execute(
        "INSERT INTO builder_turn (id, session_id, seq, question_json, answer_text, created_at) VALUES ('T1','S1',1,'{}','sì',?1)",
        [T]).is_err(), "risposta senza autore");
    assert!(c.execute("UPDATE builder_session SET questions_asked = 6", []).is_err(), "al massimo 5 domande");
    assert!(c.execute("UPDATE builder_session SET status = 'failed'", []).is_err(), "fallita senza errore");
    assert!(c.execute(
        "INSERT INTO model_call (id, session_id, step, provider, model, outcome, input_sha256, duration_ms, started_at)
         VALUES ('M1','S1','ask','scripted','sonnet','success','sha256:00',1,?1)", [T]).is_err(), "esito inventato");
}

/// Un pacchetto non verificato non può essere collegato al catalogo.
#[test]
fn p4_00_unverified_package_cannot_enter_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    session(&store);
    c.execute("INSERT INTO build_spec (id, session_id, spec_json, created_at) VALUES ('P1','S1','{}',?1)", [T]).unwrap();
    c.execute("INSERT INTO build_plan (id, spec_id, mode, plan_json, created_at) VALUES ('L1','P1','generate','{}',?1)", [T]).unwrap();
    let r = c.execute(
        "INSERT INTO generated_package (id, plan_id, plugin_name, plugin_version, staging_path, file_set_json, files_json, content_hash, verify_status, version_id, created_at)
         VALUES ('G1','L1','plutonio-x','0.1.0','staging/G1','{}','[]','sha256:00','pending','V1',?1)", [T]);
    assert!(r.is_err());
}
