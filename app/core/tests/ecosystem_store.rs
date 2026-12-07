//! Tappa 8.0 del blueprint di Fase 8: migrazione 0008 (altri programmi, esportazioni, raccolte, automazioni).
use plutonio_core::store::{Migration, Store, MIGRATIONS};
use rusqlite::{params, Connection};

fn leak(list: Vec<Migration>) -> &'static [Migration] {
    Box::leak(list.into_boxed_slice())
}

const T: &str = "2026-12-07T22:00:00Z";
const H: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PRJ: &str = "01TESTPROJECT0000000000000";

fn component(c: &Connection, id: &str, executable: bool, approve: bool) {
    c.execute("INSERT INTO component (id, slug, name, component_type, portability, origin_kind, created_at) VALUES (?1, ?1, ?1, 'skill', 'cross_agent', 'imported', ?2)", [id, T]).unwrap();
    c.execute("INSERT INTO component_version (id, component_id, content_hash, has_executable_surface, record_json, created_at) VALUES (?1, ?2, ?3, ?4, '{}', ?5)",
        params![format!("V{id}"), id, H, executable as i64, T]).unwrap();
    if !approve {
        return;
    }
    for s in ["parsed", "analyzing", "reviewed"] {
        c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [s, &format!("V{id}")]).unwrap();
    }
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at) VALUES (?1, 'component_version', ?2, ?3, 'approved', 'user', ?4)",
        params![format!("A{id}"), format!("V{id}"), H, T]).unwrap();
    c.execute("UPDATE component_version SET state = 'approved' WHERE id = ?1", [&format!("V{id}")]).unwrap();
}

fn skill_plan(c: &Connection, id: &str, version: &str, action: &str) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT INTO skill_install_plan (id, action, runtime_id, version_id, skill_name, target, scope, dest_dir, readers_json, plan_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES (?1, ?2, 'gemini_cli', ?3, 'x', 'gemini_own', 'user', '/h/.gemini/skills/x', '[\"gemini_cli\"]', '{}', ?4, 1, ?5, ?5)",
        params![id, action, version, H, T])
}

#[test]
fn p8_00_migration_from_v7_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open_with(dir.path(), leak(MIGRATIONS[..7].iter().map(|m| Migration { version: m.version, name: m.name, sql: m.sql }).collect())).unwrap();
        assert_eq!(store.schema_version().unwrap(), 7);
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, 'Progetto A', ?2)", [PRJ, T]).unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), 8);
    let n: i64 = store.conn().query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}

/// T-23 anche per gli altri programmi: niente piano per componenti non approvati o con parti eseguibili; piano immutabile.
#[test]
fn p8_00_skill_plan_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    component(c, "ok", false, true);
    component(c, "no", false, false);
    component(c, "exe", true, false);
    assert!(skill_plan(c, "N1", "Vno", "install").unwrap_err().to_string().contains("component_not_approved"));
    assert!(skill_plan(c, "N2", "Vexe", "install").is_err());
    skill_plan(c, "P1", "Vok", "install").unwrap();
    // Rimuovere una skill di un componente non più approvato è sempre possibile.
    skill_plan(c, "P2", "Vno", "remove").unwrap();
    assert!(c.execute("UPDATE skill_install_plan SET skill_name = 'y'", []).unwrap_err().to_string().contains("immutable"));
    // L'ambito progetto richiede il progetto.
    assert!(c.execute(
        "INSERT INTO skill_install_plan (id, action, runtime_id, version_id, skill_name, target, scope, dest_dir, readers_json, plan_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES ('P3', 'install', 'codex', 'Vok', 'x', 'shared_agents', 'project', '/p/.agents/skills/x', '[]', '{}', ?1, 1, ?2, ?2)", params![H, T]).is_err());
    // Esportazione solo di componenti approvati.
    assert!(c.execute("INSERT INTO export_bundle (id, version_id, format, path, files_json, content_hash, not_ported_json, created_at) VALUES ('E1', 'Vno', 'agent_skill', 'exports/x', '[]', ?1, '[]', ?2)", params![H, T])
        .unwrap_err().to_string().contains("component_not_approved"));
    c.execute("INSERT INTO export_bundle (id, version_id, format, path, files_json, content_hash, not_ported_json, created_at) VALUES ('E2', 'Vok', 'agent_skill', 'exports/x', '[]', ?1, '[]', ?2)", params![H, T]).unwrap();
}

/// Raccolte: una firma non valida non fa entrare nulla; una sola chiave attiva.
#[test]
fn p8_00_collection_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    for (id, st) in [("C1", "invalid"), ("C2", "signed_by_me")] {
        c.execute("INSERT INTO collection (id, direction, name, path, manifest_json, manifest_sha256, key_fingerprint, signature_state, created_at) VALUES (?1, 'imported', 'r', 'p', '{}', ?2, ?2, ?3, ?4)",
            params![id, H, st, T]).unwrap();
    }
    let item = |col: &str| c.execute("INSERT INTO collection_item (collection_id, name, format, content_hash) VALUES (?1, 'x', 'agent_skill', ?2)", params![col, H]);
    assert!(item("C1").unwrap_err().to_string().contains("collection_signature_invalid"));
    item("C2").unwrap();
    let key = |id: &str, pk: &str, fp: &str| c.execute("INSERT INTO signing_key (id, algorithm, public_key, fingerprint, protected_path, state, created_at) VALUES (?1, 'ed25519', ?2, ?3, 'keys/k', 'active', ?4)", params![id, pk, fp, T]);
    key("K1", "AAA", "sha256:01").unwrap();
    assert!(key("K2", "BBB", "sha256:02").is_err(), "una sola chiave attiva");
    // Una chiave di altri richiede l'approvazione di Valerio.
    assert!(c.execute("INSERT INTO trusted_key (fingerprint, public_key, label, origin, trusted_at) VALUES ('sha256:03', 'CCC', 'altro PC', 'user_trusted', ?1)", [T]).is_err());
}

/// Un compito ricorrente non è attivo senza modello approvato, tetto e approvazione.
#[test]
fn p8_00_automation_rules() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    c.execute("INSERT INTO automation (id, kind, label, every_minutes, state, next_due_at, created_at, updated_at) VALUES ('A1', 'source_updates', 'Aggiornamenti', 1440, 'active', ?1, ?1, ?1)", [T]).unwrap();
    assert!(c.execute("INSERT INTO automation (id, kind, label, every_minutes, state, next_due_at, created_at, updated_at) VALUES ('A2', 'recurring_task', 'Compito', 1440, 'active', ?1, ?1, ?1)", [T]).is_err());
    assert!(c.execute("INSERT INTO automation (id, kind, label, every_minutes, state, next_due_at, created_at, updated_at) VALUES ('A3', 'source_updates', 'Troppo spesso', 5, 'active', ?1, ?1, ?1)", [T]).is_err(), "almeno ogni ora");
}
