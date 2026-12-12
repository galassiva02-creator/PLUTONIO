//! T-96 (blueprint 1.6.0 §4, FR-060): il plugin di modulo si installa spento in ambito utente e si accende
//! per un solo progetto con `claude plugin enable --scope local` dalla cartella del progetto: acceso dentro,
//! spento fuori, copia di `settings.local.json` prima di cambiarlo, solo cartelle di progetti registrati.
//! T-97: accendere un modulo non cambia il plugin `plutonio` né gli hook dello Standard.
//! Con il Claude Code vero in un profilo separato; non usa l'abbonamento (nessun modello).
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_ecosystem::modules;
use plutonio_installer::{modules_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const ID: &str = "plutonio-mod-design-web@plutonio-local";

fn enabled_in(claude: &Path, profile: &Path, cwd: &Path) -> Option<bool> {
    let out = std::process::Command::new(claude).args(["plugin", "list", "--json"]).env("CLAUDE_CONFIG_DIR", profile).current_dir(cwd).output().unwrap();
    let list: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    list.as_array()?.iter().filter(|p| p["id"] == ID).map(|p| p["enabled"] == true).reduce(|a, b| a || b)
}

#[test]
fn t96_acceso_solo_nel_progetto() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-96 con Claude Code vero non eseguita");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("lavoro");
    let project = t.path().join("progetto");
    let outside = t.path().join("fuori");
    for d in [&work, &project, &outside] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    std::fs::write(project.join(".claude/settings.local.json"), "{\"permissions\":{\"allow\":[]}}").unwrap();
    std::fs::write(project.join(".gitignore"), "target/\n").unwrap();
    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let profile = t.path().join("profilo");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(profile.join("settings.json"), "{}").unwrap();

    let g = modules::generate(app.store(), "design-web").unwrap();
    let target = CliTarget { config_dir: Some(profile.clone()), cwd: None };
    let env = Env { cli: Some(&cc), target, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    let src = modules::plugin_dir(app.store().data_dir(), "design-web");
    let r = modules_plugin::deploy(app.store(), &env, &src, "plutonio-mod-design-web").unwrap();
    eprintln!("T-96 deploy: {r}");
    assert_eq!(modules_plugin::installed(&env, "plutonio-mod-design-web").unwrap(), Some((g.version.clone(), false)), "installato spento in ambito utente");

    // Una cartella che non è un progetto di Plutonio: rifiutata.
    assert!(modules_plugin::set_enabled(app.store(), &env, "plutonio-mod-design-web", true, Some(&project)).is_err());
    app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Prova', ?1, '2026-12-12T00:00:00Z')", [project.to_string_lossy()]).unwrap();
    let r = modules_plugin::set_enabled(app.store(), &env, "plutonio-mod-design-web", true, Some(&project)).unwrap();
    eprintln!("T-96 enable local: {r}");
    assert_eq!(enabled_in(&claude, &profile, &project), Some(true), "acceso nel progetto");
    assert_eq!(enabled_in(&claude, &profile, &outside), Some(false), "spento fuori");
    let local: Value = serde_json::from_str(&std::fs::read_to_string(project.join(".claude/settings.local.json")).unwrap()).unwrap();
    assert_eq!(local["enabledPlugins"][ID], true);
    assert!(local["permissions"]["allow"].is_array(), "il resto del file resta");
    assert_eq!(std::fs::read_to_string(project.join(".gitignore")).unwrap(), "target/\n", ".gitignore non toccato");
    let backups = app.store().data_dir().join("install-backups/modules-projects");
    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 1, "copia prima di cambiare");
    // Ancora una volta: nessun errore.
    assert!(modules_plugin::set_enabled(app.store(), &env, "plutonio-mod-design-web", true, Some(&project)).is_ok());
    // Spegnere nel progetto.
    modules_plugin::set_enabled(app.store(), &env, "plutonio-mod-design-web", false, Some(&project)).unwrap();
    assert_eq!(enabled_in(&claude, &profile, &project), Some(false));
    // Nomi che non sono plugin di modulo: rifiutati.
    assert!(modules_plugin::set_enabled(app.store(), &env, "plutonio", true, None).is_err());
    assert!(modules_plugin::set_enabled(app.store(), &env, "plutonio-mod-../x", true, None).is_err());
}

#[test]
fn t97_standard_invariato() {
    // Gli hook dello Standard non dipendono dai moduli: H1–H5 accesi, H6–H11 fuori dal plugin degli hook.
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    let exe = t.path().join("plutonio-hook.exe");
    std::fs::write(&exe, "").unwrap();
    let before = plutonio_ecosystem::hooks::generate(app.store(), &exe, None).unwrap();
    let hooks_json = |d: &Path| std::fs::read_to_string(plutonio_ecosystem::hooks::plugin_dir(d).join("hooks/hooks.json")).unwrap();
    let h0 = hooks_json(app.store().data_dir());
    modules::generate(app.store(), "design-web").unwrap();
    let after = plutonio_ecosystem::hooks::generate(app.store(), &exe, None).unwrap();
    assert_eq!(hooks_json(app.store().data_dir()), h0, "hooks.json uguale");
    assert_eq!(before.version, after.version);
    for id in ["Stop", "SubagentStart", "Notification", "PostToolUseFailure"] {
        assert!(!h0.contains(id), "{id} fuori finché spento");
    }
}
