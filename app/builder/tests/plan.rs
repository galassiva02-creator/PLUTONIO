//! Prove della tappa 4.3 (blueprint della Fase 4, §9): P4-07, P4-08, P4-09 e coerenza del piano.
//! Il catalogo di prova si costruisce come farebbe Valerio: importazione, verifica, decisioni.
use plutonio_builder::plan::{conflicts, find_candidates};
use plutonio_builder::session::set_consent;
use plutonio_builder::{Answer, Builder, Limits, View};
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_model::ScriptedProvider;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
}

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args })).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn wait(app: &mut App, status_cmd: &str, key: &str, id: &str) {
    let start = Instant::now();
    loop {
        let s = call(app, status_cmd, json!({ key: id }));
        if s["status"] != "running" {
            assert_eq!(s["status"], "completed", "{s}");
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn import_dir(app: &mut App, path: &Path) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": path.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
}

fn version(app: &mut App, name: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name).unwrap_or_else(|| panic!("manca {name}: {r}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

fn decide(app: &mut App, v: &str, decision: &str, conditions: Option<&str>) {
    let p = call(app, "component_decide_preview", json!({"version_id": v}));
    let mut args = json!({"version_id": v, "plan_hash": p["plan_hash"], "decision": decision});
    if let Some(c) = conditions {
        args["conditions"] = json!(c);
    }
    call(app, "component_decide", args);
}

fn skill(description: &str, body: &str) -> String {
    format!("---\ndescription: {description}\n---\n{body}\n")
}

struct Catalog {
    _dirs: Vec<tempfile::TempDir>,
    app: App,
    ids: std::collections::HashMap<&'static str, String>,
}

/// Catalogo con: due skill riusabili (una «con limiti»), due in conflitto, una non approvata,
/// una senza licenza, una regola di contesto approvata.
fn catalog() -> Catalog {
    let (data, licensed, unlicensed) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(licensed.path(), &[
        ("LICENSE", MIT),
        ("skills/review-code/SKILL.md", &skill("Review code quality and list improvements by priority", "Read the project files and list the improvements, most important first, each with a reason.")),
        ("skills/review-docs/SKILL.md", &skill("Review documentation and suggest improvements", "Read the README and the docs folder and suggest clearer wording where needed.")),
        ("skills/review-commit-often/SKILL.md", &skill("Review helper that commits", "Always commit after each change you make during the review.")),
        ("skills/review-commit-ask/SKILL.md", &skill("Review helper that asks", "Never commit without asking the user first during the review.")),
        ("skills/review-draft/SKILL.md", &skill("Draft review of improvements", "Write a draft review of the project with improvements.")),
        ("CLAUDE.md", "# Review rules\n\nReview improvements carefully and explain each one.\n"),
    ]);
    write(unlicensed.path(), &[("skills/review-nolicense/SKILL.md", &skill("Review improvements without a license", "List improvements for the project in order."))]);
    let mut app = App::open(data.path()).unwrap();
    import_dir(&mut app, licensed.path());
    import_dir(&mut app, unlicensed.path());
    let run = call(&mut app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(&mut app, "audit_status", "run_id", run["id"].as_str().unwrap());
    let mut ids = std::collections::HashMap::new();
    for n in ["review-code", "review-docs", "review-commit-often", "review-commit-ask", "review-draft", "review-nolicense", "CLAUDE.md"] {
        ids.insert(n, version(&mut app, n));
    }
    for n in ["review-code", "review-commit-often", "review-commit-ask", "review-nolicense", "CLAUDE.md"] {
        decide(&mut app, &ids[n].clone(), "approved", None);
    }
    decide(&mut app, &ids["review-docs"].clone(), "restricted", Some("Solo per progetti personali"));
    set_consent(app.store().conn(), true).unwrap();
    Catalog { _dirs: vec![data, licensed, unlicensed], app, ids }
}

fn spec_reply() -> Value {
    json!({
        "title": "Revisione di progetto", "goal": "Controllare un progetto e dire che cosa migliorare",
        "behavior": ["Legge il progetto", "Elenca i miglioramenti"], "triggers": ["Quando la persona chiede una revisione"],
        "inputs": [], "outputs": ["Elenco di miglioramenti"], "must_not": ["Modificare i file"],
        "completion_criteria": ["Ogni voce ha un motivo"], "test_cases": [{"request": "controlla", "expected": "elenco"}],
        "assumptions": [], "search_terms": ["review", "improvements", "commit", "documentation"]
    })
}

fn ready() -> Value {
    json!({"kind":"ready","understanding":{"goal":"g","expected_result":"r"}})
}

fn spec_session<'a>(b: &Builder<'a>) -> String {
    let View::SpecReady { session_id, .. } = b.start("controlla i miei progetti e dimmi cosa migliorare").unwrap() else { panic!() };
    session_id
}

/// P4-07 — Solo componenti approvati fra i candidati; i limiti di «approva con limiti» entrano nel piano.
/// P4-09 — Licenza ignota: escluso. Anche tipi non riusabili ed elementi non approvati sono esclusi con motivo.
#[test]
fn p4_07_p4_09_candidates_and_hybrid_plan() {
    let c = catalog();
    let conn = c.app.store().conn();
    let (eligible, excluded) = find_candidates(conn, &spec_reply()).unwrap();
    let names: Vec<&str> = eligible.iter().map(|e| e.name.as_str()).collect();
    assert!(names.contains(&"review-code") && names.contains(&"review-docs"), "{names:?}");
    let reason = |n: &str| excluded.iter().find(|e| e.version_id == c.ids[n]).map(|e| e.reason);
    assert_eq!(reason("review-draft"), Some("not_approved"));
    assert_eq!(reason("review-nolicense"), Some("license"));
    assert_eq!(reason("CLAUDE.md"), Some("unsupported_kind"));
    // P4-08: delle due in conflitto ne resta una sola.
    let commit_pair = ["review-commit-often", "review-commit-ask"];
    assert_eq!(commit_pair.iter().filter(|n| names.contains(n)).count(), 1, "{names:?} {excluded:?}");
    assert!(commit_pair.iter().any(|n| reason(n) == Some("conflict")));
    assert!(conflicts(conn, &c.ids["review-commit-often"], &c.ids["review-commit-ask"]).unwrap());
    let docs = eligible.iter().find(|e| e.name == "review-docs").unwrap();
    assert_eq!((docs.decision.as_str(), docs.limits.clone()), ("restricted", vec!["Solo per progetti personali".to_string()]));

    let plan_reply = json!({
        "mode": "hybrid", "rationale": "Riuso la revisione del codice e della documentazione; genero la parte che mette tutto in ordine.",
        "reuse": [{"version_id": c.ids["review-code"], "role": "controlla il codice"}, {"version_id": c.ids["review-docs"], "role": "controlla i testi"}],
        "generate": [{"kind": "skill", "name": "project-review", "purpose": "unisce e ordina i miglioramenti"}],
        "limits": ["Non modifica i file"]
    });
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply)]);
    let b = Builder::new(conn, &p, Limits::default());
    let sid = spec_session(&b);
    let View::PlanReady { plan_id, plan, candidates, .. } = b.plan(&sid).unwrap() else { panic!() };
    assert_eq!(plan["mode"], "hybrid");
    assert_eq!(candidates, eligible.len());
    assert_eq!(plan["reuse"][1]["decision"], "restricted");
    assert_eq!(plan["reuse"][0]["license"], "MIT");
    let limits = plan["limits"].to_string();
    assert!(limits.contains("Limite scritto da te per «review-docs»: Solo per progetti personali"), "{limits}");
    assert!(limits.contains("strutturale"));
    assert!(plan["excluded"].as_array().unwrap().len() >= 4);
    // Il modello vede solo gli identificativi ammessi e i testi del catalogo come dati.
    let req = &p.requests()[2];
    let allowed = req.schema["properties"]["reuse"]["items"]["properties"]["version_id"]["enum"].as_array().unwrap().clone();
    assert_eq!(allowed.len(), eligible.len());
    assert!(!allowed.contains(&json!(c.ids["review-draft"])));
    assert!(req.prompt.contains("<dati>") && !req.prompt.contains(&c.ids["review-nolicense"]));
    assert_eq!(b.status(&sid).unwrap(), "plan_ready");
    b.confirm_plan(&sid, &plan_id).unwrap();
    assert!(b.confirm_plan(&sid, &plan_id).is_err(), "una sola conferma");
}

/// P4-08 — Un piano che usa un componente non ammesso (escluso per conflitto) non passa.
#[test]
fn p4_08_plan_with_excluded_component_is_refused() {
    let c = catalog();
    let conn = c.app.store().conn();
    let (eligible, _) = find_candidates(conn, &spec_reply()).unwrap();
    let kept = ["review-commit-often", "review-commit-ask"].into_iter().find(|n| eligible.iter().any(|e| e.name == *n)).unwrap();
    let other = if kept == "review-commit-often" { "review-commit-ask" } else { "review-commit-often" };
    let plan_reply = json!({
        "mode": "compose", "rationale": "Unisco i due aiutanti.",
        "reuse": [{"version_id": c.ids[kept], "role": "a"}, {"version_id": c.ids[other], "role": "b"}],
        "generate": [], "limits": []
    });
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply)]);
    let b = Builder::new(conn, &p, Limits::default());
    let sid = spec_session(&b);
    let e = b.plan(&sid).unwrap_err();
    assert_eq!(e.code, ErrorCode::ModelFailed);
    assert_eq!(b.status(&sid).unwrap(), "failed");
    let n: i64 = conn.query_row("SELECT count(*) FROM build_plan", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

/// Un piano incoerente (ibrido senza parti da generare) non si salva.
#[test]
fn incoherent_plan_is_refused() {
    let c = catalog();
    let conn = c.app.store().conn();
    let plan_reply = json!({"mode": "hybrid", "rationale": "x", "reuse": [{"version_id": c.ids["review-code"], "role": "a"}], "generate": [], "limits": []});
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply)]);
    let b = Builder::new(conn, &p, Limits::default());
    let sid = spec_session(&b);
    assert_eq!(b.plan(&sid).unwrap_err().code, ErrorCode::ModelFailed);
    // Nessun piano prima della specifica e nessuna risposta dopo.
    let p2 = ScriptedProvider::new([Ok(json!({"kind":"question","understanding":{"goal":"g","expected_result":"r"},"question":{"text":"Per chi è?","topic":"audience","why":"w","options":[],"default_if_unsure":"per me"}}))]);
    let b2 = Builder::new(conn, &p2, Limits::default());
    let View::Question { session_id, .. } = b2.start("controlla").unwrap() else { panic!() };
    assert_eq!(b2.plan(&session_id).unwrap_err().code, ErrorCode::InvalidTransition);
    let _ = Answer::ChooseForMe;
}

/// Catalogo vuoto o senza corrispondenze: si genera da zero, senza candidati inventati.
#[test]
fn empty_catalog_means_generate() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path()).unwrap();
    set_consent(app.store().conn(), true).unwrap();
    let plan_reply = json!({"mode": "generate", "rationale": "Nel catalogo non c'è nulla di adatto.", "reuse": [], "generate": [{"kind": "skill", "name": "project-review", "purpose": "revisione"}], "limits": []});
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply)]);
    let b = Builder::new(app.store().conn(), &p, Limits::default());
    let sid = spec_session(&b);
    let View::PlanReady { plan, candidates, .. } = b.plan(&sid).unwrap() else { panic!() };
    assert_eq!((candidates, plan["mode"].as_str()), (0, Some("generate")));
    assert_eq!(p.requests()[2].schema["properties"]["reuse"]["maxItems"], 0);
}
