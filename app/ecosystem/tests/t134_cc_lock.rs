//! T-134 (1.8.0, FR-084): le due istanze del core dell'app (`ui` e `work`) sugli stessi dati non cambiano
//! Claude Code nello stesso momento. Le letture non si fermano mai.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::{cc_lock, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};

type H = EcoHost<BrainHost<TaskHost>>;

fn host(dir: &std::path::Path) -> H {
    let app = App::open(dir).unwrap();
    let install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, None));
    EcoHost::new(BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing), None)
}

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

fn conflict(r: Result<Value, AppError>) -> Option<String> {
    match r {
        Err(e) if e.code == ErrorCode::Conflict => Some(e.message),
        _ => None,
    }
}

#[test]
fn repair_blocks_changes_from_the_other_instance_until_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    let (mut work, mut ui) = (host(dir.path()), host(dir.path()));

    // «Ripara» parte sull'istanza `work` e tiene il blocco.
    send(&mut work, "setup_repair", json!({})).expect("Ripara parte");
    assert_eq!(cc_lock::holder(dir.path()).as_deref(), Some("setup_repair"));

    // Dall'istanza delle schermate ogni cambiamento a Claude Code risponde «occupato», con il motivo.
    for (cmd, args) in [
        ("setup_bulk_remove", json!({"items": [], "confirmed": true})),
        ("setup_modules_set", json!({"module": "design-web", "enabled": true})),
        ("install_run", json!({"plan_id": "x", "confirmed": true})),
        ("setup_cleanup_apply", json!({"confirmed": true})),
        ("setup_hooks_toggle", json!({"id": "H1", "enabled": false})),
    ] {
        let m = conflict(send(&mut ui, cmd, args)).unwrap_or_else(|| panic!("{cmd} doveva essere fermato"));
        assert!(m.contains("«Ripara»"), "{cmd}: {m}");
    }
    // Le letture continuano a rispondere su tutte e due le istanze.
    send(&mut ui, "install_list", json!({})).expect("lettura dalle schermate");
    send(&mut ui, "setup_bulk_list", json!({})).map(|_| ()).or_else(|e| if e.code == ErrorCode::Conflict { Err(e) } else { Ok(()) }).expect("nessun blocco sulle letture");
    send(&mut work, "setup_prepare_status", json!({})).expect("stato del lavoro");
    // Un secondo «Ripara» o «Prepara tutto» non ricomincia e non si blocca da solo.
    send(&mut work, "setup_repair", json!({})).expect("stesso lavoro");
    send(&mut work, "setup_prepare_all", json!({})).expect("stesso lavoro");

    // Il lavoro viene annullato: il blocco si libera e i cambiamenti tornano possibili.
    send(&mut work, "consent_revoke", json!({})).unwrap();
    assert_eq!(cc_lock::holder(dir.path()), None);
    assert!(conflict(send(&mut ui, "setup_bulk_remove", json!({"items": [], "confirmed": true}))).is_none());
}

#[test]
fn a_change_in_progress_stops_repair_from_starting() {
    let dir = tempfile::tempdir().unwrap();
    let mut work = host(dir.path());
    // Un cambiamento in corso dall'altra istanza (per esempio la pulizia in blocco, che dura minuti).
    let g = cc_lock::acquire(dir.path(), "setup_bulk_remove").unwrap();
    let m = conflict(send(&mut work, "setup_repair", json!({}))).expect("Ripara non parte");
    assert!(m.contains("pulizia in blocco"), "{m}");
    assert!(conflict(send(&mut work, "setup_prepare_all", json!({}))).is_some());
    drop(g);
    send(&mut work, "setup_repair", json!({})).expect("ora parte");
    send(&mut work, "consent_revoke", json!({})).unwrap();
}

#[test]
fn a_failed_change_releases_the_lock() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = host(dir.path());
    // Un comando che fallisce (argomenti sbagliati) non lascia il blocco preso.
    let _ = send(&mut ui, "setup_modules_set", json!({"module": "non-esiste"}));
    assert_eq!(cc_lock::holder(dir.path()), None);
    let _ = send(&mut ui, "setup_bulk_remove", json!({}));
    assert_eq!(cc_lock::holder(dir.path()), None);
}
