//! T-41 (tappa 9.10, D-39, D-40 caso B): ciò che c'era già in Claude Code. Profilo separato con un plugin, una skill e
//! un connettore messi a mano; Plutonio li trova, li verifica in sola lettura, propone; senza sì non toglie nulla; col sì
//! toglie con copia; «Rimetti com'era» riporta tutto come prima; fuori dall'ambito utente non tocca nulla.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::{Below, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};
use std::path::Path;

type H = EcoHost<BrainHost<TaskHost>>;

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

fn claude_in(claude: &Path, profile: &Path, cwd: &Path, args: &[&str]) -> (i32, String) {
    let o = std::process::Command::new(claude).args(args).env("CLAUDE_CONFIG_DIR", profile).current_dir(cwd).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn write(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}

fn cfg(profile: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(profile.join(".claude.json")).unwrap()).unwrap()
}

#[test]
fn t41_existing_components_found_checked_removed_and_restored() {
    let Some(claude) = plutonio_model::find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: prova non eseguita");
        return;
    };
    let (data, profile, mk, wd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = profile.path();
    // Messi «a mano», fuori da Plutonio.
    write(&mk.path().join(".claude-plugin/marketplace.json"), r#"{"name":"mano","owner":{"name":"x"},"plugins":[{"name":"foo","source":"./plugins/foo","description":"prova"}]}"#);
    write(&mk.path().join("plugins/foo/.claude-plugin/plugin.json"), r#"{"name":"foo","version":"1.2.0","description":"prova","author":{"name":"x"}}"#);
    write(&mk.path().join("plugins/foo/skills/ciao/SKILL.md"), "---\nname: ciao\ndescription: Saluta\n---\nSaluta in italiano.\n");
    write(&mk.path().join("plugins/foo/LICENSE"), "MIT License\n\nCopyright (c) 2026 x\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n");
    let mkp = mk.path().to_string_lossy().to_string();
    assert_eq!(claude_in(&claude, p, wd.path(), &["plugin", "marketplace", "add", &mkp]).0, 0);
    let (code, out) = claude_in(&claude, p, wd.path(), &["plugin", "install", "foo@mano", "--scope", "user"]);
    assert_eq!(code, 0, "{out}");
    write(&p.join("skills/manuale/SKILL.md"), "---\nname: manuale\ndescription: Skill messa a mano\n---\nRispondi in breve.\n");
    let (code, out) = claude_in(&claude, p, wd.path(), &["mcp", "add", "--transport", "http", "--scope", "user", "servizio-mano", "https://example.com/mcp", "-H", "X-Chiave: prova"]);
    assert_eq!(code, 0, "{out}");
    let conn_before = cfg(p)["mcpServers"]["servizio-mano"].clone();
    assert!(conn_before.is_object());

    let app = App::open(data.path()).unwrap();
    let engine = plutonio_builder::host::Engine::claude(claude.clone(), data.path());
    let mut install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, Some(engine)));
    install.profile_override = Some(p.to_path_buf());
    let brain = BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing);
    let mut h: H = EcoHost::new(brain, None);

    // Controllo: trovati e verificati in sola lettura.
    let mut s = send(&mut h, "setup_existing_check", json!({})).unwrap();
    for _ in 0..3000 {
        if s["done"] == true {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        s = send(&mut h, "setup_existing_tick", json!({})).unwrap();
    }
    assert_eq!(s["done"], true, "{s:#}");
    let items = s["items"].as_array().unwrap().clone();
    let by = |kind: &str| items.iter().find(|i| i["kind"] == kind).cloned().unwrap_or_else(|| panic!("manca {kind}: {s:#}"));
    let (plugin, skill, conn) = (by("plugin"), by("skill"), by("connector"));
    assert_eq!(items.len(), 3, "{s:#}");
    assert_eq!(plugin["name"], "foo@mano");
    assert_eq!(skill["name"], "manuale");
    assert_eq!(conn["name"], "servizio-mano");
    for it in [&plugin, &skill] {
        assert!(it["version_id"].is_string(), "{it:#}");
        assert!(matches!(it["verdict"].as_str(), Some("ok" | "warning" | "blocked")), "{it:#}");
        assert_eq!(it["scope"], "user");
    }
    assert_eq!(conn["verdict"], "not_verifiable");
    assert_eq!(conn["location"], "https://example.com/mcp");
    // Solo lettura: nulla approvato, nulla installato da Plutonio.
    let store = h.inner().store();
    let approved: i64 = store.conn().query_row("SELECT count(*) FROM component_version WHERE state IN ('approved','restricted')", [], |r| r.get(0)).unwrap();
    assert_eq!(approved, 0);

    // Senza sì nulla cambia.
    let settings_before = std::fs::read(p.join("settings.json")).unwrap();
    for it in [&plugin, &skill, &conn] {
        let e = send(&mut h, "install_existing_remove", json!({"id": it["id"], "confirmed": false})).unwrap_err();
        assert_eq!(e.code, ErrorCode::ApprovalRequired);
    }
    assert_eq!(std::fs::read(p.join("settings.json")).unwrap(), settings_before);
    assert!(p.join("skills/manuale/SKILL.md").is_file());

    // Col sì: tolti, con copia; Claude Code risponde ancora.
    let pv = send(&mut h, "install_existing_preview", json!({"id": conn["id"]})).unwrap();
    assert_eq!(pv["allowed"], true);
    assert!(pv["consequence"].as_str().unwrap().contains("copia"));
    for it in [&plugin, &skill, &conn] {
        let r = send(&mut h, "install_existing_remove", json!({"id": it["id"], "confirmed": true})).unwrap();
        assert_eq!(r["removed"], true, "{r:#}");
        assert_eq!(r["claude_ok"], true);
        assert!(Path::new(r["backup"].as_str().unwrap()).join("settings.json").is_file());
    }
    let (_, list) = claude_in(&claude, p, wd.path(), &["plugin", "list", "--json"]);
    assert!(!list.contains("foo@mano"), "{list}");
    assert!(!p.join("skills/manuale").exists());
    assert!(cfg(p)["mcpServers"].get("servizio-mano").is_none());
    // Il nuovo controllo non le rimette e le mostra come tolte.
    let l = send(&mut h, "install_existing_scan", json!({})).unwrap();
    assert!(l["items"].as_array().unwrap().iter().all(|i| i["state"] == "removed"), "{l:#}");

    // «Rimetti com'era».
    for it in [&plugin, &skill, &conn] {
        let r = send(&mut h, "install_existing_restore", json!({"id": it["id"]})).unwrap();
        assert_eq!(r["restored"], true, "{r:#}");
    }
    let (_, list) = claude_in(&claude, p, wd.path(), &["plugin", "list", "--json"]);
    assert!(list.contains("foo@mano"), "{list}");
    assert!(p.join("skills/manuale/SKILL.md").is_file());
    assert_eq!(cfg(p)["mcpServers"]["servizio-mano"], conn_before);
    let l = send(&mut h, "install_existing_list", json!({})).unwrap();
    assert!(l["items"].as_array().unwrap().iter().all(|i| i["state"] == "restored" && i["present"] == true), "{l:#}");

    // Fuori dall'ambito utente (organizzazione, progetto): solo da vedere.
    h.inner()
        .store()
        .conn()
        .execute("INSERT INTO existing_component (id, kind, name, scope, present, proposal, first_seen, last_seen) VALUES ('plugin:org@ditta:managed', 'plugin', 'org@ditta', 'managed', 1, 'view_only', 'x', 'x')", [])
        .unwrap();
    assert_eq!(send(&mut h, "install_existing_preview", json!({"id": "plugin:org@ditta:managed"})).unwrap()["allowed"], false);
    let e = send(&mut h, "install_existing_remove", json!({"id": "plugin:org@ditta:managed", "confirmed": true})).unwrap_err();
    assert_eq!(e.code, ErrorCode::IoDenied);

    // Registro.
    let n: i64 = h.inner().store().conn().query_row("SELECT count(*) FROM audit_event WHERE action IN ('existing.removed','existing.restored') AND outcome = 'ok'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 6);
}
