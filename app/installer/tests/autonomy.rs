//! Prova della tappa 5.4 (blueprint della Fase 5, §6 e §9): P5-11 (T-17).
mod common;

use common::*;
use plutonio_core::ErrorCode;
use plutonio_installer::{prepare, run_if_allowed, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};

fn reasons(e: &plutonio_core::AppError) -> Vec<String> {
    e.details["reasons"].as_array().unwrap().iter().map(|r| r.as_str().unwrap().to_string()).collect()
}

/// Il gesto dell'utente: prepara e, se il piano non chiede conferme, esegue.
fn gesture(w: &mut World, cli: &Fake, req: Request) -> Result<(Value, String), (plutonio_core::AppError, String, String)> {
    let e = env(cli, &w.profile);
    let p = prepare(w.app.store_mut(), &e, req).unwrap_or_else(|x| panic!("{req:?}: {x}"));
    let hash = p.plan["plan_hash"].as_str().unwrap().to_string();
    match run_if_allowed(w.app.store_mut(), &e, &p.installation_id) {
        Ok(r) => Ok((r, p.installation_id)),
        Err(x) => Err((x, p.installation_id, hash)),
    }
}

fn confirm(w: &mut World, cli: &Fake, id: &str, hash: &str) -> Value {
    let e = env(cli, &w.profile);
    approve(w.app.store_mut(), id, hash).unwrap();
    execute(w.app.store_mut(), &e, id).unwrap()
}

/// P5-11: con «Autonomo controllato» un'installazione approvata procede dopo «Installa»;
/// prima installazione, rimozione e permessi nuovi aspettano la conferma; tutto nel registro.
#[test]
fn p5_11_controlled_autonomy() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    assert_eq!(call(&mut w.app, "settings_get", json!({}))["default_autonomy_profile"], "controlled_autonomy");
    let cli = fake(&w.profile);
    let pkg = w.package_id.clone();

    // Prima installazione in assoluto: aspetta la conferma (Plutonio aggiunge il suo elenco a Claude Code).
    let (err, id, hash) = gesture(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }).unwrap_err();
    assert_eq!(err.code, ErrorCode::ApprovalRequired);
    assert_eq!(reasons(&err), ["first_install"]);
    assert!(!cli.calls.borrow().iter().any(|c| c == "install"), "nulla è partito senza conferma");
    assert_eq!(confirm(&mut w, &cli, &id, &hash)["state"], "installed");

    // Disattivare e riattivare: da solo dopo il gesto.
    let (r, id) = gesture(&mut w, &cli, Request::Disable { current: &id }).unwrap();
    assert_eq!(r["state"], "disabled");
    let (r, id) = gesture(&mut w, &cli, Request::Enable { current: &id }).unwrap();
    assert_eq!(r["state"], "installed");

    // Aggiornamento senza permessi nuovi: da solo. Con un permesso nuovo: aspetta.
    let pkg2 = new_version(&mut w, "0.2.0", &[], &[]);
    let (r, id) = gesture(&mut w, &cli, Request::Update { current: &id, package_id: &pkg2 }).unwrap();
    assert_eq!(r["state"], "installed");
    let pkg3 = new_version(&mut w, "0.3.0", &[("controllore", "Read, Write")], &[]);
    let (err, id3, hash3) = gesture(&mut w, &cli, Request::Update { current: &id, package_id: &pkg3 }).unwrap_err();
    assert_eq!(reasons(&err), ["new_permission"]);
    assert_eq!(confirm(&mut w, &cli, &id3, &hash3)["state"], "installed");

    // Tornare alla versione precedente e rimuovere: sempre con conferma.
    let (err, id4, hash4) = gesture(&mut w, &cli, Request::RollbackVersion { current: &id3 }).unwrap_err();
    assert_eq!(reasons(&err), ["rollback_version"]);
    assert_eq!(confirm(&mut w, &cli, &id4, &hash4)["state"], "installed");
    let (err, id5, hash5) = gesture(&mut w, &cli, Request::Remove { current: &id4 }).unwrap_err();
    assert_eq!(reasons(&err), ["remove"]);
    assert_eq!(confirm(&mut w, &cli, &id5, &hash5)["state"], "removed");

    // Era l'ultimo plugin di Plutonio: la rimozione ha tolto anche l'elenco di Plutonio da Claude Code,
    // quindi installare di nuovo è un'altra «prima installazione» e aspetta la conferma.
    let (err, id7, hash7) = gesture(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }).unwrap_err();
    assert_eq!(reasons(&err), ["first_install"]);
    let r = confirm(&mut w, &cli, &id7, &hash7);
    assert_eq!(r["state"], "installed", "{r:#}");
    let id = id7;

    // Registro: ogni operazione ha la sua approvazione dell'utente e il suo esito; le attese sono annotate.
    let done = count(&w.app, "SELECT count(*) FROM installation WHERE state IN ('installed','disabled','removed')");
    assert_eq!(done, 8);
    assert_eq!(count(&w.app, "SELECT count(*) FROM approval WHERE subject_type = 'install_plan' AND decided_by = 'user' AND consumed_at IS NOT NULL"), 8);
    assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.confirmation_required'"), 5);
    assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.approval' AND outcome = 'ok'"), 8);
    assert_eq!(call(&mut w.app, "audit_verify", json!({}))["intact"], true);

    // Profilo «Bilanciato»: installare e riattivare chiedono conferma, disattivare no.
    call(&mut w.app, "settings_set", json!({"key": "default_autonomy_profile", "value": "balanced"}));
    let (r, id) = gesture(&mut w, &cli, Request::Disable { current: &id }).unwrap();
    assert_eq!(r["state"], "disabled");
    let (err, id6, hash6) = gesture(&mut w, &cli, Request::Enable { current: &id }).unwrap_err();
    assert_eq!(reasons(&err), ["install"]);
    assert_eq!(confirm(&mut w, &cli, &id6, &hash6)["state"], "installed");

    // Profilo «Assistito»: anche disattivare chiede conferma.
    call(&mut w.app, "settings_set", json!({"key": "default_autonomy_profile", "value": "assisted"}));
    let (err, _, _) = gesture(&mut w, &cli, Request::Disable { current: &id6 }).unwrap_err();
    assert_eq!(reasons(&err), ["install"]);

    // Un progetto più prudente del profilo generale vale per le installazioni in quel progetto.
    call(&mut w.app, "settings_set", json!({"key": "default_autonomy_profile", "value": "controlled_autonomy"}));
    let project = w.project_id.clone();
    call(&mut w.app, "project_update", json!({"id": project, "autonomy_profile": "assisted"}));
    let (err, _, _) = gesture(&mut w, &cli, Request::Install { package_id: &pkg, scope: Scope::Local, project_id: Some(&project) }).unwrap_err();
    assert_eq!(reasons(&err), ["install"]);
}
