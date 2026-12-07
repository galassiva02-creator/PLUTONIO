//! Tappa 7.0 del blueprint di Fase 7: migrazione 0007 (Second Brain) e invarianti del database.
use plutonio_core::store::{Migration, Store, MIGRATIONS};
use rusqlite::{params, Connection};

fn leak(list: Vec<Migration>) -> &'static [Migration] {
    Box::leak(list.into_boxed_slice())
}

const T: &str = "2026-12-07T21:00:00Z";
const A: &str = "01TESTPROJECTA000000000000";
const B: &str = "01TESTPROJECTB000000000000";

fn setup() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for (id, n) in [(A, "A"), (B, "B")] {
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, ?2, ?3)", [id, n, T]).unwrap();
    }
    (dir, store)
}

fn item(c: &Connection, id: &str, project: &str, kind: &str, origin: &str, status: &str) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, origin, created_at) VALUES (?1, ?2, ?3, ?1, ?4, ?5, ?6)",
        params![id, project, kind, status, origin, T])
}

fn doc_with_chunk(c: &Connection, id: &str, project: &str, text: &str) {
    item(c, id, project, "document", "user", "source_claim").unwrap();
    c.execute("INSERT INTO knowledge_version (id, item_id, version, content_ref, sha256, author, created_at) VALUES (?1, ?2, 1, 'blob', 'sha256:x', 'user', ?3)",
        params![format!("V{id}"), id, T]).unwrap();
    c.execute("INSERT INTO chunk (id, version_id, project_id, ordinal, text) VALUES (?1, ?2, ?3, 0, ?4)",
        params![format!("C{id}"), format!("V{id}"), project, text]).unwrap();
}

fn err(r: rusqlite::Result<usize>) -> String {
    r.unwrap_err().to_string()
}

#[test]
fn p7_00_migration_from_v6_keeps_data() {
    let dir = tempfile::tempdir().unwrap();
    {
        let store = Store::open_with(dir.path(), leak(MIGRATIONS[..6].iter().map(|m| Migration { version: m.version, name: m.name, sql: m.sql }).collect())).unwrap();
        assert_eq!(store.schema_version().unwrap(), 6);
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, 'A', ?2)", [A, T]).unwrap();
        store.conn().execute("INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, created_at) VALUES ('K0', ?1, 'note', 'vecchia', 'hypothesis', ?2)", [A, T]).unwrap();
    }
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.schema_version().unwrap(), 8);
    let o: String = store.conn().query_row("SELECT origin FROM knowledge_item WHERE id = 'K0'", [], |r| r.get(0)).unwrap();
    assert_eq!(o, "user");
}

#[test]
fn p7_00_kinds_and_model_overclaims() {
    let (_d, s) = setup();
    let c = s.conn();
    assert!(err(item(c, "K1", A, "chat_log", "user", "hypothesis")).contains("knowledge_kind_invalid"));
    assert!(err(item(c, "K2", A, "note", "model", "verified_fact")).contains("model_item_overclaims"));
    assert!(err(item(c, "K3", A, "note", "model", "approved_decision")).contains("model_item_overclaims"));
    item(c, "K4", A, "note", "model", "inference").unwrap();
    assert!(err(c.execute("UPDATE knowledge_item SET epistemic_status = 'verified_fact' WHERE id = 'K4'", [])).contains("model_item_overclaims"));
    assert!(err(c.execute("UPDATE knowledge_item SET project_id = ?1 WHERE id = 'K4'", [B])).contains("knowledge_project_fixed"));
}

