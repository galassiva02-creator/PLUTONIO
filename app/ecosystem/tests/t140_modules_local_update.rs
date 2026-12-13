//! T-140 (1.8.2): quando un modulo si aggiorna, anche le copie installate in un progetto (ambito local) passano
//! alla versione nuova: `claude plugin update --scope user` le lascia indietro (su NZXT 1.6.1 contro 1.6.2).
//! Con il Claude Code vero in un profilo separato; non usa l'abbonamento (nessun modello).
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_ecosystem::modules;
use plutonio_installer::{modules_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

const PLUGIN: &str = "plutonio-mod-design-web";

fn local_version(claude: &Path, profile: &Path) -> Option<String> {
    let out = std::process::Command::new(claude).args(["plugin", "list", "--json"]).env("CLAUDE_CONFIG_DIR", profile).output().unwrap();
    let list: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    list.as_array()?.iter().find(|p| p["id"] == format!("{PLUGIN}@plutonio-local") && p["scope"] == "local").and_then(|p| p["version"].as_str().map(str::to_string))
}

fn copy_dir(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let d = to.join(e.file_name());
        if e.path().is_dir() {
            std::fs::create_dir_all(&d).unwrap();
            copy_dir(&e.path(), &d);
        } else {
            std::fs::copy(e.path(), d).unwrap();
        }
    }
}

#[test]
fn t140_copie_nei_progetti_aggiornate() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-140 con Claude Code vero non eseguita");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("lavoro");
    let project = t.path().join("progetto");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let profile = t.path().join("profilo");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(profile.join("settings.json"), "{}").unwrap();
    let env = Env { cli: Some(&cc), target: CliTarget { config_dir: Some(profile.clone()), cwd: None }, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };

    let g = modules::generate(app.store(), "design-web").unwrap();
    let src = modules::plugin_dir(app.store().data_dir(), "design-web");
    let r = modules_plugin::deploy(app.store(), &env, &src, PLUGIN).unwrap();
    assert_eq!(r["state"], "installed", "{r}");
    // Una copia installata nel progetto, come facevano le versioni di prima.
    let out = std::process::Command::new(&claude).args(["plugin", "install", &format!("{PLUGIN}@plutonio-local"), "--scope", "local"]).env("CLAUDE_CONFIG_DIR", &profile).current_dir(&project).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(local_version(&claude, &profile).as_deref(), Some(g.version.as_str()));
    assert!(modules_plugin::stale_local(&env, PLUGIN, &g.version).unwrap().is_empty(), "alla stessa versione non è vecchia");

    // Versione nuova del modulo (stessi file, numero più alto).
    let newer = t.path().join("nuovo").join(PLUGIN);
    std::fs::create_dir_all(&newer).unwrap();
    copy_dir(&src, &newer);
    let mf = newer.join(".claude-plugin/plugin.json");
    let mut m: Value = serde_json::from_str(&std::fs::read_to_string(&mf).unwrap()).unwrap();
    let v2 = format!("{}9", g.version);
    m["version"] = Value::from(v2.clone());
    std::fs::write(&mf, serde_json::to_string_pretty(&m).unwrap()).unwrap();
    let r = modules_plugin::deploy(app.store(), &env, &newer, PLUGIN).unwrap();
    eprintln!("T-140 deploy: {r}");
    assert_eq!(r["state"], "installed", "{r}");
    assert_eq!(modules_plugin::installed(&env, PLUGIN).unwrap().map(|(v, _)| v), Some(v2.clone()));
    assert_eq!(r["local_updated"].as_array().map(Vec::len), Some(1), "la copia nel progetto è stata aggiornata: {r}");
    assert_eq!(local_version(&claude, &profile).as_deref(), Some(v2.as_str()), "copia nel progetto alla versione nuova");
    assert!(modules_plugin::stale_local(&env, PLUGIN, &v2).unwrap().is_empty());
}
