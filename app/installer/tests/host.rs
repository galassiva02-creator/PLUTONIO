//! Comandi `install_*` dell'interfaccia (tappa 5.5), con Claude Code vero in un profilo separato:
//! solo comandi `claude plugin`, che non usano il modello né l'abbonamento. Senza `claude` la prova si salta.
#![cfg(unix)]
mod common;
use common::*;
use plutonio_builder::host::{Engine, Host};
use plutonio_core::ErrorCode;
use plutonio_installer::host::InstallHost;
use plutonio_model::find_claude;
use serde_json::{json, Value};

fn ok(h: &mut InstallHost, command: &str, args: Value) -> Value {
    h.handle(&json!({"command": command, "args": args})).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn refused(h: &mut InstallHost, command: &str, args: Value) -> ErrorCode {
    h.handle(&json!({"command": command, "args": args})).expect_err("deve fallire").code
}

#[test]
fn p5_14_ipc_install_commands_with_real_claude_code() {
    let Some(exe) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("SALTATA: claude non trovato");
        return;
    };
    let World { _dirs, app, package_id, profile, .. } = world(true, "Leggi il testo e scrivi cinque punti.");
    let before = r#"{"model":"opus"}"#;
    std::fs::write(profile.join("settings.json"), before).unwrap();
    let mut h = InstallHost::new(Host::new(app, Some(Engine::claude(exe, _dirs[0].path()))));
    h.profile_override = Some(profile.clone());

    let env = ok(&mut h, "install_environment", json!({}));
    assert_eq!((env["status"].as_str(), env["config_dir"].as_str()), (Some("ok"), profile.to_str()), "{env}");
    let list = ok(&mut h, "install_list", json!({}));
    assert_eq!(list["installed"].as_array().map(Vec::len), Some(0));

    // Fuori dal contratto: rifiutato prima di arrivare al codice.
    assert_eq!(refused(&mut h, "install_prepare", json!({"action": "install", "package_id": package_id, "scope": "project"})), ErrorCode::ValidationFailed);
    assert_eq!(refused(&mut h, "install_run", json!({"installation_id": "x", "force": true})), ErrorCode::ValidationFailed);

    let p = ok(&mut h, "install_prepare", json!({"action": "install", "package_id": package_id, "scope": "user"}));
    check(PREVIEW, &p["preview"]);
    let (id, hash) = (p["installation_id"].as_str().unwrap().to_string(), p["plan_hash"].as_str().unwrap().to_string());
    assert_eq!(p["preview"]["confirmation"]["needed"], true);
    // Prima installazione: senza la conferma non parte; con un'impronta diversa nemmeno. Nulla è cambiato.
    assert_eq!(refused(&mut h, "install_run", json!({"installation_id": id})), ErrorCode::ApprovalRequired);
    assert!(h.handle(&json!({"command": "install_run", "args": {"installation_id": id, "confirmed_plan_hash": "0".repeat(64)}})).is_err());
    assert_eq!(std::fs::read_to_string(profile.join("settings.json")).unwrap(), before);

    let r = ok(&mut h, "install_run", json!({"installation_id": id, "confirmed_plan_hash": hash}));
    assert_eq!(r["installation"]["state"], "installed", "{r:#}");
    check(INSTALLATION, &r["installation"]);
    let s = settings(&profile.join("settings.json")).unwrap();
    assert_eq!((s["model"].as_str(), s["enabledPlugins"][format!("{PLUGIN}@plutonio-local")].as_bool()), (Some("opus"), Some(true)));

    let list = ok(&mut h, "install_list", json!({}));
    assert_eq!(list["installed"][0]["plugin_name"], PLUGIN);
    assert!(list["inventory"]["data"]["plugins"].as_array().unwrap().iter().any(|p| p["managed_by_plutonio"] == true), "{list:#}");
    assert_eq!(ok(&mut h, "install_check", json!({"installation_id": id}))["status"], "ok");
    // Tutte le voci in un solo giro (Claude Code letto una volta): stesso esito del controllo singolo.
    let all = ok(&mut h, "install_list", json!({"check": true}));
    assert_eq!(all["installed"][0]["check"]["status"], "ok", "{all:#}");
    assert!(list["installed"][0].get("check").is_none(), "senza `check` nessun controllo");
    let g = ok(&mut h, "install_get", json!({"installation_id": id}));
    assert_eq!(g["preview"]["plan_hash"], hash.as_str());
    assert!(!ok(&mut h, "install_backups", json!({}))["backups"].as_array().unwrap().is_empty());

    // Disattivare non chiede una conferma in più con il profilo predefinito; rimuovere sì, sempre.
    let d = ok(&mut h, "install_prepare", json!({"action": "disable", "installation_id": id}));
    let d = ok(&mut h, "install_run", json!({"installation_id": d["installation_id"]}));
    assert_eq!(d["installation"]["state"], "disabled");
    let current = d["installation"]["id"].as_str().unwrap().to_string();
    let rm = ok(&mut h, "install_prepare", json!({"action": "remove", "installation_id": current}));
    assert_eq!(refused(&mut h, "install_run", json!({"installation_id": rm["installation_id"]})), ErrorCode::ApprovalRequired);
    let rm = ok(&mut h, "install_run", json!({"installation_id": rm["installation_id"], "confirmed_plan_hash": rm["plan_hash"]}));
    assert_eq!(rm["installation"]["state"], "removed");
    assert_eq!(ok(&mut h, "install_list", json!({}))["installed"].as_array().map(Vec::len), Some(0));
    let s = settings(&profile.join("settings.json")).unwrap();
    assert_eq!(s["model"], "opus");
    assert!(s["enabledPlugins"].get(format!("{PLUGIN}@plutonio-local")).is_none());
    // Era l'ultimo plugin di Plutonio: anche il suo elenco è stato tolto dalle impostazioni di Claude Code.
    assert!(s["extraKnownMarketplaces"].get("plutonio-local").is_none(), "{s:#}");
    assert!(rm["installation"]["steps"].to_string().contains("marketplace_remove"), "{rm:#}");
}
