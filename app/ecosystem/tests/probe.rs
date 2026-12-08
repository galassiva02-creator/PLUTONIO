//! Tappa 9.5: il primo avvio con i fatti veri del computer (qui Linux in cloud: Windows «non supportato»;
//! Claude Code vero se c'è, senza accesso all'abbonamento). Nessuna installazione, nessun cambio.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_ecosystem::probe::SystemProbe;
use plutonio_ecosystem::{Below, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::json;

#[test]
fn setup_run_with_the_real_probe() {
    let (data, work) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let app = App::open(data.path()).unwrap();
    let install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, None));
    let brain = BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing);
    let mut h = EcoHost::new(brain, None);
    // Senza i fatti del PC il primo avvio lo dice chiaramente.
    assert!(h.handle(&json!({"command": "setup_run", "args": {}})).is_err());
    let claude = plutonio_model::find_claude(std::env::var_os("PATH").as_deref());
    h.probe = Some(Box::new(SystemProbe { claude: claude.clone(), data_dir: work.path().to_path_buf(), runtime_ok: false, webview2: None }));
    let before: i64 = h.inner().store().conn().query_row("SELECT count(*) FROM installation", [], |r| r.get(0)).unwrap();
    let r = h.handle(&json!({"command": "setup_run", "args": {}})).unwrap();
    let step = |name: &str| r["steps"].as_array().unwrap().iter().find(|s| s["step"] == name).unwrap_or_else(|| panic!("manca {name}: {r:#}")).clone();
    let c = step("claude_code");
    if claude.is_none() {
        assert_eq!(c["actions"][0]["auto"], true, "{c:#}");
    } else {
        // In cloud Claude Code c'è ma senza accesso: il passo chiede l'accesso, che fa la persona.
        assert_ne!(c["outcome"], "impossible", "{c:#}");
    }
    assert_eq!(step("second_brain")["outcome"], "todo", "senza motore locale non è pronto");
    let after: i64 = h.inner().store().conn().query_row("SELECT count(*) FROM installation", [], |r| r.get(0)).unwrap();
    assert_eq!(before, after, "il primo avvio non installa nulla");
    let rep = h.handle(&json!({"command": "setup_report", "args": {}})).unwrap();
    assert!(rep["report"].is_object(), "{rep:#}");
}
