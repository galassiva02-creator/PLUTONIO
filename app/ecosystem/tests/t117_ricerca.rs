//! T-117, T-118, T-120 (blueprint `specs/release-1.6.4-blueprint.md` §3, §6, D-66): modulo `Ricerca e Dati` con il solo
//! specialista, connettori remoti Exa e Firecrawl solo in un progetto registrato, voci della base mai con «Ripara».
//! Con il Claude Code vero (se c'è) `validate --strict` e i connettori in un profilo separato; nessun modello,
//! nessuna chiamata a Exa o Firecrawl (si guarda solo la configurazione).
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_ecosystem::modules;
use plutonio_installer::{modules_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider, PluginCommand};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

#[test]
fn t117_modulo_ricerca() {
    let m = modules::module("ricerca-dati").unwrap();
    assert_eq!(m["plugin"], "plutonio-mod-ricerca-dati");
    assert_eq!(m["release"], "1.6.4");
    assert!(m["kit"].is_null() && m["texts"].is_null());
    let r = modules::render(&m, &[], "1.6.4").unwrap();
    let paths: Vec<&str> = r.files.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(paths, vec![".claude-plugin/plugin.json", "agents/ricerca.md"]);
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("plutonio-mod-ricerca-dati");
    for (rel, text) in &r.files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    assert_eq!(modules::measured_listing(&dir), r.listing_chars, "peso dichiarato = misurato");
    assert!(modules_plugin::check_files(&dir, "plutonio-mod-ricerca-dati").is_ok());
    let a = std::fs::read_to_string(dir.join("agents/ricerca.md")).unwrap();
    assert!(a.contains("tools: Read, Glob, Grep, Write, WebFetch, WebSearch, mcp__exa__*, mcp__firecrawl__*\n") && !a.contains("skills:") && !a.contains("Bash"), "{a}");
    if let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) {
        let out = std::process::Command::new(&claude).args(["plugin", "validate", "--strict"]).arg(&dir).env("CLAUDE_CONFIG_DIR", t.path().join("profilo")).output().unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    // I connettori del modulo sono quelli nominati nell'installatore, con l'indirizzo fissato.
    let names: Vec<&str> = m["connectors"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["exa", "firecrawl"]);
    assert_eq!(modules_plugin::connector_url("exa"), Some("https://mcp.exa.ai/mcp"));
    assert_eq!(modules_plugin::connector_url("firecrawl"), Some("https://mcp.firecrawl.dev/v2/mcp"));
    assert!(modules_plugin::connector_url("playwright").is_none() && modules_plugin::connector_command("exa").is_none());
}

#[test]
fn t118_comando_remoto_locale() {
    let a: Vec<String> = PluginCommand::McpAddHttpLocal { name: "exa".into(), url: "https://mcp.exa.ai/mcp".into() }.args().unwrap().iter().map(|s| s.to_string_lossy().into_owned()).collect();
    assert_eq!(a, ["mcp", "add", "--transport", "http", "--scope", "local", "exa", "https://mcp.exa.ai/mcp"]);
    for (n, u) in [("exa", "http://mcp.exa.ai/mcp"), ("exa", "https://u:p@mcp.exa.ai/mcp"), ("Exa X", "https://mcp.exa.ai/mcp"), ("exa", "https://mcp.exa.ai/mcp?exaApiKey= x")] {
        assert!(PluginCommand::McpAddHttpLocal { name: n.into(), url: u.into() }.args().is_err(), "{n} {u}");
    }
}

#[test]
fn t120_voci_della_base() {
    let base: Value = serde_json::from_str(plutonio_ecosystem::space::BASE).unwrap();
    for (id, rollout) in [("exa-labs/exa-mcp-server", "1.6.4"), ("firecrawl/firecrawl-mcp-server", "1.6.4"), ("unclecode/crawl4ai", "1.6.0")] {
        let e = base["entries"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap();
        assert_eq!(e["rollout"], rollout, "{id}");
        assert_eq!(plutonio_core::consent::entry_gate(e, "1.6.4").map(|(c, _)| c), Some("module"), "{id}: mai con «Ripara»");
    }
    // Crawl4AI resta solo scheda: nessun modulo lo nomina (né programma né connettore).
    let all: Value = serde_json::from_str(modules::SEED).unwrap();
    assert!(!all.to_string().contains("unclecode/crawl4ai"), "Crawl4AI senza pulsante");
}

fn server(profile: &Path, p: &Path, name: &str) -> Value {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(profile.join(".claude.json")).unwrap_or_default()).unwrap_or(Value::Null);
    let want = p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    v["projects"].as_object().into_iter().flatten().find(|(k, _)| k.replace('\\', "/").trim_end_matches('/').to_lowercase() == want).map(|(_, x)| x["mcpServers"][name].clone()).unwrap_or(Value::Null)
}

#[test]
fn t118_connettori_remoti_solo_nel_progetto() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-118 con Claude Code vero non eseguita");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let (work, project, outside, profile) = (t.path().join("lavoro"), t.path().join("progetto"), t.path().join("fuori"), t.path().join("profilo"));
    for d in [&work, &project, &outside, &profile] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(profile.join("settings.json"), "{}").unwrap();
    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let env = Env { cli: Some(&cc), target: CliTarget { config_dir: Some(profile.clone()), cwd: None }, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    assert!(modules_plugin::set_connector_local(app.store(), &env, "exa", true, &project).is_err(), "solo progetti registrati");
    app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Prova', ?1, '2026-12-13T00:00:00Z')", [project.to_string_lossy()]).unwrap();
    assert!(modules_plugin::set_connector_local(app.store(), &env, "tavily", true, &project).is_err(), "solo i connettori nominati");
    for (name, url) in modules_plugin::MODULE_REMOTE_CONNECTORS {
        modules_plugin::set_connector_local(app.store(), &env, name, true, &project).unwrap();
        let s = server(&profile, &project, name);
        assert_eq!(s["url"], url, "{name}: indirizzo fissato nel progetto: {s}");
        assert!(s["headers"].is_null(), "{name}: nessuna intestazione né chiave");
        assert!(server(&profile, &outside, name).is_null(), "{name}: niente fuori");
        assert!(modules_plugin::set_connector_local(app.store(), &env, name, true, &project).is_ok(), "{name}: due volte non è un errore");
    }
    let user: Value = serde_json::from_str(&std::fs::read_to_string(profile.join(".claude.json")).unwrap()).unwrap();
    assert!(user["mcpServers"]["exa"].is_null() && user["mcpServers"]["firecrawl"].is_null(), "nessun connettore in ambito utente");
    for (name, _) in modules_plugin::MODULE_REMOTE_CONNECTORS {
        modules_plugin::set_connector_local(app.store(), &env, name, false, &project).unwrap();
        assert!(server(&profile, &project, name).is_null(), "{name}: tolto");
    }
    assert!(std::fs::read_dir(app.store().data_dir().join("install-backups/modules-connectors")).unwrap().count() >= 4, "copia di .claude.json prima di ogni cambio");
}
