//! Prove della tappa 5.3 (blueprint della Fase 5, §9): P5-07, P5-08, P5-09.
//! Condivide l'ambiente di prova con `install.rs`.
mod common;

use common::*;
use plutonio_installer::{approve, execute, get, prepare, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};

/// Prepara, conferma l'impronta vista ed esegue. Restituisce (esito, installazione, anteprima, piano).
fn run(w: &mut World, cli: &dyn plutonio_model::PluginCli, req: Request, fail_at: Option<&'static str>) -> (Value, Value, Value, Value) {
    let mut e = env(cli, &w.profile);
    e.fail_at = fail_at;
    let p = prepare(w.app.store_mut(), &e, req).unwrap_or_else(|x| panic!("{req:?}: {x} {}", x.details));
    check(PLAN, &p.plan);
    check(PREVIEW, &p.preview);
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    (r, v, p.preview, p.plan)
}

fn mk(w: &World) -> std::path::PathBuf {
    w.app.store().data_dir().join("claude-marketplace")
}

fn disk_version(w: &World) -> Option<String> {
    let b = std::fs::read(mk(w).join("plugins/plutonio-riassunto/.claude-plugin/plugin.json")).ok()?;
    serde_json::from_slice::<Value>(&b).ok()?["version"].as_str().map(str::to_string)
}

/// P5-09: disattiva, riattiva, aggiorna, torna alla versione precedente, rimuovi; Claude Code e Plutonio
/// coerenti a ogni passo; dopo la rimozione nel marketplace di Plutonio non resta nulla.
fn lifecycle(w: &mut World, cli: &dyn plutonio_model::PluginCli, user_settings: &dyn Fn() -> Value) {
    let pkg = w.package_id.clone();
    let (r, v, _, _) = run(w, cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }, None);
    assert_eq!(r["state"], "installed", "{r:#}");
    let mut current = v["id"].as_str().unwrap().to_string();

    let (r, v, preview, _) = run(w, cli, Request::Disable { current: &current }, None);
    assert_eq!(r["state"], "disabled", "{r:#}");
    assert_eq!(preview["confirmation"]["needed"], false, "disattivare non chiede conferma: {preview:#}");
    assert_eq!(user_settings()["enabledPlugins"][ID], false);
    current = v["id"].as_str().unwrap().to_string();

    let (r, v, _, _) = run(w, cli, Request::Enable { current: &current }, None);
    assert_eq!(r["state"], "installed", "{r:#}");
    assert_eq!(user_settings()["enabledPlugins"][ID], true);
    let first = current.clone();
    current = v["id"].as_str().unwrap().to_string();
    // Un'operazione superata non si ripete: si parte sempre da quella attiva.
    assert!(prepare(w.app.store_mut(), &env(cli, &w.profile), Request::Disable { current: &first }).is_err());

    let pkg2 = new_version(w, "0.2.0", &[], &[]);
    let (r, v, _, plan) = run(w, cli, Request::Update { current: &current, package_id: &pkg2 }, None);
    assert_eq!(r["state"], "installed", "{r:#}");
    assert_eq!(plan["plugin"]["previous_version"], "0.1.0");
    assert_eq!(disk_version(w).as_deref(), Some("0.2.0"));
    assert!(!w.app.store().data_dir().join("install-versions").join(v["id"].as_str().unwrap()).exists(), "nessuna modifica a mano: la vecchia copia non serve");
    current = v["id"].as_str().unwrap().to_string();

    let (r, v, preview, plan) = run(w, cli, Request::RollbackVersion { current: &current }, None);
    assert_eq!(r["state"], "installed", "{r:#}");
    assert_eq!(plan["plugin"]["version"], "0.1.0");
    assert!(plan["required_approvals"].as_array().unwrap().contains(&json!("rollback_version")));
    assert_eq!(preview["confirmation"]["needed"], true);
    assert_eq!(disk_version(w).as_deref(), Some("0.1.0"));
    current = v["id"].as_str().unwrap().to_string();

    let (r, _, _, plan) = run(w, cli, Request::Remove { current: &current }, None);
    assert_eq!(r["state"], "removed", "{r:#}");
    assert!(plan["required_approvals"].as_array().unwrap().contains(&json!("remove")));
    assert!(user_settings()["enabledPlugins"].get(ID).is_none());
    assert!(!mk(w).join("plugins/plutonio-riassunto").exists());
    let index: Value = serde_json::from_slice(&std::fs::read(mk(w).join(".claude-plugin/marketplace.json")).unwrap()).unwrap();
    assert_eq!(index["plugins"], json!([]));
    let removed = count(&w.app, "SELECT count(*) FROM owned_file WHERE operation = 'removed'");
    assert_eq!(removed, 3);
    // Dopo la rimozione non c'è più nulla da disattivare.
    assert!(prepare(w.app.store_mut(), &env(cli, &w.profile), Request::Disable { current: &current }).is_err());
}

