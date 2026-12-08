//! T-38 con i canali veri (npm e uv) dove ci sono, in cartelle temporanee: nessuna traccia sul sistema.
//! WinGet c'è solo su Windows: lo prova la 9.8 sul PC.
mod common;

use common::*;
use plutonio_core::consent;
use plutonio_core::ipc::App;
use plutonio_installer::program;
use plutonio_model::programs::{Channel, ProgramRunner, SystemPrograms};
use serde_json::Value;

#[test]
fn t38_real_npm_and_uv_in_temporary_folders() {
    let (data, npm_prefix, uv_tools, uv_bin, work) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Tutto va nelle cartelle temporanee della prova (unico test di questo file: l'ambiente è del processo).
    std::env::set_var("npm_config_prefix", npm_prefix.path());
    std::env::set_var("UV_TOOL_DIR", uv_tools.path());
    std::env::set_var("UV_TOOL_BIN_DIR", uv_bin.path());
    let runner = SystemPrograms { path: std::env::var_os("PATH"), extra_dirs: vec![], work_dir: work.path().to_path_buf() };
    let mut app = App::open(data.path()).unwrap();
    let base: Value = serde_json::from_str(include_str!("../../core/seed/ecosystem-base.json")).unwrap();
    for e in base["entries"].as_array().unwrap() {
        app.store().conn().execute("INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, '2026-12-08T00:00:00Z')",
            rusqlite::params![e["id"].as_str().unwrap(), e.to_string()]).unwrap();
    }
    consent::grant(app.store_mut()).unwrap();

    if runner.locate(Channel::Npm).is_some() {
        let r = program::install(app.store(), &runner, "vercel-labs/skills").unwrap();
        assert_eq!(r["state"], "installed", "{r}");
        assert_eq!(r["version"], "1.10.1");
        assert!(npm_prefix.path().join("lib/node_modules/skills/package.json").is_file() || npm_prefix.path().join("node_modules/skills/package.json").is_file());
        assert_eq!(program::install(app.store(), &runner, "vercel-labs/skills").unwrap()["already"], true);
        assert_eq!(program::uninstall(app.store(), &runner, "vercel-labs/skills", true).unwrap()["removed"], true);
        assert!(!npm_prefix.path().join("lib/node_modules/skills").exists());
    } else {
        eprintln!("npm non trovato: parte npm saltata");
    }
    if runner.locate(Channel::Uv).is_some() {
        // uv c'è già (in cloud): la voce risulta «present» se la si chiede con WinGet; qui si prova uv tool direttamente.
        app.store().conn().execute("INSERT INTO program_installation (expected_id, channel, package, version, owned, state, installed_at) VALUES ('astral-sh/uv','winget','astral-sh.uv','0.13.13',0,'present','2026-12-08T00:00:00Z')", []).unwrap();
        let r = program::install(app.store(), &runner, "graphify-labs/graphify").unwrap();
        assert_eq!(r["state"], "installed", "{r}");
        assert_eq!(r["version"], "0.9.128");
        let exe = if cfg!(windows) { "graphify.exe" } else { "graphify" };
        assert!(uv_bin.path().join(exe).exists(), "comando graphify non creato");
        assert_eq!(program::uninstall(app.store(), &runner, "graphify-labs/graphify", true).unwrap()["removed"], true);
        assert!(!uv_bin.path().join(exe).exists());
    } else {
        eprintln!("uv non trovato: parte uv saltata");
    }
    let _ = count(&app, "SELECT 1");
}
