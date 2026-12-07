//! P1-07 — Le regole di stato sono fatte rispettare dal database, anche scrivendo direttamente SQL.
use plutonio_core::store::Store;
use plutonio_core::{AppError, ErrorCode};

const HASH: &str = "sha256:1111111111111111111111111111111111111111111111111111111111111111";

fn seed(store: &Store, state: &str) -> rusqlite::Result<usize> {
    store.conn().execute(
        "INSERT OR IGNORE INTO component (id, slug, name, component_type, portability, origin_kind, created_at)
         VALUES ('C1', 'demo', 'Demo', 'skill', 'unknown', 'generated', '2026-12-07T00:00:00.000Z')", [])?;
    store.conn().execute(
        "INSERT INTO component_version (id, component_id, content_hash, state, record_json, created_at)
         VALUES ('V1', 'C1', ?1, ?2, '{}', '2026-12-07T00:00:00.000Z')", [HASH, state])
}

fn set_state(store: &Store, state: &str) -> Result<usize, AppError> {
    Ok(store.conn().execute("UPDATE component_version SET state = ?1 WHERE id = 'V1'", [state])?)
}

fn approve(store: &Store, id: &str, decision: &str, by: &str, plan_hash: &str) -> rusqlite::Result<usize> {
    store.conn().execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at)
         VALUES (?1, 'component_version', 'V1', ?2, ?3, ?4, '2026-12-07T00:00:00.000Z')",
        [id, plan_hash, decision, by])
}

#[test]
fn p1_07_state_transitions_are_enforced_by_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();

    // Una versione nuova non può nascere già approvata.
    assert!(seed(&store, "approved").is_err());
    seed(&store, "imported").unwrap();

    // Niente salti.
    assert_eq!(set_state(&store, "approved").unwrap_err().code, ErrorCode::InvalidTransition);
    assert_eq!(set_state(&store, "reviewed").unwrap_err().code, ErrorCode::InvalidTransition);
    assert!(set_state(&store, "inventato").is_err());
    for s in ["parsed", "analyzing", "reviewed"] {
        set_state(&store, s).unwrap();
    }

    // Senza approvazione dell'utente non si approva.
    assert_eq!(set_state(&store, "approved").unwrap_err().code, ErrorCode::ApprovalRequired);
    // Solo l'utente può approvare.
    assert!(approve(&store, "A0", "approved", "plutonio", HASH).is_err());
    // Un'approvazione data per un contenuto diverso non vale.
    approve(&store, "A1", "approved", "user", "sha256:altro").unwrap();
    assert_eq!(set_state(&store, "approved").unwrap_err().code, ErrorCode::ApprovalRequired);
    // Un rifiuto non autorizza un'approvazione.
    approve(&store, "A2", "rejected", "user", HASH).unwrap();
    assert_eq!(set_state(&store, "approved").unwrap_err().code, ErrorCode::ApprovalRequired);

    approve(&store, "A3", "approved", "user", HASH).unwrap();
    set_state(&store, "approved").unwrap();

    // Una versione è immutabile.
    let err: AppError = store.conn()
        .execute("UPDATE component_version SET description = 'cambiata' WHERE id = 'V1'", [])
        .unwrap_err().into();
    assert_eq!(err.code, ErrorCode::Conflict);
    assert!(store.conn().execute("UPDATE component_version SET content_hash = 'sha256:x' WHERE id = 'V1'", []).is_err());
}

#[test]
fn structural_invariants() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let c = store.conn();
    c.execute("INSERT INTO source_repository (id, kind, url, first_seen_at) VALUES ('R1', 'github', 'https://example.invalid/r', '2026-12-07T00:00:00.000Z')", []).unwrap();
    // I-1: un'importazione non può dichiarare di aver eseguito script.
    assert!(c.execute("INSERT INTO import (id, repository_id, imported_at, importer_version, scripts_executed) VALUES ('I1', 'R1', '2026-12-07T00:00:00.000Z', '0', 1)", []).is_err());
    // Licenza nota solo con evidenza.
    c.execute("INSERT INTO component (id, slug, name, component_type, portability, origin_kind, created_at) VALUES ('C1', 'demo', 'Demo', 'skill', 'unknown', 'imported', '2026-12-07T00:00:00.000Z')", []).unwrap();
    assert!(c.execute("INSERT INTO component_version (id, component_id, content_hash, license_value, record_json, created_at) VALUES ('V1', 'C1', 'sha256:a', 'MIT', '{}', '2026-12-07T00:00:00.000Z')", []).is_err());
    // Tipo fuori vocabolario.
    assert!(c.execute("INSERT INTO component (id, slug, name, component_type, portability, origin_kind, created_at) VALUES ('C2', 'x', 'X', 'inventato', 'unknown', 'imported', '2026-12-07T00:00:00.000Z')", []).is_err());
    // La conoscenza ha sempre un progetto.
    assert!(c.execute("INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, created_at) VALUES ('K1', NULL, 'note', 'T', 'hypothesis', '2026-12-07T00:00:00.000Z')", []).is_err());
    assert!(c.execute("INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, created_at) VALUES ('K1', 'NON-ESISTE', 'note', 'T', 'hypothesis', '2026-12-07T00:00:00.000Z')", []).is_err());
    // Un'inferenza senza confidenza e metodo non entra.
    assert!(c.execute("INSERT INTO edge (id, type, from_ref, to_ref, origin, created_at) VALUES ('E1', 'duplicates', 'a', 'b', 'inferred', '2026-12-07T00:00:00.000Z')", []).is_err());
    c.execute("INSERT INTO edge (id, type, from_ref, to_ref, origin, confidence, method, created_at) VALUES ('E1', 'duplicates', 'a', 'b', 'inferred', 0.8, 'test', '2026-12-07T00:00:00.000Z')", []).unwrap();
}

