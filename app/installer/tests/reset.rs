//! T-150 (1.8.7, D-69): dopo «Ripristina» anche ciò che aveva installato Plutonio risulta tolto nei suoi dati, così
//! «Prepara tutto» lo rimette: un'installazione nuova dello stesso pacchetto riesce (l'elenco `plutonio-local` si
//! riaggiunge da solo). Claude Code vero, profilo separato.
mod common;

use common::*;
use plutonio_installer::{approve, execute, prepare, reset, Request};
use plutonio_model::Scope;

fn install(w: &mut World, cli: &dyn plutonio_model::PluginCli) -> serde_json::Value {
    let e = env(cli, &w.profile);
    let pkg = w.package_id.clone();
    let p = prepare(w.app.store_mut(), &e, Request::Install { package_id: &pkg, scope: Scope::User, project_id: None }).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    execute(w.app.store_mut(), &e, &p.installation_id).unwrap()
}

#[test]
fn t150_plutonio_installs_marked_removed_and_reinstallable() {
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: prova con Claude Code vero non eseguita");
        return;
    };
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let r = install(&mut w, &cc);
    assert_eq!(r["state"], "installed", "{r:#}");
    assert_eq!(count(&w.app, "SELECT count(*) FROM installation WHERE state = 'installed'"), 1);

    let e = env(&cc, &w.profile);
    let pv = reset::preview(w.app.store(), &e).unwrap();
    assert_eq!(pv["items"]["plugins"][0]["origin"], "plutonio", "{pv:#}");
    let hash = pv["hash"].as_str().unwrap().to_string();
    let done = reset::apply(w.app.store_mut(), &e, &hash, "RIPRISTINA").unwrap();
    assert_eq!(done["ok"], true, "{done:#}");
    assert_eq!(count(&w.app, "SELECT count(*) FROM installation WHERE state = 'installed'"), 0);
    assert_eq!(count(&w.app, "SELECT count(*) FROM installation WHERE state = 'removed'"), 1);

    // «Rimetti com'era»: tornano il plugin in Claude Code, la cartella nell'elenco di Plutonio e i suoi dati.
    let back = reset::restore(w.app.store_mut(), &e, done["id"].as_str().unwrap(), true).unwrap();
    assert_eq!(back["ok"], true, "{back:#}");
    assert_eq!(count(&w.app, "SELECT count(*) FROM installation WHERE state = 'installed'"), 1);
    let pv = reset::preview(w.app.store(), &e).unwrap();
    assert_eq!(pv["counts"]["plugins"], 1, "{pv:#}");

    // Di nuovo vuoto, poi «Prepara tutto» usa la stessa installazione: riesce da zero.
    let done = reset::apply(w.app.store_mut(), &e, pv["hash"].as_str().unwrap(), "RIPRISTINA").unwrap();
    assert_eq!(done["ok"], true, "{done:#}");
    let again = install(&mut w, &cc);
    assert_eq!(again["state"], "installed", "{again:#}");
}
