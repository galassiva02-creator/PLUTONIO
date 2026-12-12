//! T-79 (HK-05 per `plutonio`, blueprint 1.4.0 §7): il plugin generato passa `claude plugin validate --strict` e si
//! installa in un profilo separato con il Claude Code vero; Claude Code vede l'orchestratore e i sei agenti.
//! Non usa l'abbonamento (i comandi `claude plugin` non chiamano il modello).
use plutonio_core::ipc::App;
use plutonio_ecosystem::bridge;
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider, PluginCli, PluginCommand, Scope};
use serde_json::Value;
use std::collections::BTreeSet;
use std::time::Duration;

#[test]
fn t79_generated_plugin_validates_and_installs_with_real_claude_code() {
    let Some(exe) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-79 con Claude Code vero non eseguita");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("lavoro");
    std::fs::create_dir_all(&work).unwrap();
    let cc = ClaudeCodeProvider::new(exe, work);
    let app = App::open(&t.path().join("dati")).unwrap();
    let present: BTreeSet<String> = ["mattpocock-skills:tdd".to_string()].into_iter().collect();
    let g = bridge::generate(app.store(), &present, Some("Scrivi il minimo codice che funziona.\n\nLicenza di Ponytail:\n\n```\nMIT License\n```")).unwrap();
    let plugin = plutonio_core::consent::bridge_dir(app.store().data_dir());

    let profile = t.path().join("profilo");
    std::fs::create_dir_all(&profile).unwrap();
    let target = CliTarget { config_dir: Some(profile.clone()), cwd: None };
    let run = |cmd: PluginCommand| {
        let o = cc.plugin_at(&cmd, &target, Duration::from_secs(120)).unwrap();
        assert_eq!(o.code, Some(0), "{cmd:?}: {} {}", o.stdout, o.stderr);
        o.stdout
    };
    run(PluginCommand::Validate(plugin.clone()));

    // Elenco locale con il solo plugin generato (come fa Plutonio con `plutonio-local`).
    let mk = t.path().join("elenco");
    std::fs::create_dir_all(mk.join(".claude-plugin")).unwrap();
    let copy = mk.join("plugins/plutonio");
    copy_dir(&plugin, &copy);
    std::fs::write(mk.join(".claude-plugin/marketplace.json"), r#"{"name":"prova-plutonio","owner":{"name":"Plutonio"},"plugins":[{"name":"plutonio","source":"./plugins/plutonio","description":"prova"}]}"#).unwrap();
    run(PluginCommand::MarketplaceAddUser(mk.clone()));
    run(PluginCommand::InstallScoped { plugin: "plutonio".into(), marketplace: "prova-plutonio".into(), scope: Scope::User });
    let list: Value = serde_json::from_str(run(PluginCommand::List).trim()).unwrap();
    let me = list.as_array().unwrap().iter().find(|p| p["id"] == "plutonio@prova-plutonio").expect("plutonio installato");
    assert_eq!(me["enabled"], true);
    assert_eq!(me["version"].as_str(), Some(g.version.as_str()));
    let details = run(PluginCommand::Details { plugin: "plutonio".into(), marketplace: "prova-plutonio".into() });
    for name in ["orchestratore", "pianificatore", "revisore", "sviluppatore", "frontend", "ricercatore", "debugger"] {
        assert!(details.contains(name), "manca {name} nei dettagli:\n{details}");
    }
    assert!(!details.contains("controllore"), "{details}");
    for none in ["Hooks (0)", "MCP servers (0)", "LSP servers (0)"] {
        assert!(details.contains(none), "{none}:\n{details}");
    }
    eprintln!("T-79:\n{details}");
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &dest);
        } else {
            std::fs::copy(&p, &dest).unwrap();
        }
    }
}