fn audit_result(store: &Store, id: &str, outcome: &str, hash: &str, at: &str) -> rusqlite::Result<usize> {
    store.conn().execute(
        "INSERT OR IGNORE INTO audit_run (id, scope_kind, analyzer_version, rules_version, status, started_at)
         VALUES ('RUN1', 'all', '0.3.0', '2026-12-07.1', 'running', '2026-12-07T00:00:00.000Z')", [])?;
    store.conn().execute(
        "INSERT INTO audit_result (id, audit_run_id, version_id, content_hash, analyzer_version, rules_version,
           outcome, redistribution, report_json, report_hash, created_at)
         VALUES (?1, 'RUN1', 'V1', ?2, '0.3.0', '2026-12-07.1', ?3, 'allowed', '{}', ?4, ?5)",
        [id, hash, outcome, HASH, at])
}

/// Migrazione 0003: un componente bloccato dalla verifica non si approva; gli esiti sono immutabili.
#[test]
fn p3_audit_results_are_enforced_by_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    seed(&store, "imported").unwrap();
    for s in ["parsed", "analyzing", "reviewed"] {
        set_state(&store, s).unwrap();
    }
    // L'esito deve riguardare il contenuto esatto della versione.
    assert!(audit_result(&store, "AR0", "compatible", "sha256:altro", "2026-12-07T00:00:01.000Z").is_err());
    audit_result(&store, "AR1", "blocked", HASH, "2026-12-07T00:00:01.000Z").unwrap();
    // Anche con l'approvazione dell'utente, un componente bloccato non si approva né con limiti.
    approve(&store, "A1", "approved", "user", HASH).unwrap();
    approve(&store, "A2", "restricted", "user", HASH).unwrap();
    assert_eq!(set_state(&store, "approved").unwrap_err().code, ErrorCode::DecisionBlocked);
    assert_eq!(set_state(&store, "restricted").unwrap_err().code, ErrorCode::DecisionBlocked);
    // Il rifiuto resta possibile.
    approve(&store, "A3", "rejected", "user", HASH).unwrap();
    set_state(&store, "rejected").unwrap();
    set_state(&store, "reviewed").unwrap();
    // L'esito non si cambia; «da rifare» si mette ma non si toglie.
    let c = store.conn();
    let err: AppError = c.execute("UPDATE audit_result SET outcome = 'compatible' WHERE id = 'AR1'", []).unwrap_err().into();
    assert_eq!(err.code, ErrorCode::Conflict);
    c.execute("UPDATE audit_result SET stale = 1 WHERE id = 'AR1'", []).unwrap();
    assert!(c.execute("UPDATE audit_result SET stale = 0 WHERE id = 'AR1'", []).is_err());
    // Un esito più recente non bloccato permette l'approvazione.
    c.execute("INSERT INTO audit_run (id, scope_kind, analyzer_version, rules_version, status, started_at)
               VALUES ('RUN2', 'component', '0.3.0', '2026-12-07.1', 'running', '2026-12-07T00:00:00.000Z')", []).unwrap_err();
    c.execute("INSERT INTO audit_run (id, scope_kind, scope_ref, analyzer_version, rules_version, status, started_at)
               VALUES ('RUN2', 'component', 'C1', '0.3.0', '2026-12-07.1', 'running', '2026-12-07T00:00:00.000Z')", []).unwrap();
    c.execute("INSERT INTO audit_result (id, audit_run_id, version_id, content_hash, analyzer_version, rules_version,
                 outcome, redistribution, report_json, report_hash, created_at)
               VALUES ('AR2', 'RUN2', 'V1', ?1, '0.3.0', '2026-12-07.1', 'compatible', 'allowed', '{}', ?1, '2026-12-07T00:00:02.000Z')", [HASH]).unwrap();
    set_state(&store, "approved").unwrap();
    // Una verifica completata ha sempre riepilogo e fine; una relazione dedotta ha confidenza e metodo.
    assert!(c.execute("UPDATE audit_run SET status = 'completed' WHERE id = 'RUN2'", []).is_err());
    assert!(c.execute("INSERT INTO edge (id, type, from_ref, to_ref, origin, created_at, rule, score)
                       VALUES ('E1', 'duplicates', 'V1', 'V2', 'inferred', '2026-12-07T00:00:00.000Z', 'R-02', 0.9)", []).is_err());
    c.execute("INSERT INTO edge (id, type, from_ref, to_ref, origin, confidence, method, created_at, rule, score, audit_run_id)
               VALUES ('E1', 'duplicates', 'V1', 'V2', 'inferred', 0.9, 'minhash', '2026-12-07T00:00:00.000Z', 'R-02', 0.9, 'RUN2')", []).unwrap();
}
