//! Tappa 7.3: P7-10 (fonti automatiche) e P7-12 (grafo).
use plutonio_brain::{docs, graph, search, sources};
use plutonio_core::store::Store;
use rusqlite::params;

const T: &str = "2026-12-07T21:00:00Z";
const A: &str = "01JG7PRJA00000000000000000";
const B: &str = "01JG7PRJB00000000000000000";
const H: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn setup() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for (id, n) in [(A, "A"), (B, "B")] {
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, ?2, ?3)", [id, n, T]).unwrap();
    }
    (dir, store)
}

fn component(s: &Store, id: &str, name: &str) {
    s.conn().execute("INSERT INTO component (id, slug, name, component_type, portability, origin_kind, created_at) VALUES (?1, ?1, ?2, 'skill', 'cross_agent', 'imported', ?3)", [id, name, T]).unwrap();
    s.conn().execute("INSERT INTO component_version (id, component_id, content_hash, has_executable_surface, record_json, created_at) VALUES (?1, ?2, ?3, 0, '{}', ?4)", params![format!("V{id}"), id, H, T]).unwrap();
}

fn run(s: &Store, id: &str, project: &str, state: &str, request: &str, result: Option<&str>, error: Option<&str>) {
    let plan = serde_json::json!({"request": request}).to_string();
    s.conn().execute("INSERT INTO task_plan (id, project_id, plan_json, plan_hash, writes, estimated_cost_usd, needs_confirmation, created_at, expires_at) VALUES (?1, ?2, ?3, ?4, 0, 0.1, 0, ?5, ?5)",
        params![format!("P{id}"), project, plan, H, T]).unwrap();
    s.conn().execute("INSERT INTO task_run (id, plan_id, project_id, state, result_json, error_json, created_at, finished_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, format!("P{id}"), project, state, result, error, T]).unwrap();
}

#[test]
fn p7_10_automatic_sources_with_provenance() {
    let (_d, mut s) = setup();
    component(&s, "CMP1", "analisi-progetto");
    let result = serde_json::json!({"outcome": "verified", "summary": {"done": ["Analizzato il sito"], "used_components": ["analisi-progetto"], "permissions": ["lettura"], "not_verified": [], "remaining": []},
        "second_brain_proposals": [{"text": "Il sito usa solo HTML statico", "status": "proposed"}]}).to_string();
    run(&s, "R1", A, "succeeded", "analizza il sito", Some(&result), None);
    run(&s, "R2", A, "failed", "riscrivi la home", None, Some(r#"{"message":"il controllore ha detto non verificato"}"#));
    s.conn().execute("INSERT INTO task_step (run_id, step_id, mode, tools_json, state, error) VALUES ('R2', 's1', 'read', '[\"Read\"]', 'blocked_by_guard', 'strumento Bash fuori piano')", []).unwrap();
    s.conn().execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at) VALUES ('AP1', 'component_version', 'VCMP1', ?1, 'approved', 'user', ?2)", [H, T]).unwrap();

    let r = sources::sync_automatic(&mut s).unwrap();
    assert_eq!((r.task_results, r.incidents, r.decisions, r.proposals), (2, 2, 1, 1), "{r:?}");
    // idempotente
    assert_eq!(sources::sync_automatic(&mut s).unwrap(), sources::SyncReport::default());

    let c = s.conn();
    let row = |origin_ref: &str| -> (String, String, String, String, String) {
        c.query_row("SELECT project_id, kind, epistemic_status, state, origin FROM knowledge_item WHERE origin_ref = ?1", [origin_ref], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).unwrap()
    };
    assert_eq!(row("task_run:R1"), (A.into(), "task_result".into(), "verified_fact".into(), "published".into(), "plutonio".into()));
    assert_eq!(row("incident:task_run:R2").1, "incident");
    assert_eq!(row("incident:task_step:R2:s1").1, "incident");
    // la decisione su un componente va nell'area Generale, non nel progetto A
    let d = row("approval:AP1");
    assert_eq!((d.0.as_str(), d.1.as_str(), d.2.as_str()), (sources::GENERAL_PROJECT_ID, "decision", "approved_decision"));
    // la proposta resta proposta, ipotesi del modello
    let p = row("proposal:R1:0");
    assert_eq!((p.2.as_str(), p.3.as_str(), p.4.as_str()), ("hypothesis", "proposed", "model"));
    // cercabili, ognuna nel suo progetto
    assert!(search::search_words(c, A, "controllore", 10).unwrap().iter().any(|h| h.kind == "incident"));
    assert!(search::search_words(c, B, "controllore", 10).unwrap().is_empty());
    assert!(search::search_words(c, A, "analisi-progetto", 10).unwrap().iter().all(|h| h.kind != "decision"));
    assert!(!search::search_words(c, sources::GENERAL_PROJECT_ID, "analisi-progetto", 10).unwrap().is_empty());
    // collegamenti certi
    let item: String = c.query_row("SELECT id FROM knowledge_item WHERE origin_ref = 'task_run:R1'", [], |r| r.get(0)).unwrap();
    let l = graph::neighbors(c, A, &format!("item:{item}"), 1).unwrap();
    assert!(l.iter().any(|x| x.ty == "records" && x.to == "task_run:R1" && x.origin == "extracted"));
}

#[test]
fn p7_12_graph_links_mentions_and_verification() {
    let (_d, mut s) = setup();
    component(&s, "CMP1", "analisi-progetto");
    component(&s, "CMP2", "seo");
    let a = docs::add_document(&mut s, A, "note.md", "Usiamo analisi-progetto ogni settimana. La parola analisi-progetto-bis no.\nIl seo-tool non conta.".as_bytes()).unwrap();
    let c = s.conn();
    let l = graph::neighbors(c, A, &format!("item:{}", a.item_id), 1).unwrap();
    let mentions: Vec<&str> = l.iter().filter(|x| x.ty == "mentions").map(|x| x.to.as_str()).collect();
    assert_eq!(mentions, vec!["component:CMP1"], "nome esatto come parola intera; «seo» (3 lettere) escluso");
    // collegamento dedotto: segnato, confermabile e rifiutabile
    let b = docs::add_document(&mut s, A, "lezione.md", b"Prima di installare fare il backup.").unwrap();
    sources::link(s.conn(), A, "relates_to", &format!("item:{}", b.item_id), &format!("item:{}", a.item_id), "inferred", Some(0.6), Some("model")).unwrap();
    let l = graph::neighbors(s.conn(), A, &format!("item:{}", b.item_id), 2).unwrap();
    assert!(l.iter().any(|x| x.depth == 2 && x.to == "component:CMP1"), "a due passi");
    let inferred = l.iter().find(|x| x.origin == "inferred").unwrap().clone();
    assert_eq!((inferred.confidence, inferred.verification_state.as_str()), (Some(0.6), "unverified"));
    // altro progetto: niente
    assert!(graph::neighbors(s.conn(), B, &format!("item:{}", b.item_id), 2).unwrap().is_empty());
    assert!(graph::set_verification(&s, B, &inferred.id, true).is_err());
    graph::set_verification(&s, A, &inferred.id, false).unwrap();
    assert!(graph::neighbors(s.conn(), A, &format!("item:{}", b.item_id), 2).unwrap().iter().all(|x| x.id != inferred.id), "rifiutato: sparisce");
}
