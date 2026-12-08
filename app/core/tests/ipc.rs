//! Prove del punto d'ingresso unico: ogni comando del contratto, più i rifiuti.
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use serde_json::{json, Value};

fn open() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path()).unwrap();
    (dir, app)
}

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args })).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn fail(app: &mut App, request: Value) -> ErrorCode {
    app.handle(&request).expect_err("deve fallire").code
}

/// Tutti i comandi dello schema hanno un'implementazione, e nessuno in più.
#[test]
fn every_command_in_the_contract_is_implemented() {
    let schema: Value = serde_json::from_str(include_str!("../../../architecture/schemas/ipc-request.schema.json")).unwrap();
    let commands: Vec<String> = schema["oneOf"].as_array().unwrap().iter()
        .map(|c| c["properties"]["command"]["const"].as_str().unwrap().to_string()).collect();
    assert_eq!(commands.len(), 156);
    // I comandi del Builder (Fase 4), dell'installatore (Fase 5), dei compiti (Fase 6) e del Second Brain (Fase 7) stanno in crate propri, sopra il core.
    let of = |prefix: &str| commands.iter().filter(|c| c.starts_with(prefix)).collect::<Vec<_>>();
    // Fase 8: altri programmi, raccolte e automazioni stanno in plutonio-ecosystem.
    // Fase 9: primo avvio, piano dei componenti previsti e regola D-40, nello stesso crate.
    const ECO: [&str; 8] = ["runtime_", "skill_", "collection_", "automation_", "setup_", "consent_", "align_", "ecosystem_"];
    let (builder, install, task, brain) = (of("builder_"), of("install_"), of("task_"), of("brain_"));
    let eco: Vec<&String> = commands.iter().filter(|c| ECO.iter().any(|p| c.starts_with(p))).collect();
    let core: Vec<&String> = commands.iter().filter(|c| !c.starts_with("builder_") && !c.starts_with("install_") && !c.starts_with("task_") && !c.starts_with("brain_") && !ECO.iter().any(|p| c.starts_with(p))).collect();
    assert_eq!((core.len(), builder.len(), install.len(), task.len(), brain.len(), eco.len()), (39, 15, 23, 16, 24, 39));
    for (source, list) in [
        (include_str!("../src/ipc.rs"), &core),
        (include_str!("../../builder/src/host.rs"), &builder),
        (include_str!("../../installer/src/host.rs"), &install),
        (include_str!("../../orchestrator/src/host.rs"), &task),
        (include_str!("../../brain/src/host.rs"), &brain),
        (include_str!("../../ecosystem/src/lib.rs"), &eco),
    ] {
        for c in list.iter() {
            assert!(source.contains(&format!("\"{c}\" =>")), "comando senza implementazione: {c}");
        }
        // Nell'installatore ci sono anche i `match` sulle azioni: si contano solo i rami dei comandi.
        let implemented = if list.first().is_some_and(|c| ECO.iter().any(|p| c.starts_with(p))) {
            source.lines().filter(|l| ECO.iter().any(|p| l.trim_start().starts_with(&format!("\"{p}"))) && l.contains("\" =>")).count()
        } else if let Some(p) = list.first().and_then(|c| ["install_", "task_", "brain_"].into_iter().find(|p| c.starts_with(p))) {
            source.lines().filter(|l| l.trim_start().starts_with(&format!("\"{p}")) && l.contains("\" =>")).count()
        } else {
            source.matches("\" =>").count()
        };
        assert_eq!(implemented, list.len(), "comandi implementati ma non nel contratto");
    }
}

