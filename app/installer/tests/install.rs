//! Prove della tappa 5.2 (blueprint della Fase 5, §9): P5-01, P5-03, P5-04, P5-05, P5-06, P5-10.
//! Le prove con il Claude Code finto simulano le scritture di Claude Code nelle impostazioni;
//! quelle con `claude` nel PATH usano Claude Code vero, solo in un profilo separato (`CLAUDE_CONFIG_DIR`
//! temporaneo): i comandi `claude plugin` non chiamano il modello e non usano l'abbonamento.
mod common;

use common::*;
use plutonio_core::ErrorCode;
use plutonio_model::Scope;
use serde_json::{json, Value};

/// P5-01 (T-23): un componente non approvato non diventa un piano; errore tipizzato e registro.
#[test]
fn p5_01_not_approved_is_refused() {
    let mut w = world(false, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let e = env(&cli, &w.profile);
    let err = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap_err();
    assert_eq!(err.code, ErrorCode::ApprovalRequired);
    assert_eq!(err.details["adapter_code"], "COMPONENT_NOT_APPROVED");
    assert_eq!(count(&w.app, "SELECT count(*) FROM install_plan"), 0);
    assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.refused' AND outcome = 'denied'"), 1);
    assert!(cli.calls.borrow().is_empty(), "nessun comando verso Claude Code");
    // Anche scavalcando il controllo, il database rifiuta il piano.
    let r = w.app.store().conn().execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, package_id, plugin_name, plugin_version, scope, plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES ('x','install','generated_package',?1,?2,'p','0.1.0','user','{}','{}','sha256:ab',1,'t','t')",
        rusqlite::params![w.version_id, w.package_id],
    );
    assert!(r.unwrap_err().to_string().contains("component_not_approved"));
}

/// P5-03: l'approvazione è legata all'impronta, vale una volta, e un mondo cambiato dopo la conferma
/// non si applica (`PLAN_HASH_MISMATCH`).
#[test]
fn p5_03_approval_bound_to_plan() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let e = env(&cli, &w.profile);
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    check(PLAN, &p.plan);
    check(PREVIEW, &p.preview);
    check(INSTALLATION, &get(w.app.store(), &p.installation_id).unwrap());
    // Senza conferma non parte.
    assert_eq!(execute(w.app.store_mut(), &e, &p.installation_id).unwrap_err().code, ErrorCode::ApprovalRequired);
    // Impronta diversa: rifiutata.
    let err = approve(w.app.store_mut(), &p.installation_id, "sha256:0000").unwrap_err();
    assert_eq!(err.code, ErrorCode::ApprovalMismatch);
    let hash = p.plan["plan_hash"].as_str().unwrap();
    approve(w.app.store_mut(), &p.installation_id, hash).unwrap();
    assert_eq!(approve(w.app.store_mut(), &p.installation_id, hash).unwrap_err().code, ErrorCode::Conflict);
    // Lo stesso piano si può preparare di nuovo, ma un'approvazione non si riusa (trigger).
    let a: String = w.app.store().conn().query_row("SELECT approval_id FROM installation WHERE id = ?1", [&p.installation_id], |r| r.get(0)).unwrap();
    let p2 = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    assert_eq!(p2.plan["plan_hash"], p.plan["plan_hash"]);
    let reuse = w.app.store().conn().execute("UPDATE installation SET approval_id = ?1 WHERE id = ?2", rusqlite::params![a, p2.installation_id]);
    assert!(reuse.unwrap_err().to_string().contains("approval_already_used"));

    // Dopo la conferma qualcuno cambia le impostazioni di Claude Code: il piano non si applica.
    // (qui: qualcuno aggiunge a mano il marketplace di Plutonio, quindi il passo marketplace_add cambierebbe).
    cli.state.borrow_mut().known = true;
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "failed");
    assert_eq!(r["error"]["code"], "PLAN_HASH_MISMATCH");
    let calls = cli.calls.borrow().clone();
    assert!(!calls.iter().any(|c| c == "install" || c == "marketplace-add"), "{calls:?}");
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    assert_eq!(v["state"], "failed");
}

