//! Prove della tappa 8.2 (blueprint della Fase 8, §9): P8-03…P8-06.
#![cfg(unix)]
mod common;
use common::*;
use plutonio_adapter_skills::install::{self, Request};
use plutonio_adapter_skills::runtime::{self, Env, Runtime, Target};
use plutonio_core::ErrorCode;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const INFO: &str = include_str!("../../../architecture/schemas/runtime-info.schema.json");
const PLAN: &str = include_str!("../../../architecture/schemas/skill-install-plan.schema.json");

struct World {
    cat: Cat,
    vs: Vec<(String, String)>,
    home: tempfile::TempDir,
    bin: tempfile::TempDir,
}

impl World {
    fn env(&self) -> Env {
        Env { home: self.home.path().to_path_buf(), path_var: Some(self.bin.path().join("bin").into_os_string()), codex_home: None }
    }
    fn gemini_dir(&self) -> PathBuf {
        self.home.path().join(".gemini/skills")
    }
}

/// Gemini CLI finto installato come lo installa npm su Linux: `<prefisso>/bin/gemini` e `<prefisso>/lib/node_modules/@google/gemini-cli`.
fn world(profile: &str) -> World {
    let (mut cat, vs) = catalog();
    call(&mut cat.app, "settings_set", json!({"key": "default_autonomy_profile", "value": profile}));
    let (home, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(bin.path(), &[
        ("bin/gemini", "#!/bin/sh\necho 'non deve partire' > \"$(dirname \"$0\")/../avviato\"\n"),
        ("lib/node_modules/@google/gemini-cli/package.json", "{\"name\": \"@google/gemini-cli\", \"version\": \"0.72.1\"}"),
    ]);
    std::fs::write(home.path().join("segreto-non-letto.json"), "{\"token\": \"sk-finto-1234567890\"}").unwrap();
    World { cat, vs, home, bin }
}

fn plan(w: &mut World, req: Request) -> Value {
    let env = w.env();
    let p = install::plan(w.cat.app.store(), &env, &req).unwrap();
    check(PLAN, &p["plan"]);
    p
}

fn apply(w: &mut World, p: &Value, confirmed: bool) -> plutonio_core::error::Result<Value> {
    install::apply(w.cat.app.store_mut(), p["plan_id"].as_str().unwrap(), p["plan_hash"].as_str().unwrap(), confirmed)
}

fn count(w: &World, sql: &str) -> i64 {
    w.cat.app.store().conn().query_row(sql, [], |r| r.get(0)).unwrap()
}

/// P8-03 — rilevamento senza avviare nulla e senza leggere credenziali.
#[test]
fn p8_03_detection() {
    let w = world("controlled_autonomy");
    let list = runtime::detect_all(w.cat.app.store(), &w.env()).unwrap();
    for i in &list {
        check(INFO, i);
    }
    let g = &list[0];
    assert_eq!((g["runtime"].as_str(), g["found"].as_bool(), g["version"].as_str()), (Some("gemini_cli"), Some(true), Some("0.72.1")));
    assert_eq!(g["capabilities"]["install_skill"], "supported");
    assert_eq!(g["capabilities"]["list_skills"], "not_verified");
    let c = &list[1];
    assert_eq!((c["found"].as_bool(), &c["version"]), (Some(false), &Value::Null));
    assert!(!w.bin.path().join("avviato").exists(), "l'eseguibile non è stato avviato");
    // Versione illeggibile: trovato, versione ignota.
    std::fs::write(w.bin.path().join("lib/node_modules/@google/gemini-cli/package.json"), "non json").unwrap();
    let g = runtime::detect(&w.env(), Runtime::Gemini, "2026-12-07T22:00:00Z");
    check(INFO, &g);
    assert_eq!((g["found"].as_bool(), &g["version"]), (Some(true), &Value::Null));
    let n = count(&w, "SELECT count(*) FROM runtime WHERE id IN ('gemini_cli','codex')");
    assert_eq!(n, 2);
}

/// P8-04 — anteprima, conferma, copia, impronte, registro; cartella comune con due lettori.
#[test]
fn p8_04_install() {
    let mut w = world("balanced");
    runtime::detect_all(w.cat.app.store(), &w.env()).unwrap();
    let vid = v(&w.vs, "conta-parole").to_string();
    let p = plan(&mut w, Request::Install { version_id: vid.clone(), runtime: Runtime::Gemini, target: Target::GeminiOwn, project_id: None });
    assert_eq!((p["needs_confirmation"].as_bool(), p["plan"]["existing"].as_str()), (Some(true), Some("none")), "Bilanciato chiede conferma");
    assert_eq!(p["preview"]["readers_found"], json!(["gemini_cli"]));
    assert!(!w.gemini_dir().join("conta-parole").exists(), "il piano non scrive nulla");
    assert_eq!(apply(&mut w, &p, false).unwrap_err().code, ErrorCode::ApprovalRequired);
    let bad = install::apply(w.cat.app.store_mut(), p["plan_id"].as_str().unwrap(), "sha256:0000000000000000000000000000000000000000000000000000000000000000", true);
    assert_eq!(bad.unwrap_err().code, ErrorCode::ApprovalMismatch);
    let r = apply(&mut w, &p, true).unwrap();
    assert_eq!((r["state"].as_str(), r["health"]["status"].as_str()), (Some("installed"), Some("ok")));
    let skill = std::fs::read_to_string(w.gemini_dir().join("conta-parole/SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: conta-parole\n"));
    assert!(w.gemini_dir().join("conta-parole/LICENSE").is_file());
    assert_eq!(apply(&mut w, &p, true).unwrap_err().code, ErrorCode::Conflict, "un piano si usa una volta");
    assert_eq!(count(&w, "SELECT count(*) FROM approval WHERE subject_type = 'skill_install_plan'"), 1);
    assert_eq!(count(&w, "SELECT count(*) FROM audit_event WHERE action = 'skill.install' AND outcome = 'ok'"), 1);
    let h = install::check(w.cat.app.store(), r["installation_id"].as_str().unwrap()).unwrap();
    assert_eq!((h["status"].as_str(), h["seen_by_runtime"].as_str()), (Some("ok"), Some("not_verified")));

    // Cartella comune: due programmi la leggono, conferma anche con «Autonomo controllato».
    call(&mut w.cat.app, "settings_set", json!({"key": "default_autonomy_profile", "value": "controlled_autonomy"}));
    let p = plan(&mut w, Request::Install { version_id: vid.clone(), runtime: Runtime::Codex, target: Target::SharedAgents, project_id: None });
    assert_eq!(p["plan"]["readers"], json!(["gemini_cli", "codex"]));
    assert_eq!(p["needs_confirmation"], true);
    // Con «Autonomo controllato» la propria cartella di Gemini parte dopo il gesto.
    std::fs::remove_dir_all(w.gemini_dir().join("conta-parole")).unwrap();
    let p2 = plan(&mut w, Request::Install { version_id: vid.clone(), runtime: Runtime::Gemini, target: Target::GeminiOwn, project_id: None });
    assert_eq!(p2["needs_confirmation"], false);
    // Cartella sbagliata per il programma, componente con script, skill non portabile: rifiutati.
    let env = w.env();
    assert!(install::plan(w.cat.app.store(), &env, &Request::Install { version_id: vid.clone(), runtime: Runtime::Gemini, target: Target::CodexOwn, project_id: None }).is_err());
    for name in ["con-script", "Nome-Sbagliato", "senza-licenza"] {
        let e = install::plan(w.cat.app.store(), &env, &Request::Install { version_id: v(&w.vs, name).to_string(), runtime: Runtime::Gemini, target: Target::GeminiOwn, project_id: None });
        assert!(e.is_err(), "{name}");
    }
}

/// P8-04 e P8-05 — una skill non di Plutonio già presente: messa da parte, rimessa alla rimozione;
/// disattiva, riattiva; file cambiato a mano non tolto (T-11).
#[test]
fn p8_05_lifecycle() {
    let mut w = world("controlled_autonomy");
    let vid = v(&w.vs, "conta-parole").to_string();
    write(&w.gemini_dir(), &[("conta-parole/SKILL.md", "---\nname: conta-parole\ndescription: la mia versione\n---\nMia.\n")]);
    let p = plan(&mut w, Request::Install { version_id: vid.clone(), runtime: Runtime::Gemini, target: Target::GeminiOwn, project_id: None });
    assert_eq!((p["plan"]["existing"].as_str(), p["needs_confirmation"].as_bool()), (Some("foreign"), Some(true)));
    assert!(!p["preview"]["warnings"].as_array().unwrap().is_empty());
    let r = apply(&mut w, &p, true).unwrap();
    let id = r["installation_id"].as_str().unwrap().to_string();
    let dir = w.gemini_dir().join("conta-parole");
    assert!(!std::fs::read_to_string(dir.join("SKILL.md")).unwrap().contains("la mia versione"));

    let p = plan(&mut w, Request::Disable { installation_id: id.clone() });
    let r = apply(&mut w, &p, false).unwrap();
    assert_eq!(r["state"], "disabled");
    assert!(!dir.exists(), "Gemini non la vede più");
    let id = r["installation_id"].as_str().unwrap().to_string();
    let p = plan(&mut w, Request::Enable { installation_id: id.clone() });
    let r = apply(&mut w, &p, false).unwrap();
    assert_eq!((r["state"].as_str(), r["health"]["status"].as_str()), (Some("installed"), Some("ok")));
    let id = r["installation_id"].as_str().unwrap().to_string();
    assert_eq!(install::list(w.cat.app.store()).unwrap().len(), 1);

    // File cambiato a mano + file aggiunto a mano.
    std::fs::write(dir.join("esempi.md"), "cambiato a mano").unwrap();
    std::fs::write(dir.join("mio.md"), "mio").unwrap();
    let p = plan(&mut w, Request::Remove { installation_id: id.clone() });
    assert_eq!(p["needs_confirmation"], true, "la rimozione chiede sempre conferma");
    assert_eq!(p["preview"]["warnings"].as_array().unwrap().len(), 2, "{p:#}");
    let r = apply(&mut w, &p, true).unwrap();
    assert_eq!(r["state"], "removed");
    assert!(dir.join("esempi.md").is_file() && dir.join("mio.md").is_file(), "file non di Plutonio o cambiati: restano");
    assert!(!dir.join("SKILL.md").exists() || std::fs::read_to_string(dir.join("SKILL.md")).unwrap().contains("la mia versione"));
    assert!(install::list(w.cat.app.store()).unwrap().is_empty());

    // Senza modifiche a mano la versione di prima torna al suo posto.
    let mut w = world("controlled_autonomy");
    write(&w.gemini_dir(), &[("conta-parole/SKILL.md", "---\nname: conta-parole\ndescription: la mia versione\n---\nMia.\n")]);
    let vid = v(&w.vs, "conta-parole").to_string();
    let p = plan(&mut w, Request::Install { version_id: vid, runtime: Runtime::Gemini, target: Target::GeminiOwn, project_id: None });
    let id = apply(&mut w, &p, true).unwrap()["installation_id"].as_str().unwrap().to_string();
    let p = plan(&mut w, Request::Remove { installation_id: id });
    apply(&mut w, &p, true).unwrap();
    assert!(std::fs::read_to_string(w.gemini_dir().join("conta-parole/SKILL.md")).unwrap().contains("la mia versione"), "rimessa com'era");
}

/// P8-06 — guasto a metà installazione: nulla cambia, la skill che c'era resta, lo stato lo dice.
#[test]
fn p8_06_failure_leaves_everything_as_it_was() {
    let mut w = world("controlled_autonomy");
    write(&w.gemini_dir(), &[("conta-parole/SKILL.md", "mia\n")]);
    let vid = v(&w.vs, "conta-parole").to_string();
    let p = plan(&mut w, Request::Install { version_id: vid, runtime: Runtime::Gemini, target: Target::GeminiOwn, project_id: None });
    // La copia di sicurezza non si può fare: un file occupa il posto della cartella.
    std::fs::write(w.cat.data().join("skill-backups"), "occupato").unwrap();
    assert!(apply(&mut w, &p, true).is_err());
    assert_eq!(std::fs::read_to_string(w.gemini_dir().join("conta-parole/SKILL.md")).unwrap(), "mia\n");
    let leftovers: Vec<_> = std::fs::read_dir(w.gemini_dir()).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(leftovers.len(), 1, "nessuna cartella temporanea rimasta: {leftovers:?}");
    assert_eq!(count(&w, "SELECT count(*) FROM skill_installation WHERE state = 'failed' AND error_json IS NOT NULL"), 1);
    assert_eq!(count(&w, "SELECT count(*) FROM audit_event WHERE action = 'skill.install' AND outcome = 'failed'"), 1);
    let _ = Path::new("");
}
