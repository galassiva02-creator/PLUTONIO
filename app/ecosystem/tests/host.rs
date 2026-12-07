//! Tappa 8.6 (P8-13, parte del core): i comandi della Fase 8 passano dal controllo dello schema e arrivano
//! ai moduli giusti; le automazioni girano con i comandi esistenti.
#[path = "../../adapter-skills/tests/common/mod.rs"]
mod common;
use common::*;
use plutonio_adapter_skills::runtime::Env;
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::EcoHost;
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};
use std::sync::Arc;

type H = EcoHost<BrainHost<TaskHost>>;

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

#[test]
fn p8_13_core_commands() {
    let (cat, list) = catalog();
    let Cat { dirs: _dirs, app } = cat;
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join(".gemini/skills")).unwrap();
    let install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, None));
    let tasks = TaskHost::new(install, None);
    let brain = BrainHost::new(tasks, None, None, EmbedSource::TestHashing);
    let env = Env { home: home.path().to_path_buf(), path_var: Some(std::ffi::OsString::new()), codex_home: None };
    let mut h: H = EcoHost::new(brain, Some(env));
    let skill = v(&list, "conta-parole").to_string();

    // I comandi degli altri passano sotto.
    assert!(send(&mut h, "app_status", json!({})).is_ok());
    // Programmi: nessuno installato, cartella di Gemini trovata come sorgente.
    let r = send(&mut h, "runtime_list", json!({})).unwrap();
    assert!(r["runtimes"].as_array().unwrap().iter().all(|x| x["found"] == false));
    assert_eq!(r["skill_sources"][0]["target"], "gemini_own");
    // Schema: percorsi al posto dei nomi rifiutati prima di toccare qualcosa.
    let e = send(&mut h, "skill_plan", json!({"action": "install", "version_id": skill, "runtime": "gemini_cli", "target": "/tmp/x"})).unwrap_err();
    assert_eq!(e.code, ErrorCode::ValidationFailed);
    // Portabilità, esportazione, installazione con anteprima e conferma.
    assert_eq!(send(&mut h, "skill_check", json!({"version_id": skill})).unwrap()["verdict"], "cross_agent");
    let ex = send(&mut h, "skill_export", json!({"version_id": skill, "format": "gemini_extension"})).unwrap();
    assert!(ex.to_string().contains("gemini-extension.json"), "{ex}");
    let p = send(&mut h, "skill_plan", json!({"action": "install", "version_id": skill, "runtime": "gemini_cli", "target": "gemini_own"})).unwrap();
    let applied = send(&mut h, "skill_apply", json!({"plan_id": p["plan_id"], "plan_hash": p["plan_hash"], "confirmed": true})).unwrap();
    assert!(home.path().join(".gemini/skills/conta-parole/SKILL.md").is_file(), "{applied}");
    let inst = send(&mut h, "skill_installations", json!({})).unwrap();
    let iid = inst["installations"][0]["installation_id"].as_str().unwrap().to_string();
    assert_eq!(send(&mut h, "skill_installation_check", json!({"installation_id": iid})).unwrap()["status"], "ok");

    // Raccolte.
    assert_eq!(send(&mut h, "collection_key", json!({})).unwrap()["exists"], false);
    assert_eq!(send(&mut h, "collection_key_create", json!({"confirmed": false})).unwrap_err().code, ErrorCode::ValidationFailed, "solo con conferma");
    send(&mut h, "collection_key_create", json!({"confirmed": true})).unwrap();
    let c = send(&mut h, "collection_create", json!({"name": "prova", "version_ids": [skill], "confirmed": true})).unwrap();
    let back = send(&mut h, "collection_import", json!({"path": c["path"], "confirmed": true})).unwrap();
    assert_eq!(back["signature_state"], "signed_by_me");
    assert_eq!(send(&mut h, "collection_list", json!({})).unwrap()["collections"].as_array().unwrap().len(), 2);

    // Automazioni con un orologio finto: i controlli usano i comandi esistenti e non cambiano nulla.
    for kind in ["source_updates", "reaudit", "brain_reindex"] {
        send(&mut h, "automation_create", json!({"kind": kind, "label": format!("Controllo {kind}"), "every_minutes": 60})).unwrap();
    }
    let e = send(&mut h, "automation_create", json!({"kind": "recurring_task", "label": "x", "every_minutes": 60, "template_run_id": skill, "max_usd_per_run": 1, "max_usd_per_month": 2})).unwrap_err();
    assert_eq!(e.code, ErrorCode::NotFound, "il modello deve essere un compito");
    plutonio_ecosystem::Below::store(h.inner()).conn().execute("UPDATE automation SET next_due_at = '2026-12-08T10:00:00.000Z'", []).unwrap();
    let approvals: i64 = plutonio_ecosystem::Below::store(h.inner()).conn().query_row("SELECT count(*) FROM approval", [], |r| r.get(0)).unwrap();
    h.clock = Arc::new(|_| Ok("2026-12-08T10:02:00.000Z".to_string()));
    let t = send(&mut h, "automation_tick", json!({})).unwrap();
    let ran = t["ran"].as_array().unwrap();
    assert_eq!(ran.len(), 3, "{t}");
    assert!(ran.iter().all(|r| r["outcome"] == "ok"), "{t}");
    let src = ran.iter().find(|r| r["kind"] == "source_updates").unwrap();
    assert_eq!(src["summary"]["checked"], 0, "nessuna sorgente GitHub: nessuna richiesta");
    assert_eq!(ran.iter().find(|r| r["kind"] == "reaudit").unwrap()["summary"]["started"], false);
    assert_eq!(send(&mut h, "automation_tick", json!({})).unwrap()["ran"].as_array().unwrap().len(), 0);
    let after: i64 = plutonio_ecosystem::Below::store(h.inner()).conn().query_row("SELECT count(*) FROM approval", [], |r| r.get(0)).unwrap();
    assert_eq!(approvals, after);
    let l = send(&mut h, "automation_list", json!({})).unwrap();
    let id = l["automations"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(l["automations"][0]["status"]["last"]["outcome"], "ok");
    send(&mut h, "automation_update", json!({"automation_id": id, "changes": {"state": "paused"}})).unwrap();
    assert_eq!(send(&mut h, "automation_runs", json!({"automation_id": id})).unwrap()["runs"].as_array().unwrap().len(), 1);
    assert_eq!(send(&mut h, "automation_update", json!({"automation_id": id, "changes": {}})).unwrap_err().code, ErrorCode::ValidationFailed);
}