#[test]
fn p5_09_lifecycle_with_fake() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let profile = w.profile.clone();
    lifecycle(&mut w, &cli, &|| settings(&profile.join("settings.json")).unwrap());
    let calls = cli.calls.borrow().clone();
    for c in ["install", "disable", "enable", "update", "uninstall"] {
        assert!(calls.iter().any(|x| x == c), "{c}: {calls:?}");
    }
    assert!(cli.state.borrow().installed.is_empty());
}

#[test]
fn p5_09_lifecycle_real_claude_code() {
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: prova con Claude Code vero non eseguita");
        return;
    };
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let profile = w.profile.clone();
    lifecycle(&mut w, &cc, &|| settings(&profile.join("settings.json")).unwrap());
}

/// Errore durante un aggiornamento: tornano i file e la versione di prima, anche per Claude Code.
#[test]
fn p5_05_update_failure_restores_previous_version() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let pkg = w.package_id.clone();
    let (_, v, _, _) = run(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }, None);
    let current = v["id"].as_str().unwrap().to_string();
    let before_files = std::fs::read(mk(&w).join("plugins/plutonio-riassunto/skills/riassunto/SKILL.md")).unwrap();
    let pkg2 = new_version(&mut w, "0.2.0", &[], &[]);
    let (r, v, _, _) = run(&mut w, &cli, Request::Update { current: &current, package_id: &pkg2 }, Some("health_check"));
    assert_eq!(r["state"], "rolled_back", "{r:#}\n{v:#}");
    assert_eq!(disk_version(&w).as_deref(), Some("0.1.0"));
    assert_eq!(std::fs::read(mk(&w).join("plugins/plutonio-riassunto/skills/riassunto/SKILL.md")).unwrap(), before_files);
    assert_eq!(cli.state.borrow().installed.values().next().unwrap().1, "0.1.0");
    // L'installazione di prima resta quella attiva.
    let (r, ..) = run(&mut w, &cli, Request::Disable { current: &current }, None);
    assert_eq!(r["state"], "disabled");
}

