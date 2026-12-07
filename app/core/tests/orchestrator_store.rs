//! Tappa 6.0 del blueprint di Fase 6: migrazione 0006 (profili di capacità, compiti, passi, verifiche, modifiche).
use plutonio_core::store::{Migration, Store, MIGRATIONS};
use rusqlite::{params, Connection};

fn leak(list: Vec<Migration>) -> &'static [Migration] {
    Box::leak(list.into_boxed_slice())
}

const T: &str = "2026-12-07T19:00:00Z";
const H: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const P: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const PROJ: &str = "01TESTPROJECT0000000000000";

fn component(c: &Connection, id: &str, executable: bool, approve: bool) {
    c.execute(
        "INSERT INTO component (id, slug, name, component_type, portability, origin_kind, created_at)
         VALUES (?1, ?1, ?1, 'skill', 'cross_agent', 'imported', ?2)", [id, T]).unwrap();
    let hash = format!("sha256:{:0>64}", id.len());
    c.execute(
        "INSERT INTO component_version (id, component_id, content_hash, has_executable_surface, record_json, created_at)
         VALUES (?1, ?2, ?3, ?4, '{}', ?5)",
        params![format!("V{id}"), id, hash, executable as i64, T]).unwrap();
    if !approve {
        return;
    }
    for s in ["parsed", "analyzing", "reviewed"] {
        c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [s, &format!("V{id}")]).unwrap();
    }
    c.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
         VALUES (?1, 'component_version', ?2, ?3, 'approved', 'user', ?4)",
        params![format!("A{id}"), format!("V{id}"), hash, T]).unwrap();
    c.execute("UPDATE component_version SET state = 'approved' WHERE id = ?1", [&format!("V{id}")]).unwrap();
}

fn profile(c: &Connection, version: &str, eligible: bool) -> rusqlite::Result<usize> {
    c.execute("INSERT INTO capability_profile (version_id, profile_json, eligible, computed_at) VALUES (?1, '{}', ?2, ?3)",
        params![version, eligible as i64, T])
}

fn setup() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, 'Progetto A', ?2)", [PROJ, T]).unwrap();
    (dir, store)
}

fn plan(c: &Connection, id: &str, hash: &str) {
    c.execute(
        "INSERT INTO task_plan (id, project_id, plan_json, plan_hash, writes, estimated_cost_usd, needs_confirmation, created_at, expires_at)
         VALUES (?1, ?2, '{}', ?3, 1, 0.5, 1, ?4, ?4)", params![id, PROJ, hash, T]).unwrap();
}

/// I dati della Fase 5 restano dopo il passaggio dallo schema 5 allo schema 6.
#[test]
fn p6_00_migration_from_v5_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open_with(dir.path(), leak(MIGRATIONS[..5].iter().map(|m| Migration { version: m.version, name: m.name, sql: m.sql }).collect())).unwrap();
        assert_eq!(store.schema_version().unwrap(), 5);
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, 'Progetto A', ?2)", [PROJ, T]).unwrap();
        component(store.conn(), "ok", false, true);
    }
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), 7);
    let n: i64 = store.conn().query_row("SELECT count(*) FROM project", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let s: String = store.conn().query_row("SELECT state FROM component_version WHERE id = 'Vok'", [], |r| r.get(0)).unwrap();
    assert_eq!(s, "approved");
}