#[test]
fn p7_00_chunks_fts_and_boundary() {
    let (_d, s) = setup();
    let c = s.conn();
    doc_with_chunk(c, "D1", A, "Il compenso pattuito è di diecimila euro.");
    // stesso testo indicizzato per parole, senza accenti
    let n: i64 = c.query_row("SELECT count(*) FROM chunk_fts WHERE chunk_fts MATCH 'pattuito' AND project_id = ?1", [A], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let n: i64 = c.query_row("SELECT count(*) FROM chunk_fts WHERE chunk_fts MATCH 'e' AND project_id = ?1", [A], |r| r.get(0)).unwrap();
    assert_eq!(n, 1, "è → e con remove_diacritics");
    // pezzo con progetto diverso dalla voce: rifiutato
    assert!(err(c.execute("INSERT INTO chunk (id, version_id, project_id, ordinal, text) VALUES ('X', 'VD1', ?1, 1, 'x')", [B])).contains("chunk_project_mismatch"));
    // pezzi immutabili; cancellazione tolta anche dall'indice
    assert!(err(c.execute("UPDATE chunk SET text = 'altro' WHERE id = 'CD1'", [])).contains("chunk_immutable"));
    c.execute("DELETE FROM chunk WHERE id = 'CD1'", []).unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM chunk_fts", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn p7_00_vectors_checked() {
    let (_d, s) = setup();
    let c = s.conn();
    doc_with_chunk(c, "D1", A, "testo");
    let model = |id: &str, state: &str, consent: Option<&str>, provider: &str| {
        c.execute("INSERT INTO embedding_model (id, provider, model, revision, license, dim, leaves_device, files_json, state, consented_at, created_at)
                   VALUES (?1, ?4, 'm', ?1, 'MIT', 4, 0, '[]', ?2, ?3, ?5)", params![id, state, consent, provider, T])
    };
    assert!(model("M0", "ready", None, "local-onnx").is_err(), "pronto senza consenso");
    model("M1", "ready", Some(T), "local-onnx").unwrap();
    model("M2", "downloading", Some(T), "local-onnx").unwrap();
    let blob = |n: usize| vec![0u8; n * 4];
    let v = |m: &str, p: &str, b: Vec<u8>| c.execute("INSERT INTO chunk_vector (chunk_id, model_id, project_id, vector, created_at) VALUES ('CD1', ?1, ?2, ?3, ?4)", params![m, p, b, T]);
    assert!(err(v("M1", A, blob(3))).contains("vector_dim_mismatch"));
    assert!(err(v("M1", B, blob(4))).contains("chunk_project_mismatch"));
    assert!(err(v("M2", A, blob(4))).contains("embedding_model_not_ready"));
    v("M1", A, blob(4)).unwrap();
    c.execute("DELETE FROM chunk WHERE id = 'CD1'", []).unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM chunk_vector", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn p7_00_share_only_to_other_project() {
    let (_d, s) = setup();
    let c = s.conn();
    item(c, "K1", A, "note", "user", "preference").unwrap();
    assert!(err(c.execute("INSERT INTO knowledge_share (item_id, to_project_id, shared_at) VALUES ('K1', ?1, ?2)", [A, T])).contains("share_same_project"));
    c.execute("INSERT INTO knowledge_share (item_id, to_project_id, shared_at) VALUES ('K1', ?1, ?2)", [B, T]).unwrap();
}

#[test]
fn p7_00_lessons_need_repeatability_and_approval() {
    let (_d, s) = setup();
    let c = s.conn();
    item(c, "L1", A, "lesson", "model", "hypothesis").unwrap();
    assert!(err(c.execute("INSERT INTO lesson_review (item_id, stage) VALUES ('L1', 'approved')", [])).contains("lesson_stage_skip"));
    c.execute("INSERT INTO lesson_review (item_id, stage, incident_refs_json) VALUES ('L1', 'proposed', '[\"item:I1\"]')", []).unwrap();
    // la voce non si pubblica senza revisione approvata
    assert!(err(c.execute("UPDATE knowledge_item SET state = 'published' WHERE id = 'L1'", [])).contains("lesson_not_approved"));
    c.execute("UPDATE lesson_review SET stage = 'repeatability_check' WHERE item_id = 'L1'", []).unwrap();
    // un solo incidente e nessuna conferma: non passa
    assert!(err(c.execute("UPDATE lesson_review SET stage = 'under_review' WHERE item_id = 'L1'", [])).contains("lesson_not_repeatable"));
    c.execute("UPDATE lesson_review SET single_case_confirmed = 1 WHERE item_id = 'L1'", []).unwrap();
    c.execute("UPDATE lesson_review SET stage = 'under_review' WHERE item_id = 'L1'", []).unwrap();
    // salto e approvatore diverso da user
    assert!(err(c.execute("UPDATE lesson_review SET stage = 'published' WHERE item_id = 'L1'", [])).contains("lesson_stage_skip"));
    assert!(c.execute("UPDATE lesson_review SET stage = 'approved', approved_by = 'plutonio', approved_at = ?1 WHERE item_id = 'L1'", [T]).is_err());
    assert!(c.execute("UPDATE lesson_review SET stage = 'approved' WHERE item_id = 'L1'", []).is_err(), "approvata senza approvatore");
    c.execute("UPDATE lesson_review SET stage = 'approved', approved_by = 'user', approved_at = ?1 WHERE item_id = 'L1'", [T]).unwrap();
    c.execute("UPDATE knowledge_item SET state = 'approved' WHERE id = 'L1'", []).unwrap();
    c.execute("UPDATE lesson_review SET stage = 'published' WHERE item_id = 'L1'", []).unwrap();
    c.execute("UPDATE knowledge_item SET state = 'published' WHERE id = 'L1'", []).unwrap();
    // una lezione non nasce già pubblicata
    assert!(c.execute("INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, state, created_at) VALUES ('L2', ?1, 'lesson', 'x', 'hypothesis', 'published', ?2)", [A, T]).is_err());
}

#[test]
fn p7_00_question_requires_consent() {
    let (_d, s) = setup();
    let c = s.conn();
    let q = || c.execute("INSERT INTO brain_question (id, project_id, question, chunk_refs_json, state, created_at) VALUES ('Q1', ?1, 'domanda', '[]', 'running', ?2)", [A, T]);
    assert!(err(q()).contains("project_consent_required"));
    c.execute("INSERT INTO project_consent (project_id, granted_at) VALUES (?1, ?2)", [A, T]).unwrap();
    q().unwrap();
}

#[test]
fn p7_00_links_mark_inferences() {
    let (_d, s) = setup();
    let c = s.conn();
    let l = |origin: &str, conf: Option<f64>, method: Option<&str>| c.execute(
        "INSERT INTO knowledge_link (id, project_id, type, from_ref, to_ref, origin, confidence, method, created_at) VALUES (?1, ?2, 'resolves', 'item:L', 'item:I', ?3, ?4, ?5, ?6)",
        params![format!("{origin}{conf:?}"), A, origin, conf, method, T]);
    assert!(l("inferred", None, None).is_err());
    l("inferred", Some(0.6), Some("model")).unwrap();
}