fn install_ok(w: &mut World, cli: &Fake, scope: Scope) -> Value {
    let e = env(cli, &w.profile);
    let project = (scope == Scope::Local).then_some(w.project_id.clone());
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, scope, project.as_deref()).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    json!({"result": r, "installation": v, "id": p.installation_id})
}

/// P5-04 con il Claude Code finto: passi, file posseduti, stato `installed`, registro.
#[test]
fn p5_04_install_with_fake() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let r = install_ok(&mut w, &cli, Scope::User);
    assert_eq!(r["result"]["state"], "installed", "{r:#}");
    let steps: Vec<&str> = r["installation"]["steps"].as_array().unwrap().iter().map(|s| s["kind"].as_str().unwrap()).collect();
    assert_eq!(steps, ["write_marketplace_files", "update_marketplace_index", "marketplace_add", "plugin_install"]);
    assert_eq!(count(&w.app, "SELECT count(*) FROM owned_file"), 3);
    let mk = w.app.store().data_dir().join("claude-marketplace");
    assert!(mk.join("plugins/plutonio-riassunto/skills/riassunto/SKILL.md").is_file());
    let index: Value = serde_json::from_slice(&std::fs::read(mk.join(".claude-plugin/marketplace.json")).unwrap()).unwrap();
    assert_eq!(index["plugins"][0]["name"], PLUGIN);
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert_eq!(s["enabledPlugins"][ID], true);
    assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.installed'"), 1);
    assert_eq!(count(&w.app, "SELECT count(*) FROM approval WHERE subject_type = 'install_plan' AND consumed_at IS NOT NULL"), 1);
    assert_eq!(count(&w.app, "SELECT count(*) FROM settings_backup WHERE verified = 1"), 1);
}

/// P5-05 (T-10): errore a ogni passo → contrari in ordine inverso, impostazioni equivalenti alla copia,
/// marketplace di Plutonio com'era, stato `rolled_back`.
#[test]
fn p5_05_failure_at_every_step_rolls_back() {
    for at in ["write_marketplace_files", "update_marketplace_index", "marketplace_add", "plugin_install", "health_check"] {
        let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
        // Impostazioni dell'utente preesistenti, con altre chiavi da conservare.
        let user = w.profile.join("settings.json");
        std::fs::write(&user, "{\"model\":\"opus\",\"permissions\":{\"allow\":[\"Read\"]}}").unwrap();
        let before = settings(&user);
        let cli = fake(&w.profile);
        let mut e = env(&cli, &w.profile);
        e.fail_at = Some(at);
        let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
        approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
        let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
        assert_eq!(r["state"], "rolled_back", "{at}: {r:#}");
        let v = get(w.app.store(), &p.installation_id).unwrap();
        check(INSTALLATION, &v);
        assert!(v["steps"].as_array().unwrap().iter().all(|s| s["status"] != "ok"), "{at}: {v:#}");
        let after = settings(&user).unwrap();
        assert!(plutonio_adapter_claude::environment::settings_equivalent(before.as_ref(), Some(&after)), "{at}: {after}");
        assert_eq!(after["model"], "opus");
        let mk = w.app.store().data_dir().join("claude-marketplace");
        assert!(!mk.join("plugins/plutonio-riassunto").exists(), "{at}");
        assert!(!mk.join(".claude-plugin/marketplace.json").exists(), "{at}");
        assert!(cli.state.borrow().installed.is_empty() && !cli.state.borrow().known, "{at}");
        assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.rolled_back'"), 1, "{at}");
    }
}

/// Un comando di Claude Code che fallisce dopo aver già scritto: il tentativo prudente lo annulla.
#[test]
fn p5_05_partial_command_failure_rolls_back() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let mut cli = fake(&w.profile);
    cli.fail_cmd = Some("install");
    cli.partial = true;
    let r = install_ok(&mut w, &cli, Scope::User);
    assert_eq!(r["result"]["state"], "rolled_back", "{r:#}");
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert!(plutonio_adapter_claude::environment::settings_equivalent(None, Some(&s)), "{s}");
}

