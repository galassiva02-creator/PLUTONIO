//! 1.4.5 (blueprint 1.4.0 §6): T-80. Correzioni nate dal PC il 2026-12-12: plugin `@plutonio-local` senza
//! installazione in Plutonio (orfani) spegnibili e togliibili; ambito dedotto dalla cartella quando Claude Code non
//! lo dice (caso ECC). Claude Code finto: risponde solo a `plugin list`.
use plutonio_adapter_claude::environment::ConfigDir;
use plutonio_core::ipc::App;
use plutonio_installer::existing;
use plutonio_installer::toggle::{check, check_in, has_installation};
use plutonio_model::{CliOutput, CliTarget, ModelError, PluginCli, PluginCommand};
use std::path::Path;
use std::time::Duration;

struct ListOnly(String);
impl PluginCli for ListOnly {
    fn version(&self) -> Option<String> {
        Some("2.1.346".into())
    }
    fn plugin(&self, cmd: &PluginCommand, dir: &Path, t: Duration) -> Result<CliOutput, ModelError> {
        self.plugin_at(cmd, &CliTarget { config_dir: Some(dir.into()), cwd: None }, t)
    }
    fn plugin_at(&self, cmd: &PluginCommand, _: &CliTarget, _: Duration) -> Result<CliOutput, ModelError> {
        let stdout = if matches!(cmd, PluginCommand::List) { self.0.clone() } else { String::new() };
        Ok(CliOutput { code: Some(0), stdout, stderr: String::new(), timed_out: false, duration_ms: 1 })
    }
}

#[test]
fn t80_orphan_plutonio_local_can_be_toggled() {
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    // Senza dati il rifiuto generico resta (T-72), ma qui non c'è nessuna installazione: orfano ammesso.
    assert!(check("remotion-upgrade@plutonio-local").is_err());
    assert!(!has_installation(app.store(), "remotion-upgrade"));
    assert_eq!(check_in(app.store(), "remotion-upgrade@plutonio-local").unwrap(), ("remotion-upgrade".into(), "plutonio-local".into()));
    // Il plugin ponte mai; gli altri rifiuti restano.
    assert!(check_in(app.store(), "plutonio@plutonio-local").is_err());
    assert!(check_in(app.store(), "x@synced").is_err());
    assert!(check_in(app.store(), "a b@plutonio-local").is_err());
}

#[test]
fn t80_scan_lists_orphans_and_infers_user_scope() {
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    let profile = t.path().join("profilo");
    std::fs::create_dir_all(&profile).unwrap();
    let inside = profile.join("plugins").join("cache").join("ecc").join("ecc").join("1.0.0");
    let list = serde_json::json!([
        {"id": "remotion-upgrade@plutonio-local", "scope": "user", "enabled": true, "installPath": profile.join("plugins/cache/plutonio-local/remotion-upgrade/0.1.0").display().to_string()},
        {"id": "plutonio@plutonio-local", "scope": "user", "enabled": true},
        {"id": "ecc@ecc", "enabled": true, "installPath": inside.display().to_string()},
        {"id": "altrove@x", "enabled": true, "installPath": t.path().join("fuori").display().to_string()},
        {"id": "cc-plugin-privacy@builtin", "enabled": true}
    ]);
    let cli = ListOnly(list.to_string());
    let target = CliTarget { config_dir: Some(profile.clone()), cwd: None };
    let config = ConfigDir { path: profile.clone(), source: "env" };
    existing::scan_with(app.store(), &cli, &target, Some(&config), true).unwrap();
    let rows = existing::list(app.store()).unwrap();
    let scope_of = |name: &str| rows.iter().find(|r| r["name"] == name).map(|r| r["scope"].as_str().unwrap_or_default().to_string());
    assert_eq!(scope_of("remotion-upgrade@plutonio-local").as_deref(), Some("user"), "{rows:#?}");
    assert_eq!(scope_of("plutonio@plutonio-local"), None);
    assert_eq!(scope_of("cc-plugin-privacy@builtin"), None);
    assert_eq!(scope_of("ecc@ecc").as_deref(), Some("user"));
    assert_eq!(scope_of("altrove@x").as_deref(), Some("unknown"));
}