/// Profili: deduzioni marcate (invariante 7); ammessi solo componenti approvati e senza parti eseguibili.
#[test]
fn p6_00_capability_rules() {
    let (_d, store) = setup();
    let c = store.conn();
    component(c, "ok", false, true);
    component(c, "nonapprovato", false, false);
    component(c, "eseguibile", true, false);
    c.execute("INSERT INTO capability (key, created_at) VALUES ('review.project', ?1)", [T]).unwrap();
    for bad in ["Review", "review", "review.Project", "review project", "review.pro-ject"] {
        assert!(c.execute("INSERT INTO capability (key, created_at) VALUES (?1, ?2)", [bad, T]).is_err(), "chiave {bad}");
    }
    let link = |origin: &str, conf: Option<f64>| c.execute(
        "INSERT OR REPLACE INTO component_capability (version_id, capability, direction, origin, confidence, recorded_at)
         VALUES ('Vok', 'review.project', 'provides', ?1, ?2, ?3)", params![origin, conf, T]);
    assert!(link("inferred", None).is_err(), "deduzione senza confidenza");
    assert!(link("declared", Some(0.9)).is_err(), "confidenza su un campo certo");
    link("inferred", Some(0.8)).unwrap();
    link("user", None).unwrap();
    assert!(profile(c, "Vnonapprovato", true).unwrap_err().to_string().contains("component_not_eligible"));
    assert!(profile(c, "Veseguibile", true).unwrap_err().to_string().contains("component_not_eligible"));
    profile(c, "Vnonapprovato", false).unwrap();
    profile(c, "Vok", true).unwrap();
    assert!(c.execute("UPDATE capability_profile SET eligible = 1 WHERE version_id = 'Vnonapprovato'", []).is_err());
}

/// Piano immutabile; nel piano solo componenti con profilo ammesso; strumenti senza comandi né rete.
#[test]
fn p6_00_plan_rules() {
    let (_d, store) = setup();
    let c = store.conn();
    component(c, "ok", false, true);
    component(c, "nonapprovato", false, false);
    profile(c, "Vok", true).unwrap();
    profile(c, "Vnonapprovato", false).unwrap();
    plan(c, "TP1", H);
    assert!(c.execute("UPDATE task_plan SET plan_hash = ?1", [P]).is_err(), "piano immutabile");
    let comp = |v: &str| c.execute(
        "INSERT INTO task_plan_component (plan_id, step_id, version_id, kind, invoke_as) VALUES ('TP1', 's1', ?1, 'skill', 'x:y')", [v]);
    assert!(comp("Vnonapprovato").unwrap_err().to_string().contains("component_not_eligible"));
    comp("Vok").unwrap();
    c.execute("INSERT INTO task_run (id, plan_id, project_id, created_at) VALUES ('R1', 'TP1', ?1, ?2)", [PROJ, T]).unwrap();
    let step = |id: &str, mode: &str, tools: &str| c.execute(
        "INSERT INTO task_step (run_id, step_id, mode, tools_json) VALUES ('R1', ?1, ?2, ?3)", [id, mode, tools]);
    for bad in [r#"["Read","Bash"]"#, r#"["Read","PowerShell"]"#, r#"["Read","WebFetch"]"#, r#"["Read","WebSearch"]"#, r#"["Read","mcp__x__y"]"#] {
        assert!(step("s1", "write", bad).is_err(), "strumenti {bad}");
    }
    assert!(step("s1", "read", r#"["Read","Edit"]"#).is_err(), "lettura con Edit");
    assert!(step("s1", "read", r#"["Read","Write"]"#).is_err(), "lettura con Write");
    assert!(step("x1", "read", r#"["Read"]"#).is_err(), "nome del passo");
    step("s1", "read", r#"["Read","Grep","Glob","Skill"]"#).unwrap();
    step("s2", "write", r#"["Read","Edit","Write"]"#).unwrap();
}

/// Stati del compito: approvazione legata all'impronta e usata una volta, consenso del progetto,
/// passi che passano solo con verifica «pass», riuscito solo con tutti i passi passati.
#[test]
fn p6_00_run_rules() {
    let (_d, store) = setup();
    let c = store.conn();
    plan(c, "TP1", H);
    c.execute("INSERT INTO task_run (id, plan_id, project_id, created_at) VALUES ('R1', 'TP1', ?1, ?2)", [PROJ, T]).unwrap();
    c.execute("INSERT INTO task_step (run_id, step_id, mode, tools_json) VALUES ('R1','s1','read','[\"Read\"]')", []).unwrap();
    let set = |s: &str| c.execute("UPDATE task_run SET state = ?1 WHERE id = 'R1'", [s]);
    assert!(set("running").is_err(), "salto di stati");
    set("planned").unwrap();
    set("awaiting_approval").unwrap();
    assert!(set("running").unwrap_err().to_string().contains("approval_required"));
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
               VALUES ('AX','task_plan','TP1',?1,'approved','user',?2)", [P, T]).unwrap();
    c.execute("UPDATE task_run SET approval_id = 'AX' WHERE id = 'R1'", []).unwrap();
    assert!(set("running").unwrap_err().to_string().contains("approval_required"), "impronta diversa");
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
               VALUES ('A1','task_plan','TP1',?1,'approved','user',?2)", [H, T]).unwrap();
    c.execute("UPDATE task_run SET approval_id = 'A1' WHERE id = 'R1'", []).unwrap();
    assert!(set("running").unwrap_err().to_string().contains("project_consent_required"));
    c.execute("INSERT INTO project_consent (project_id, granted_at) VALUES (?1, ?2)", [PROJ, T]).unwrap();
    set("running").unwrap();
    // Un passo non parte se il compito non gira; passa solo con verifica «pass».
    let step = |s: &str| c.execute("UPDATE task_step SET state = ?1 WHERE run_id = 'R1' AND step_id = 's1'", [s]);
    step("running").unwrap();
    assert!(step("passed").is_err(), "salto di stati");
    step("verifying").unwrap();
    assert!(step("passed").unwrap_err().to_string().contains("verification_required"));
    let verify = |m: &str, v: &str| c.execute(
        "INSERT OR REPLACE INTO task_verification (run_id, step_id, method, verdict, at) VALUES ('R1','s1',?1,?2,?3)", [m, v, T]);
    verify("fixed", "pass").unwrap();
    verify("model", "unknown").unwrap();
    assert!(step("passed").unwrap_err().to_string().contains("verification_required"), "un verdetto non pass");
    verify("model", "pass").unwrap();
    step("passed").unwrap();
    set("verifying").unwrap();
    set("succeeded").unwrap();
    // La stessa approvazione non vale per un secondo compito.
    plan(c, "TP2", H);
    c.execute("INSERT INTO task_run (id, plan_id, project_id, created_at) VALUES ('R2', 'TP2', ?1, ?2)", [PROJ, T]).unwrap();
    assert!(c.execute("UPDATE task_run SET approval_id = 'A1' WHERE id = 'R2'", []).unwrap_err().to_string().contains("approval_already_used"));
    // Fallito senza motivo non si registra; riuscito con un passo fallito nemmeno.
    c.execute("INSERT INTO task_step (run_id, step_id, mode, tools_json) VALUES ('R2','s1','read','[\"Read\"]')", []).unwrap();
    assert!(c.execute("UPDATE task_run SET state = 'failed' WHERE id = 'R2'", []).is_err());
    c.execute("UPDATE task_run SET state = 'failed', error_json = '{}' WHERE id = 'R2'", []).unwrap();
    assert!(c.execute("UPDATE task_step SET state = 'running' WHERE run_id = 'R2'", []).unwrap_err().to_string().contains("run_not_running"));
    // Il registro degli eventi non si cambia.
    c.execute("INSERT INTO task_event (run_id, step_id, seq, at, kind, event_json) VALUES ('R1','s1',0,?1,'tool_used','{}')", [T]).unwrap();
    assert!(c.execute("UPDATE task_event SET kind = 'session_ended'", []).is_err());
    assert!(c.execute("DELETE FROM task_event", []).is_err());
}

/// Modifiche: percorsi dentro la copia; «Applica» solo con copia di sicurezza verificata e conferma esplicita.
#[test]
fn p6_00_change_rules() {
    let (_d, store) = setup();
    let c = store.conn();
    plan(c, "TP1", H);
    c.execute("INSERT INTO task_run (id, plan_id, project_id, created_at) VALUES ('R1', 'TP1', ?1, ?2)", [PROJ, T]).unwrap();
    assert!(c.execute("UPDATE task_run SET changes_state = 'changes_ready' WHERE id = 'R1'", []).is_err(), "modifiche a compito non concluso");
    c.execute("UPDATE task_run SET state = 'cancelled' WHERE id = 'R1'", []).unwrap();
    let ch = |p: &str, kind: &str, before: Option<&str>, after: Option<&str>| c.execute(
        "INSERT INTO task_change (run_id, path, change, sha_before, sha_after) VALUES ('R1', ?1, ?2, ?3, ?4)", params![p, kind, before, after]);
    for bad in ["../x", "/etc/x", "C:/x", "a\\b", "a/../b", ".."] {
        assert!(ch(bad, "added", None, Some(H)).is_err(), "percorso {bad}");
    }
    assert!(ch("nuovo.md", "added", Some(H), Some(P)).is_err(), "aggiunto con impronta precedente");
    assert!(ch("vecchio.md", "deleted", Some(H), Some(P)).is_err(), "cancellato con impronta dopo");
    ch("nuovo.md", "added", None, Some(H)).unwrap();
    ch("src/main.rs", "modified", Some(H), Some(P)).unwrap();
    assert!(c.execute("UPDATE task_run SET changes_state = 'applied' WHERE id = 'R1'", []).is_err(), "salto: none → applied");
    c.execute("UPDATE task_run SET changes_state = 'changes_ready' WHERE id = 'R1'", []).unwrap();
    let apply = || c.execute("UPDATE task_run SET changes_state = 'applied' WHERE id = 'R1'", []);
    assert!(apply().unwrap_err().to_string().contains("backup_required"));
    assert!(c.execute("UPDATE task_change SET backup_verified = 1 WHERE path = 'src/main.rs'", []).is_err(), "verificata senza copia");
    c.execute("UPDATE task_change SET backup_path = 'task-backups/R1/src/main.rs', backup_verified = 1 WHERE path = 'src/main.rs'", []).unwrap();
    assert!(apply().unwrap_err().to_string().contains("apply_confirmation_required"));
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at)
               VALUES ('AP','task_changes','R1',?1,'approved','autonomy_profile','user',?2)", [H, T]).unwrap();
    assert!(apply().unwrap_err().to_string().contains("apply_confirmation_required"), "il profilo non basta");
    c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
               VALUES ('AQ','task_changes','R1',?1,'approved','user',?2)", [H, T]).unwrap();
    apply().unwrap();
    c.execute("UPDATE task_run SET changes_state = 'reverted' WHERE id = 'R1'", []).unwrap();
}