/// P5-06: le impostazioni cambiano per mano d'altri durante l'operazione → nessuna sovrascrittura,
/// `recovery_required` con l'elenco di che cosa resta.
#[test]
fn p5_06_settings_changed_by_someone_else() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let user = w.profile.join("settings.json");
    std::fs::write(&user, "{\"model\":\"opus\"}").unwrap();
    let mut cli = fake(&w.profile);
    cli.meddle_on = Some("install");
    let mut e = env(&cli, &w.profile);
    e.fail_at = Some("health_check");
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "recovery_required", "{r:#}");
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    assert!(v["remaining"].to_string().contains("non lo sovrascrive"), "{v:#}");
    // Il cambiamento altrui è rimasto: Plutonio non ha riscritto il file.
    assert_eq!(settings(&user).unwrap()["theme"], "dark");
    // La copia di sicurezza è nei dati di Plutonio, identica all'originale.
    let blob: String = w.app.store().conn().query_row("SELECT blob_path FROM settings_backup WHERE file_kind = 'user_settings'", [], |r| r.get(0)).unwrap();
    assert_eq!(std::fs::read(w.app.store().data_dir().join(blob)).unwrap(), b"{\"model\":\"opus\"}");
}

/// P5-10 con il Claude Code finto: in ambito `local` cambia solo `.claude/settings.local.json`;
/// in errore il file creato da Claude Code e rimasto vuoto sparisce.
#[test]
fn p5_10_local_scope_with_fake() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    write(&w.project, &[(".claude/settings.json", "{\"permissions\":{\"allow\":[\"Read\"]}}")]);
    let shared = std::fs::read(w.project.join(".claude/settings.json")).unwrap();
    let cli = fake(&w.profile);
    let r = install_ok(&mut w, &cli, Scope::Local);
    assert_eq!(r["result"]["state"], "installed", "{r:#}");
    assert_eq!(settings(&w.project.join(".claude/settings.local.json")).unwrap()["enabledPlugins"][ID], true);
    assert_eq!(std::fs::read(w.project.join(".claude/settings.json")).unwrap(), shared);
    assert!(settings(&w.profile.join("settings.json")).unwrap().get("enabledPlugins").is_none());

    // Seconda prova, con errore finale: il file locale torna assente.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let mut e = env(&cli, &w.profile);
    e.fail_at = Some("health_check");
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::Local, Some(&w.project_id.clone())).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "rolled_back", "{r:#}");
    assert!(!w.project.join(".claude/settings.local.json").exists());
}

/// P5-04, P5-05 e P5-10 con Claude Code vero in un profilo separato (mai quello dell'utente).
#[test]
fn p5_04_p5_10_real_claude_code() {
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: prova con Claude Code vero non eseguita");
        return;
    };
    // P5-04: installazione in ambito user.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let e = env(&cc, &w.profile);
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    assert_eq!(r["state"], "installed", "{r:#}\n{v:#}");
    assert!(v["health"]["checks"].as_array().unwrap().iter().all(|c| c["ok"] == true));
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert_eq!(s["enabledPlugins"][ID], true, "{s}");
    assert_eq!(s["extraKnownMarketplaces"]["plutonio-local"]["source"]["source"], "directory", "{s}");

    // P5-05 con Claude Code vero: errore al controllo finale → disinstallazione e rimozione dell'elenco.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    std::fs::write(w.profile.join("settings.json"), "{\"model\":\"opus\"}").unwrap();
    let mut e = env(&cc, &w.profile);
    e.fail_at = Some("health_check");
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "rolled_back", "{r:#}");
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert!(plutonio_adapter_claude::environment::settings_equivalent(Some(&json!({"model": "opus"})), Some(&s)), "{s}");

    // P5-10: ambito local, solo settings.local.json del progetto.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    write(&w.project, &[(".claude/settings.json", "{\"permissions\":{\"allow\":[\"Read\"]}}")]);
    let shared = std::fs::read(w.project.join(".claude/settings.json")).unwrap();
    let e = env(&cc, &w.profile);
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::Local, Some(&w.project_id.clone())).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    assert_eq!(r["state"], "installed", "{r:#}\n{v:#}");
    assert_eq!(settings(&w.project.join(".claude/settings.local.json")).unwrap()["enabledPlugins"][ID], true);
    assert_eq!(std::fs::read(w.project.join(".claude/settings.json")).unwrap(), shared);
    let user = settings(&w.profile.join("settings.json")).unwrap();
    assert!(user["enabledPlugins"].get(ID).is_none(), "{user}");
}