#[test]
fn full_session_through_the_single_entry_point() {
    let (dir, mut app) = open();
    let status = call(&mut app, "app_status", json!({}));
    assert_eq!((status["schema_version"].as_i64(), status["components"].as_i64()), (Some(9), Some(0)));

    let report = call(&mut app, "catalog_load_fixtures", json!({}));
    assert_eq!(report["accepted"], 30);
    let found = call(&mut app, "catalog_search", json!({ "text": "revisione", "filters": { "component_type": ["skill"] }, "limit": 10 }));
    assert!(found["total"].as_i64().unwrap() >= 1);
    let id = found["items"][0]["id"].as_str().unwrap().to_string();
    let detail = call(&mut app, "component_get", json!({ "id": id }));
    assert_eq!(detail["record"]["id"], json!(id));
    assert!(detail["record"]["version"]["description"]["origin"].is_string(), "ogni dato porta la sua origine");

    let one = include_str!("../fixtures/catalog-30.json");
    let again = call(&mut app, "catalog_load_json", json!({ "file_name": "stesso.json", "text": one }));
    assert_eq!((again["accepted"].as_i64(), again["unchanged"].as_i64()), (Some(0), Some(30)));

    let project = call(&mut app, "project_create", json!({ "name": "Sito", "autonomy_profile": "balanced" }));
    let pid = project["id"].as_str().unwrap().to_string();
    let updated = call(&mut app, "project_update", json!({ "id": pid, "name": "Sito nuovo", "autonomy_profile": null }));
    assert_eq!((updated["name"].as_str(), updated["autonomy_profile"].is_null()), (Some("Sito nuovo"), true));
    assert_eq!(call(&mut app, "project_list", json!({})).as_array().unwrap().len(), 1);

    assert_eq!(call(&mut app, "settings_get", json!({}))["default_autonomy_profile"], "controlled_autonomy");
    assert_eq!(call(&mut app, "settings_set", json!({ "key": "default_autonomy_profile", "value": "balanced" }))["default_autonomy_profile"], "balanced");

    let backup = call(&mut app, "backup_create", json!({}));
    let bid = backup["id"].as_str().unwrap().to_string();
    assert_eq!(call(&mut app, "backup_list", json!({})).as_array().unwrap().len(), 1);
    assert!(backup.get("path").is_none(), "il percorso interno non esce dal core");

    call(&mut app, "component_archive", json!({ "id": id }));
    call(&mut app, "project_archive", json!({ "id": pid }));
    assert_eq!(call(&mut app, "app_status", json!({}))["components"], 29);

    // Ripristino: prima il piano, poi la decisione dell'utente, poi l'azione.
    let preview = call(&mut app, "approval_request", json!({ "subject_type": "backup", "subject_id": bid }));
    let approval = call(&mut app, "approval_decide", json!({
        "subject_type": "backup", "subject_id": bid, "plan_hash": preview["plan_hash"], "decision": "approved" }));
    call(&mut app, "backup_restore", json!({ "id": bid, "approval_id": approval["id"] }));
    let status = call(&mut app, "app_status", json!({}));
    assert_eq!((status["components"].as_i64(), status["projects"].as_i64()), (Some(30), Some(1)));
    assert!(status["warnings"].as_array().unwrap().is_empty());

    let audit = call(&mut app, "audit_list", json!({ "limit": 5 }));
    assert_eq!(audit["items"][0]["action"], "backup.restore");
    assert!(audit["total"].as_i64().unwrap() > 10);
    let denied = call(&mut app, "audit_list", json!({ "outcome": "denied" }));
    assert_eq!(denied["items"].as_array().unwrap().len(), 0);
    assert_eq!(call(&mut app, "audit_verify", json!({}))["intact"], true);

    // Le risposte non contengono mai percorsi del disco oltre alla cartella dei dati dichiarata nello stato.
    let everything = format!("{audit}{backup}{project}{detail}");
    assert!(!everything.contains(&dir.path().display().to_string()));
}

#[test]
fn requests_outside_the_contract_are_refused_before_reaching_the_code() {
    let (dir, mut app) = open();
    for request in [
        json!({ "command": "run_program", "args": { "program": "cmd" } }),
        json!({ "command": "app_status" }),
        json!({ "command": "app_status", "args": {}, "extra": 1 }),
        json!({ "command": "catalog_search", "args": { "filters": { "min_stars": 1000 } } }),
        json!({ "command": "catalog_load_json", "args": { "path": "C:\\Windows\\win.ini" } }),
        json!({ "command": "backup_restore", "args": { "id": "x.db" } }),
        json!({ "command": "project_create", "args": { "name": "A", "autonomy_profile": "totale" } }),
        json!({ "command": "settings_set", "args": { "key": "data_dir", "value": "C:\\" } }),
        json!({ "command": "audit_list", "args": { "limit": 100000 } }),
        json!("app_status"),
        json!(null),
    ] {
        assert_eq!(fail(&mut app, request.clone()), ErrorCode::ValidationFailed, "{request}");
    }
    assert_eq!(fail(&mut app, json!({ "command": "component_get", "args": { "id": "01JEK3Z8Q0R5T7V9X1B3D5F7H9" } })), ErrorCode::NotFound);
    assert_eq!(fail(&mut app, json!({ "command": "backup_restore", "args": { "id": "x.db", "approval_id": "01JEK3Z8Q0R5T7V9X1B3D5F7H9" } })), ErrorCode::NotFound);

    // Gli errori finiscono nel log tecnico; nessun dato è stato scritto.
    let log = std::fs::read_to_string(dir.path().join("logs").join("plutonio.log")).unwrap();
    assert!(log.contains("run_program") && log.contains("WARN"));
    assert_eq!(app.handle(&json!({ "command": "app_status", "args": {} })).unwrap()["audit_events"], 1);

    // Un errore serializzato rispetta lo schema degli errori.
    let err = app.handle(&json!({ "command": "run_program", "args": {} })).unwrap_err();
    let schema: Value = serde_json::from_str(include_str!("../../../architecture/schemas/ipc-error.schema.json")).unwrap();
    assert!(jsonschema::validator_for(&schema).unwrap().is_valid(&serde_json::to_value(&err).unwrap()));
}
