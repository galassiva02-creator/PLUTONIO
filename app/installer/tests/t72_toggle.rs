//! 1.3.3 (blueprint 1.3.0 §4, D-59): T-72. Spegnere e riaccendere un plugin che non è di Plutonio, con Claude Code
//! vero in un profilo separato. Nelle impostazioni cambia solo `enabledPlugins`. Rifiuti: integrati, claude.ai,
//! `plutonio-local`, spegnimento senza conferma.
mod common;
use common::*;
use plutonio_core::ipc::App;
use plutonio_installer::toggle::{check, set_enabled};
use plutonio_model::{CliTarget, PluginCli, PluginCommand};
use serde_json::Value;
use std::time::Duration;

#[test]
fn t72_refusals() {
    assert!(check("cc-plugin-privacy@builtin").is_err());
    assert!(check("small-business@synced").unwrap_err().message.contains("claude.ai"));
    assert!(check("emil@plutonio-local").is_err());
    assert!(check("senza-elenco").is_err());
    assert!(check("a b@x").is_err());
    assert_eq!(check("ecc@ecc").unwrap(), ("ecc".to_string(), "ecc".to_string()));
}

fn enabled_flag(cli: &dyn PluginCli, target: &CliTarget, id: &str) -> Option<bool> {
    let out = cli.plugin_at(&PluginCommand::List, target, Duration::from_secs(60)).unwrap();
    let v: Value = serde_json::from_str(out.stdout.trim()).unwrap();
    v.as_array().unwrap().iter().find(|p| p["id"] == id).and_then(|p| p["enabled"].as_bool())
}

#[test]
fn t72_disable_enable_real_claude_code() {
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: T-72 con Claude Code vero non eseguita");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let profile = t.path().join("profilo");
    let mk = t.path().join("elenco-altro");
    std::fs::create_dir_all(&profile).unwrap();
    write(&mk, &[
        (".claude-plugin/marketplace.json", r#"{"name":"altro","owner":{"name":"prova"},"plugins":[{"name":"pesante","source":"./plugins/pesante","description":"prova"}]}"#),
        ("plugins/pesante/.claude-plugin/plugin.json", r#"{"name":"pesante","version":"1.0.0","description":"prova","author":{"name":"prova"}}"#),
        ("plugins/pesante/skills/uno/SKILL.md", "---\nname: uno\ndescription: una skill di prova\n---\ncorpo\n"),
    ]);
    let target = CliTarget { config_dir: Some(profile.clone()), cwd: None };
    let ok = |cmd: PluginCommand| {
        let o = cc.plugin_at(&cmd, &target, Duration::from_secs(120)).unwrap();
        assert_eq!(o.code, Some(0), "{cmd:?}: {} {}", o.stdout, o.stderr);
    };
    ok(PluginCommand::MarketplaceAddUser(mk.clone()));
    ok(PluginCommand::InstallScoped { plugin: "pesante".into(), marketplace: "altro".into(), scope: plutonio_model::Scope::User });
    assert_eq!(enabled_flag(&cc, &target, "pesante@altro"), Some(true));
    let before = settings(&profile.join("settings.json")).unwrap();

    let app = App::open(&t.path().join("dati")).unwrap();
    // Senza conferma non si spegne.
    assert!(set_enabled(app.store(), &cc, &target, "pesante@altro", false, false).is_err());
    let r = set_enabled(app.store(), &cc, &target, "pesante@altro", false, true).unwrap();
    assert_eq!(r["enabled"], false);
    assert_eq!(enabled_flag(&cc, &target, "pesante@altro"), Some(false));
    let off = settings(&profile.join("settings.json")).unwrap();
    // Cambia solo `enabledPlugins`.
    let strip = |v: &Value| {
        let mut v = v.clone();
        v.as_object_mut().unwrap().remove("enabledPlugins");
        v
    };
    assert_eq!(strip(&before), strip(&off), "prima {before:#}\ndopo {off:#}");
    assert_eq!(off["enabledPlugins"]["pesante@altro"], false);

    let r = set_enabled(app.store(), &cc, &target, "pesante@altro", true, false).unwrap();
    assert_eq!(r["enabled"], true);
    assert_eq!(enabled_flag(&cc, &target, "pesante@altro"), Some(true));
    // Registro attività: una riga per lo spegnimento e una per la riaccensione.
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action IN ('plugin.disabled','plugin.enabled') AND outcome = 'ok'"), 2);
}