/// P5-07 (T-11): un file del marketplace cambiato a mano ferma rimozione e aggiornamento finché non
/// lo confermi, e non viene cancellato.
#[test]
fn p5_07_manual_change() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let pkg = w.package_id.clone();
    let (_, v, _, _) = run(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }, None);
    let current = v["id"].as_str().unwrap().to_string();
    let skill = mk(&w).join("plugins/plutonio-riassunto/skills/riassunto/SKILL.md");
    std::fs::write(&skill, "cambiato a mano da Valerio").unwrap();

    // Aggiornamento: chiede conferma, la vecchia cartella con il file cambiato resta nei dati di Plutonio.
    let pkg2 = new_version(&mut w, "0.2.0", &[], &[]);
    let (r, v, preview, plan) = run(&mut w, &cli, Request::Update { current: &current, package_id: &pkg2 }, None);
    assert!(plan["required_approvals"].as_array().unwrap().contains(&json!("manual_change")), "{plan:#}");
    assert!(preview.to_string().contains("modificato a mano"), "{preview:#}");
    assert_eq!(r["state"], "installed", "{r:#}");
    let kept = std::path::PathBuf::from(r["previous_version_kept_at"].as_str().unwrap());
    assert_eq!(std::fs::read_to_string(kept.join("skills/riassunto/SKILL.md")).unwrap(), "cambiato a mano da Valerio");
    let current = v["id"].as_str().unwrap().to_string();

    // Rimozione: chiede conferma; il file cambiato resta, gli altri vanno via.
    std::fs::write(&skill, "cambiato ancora").unwrap();
    let (r, _, _, plan) = run(&mut w, &cli, Request::Remove { current: &current }, None);
    assert!(plan["required_approvals"].as_array().unwrap().contains(&json!("manual_change")));
    assert_eq!(r["state"], "removed", "{r:#}");
    assert_eq!(r["files_left"], json!(["skills/riassunto/SKILL.md"]));
    assert_eq!(std::fs::read_to_string(&skill).unwrap(), "cambiato ancora");
    assert!(!mk(&w).join("plugins/plutonio-riassunto/README.md").exists());

    // Il piano visto prima del cambiamento non vale più (PLAN_HASH_MISMATCH).
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let pkg = w.package_id.clone();
    let (_, v, _, _) = run(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }, None);
    let current = v["id"].as_str().unwrap().to_string();
    let e = env(&cli, &w.profile);
    let p = prepare(w.app.store_mut(), &e, Request::Remove { current: &current }).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    std::fs::write(mk(&w).join("plugins/plutonio-riassunto/README.md"), "cambiato dopo la conferma").unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["error"]["code"], "PLAN_HASH_MISMATCH", "{r:#}");
    assert!(mk(&w).join("plugins/plutonio-riassunto/README.md").exists());
}

/// P5-08 (T-12): un aggiornamento che allarga gli strumenti di un agent o aggiunge host di rete
/// chiede conferma del permesso nuovo e mostra la differenza.
#[test]
fn p5_08_new_permission() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let pkg = w.package_id.clone();
    let (_, v, _, _) = run(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }, None);
    let current = v["id"].as_str().unwrap().to_string();

    // 0.2.0: agent in sola lettura (permesso nuovo rispetto a nessun agent).
    let pkg2 = new_version(&mut w, "0.2.0", &[("controllore", "Read, Grep")], &[]);
    let (r, v, preview, plan) = run(&mut w, &cli, Request::Update { current: &current, package_id: &pkg2 }, None);
    assert!(plan["required_approvals"].as_array().unwrap().contains(&json!("new_permission")), "{plan:#}");
    assert_eq!(r["state"], "installed", "{r:#}");
    let current = v["id"].as_str().unwrap().to_string();
    let _ = preview;

    // 0.3.0: stesso agent con scrittura e un host di rete: due permessi nuovi, segnati come tali.
    let pkg3 = new_version(&mut w, "0.3.0", &[("controllore", "Read, Grep, Write")], &["api.example.com"]);
    let e = env(&cli, &w.profile);
    let p = prepare(w.app.store_mut(), &e, Request::Update { current: &current, package_id: &pkg3 }).unwrap();
    check(PLAN, &p.plan);
    check(PREVIEW, &p.preview);
    let new: Vec<&Value> = p.plan["permissions"].as_array().unwrap().iter().filter(|x| x["new"] == true).collect();
    assert_eq!(new.len(), 2, "{:#}", p.plan["permissions"]);
    assert!(new.iter().any(|x| x["action"] == "network" && x["scope"] == "api.example.com"));
    assert!(new.iter().any(|x| x["action"] == "write"));
    assert!(p.plan["required_approvals"].as_array().unwrap().contains(&json!("new_permission")));
    assert!(p.preview.to_string().contains("NUOVO"), "{:#}", p.preview);
    assert_eq!(p.preview["confirmation"]["needed"], true);
}
