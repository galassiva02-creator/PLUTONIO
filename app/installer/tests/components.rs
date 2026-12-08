//! Prove della tappa 5.4 (blueprint della Fase 5, §3 b e c): installare componenti importati e approvati.
mod common;

use common::*;
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_installer::{prepare, wrap_component, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};
use std::path::Path;

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

fn import(app: &mut App, dir: &Path) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": dir.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
}

fn version_of(app: &mut App, name: &str, kind: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name && i["component_type"] == kind).unwrap_or_else(|| panic!("manca {kind} {name}: {r:#}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

fn approve_version(app: &mut App, v: &str) {
    let p = call(app, "component_decide_preview", json!({"version_id": v}));
    call(app, "component_decide", json!({"version_id": v, "plan_hash": p["plan_hash"], "decision": "approved"}));
}

struct Cat {
    _dirs: Vec<tempfile::TempDir>,
    app: App,
    profile: std::path::PathBuf,
    skill: String,
    agent: String,
    plugin: String,
    hooks_plugin: String,
}

fn catalog() -> Cat {
    let (data, repo, plug, bad, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(repo.path(), &[
        ("LICENSE", MIT),
        ("skills/review-code/SKILL.md", "---\nname: review-code\ndescription: Review code quality and list improvements by priority\n---\nRead the project files and list the improvements, most important first, each with a reason.\n"),
        ("skills/review-code/checklist.md", "# Checklist\n\n- naming\n- tests\n"),
        ("agents/doc-checker.md", "---\nname: doc-checker\ndescription: Checks that the documentation matches the code\ntools: Read, Grep, Glob\n---\nCompare the documentation with the code and list the differences.\n"),
    ]);
    write(plug.path(), &[
        ("LICENSE", MIT),
        (".claude-plugin/plugin.json", "{\n  \"name\": \"note-ordinate\",\n  \"version\": \"1.2.0\",\n  \"description\": \"Tiene in ordine le note di un progetto\",\n  \"author\": { \"name\": \"Autore di prova\" }\n}\n"),
        ("README.md", "# Note ordinate\n\nUn plugin di prova con una skill e un comando.\n"),
        ("skills/riordina/SKILL.md", "---\nname: riordina\ndescription: Riordina le note del progetto per argomento\n---\nLeggi le note e proponi un ordine per argomento.\n"),
        ("commands/indice.md", "---\ndescription: Scrive un indice delle note\n---\nScrivi un indice delle note del progetto.\n"),
    ]);
    write(bad.path(), &[
        (".claude-plugin/plugin.json", "{\n  \"name\": \"con-hook\",\n  \"version\": \"1.0.0\",\n  \"description\": \"Plugin con un hook\",\n  \"author\": { \"name\": \"Autore di prova\" }\n}\n"),
        ("hooks/hooks.json", "{\"hooks\": {\"PostToolUse\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo fatto\"}]}]}}\n"),
        ("skills/saluta/SKILL.md", "---\nname: saluta\ndescription: Saluta chi scrive\n---\nSaluta.\n"),
    ]);
    let mut app = App::open(data.path()).unwrap();
    import(&mut app, repo.path());
    import(&mut app, plug.path());
    import(&mut app, bad.path());
    let skill = version_of(&mut app, "review-code", "skill");
    let agent = version_of(&mut app, "doc-checker", "agent");
    let plugin = version_of(&mut app, "note-ordinate", "plugin");
    let hooks_plugin = version_of(&mut app, "con-hook", "plugin");
    Cat { profile: profile.path().to_path_buf(), _dirs: vec![data, repo, plug, bad, profile], app, skill, agent, plugin, hooks_plugin }
}

fn files_of(app: &App, wrapped: &str) -> (String, String, String, Vec<String>) {
    let (kind, name, version, files): (String, String, String, String) = app
        .store()
        .conn()
        .query_row("SELECT kind, plugin_name, plugin_version, files_json FROM wrapped_package WHERE id = ?1", [wrapped], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap();
    let files: Vec<Value> = serde_json::from_str(&files).unwrap();
    (kind, name, version, files.iter().map(|f| f["path"].as_str().unwrap().to_string()).collect())
}

/// Preparazione dei pacchetti: solo componenti approvati; skill e agent impacchettati con licenza e
/// provenienza; plugin copiato com'è; plugin con hook rifiutato.
#[test]
fn wrap_imported_components() {
    let mut c = catalog();
    // Non approvato: nessun pacchetto.
    let e = wrap_component(c.app.store(), &c.skill).unwrap_err();
    assert_eq!(e.details["adapter_code"], "COMPONENT_NOT_APPROVED");
    assert_eq!(count(&c.app, "SELECT count(*) FROM wrapped_package"), 0);

    approve_version(&mut c.app, &c.skill.clone());
    let w = wrap_component(c.app.store(), &c.skill).unwrap();
    let (kind, name, version, files) = files_of(&c.app, &w);
    assert_eq!((kind.as_str(), name.as_str(), version.as_str()), ("wrapped_component", "plutonio-review-code", "0.1.0"));
    for f in [".claude-plugin/plugin.json", "README.md", "plutonio.json", "skills/review-code/SKILL.md", "skills/review-code/checklist.md", "licenses/review-code/LICENSE"] {
        assert!(files.iter().any(|x| x == f), "{f}: {files:?}");
    }
    // I file originali sono copiati byte per byte.
    let root = c.app.store().data_dir().join(format!("install-packages/{w}/plutonio-review-code"));
    assert!(std::fs::read_to_string(root.join("skills/review-code/SKILL.md")).unwrap().contains("most important first"));
    assert!(std::fs::read_to_string(root.join("README.md")).unwrap().contains("review-code"));
    // Preparato una volta sola.
    assert_eq!(wrap_component(c.app.store(), &c.skill).unwrap(), w);

    approve_version(&mut c.app, &c.agent.clone());
    let w = wrap_component(c.app.store(), &c.agent).unwrap();
    let (_, name, _, files) = files_of(&c.app, &w);
    assert_eq!(name, "plutonio-doc-checker");
    assert!(files.iter().any(|x| x == "agents/doc-checker.md"), "{files:?}");

    approve_version(&mut c.app, &c.plugin.clone());
    let w = wrap_component(c.app.store(), &c.plugin).unwrap();
    let (kind, name, version, mut files) = files_of(&c.app, &w);
    files.sort();
    assert_eq!((kind.as_str(), name.as_str(), version.as_str()), ("plugin_copy", "note-ordinate", "1.2.0"));
    assert_eq!(files, [".claude-plugin/plugin.json", "LICENSE", "README.md", "commands/indice.md", "skills/riordina/SKILL.md"]);

    // Plugin con un hook: anche se lo approvi, Plutonio non lo prepara (contiene parti che eseguono programmi).
    approve_version(&mut c.app, &c.hooks_plugin.clone());
    let state: String = c.app.store().conn().query_row("SELECT state FROM component_version WHERE id = ?1", [&c.hooks_plugin], |r| r.get(0)).unwrap();
    assert_eq!(state, "approved");
    let e = wrap_component(c.app.store(), &c.hooks_plugin).unwrap_err();
    assert_eq!(e.code, ErrorCode::DecisionBlocked);
    assert_eq!(e.details["adapter_code"], "UNSUPPORTED_COMPONENT_TYPE");
    assert!(e.message.contains("hooks/hooks.json"), "{}", e.message);
    assert_eq!(count(&c.app, "SELECT count(*) FROM wrapped_package"), 3);
    assert_eq!(count(&c.app, "SELECT count(*) FROM audit_event WHERE action = 'install.package_prepared'"), 3);
}

/// Con Claude Code vero, profilo separato: una skill importata e un plugin importato si installano,
/// si vedono in Claude Code e si rimuovono.
#[test]
fn install_imported_components_real_claude_code() {
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: prova con Claude Code vero non eseguita");
        return;
    };
    let mut c = catalog();
    approve_version(&mut c.app, &c.skill.clone());
    approve_version(&mut c.app, &c.plugin.clone());
    let profile = c.profile.clone();
    for (version, id, part) in [(c.skill.clone(), "plutonio-review-code@plutonio-local", "review-code"), (c.plugin.clone(), "note-ordinate@plutonio-local", "riordina")] {
        let e = env(&cc, &profile);
        let p = prepare(c.app.store_mut(), &e, Request::InstallComponent { version_id: &version, scope: Scope::User, project_id: None }).unwrap();
        check(PLAN, &p.plan);
        check(PREVIEW, &p.preview);
        assert_eq!(p.plan["target"]["kind"], "component_version");
        assert!(p.preview["adds"].to_string().contains(part), "{:#}", p.preview);
        approve(c.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
        let r = execute(c.app.store_mut(), &e, &p.installation_id).unwrap();
        assert_eq!(r["state"], "installed", "{id}: {r:#}");
        check(INSTALLATION, &get(c.app.store(), &p.installation_id).unwrap());
        assert_eq!(settings(&profile.join("settings.json")).unwrap()["enabledPlugins"][id], true);

        let p2 = prepare(c.app.store_mut(), &e, Request::Remove { current: &p.installation_id }).unwrap();
        approve(c.app.store_mut(), &p2.installation_id, p2.plan["plan_hash"].as_str().unwrap()).unwrap();
        let r = execute(c.app.store_mut(), &e, &p2.installation_id).unwrap();
        assert_eq!(r["state"], "removed", "{id}: {r:#}");
    }
    let mk = c.app.store().data_dir().join("claude-marketplace/plugins");
    assert!(std::fs::read_dir(&mk).map(|d| d.count() == 0).unwrap_or(true));
}
