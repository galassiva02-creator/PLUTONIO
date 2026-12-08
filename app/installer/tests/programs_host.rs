//! Comandi `install_program_*` (tappa 9.7): l'installazione gira in sottofondo, una alla volta, e
//! il risultato arriva richiamando lo stesso comando. Senza esecutore (ponte di sviluppo) si rifiuta.
use plutonio_builder::host::Host;
use plutonio_core::ipc::App;
use plutonio_core::{consent, ErrorCode};
use plutonio_installer::host::InstallHost;
use plutonio_model::programs::{Channel, ProgramCommand, ProgramRunner};
use plutonio_model::{CliOutput, ModelError};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Esecutore finto lento: l'installazione dura 300 ms.
#[derive(Default)]
struct Slow(Mutex<Vec<String>>);

impl ProgramRunner for Slow {
    fn locate(&self, c: Channel) -> Option<PathBuf> {
        Some(PathBuf::from(c.tool()))
    }
    fn run(&self, cmd: &ProgramCommand, _t: Duration) -> Result<CliOutput, ModelError> {
        let mut done = self.0.lock().unwrap();
        let (code, stdout) = match cmd {
            ProgramCommand::Find { package, .. } if done.contains(package) => (0, format!("x {package} 0.13.13 winget")),
            ProgramCommand::Find { .. } => (1, String::new()),
            ProgramCommand::Install { package, .. } => {
                std::thread::sleep(Duration::from_millis(300));
                done.push(package.clone());
                (0, String::new())
            }
            ProgramCommand::Uninstall { .. } => (0, String::new()),
        };
        Ok(CliOutput { code: Some(code), stdout, stderr: String::new(), timed_out: false, duration_ms: 1 })
    }
}

fn call(h: &mut InstallHost, command: &str, args: Value) -> Result<Value, plutonio_core::AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

#[test]
fn program_install_runs_in_background_one_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let base: Value = serde_json::from_str(include_str!("../../core/seed/ecosystem-base.json")).unwrap();
    for e in base["entries"].as_array().unwrap() {
        app.store().conn().execute("INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, '2026-12-08T00:00:00Z')",
            rusqlite::params![e["id"].as_str().unwrap(), e.to_string()]).unwrap();
    }
    consent::grant(app.store_mut()).unwrap();
    let mut h = InstallHost::new(Host::new(app, None));
    // Senza esecutore: rifiutato con un messaggio chiaro.
    assert_eq!(call(&mut h, "install_program_install", json!({"expected_id": "astral-sh/uv"})).unwrap_err().code, ErrorCode::ModelUnavailable);
    h.programs = Some(Arc::new(Slow::default()));

    let preview = call(&mut h, "install_program_preview", json!({"expected_id": "astral-sh/uv"})).unwrap();
    assert!(preview["command"].as_str().unwrap().starts_with("winget install --id astral-sh.uv --exact --version 0.13.13"));
    assert_eq!(call(&mut h, "install_program_install", json!({"expected_id": "astral-sh/uv"})).unwrap()["state"], "running");
    // Un altro mentre lavora: aspetta il suo turno.
    assert_eq!(call(&mut h, "install_program_install", json!({"expected_id": "gyan/ffmpeg"})).unwrap()["state"], "busy");
    assert_eq!(call(&mut h, "install_program_uninstall", json!({"expected_id": "astral-sh/uv", "confirmed": true})).unwrap_err().code, ErrorCode::Conflict);
    let mut last = json!(null);
    for _ in 0..100 {
        last = call(&mut h, "install_program_install", json!({"expected_id": "astral-sh/uv"})).unwrap();
        if last["state"] != "running" {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(last["state"], "installed", "{last}");
    let list = call(&mut h, "install_program_list", json!({})).unwrap();
    assert_eq!(list["programs"][0]["state"], "installed");
    // Voce senza canale: risposta subito, niente sottofondo.
    assert_eq!(call(&mut h, "install_program_install", json!({"expected_id": "666ghj/mirofish"})).unwrap()["state"], "not_installable");
}
