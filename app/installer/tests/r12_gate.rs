//! Plutonio 1.2.0 (specs/release-1.2-blueprint.md §4, D-58): T-62 per l'installatore. Una voce della base senza
//! commit intero, con licenza sconosciuta o che arriva con una versione successiva non si installa nemmeno a mano.
mod common;

use common::*;
use plutonio_core::consent;
use plutonio_core::ipc::App;
use plutonio_installer::{prepare, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};
use std::path::Path;

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";
const SHA: &str = "1111111111111111111111111111111111111111";

fn import(app: &mut App, dir: &Path, github: &str) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": dir.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
    app.store()
        .conn()
        .execute("UPDATE source_repository SET url = ?1 WHERE url NOT LIKE 'https://github.com/%' AND id = (SELECT source_repository_id FROM component ORDER BY rowid DESC LIMIT 1)", [github])
        .unwrap();
}

fn audit_all(app: &mut App) {
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
}

fn version_of(app: &mut App, name: &str, kind: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name && i["component_type"] == kind).unwrap_or_else(|| panic!("manca {kind} {name}: {r:#}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

fn expect(app: &App, id: &str, url: &str, commit: &str, extra: Value) {
    let mut entry = json!({"id": id, "source": {"url": url, "commit": commit}});
    for (k, v) in extra.as_object().cloned().unwrap_or_default() {
        entry[k] = v;
    }
    app.store()
        .conn()
        .execute("INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'ecosystem', ?2, '2026-12-12T00:00:00Z')", rusqlite::params![id, entry.to_string()])
        .unwrap();
}

fn plugin_json(name: &str) -> String {
    format!("{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"description\": \"Plugin {name}\", \"author\": {{\"name\": \"Autore di prova\"}}}}\n")
}


#[test]
fn t62_installer_refuses_unpinned_or_later_entries() {
    let (data, repo, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(repo.path(), &[("LICENSE", MIT), ("plugins/alfa/.claude-plugin/plugin.json", &plugin_json("alfa")), ("plugins/alfa/skills/uno/SKILL.md", "---\nname: uno\ndescription: Uno\n---\nUno.\n")]);
    let mut app = App::open(data.path()).unwrap();
    import(&mut app, repo.path(), "https://github.com/prova/gate");
    audit_all(&mut app);
    let alfa = version_of(&mut app, "alfa", "plugin");
    let comps = json!([{"kind": "plugin", "name": "alfa", "path": "plugins/alfa"}]);
    expect(&app, "prova/gate", "https://github.com/prova/gate", "abc1234", json!({"components": comps, "install_mode": "claude_plugin", "license": "MIT"}));
    let cli = fake(profile.path());
    let e = env(&cli, profile.path());
    let try_install = |app: &mut App| prepare(app.store_mut(), &e, Request::InstallComponent { version_id: &alfa, scope: Scope::User, project_id: None }).unwrap_err();
    let err = try_install(&mut app);
    assert_eq!(err.details["adapter_code"], "S08_NOT_PINNED", "{err}: {}", err.details);
    assert!(err.message.contains("S-08"), "{err}");
    // Licenza sconosciuta con commit intero: stesso rifiuto.
    let set = |app: &App, path: &str, v: &str| app.store().conn().execute(&format!("UPDATE expected_component SET entry_json = json_set(entry_json, '{path}', ?1) WHERE id = 'prova/gate'"), [v]).unwrap();
    set(&app, "$.source.commit", SHA);
    set(&app, "$.license", "unknown");
    assert_eq!(try_install(&mut app).details["adapter_code"], "S08_NOT_PINNED");
    // Tutto fissato ma `rollout` successivo: rifiuto con il suo motivo; l'approvazione automatica non parte.
    set(&app, "$.license", "MIT");
    set(&app, "$.rollout", "9.0.0");
    let err = try_install(&mut app);
    assert_eq!(err.details["adapter_code"], "ROLLOUT_LATER", "{err}");
    assert!(err.message.contains("9.0.0"));
    consent::grant(app.store_mut()).unwrap();
    let r = consent::auto_approve(app.store_mut(), &alfa).unwrap();
    assert_eq!((r["approved"].clone(), r["reason"].clone()), (json!(false), json!("rollout")), "{r:#}");
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action = 'install.refused' AND (details LIKE '%S08_NOT_PINNED%' OR details LIKE '%ROLLOUT_LATER%')"), 3);
}
