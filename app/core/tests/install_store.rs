//! Tappa 5.0 del blueprint di Fase 5: migrazione 0005 (tabelle dell'installazione).
use plutonio_core::store::{Migration, Store, MIGRATIONS};
use rusqlite::Connection;

fn leak(list: Vec<Migration>) -> &'static [Migration] {
    Box::leak(list.into_boxed_slice())
}

const T: &str = "2026-12-07T17:00:00Z";
const H: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const P: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// Un componente con una versione; se `approve`, portata ad «approvato» con l'approvazione dell'utente.
fn component(c: &Connection, id: &str, executable: bool, approve: bool) {
    c.execute(
        "INSERT INTO component (id, slug, name, component_type, portability, origin_kind, created_at)
         VALUES (?1, ?1, ?1, 'skill', 'cross_agent', 'imported', ?2)", [id, T]).unwrap();
    let hash = format!("sha256:{:0>64}", id.len());
    c.execute(
        "INSERT INTO component_version (id, component_id, content_hash, has_executable_surface, record_json, created_at)
         VALUES (?1, ?2, ?3, ?4, '{}', ?5)",
        rusqlite::params![format!("V{id}"), id, hash, executable as i64, T]).unwrap();
    if !approve {
        return;
    }
    for s in ["parsed", "analyzing", "reviewed"] {
        c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [s, &format!("V{id}")]).unwrap();
    }
    c.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
         VALUES (?1, 'component_version', ?2, ?3, 'approved', 'user', ?4)",
        rusqlite::params![format!("A{id}"), format!("V{id}"), hash, T]).unwrap();
    c.execute("UPDATE component_version SET state = 'approved' WHERE id = ?1", [&format!("V{id}")]).unwrap();
}

/// Pacchetto preparato per una versione (serve a ogni piano con target `component_version`).
fn wrapped(c: &Connection, version: &str) -> String {
    let id = format!("W{version}");
    c.execute(
        "INSERT OR IGNORE INTO wrapped_package (id, version_id, kind, plugin_name, plugin_version, staging_path, files_json, content_hash, created_at)
         VALUES (?1, ?2, 'wrapped_component', 'plutonio-x', '0.1.0', 'install-packages/x', '[]', ?3, ?4)",
        rusqlite::params![id, version, H, T]).unwrap();
    id
}

fn plan(c: &Connection, id: &str, version: &str, hash: &str) -> rusqlite::Result<usize> {
    let w = wrapped(c, version);
    c.execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, wrapped_id, plugin_name, plugin_version, scope,
           plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES (?1, 'install', 'component_version', ?2, ?5, 'plutonio-x', '0.1.0', 'user', '{}', '{}', ?3, 1, ?4, ?4)",
        rusqlite::params![id, version, hash, T, w])
}

/// I dati della Fase 4 restano dopo il passaggio dallo schema 4 allo schema 5.
#[test]
fn p5_00_migration_from_v4_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open_with(dir.path(), leak(MIGRATIONS[..4].iter().map(|m| Migration { version: m.version, name: m.name, sql: m.sql }).collect())).unwrap();
        assert_eq!(store.schema_version().unwrap(), 4);
        store.conn().execute(
            "INSERT INTO project (id, name, created_at) VALUES ('01TESTPROJECT0000000000000', 'Progetto A', ?1)", [T]).unwrap();
        store.conn().execute(
            "INSERT INTO builder_setting (key, value, updated_at) VALUES ('model', 'sonnet', ?1)", [T]).unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), 5);
    let n: i64 = store.conn().query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let m: String = store.conn().query_row("SELECT value FROM builder_setting WHERE key='model'", [], |r| r.get(0)).unwrap();
    assert_eq!(m, "sonnet");
}

/// T-23 nel database: niente piano per componenti non approvati o con parti eseguibili;
/// ambito project rifiutato; local solo con progetto; piano immutabile.
#[test]
fn p5_00_plan_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    component(c, "ok", false, true);
    component(c, "nonapprovato", false, false);
    component(c, "eseguibile", true, false);
    assert!(plan(c, "N1", "Vnonapprovato", H).unwrap_err().to_string().contains("component_not_approved"));
    // Una versione con parti eseguibili non arriva ad «approvato» qui; il controllo vale comunque.
    assert!(plan(c, "N2", "Veseguibile", H).is_err());
    plan(c, "P1", "Vok", H).unwrap();
    assert!(c.execute("UPDATE install_plan SET plan_hash = ?1", [P]).is_err(), "piano immutabile");
    assert!(c.execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, wrapped_id, plugin_name, plugin_version, scope,
           plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES ('P2','install','component_version','Vok','WVok','plutonio-x','0.1.0','project','{}','{}',?1,1,?2,?2)",
        [P, T]).is_err(), "ambito project fuori dalla Fase 5");
    assert!(c.execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, wrapped_id, plugin_name, plugin_version, scope,
           plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES ('P3','install','component_version','Vok','WVok','plutonio-x','0.1.0','local','{}','{}',?1,1,?2,?2)",
        [P, T]).is_err(), "ambito local senza progetto");
}

