//! T-103 e T-104 (blueprint `specs/release-1.6.1-blueprint.md` §4, D-63): un plugin altrui già installato e il
//! connettore del modulo, accesi solo in un progetto registrato, con il Claude Code vero in un profilo separato.
//! Non usa l'abbonamento (nessun modello) e non avvia il connettore (si guarda solo la configurazione).
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_installer::{modules_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const ID: &str = "security-guidance@altro-autore";

fn enabled_in(claude: &Path, profile: &Path, cwd: &Path) -> Option<bool> {
    let out = std::process::Command::new(claude).args(["plugin", "list", "--json"]).env("CLAUDE_CONFIG_DIR", profile).current_dir(cwd).output().unwrap();
    let list: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    list.as_array()?.iter().filter(|p| p["id"] == ID).map(|p| p["enabled"] == true).reduce(|a, b| a || b)
}

fn sh(claude: &Path, profile: &Path, args: &[&str]) {
    let out = std::process::Command::new(claude).args(args).env("CLAUDE_CONFIG_DIR", profile).output().unwrap();
    assert!(out.status.success(), "{args:?}: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

#[test]
fn t103_t104_solo_nel_progetto() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-103/T-104 con Claude Code vero non eseguite");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let (work, project, outside, profile) = (t.path().join("lavoro"), t.path().join("progetto"), t.path().join("fuori"), t.path().join("profilo"));
    for d in [&work, &project, &outside, &profile] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(profile.join("settings.json"), "{}").unwrap();
    // Un plugin «di un altro autore» con lo stesso nome di security-guidance, installato e spento in ambito utente.
    let mk = t.path().join("altro-autore");
    std::fs::create_dir_all(mk.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(mk.join("plugins/security-guidance/.claude-plugin")).unwrap();
    std::fs::create_dir_all(mk.join("plugins/security-guidance/skills/avvisi")).unwrap();
    std::fs::write(mk.join(".claude-plugin/marketplace.json"), r#"{"name":"altro-autore","owner":{"name":"Prova"},"plugins":[{"name":"security-guidance","source":"./plugins/security-guidance","description":"Prova"}]}"#).unwrap();
    std::fs::write(mk.join("plugins/security-guidance/.claude-plugin/plugin.json"), r#"{"name":"security-guidance","version":"1.0.0","description":"Prova"}"#).unwrap();
    std::fs::write(mk.join("plugins/security-guidance/skills/avvisi/SKILL.md"), "---\nname: avvisi\ndescription: Prova.\n---\n\nTesto.\n").unwrap();
    sh(&claude, &profile, &["plugin", "marketplace", "add", mk.to_str().unwrap(), "--scope", "user"]);
    sh(&claude, &profile, &["plugin", "install", ID, "--scope", "user"]);
    sh(&claude, &profile, &["plugin", "disable", ID, "--scope", "user"]);

    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let env = Env { cli: Some(&cc), target: CliTarget { config_dir: Some(profile.clone()), cwd: None }, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    assert_eq!(modules_plugin::foreign_installed(&env, "security-guidance").unwrap(), Some(("altro-autore".into(), false)));

    // T-103: cartella non registrata, nome non nominato, plugin non installato: rifiutati.
    assert!(modules_plugin::set_foreign_enabled(app.store(), &env, "security-guidance", true, Some(&project)).is_err());
    app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Prova', ?1, '2026-12-13T00:00:00Z')", [project.to_string_lossy()]).unwrap();
    assert!(modules_plugin::set_foreign_enabled(app.store(), &env, "superpowers", true, Some(&project)).is_err());
    assert!(modules_plugin::set_foreign_enabled(app.store(), &env, "impeccable", true, Some(&project)).is_err(), "non installato: Plutonio non lo installa");
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    std::fs::write(project.join(".claude/settings.local.json"), "{\"permissions\":{\"allow\":[]}}").unwrap();
    modules_plugin::set_foreign_enabled(app.store(), &env, "security-guidance", true, Some(&project)).unwrap();
    assert_eq!(enabled_in(&claude, &profile, &project), Some(true), "acceso nel progetto");
    assert_eq!(enabled_in(&claude, &profile, &outside), Some(false), "spento fuori");
    assert_eq!(modules_plugin::foreign_installed(&env, "security-guidance").unwrap(), Some(("altro-autore".into(), false)), "ambito utente invariato");
    assert_eq!(std::fs::read_dir(app.store().data_dir().join("install-backups/modules-projects")).unwrap().count(), 1, "copia prima di cambiare");
    modules_plugin::set_foreign_enabled(app.store(), &env, "security-guidance", false, Some(&project)).unwrap();
    assert_eq!(enabled_in(&claude, &profile, &project), Some(false));
    // Un plugin nominato installato da Plutonio stesso (elenco plutonio-local, come security-guidance sul PC): ammesso.
    let pl = t.path().join("plutonio-local");
    std::fs::create_dir_all(pl.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(pl.join("plugins/impeccable/.claude-plugin")).unwrap();
    std::fs::create_dir_all(pl.join("plugins/impeccable/skills/rifinitura")).unwrap();
    std::fs::write(pl.join(".claude-plugin/marketplace.json"), r#"{"name":"plutonio-local","owner":{"name":"Prova"},"plugins":[{"name":"impeccable","source":"./plugins/impeccable","description":"Prova"}]}"#).unwrap();
    std::fs::write(pl.join("plugins/impeccable/.claude-plugin/plugin.json"), r#"{"name":"impeccable","version":"1.0.0","description":"Prova"}"#).unwrap();
    std::fs::write(pl.join("plugins/impeccable/skills/rifinitura/SKILL.md"), "---\nname: rifinitura\ndescription: Prova.\n---\n\nTesto.\n").unwrap();
    sh(&claude, &profile, &["plugin", "marketplace", "add", pl.to_str().unwrap(), "--scope", "user"]);
    sh(&claude, &profile, &["plugin", "install", "impeccable@plutonio-local", "--scope", "user"]);
    sh(&claude, &profile, &["plugin", "disable", "impeccable@plutonio-local", "--scope", "user"]);
    modules_plugin::set_foreign_enabled(app.store(), &env, "impeccable", true, Some(&project)).unwrap();
    modules_plugin::set_foreign_enabled(app.store(), &env, "impeccable", false, Some(&project)).unwrap();

    // T-104: il connettore del modulo c'è nel progetto e non fuori; poi si toglie.
    let cj = |p: &Path| -> Value {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(profile.join(".claude.json")).unwrap_or_default()).unwrap_or(Value::Null);
        // Su Windows Claude Code scrive la cartella con le barre in avanti: si confrontano i percorsi normalizzati.
        let want = p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
        v["projects"].as_object().into_iter().flatten().find(|(k, _)| k.replace('\\', "/").trim_end_matches('/').to_lowercase() == want).map(|(_, x)| x["mcpServers"]["playwright"].clone()).unwrap_or(Value::Null)
    };
    assert!(modules_plugin::set_connector_local(app.store(), &env, "altro", true, &project).is_err(), "solo i connettori dei moduli");
    assert!(modules_plugin::set_connector_local(app.store(), &env, "playwright", true, &outside).is_err(), "solo progetti registrati");
    let r = modules_plugin::set_connector_local(app.store(), &env, "playwright", true, &project).unwrap();
    eprintln!("T-104 add: {r}");
    let server = cj(&project);
    assert!(server.is_object(), "connettore nel progetto");
    let args = server["args"].to_string();
    assert!(args.contains("@playwright/mcp@0.0.87") && args.contains("--isolated"), "{server}");
    assert!(cj(&outside).is_null(), "nessun connettore fuori");
    let user: Value = serde_json::from_str(&std::fs::read_to_string(profile.join(".claude.json")).unwrap()).unwrap();
    assert!(user["mcpServers"]["playwright"].is_null(), "nessun connettore in ambito utente");
    // Ancora una volta: nessun errore.
    assert!(modules_plugin::set_connector_local(app.store(), &env, "playwright", true, &project).is_ok());
    modules_plugin::set_connector_local(app.store(), &env, "playwright", false, &project).unwrap();
    assert!(cj(&project).is_null(), "tolto");
    assert!(std::fs::read_dir(app.store().data_dir().join("install-backups/modules-connectors")).unwrap().count() >= 2, "copia di .claude.json prima di ogni cambio");
}