/// Vincoli 2 e 3 del modello, I-3, transizioni, approvazione usata una volta, percorsi dei file posseduti.
#[test]
fn p5_00_installation_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    component(c, "ok", false, true);
    plan(c, "P1", "Vok", H).unwrap();
    c.execute("INSERT INTO installation (id, plan_id, action, started_at) VALUES ('I1','P1','install',?1)", [T]).unwrap();
    let set = |s: &str| c.execute("UPDATE installation SET state = ?1 WHERE id = 'I1'", [s]);
    assert!(set("installed").is_err(), "salto di stati");
    set("awaiting_approval").unwrap();
    set("staging").unwrap();
    set("validating").unwrap();
    assert!(set("applying").unwrap_err().to_string().contains("approval_required"));
    // Approvazione per un'altra impronta: non vale.
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
               VALUES ('AX','install_plan','P1',?1,'approved','user',?2)", [P, T]).unwrap();
    c.execute("UPDATE installation SET approval_id = 'AX' WHERE id = 'I1'", []).unwrap();
    assert!(set("applying").unwrap_err().to_string().contains("approval_required"), "impronta diversa");
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
               VALUES ('A1','install_plan','P1',?1,'approved','user',?2)", [H, T]).unwrap();
    c.execute("UPDATE installation SET approval_id = 'A1' WHERE id = 'I1'", []).unwrap();
    assert!(set("applying").unwrap_err().to_string().contains("backup_required"));
    c.execute("UPDATE installation SET backup_verified = 1 WHERE id = 'I1'", []).unwrap();
    set("applying").unwrap();
    set("health_check").unwrap();
    assert!(set("installed").unwrap_err().to_string().contains("health_check_required"));
    c.execute("UPDATE installation SET health_status = 'ok' WHERE id = 'I1'", []).unwrap();
    assert!(set("installed").unwrap_err().to_string().contains("owned_files_required"), "I-3");
    for bad in ["../x", "/etc/x", "C:/x", "a\\b"] {
        assert!(c.execute(
            "INSERT INTO owned_file (installation_id, path, operation, sha256_after, size, recorded_at) VALUES ('I1',?1,'created',?2,1,?3)",
            [bad, H, T]).is_err(), "percorso {bad}");
    }
    c.execute(
        "INSERT INTO owned_file (installation_id, path, operation, sha256_after, size, recorded_at)
         VALUES ('I1','plugins/plutonio-x/skills/a/SKILL.md','created',?1,10,?2)", [H, T]).unwrap();
    set("installed").unwrap();
    // La stessa approvazione non vale per una seconda installazione.
    plan(c, "P2", "Vok", P).unwrap();
    c.execute("INSERT INTO installation (id, plan_id, action, started_at) VALUES ('I2','P2','install',?1)", [T]).unwrap();
    assert!(c.execute("UPDATE installation SET approval_id = 'A1' WHERE id = 'I2'", []).unwrap_err().to_string().contains("approval_already_used"));
    // Errore senza motivo e «da sistemare» senza elenco non si registrano.
    c.execute("UPDATE installation SET state = 'staging' WHERE id = 'I2'", []).unwrap();
    assert!(c.execute("UPDATE installation SET state = 'failed' WHERE id = 'I2'", []).is_err());
    c.execute("UPDATE installation SET state = 'failed', error_json = '{}' WHERE id = 'I2'", []).unwrap();
    c.execute("UPDATE installation SET state = 'rollback_pending' WHERE id = 'I2'", []).unwrap();
    assert!(c.execute("UPDATE installation SET state = 'recovery_required' WHERE id = 'I2'", []).is_err());
    c.execute("UPDATE installation SET state = 'rolled_back' WHERE id = 'I2'", []).unwrap();
}

/// Copia di sicurezza: un file esistente ha impronta e percorso; uno assente no.
#[test]
fn p5_00_settings_backup_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    component(c, "ok", false, true);
    plan(c, "P1", "Vok", H).unwrap();
    assert!(c.execute(
        "INSERT INTO settings_backup (id, plan_id, file_kind, existed, created_at) VALUES ('B1','P1','user_settings',1,?1)", [T]).is_err());
    c.execute(
        "INSERT INTO settings_backup (id, plan_id, file_kind, existed, sha256, blob_path, verified, created_at)
         VALUES ('B1','P1','user_settings',1,?1,'install-backups/B1',1,?2)", [H, T]).unwrap();
    c.execute(
        "INSERT INTO settings_backup (id, plan_id, file_kind, existed, created_at) VALUES ('B2','P1','project_local_settings',0,?1)", [T]).unwrap();
}
