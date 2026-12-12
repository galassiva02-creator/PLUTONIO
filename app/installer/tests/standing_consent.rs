//! T-42 (D-40, blueprint della Fase 9 §5-quinquies): regola generale delle autorizzazioni, con le
//! correzioni della 1.1.0 (D-54, D-56; T-53). Con il consenso permanente i componenti previsti e nominati
//! si approvano e si installano senza altre conferme **se non contengono programmi**; quelli con hook o
//! script restano in attesa del registro degli hook (1.5.0); un componente nuovo e una rimozione aspettano
//! sempre il sì.
mod common;

use common::*;
use plutonio_core::consent;
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_installer::{prepare, run_if_allowed, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};
use std::path::Path;

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

fn import(app: &mut App, dir: &Path, github: &str) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": dir.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
    // La prova usa cartelle locali: le collego all'indirizzo GitHub della scheda come farebbe un'importazione vera.
    app.store()
        .conn()
        .execute("UPDATE source_repository SET url = ?1 WHERE url NOT LIKE 'https://github.com/%' AND id = (SELECT source_repository_id FROM component ORDER BY rowid DESC LIMIT 1)", [github])
        .unwrap();
}

fn audit_all(app: &mut App) {
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
}

fn version_of(app: &mut App, name: &str, kind: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name && i["component_type"] == kind).unwrap_or_else(|| panic!("manca {kind} {name}: {r:#}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

fn expect(app: &App, id: &str, url: &str, components: Value) {
    let mut entry = json!({"id": id, "source": {"url": url, "commit": "1111111111111111111111111111111111111111"}});
    if !components.is_null() {
        entry["components"] = components;
    }
    app.store()
        .conn()
        .execute(
            "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, '2026-12-08T00:00:00Z')",
            rusqlite::params![id, entry.to_string()],
        )
        .unwrap();
}

fn reasons(e: &plutonio_core::AppError) -> Vec<String> {
    e.details["reasons"].as_array().map(|a| a.iter().map(|r| r.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

#[test]
fn t42_standard_setup_runs_without_extra_confirmations() {
    let (data, plug, skill, newp, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let clean = tempfile::tempdir().unwrap();
    // Plugin previsto senza programmi: solo skill.
    write(clean.path(), &[
        ("LICENSE", MIT),
        (".claude-plugin/plugin.json", "{\n  \"name\": \"pulito\",\n  \"version\": \"1.0.0\",\n  \"description\": \"Plugin previsto senza programmi\",\n  \"author\": { \"name\": \"Autore di prova\" }\n}\n"),
        ("skills/titoli/SKILL.md", "---\nname: titoli\ndescription: Propone tre titoli\n---\nProponi tre titoli brevi.\n"),
    ]);
    // Plugin previsto con un'azione automatica (hook) e uno script: «contiene programmi».
    write(plug.path(), &[
        ("LICENSE", MIT),
        (".claude-plugin/plugin.json", "{\n  \"name\": \"social-kit\",\n  \"version\": \"1.0.0\",\n  \"description\": \"Plugin previsto con programmi\",\n  \"author\": { \"name\": \"Autore di prova\" }\n}\n"),
        ("hooks/hooks.json", "{\"hooks\": {\"PostToolUse\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo fatto\"}]}]}}\n"),
        ("skills/didascalia/SKILL.md", "---\nname: didascalia\ndescription: Scrive una didascalia per un post\n---\nScrivi la didascalia, poi controllala con caption.py.\n"),
        ("skills/didascalia/caption.py", "print('controllo')\n"),
    ]);
    // Skill prevista con uno script accanto.
    write(skill.path(), &[
        ("LICENSE", MIT),
        ("skills/video-breve/SKILL.md", "---\nname: video-breve\ndescription: Prepara un video breve\n---\nPrepara il video con render.js.\n"),
        ("skills/video-breve/render.js", "console.log('render')\n"),
    ]);
    // Plugin NON previsto (caso A): resta in attesa del sì.
    write(newp.path(), &[
        ("LICENSE", MIT),
        (".claude-plugin/plugin.json", "{\n  \"name\": \"nuovo\",\n  \"version\": \"1.0.0\",\n  \"description\": \"Plugin nuovo\",\n  \"author\": { \"name\": \"Autore di prova\" }\n}\n"),
        ("skills/nuova/SKILL.md", "---\nname: nuova\ndescription: Una skill nuova\n---\nFai una cosa nuova.\n"),
    ]);
    let mut app = App::open(data.path()).unwrap();
    import(&mut app, plug.path(), "https://github.com/prova/social-kit");
    import(&mut app, skill.path(), "https://github.com/prova/video-skills");
    import(&mut app, newp.path(), "https://github.com/prova/nuovo");
    import(&mut app, clean.path(), "https://github.com/prova/pulito");
    audit_all(&mut app);
    expect(&app, "prova/social-kit", "https://github.com/prova/social-kit", json!([{"kind": "plugin", "name": "social-kit", "path": "."}]));
    expect(&app, "prova/video-skills/video-breve", "https://github.com/prova/video-skills/tree/main/skills/video-breve", Value::Null);
    expect(&app, "prova/pulito", "https://github.com/prova/pulito", json!([{"kind": "plugin", "name": "pulito", "path": "."}]));
    let pulito = version_of(&mut app, "pulito", "plugin");
    let kit = version_of(&mut app, "social-kit", "plugin");
    let video = version_of(&mut app, "video-breve", "skill");
    let nuovo = version_of(&mut app, "nuovo", "plugin");

    // Senza il consenso permanente non si approva nulla da solo.
    assert_eq!(consent::auto_approve(app.store_mut(), &kit).unwrap()["reason"], "no_consent");

    // Un solo gesto: «Prepara tutto».
    let c = consent::grant(app.store_mut()).unwrap();
    assert_eq!(consent::grant(app.store_mut()).unwrap()["id"], c["id"], "il consenso si registra una volta sola");
    let decided_by: String = app.store().conn().query_row("SELECT decided_by FROM approval WHERE id = ?1", [c["approval_id"].as_str().unwrap()], |r| r.get(0)).unwrap();
    assert_eq!(decided_by, "user", "il consenso è una decisione della persona");

    // Previsti: approvati in automatico (l'approvazione non è l'installazione). Nuovo: no (caso A).
    for v in [&kit, &video, &pulito] {
        let r = consent::auto_approve(app.store_mut(), v).unwrap();
        assert_eq!(r["approved"], true, "{r:#}");
    }
    let r = consent::auto_approve(app.store_mut(), &nuovo).unwrap();
    assert_eq!((r["approved"].clone(), r["reason"].clone()), (json!(false), json!("not_expected")));
    let state: String = app.store().conn().query_row("SELECT state FROM component_version WHERE id = ?1", [&nuovo], |r| r.get(0)).unwrap();
    assert_ne!(state, "approved");

    // Installazione: nessuna conferma, nemmeno per la prima installazione o i programmi dentro.
    // Claude Code vero in un profilo separato (come le prove della Fase 5); senza, la prova si ferma qui.
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: parte d'installazione di T-42 non eseguita");
        return;
    };
    let e = env(&cc, profile.path());
    let mut installed = vec![];
    // Senza programmi: nessuna conferma.
    let p = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: &pulito, scope: Scope::User, project_id: None }).unwrap_or_else(|x| panic!("{x}"));
    assert_eq!(p.preview["confirmation"]["needed"], false, "{:#}", p.preview);
    let r: Value = run_if_allowed(app.store_mut(), &e, &p.installation_id).unwrap_or_else(|x| panic!("{x}: {:?}", x.details));
    assert_eq!(r["state"], "installed", "{r:#}");
    installed.push(p.installation_id);
    // T-53 (D-56): con hook o script, anche col consenso, non si copia nulla.
    for v in [&kit, &video] {
        let err = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: v, scope: Scope::User, project_id: None }).unwrap_err();
        assert_eq!(err.details["adapter_code"], "UNSUPPORTED_COMPONENT_TYPE", "{err}: {}", err.details);
    }
    let mk = app.store().data_dir().join("claude-marketplace/plugins");
    assert!(!mk.join("social-kit").exists(), "nulla copiato");
    assert!(!std::fs::read_dir(&mk).unwrap().flatten().any(|d| d.path().join("skills/video-breve/render.js").exists()));

    // Il nuovo, anche approvato a mano, si installa solo dopo la conferma (prima installazione già fatta,
    // ma il profilo e le regole della Fase 5 valgono: niente consenso permanente).
    assert!(!consent::granted(app.store().conn(), &nuovo).unwrap());

    // Caso B: la rimozione aspetta sempre il sì.
    let p = prepare(app.store_mut(), &e, Request::Remove { current: &installed[0] }).unwrap();
    let err = run_if_allowed(app.store_mut(), &e, &p.installation_id).unwrap_err();
    assert_eq!(err.code, ErrorCode::ApprovalRequired);
    assert_eq!(reasons(&err), ["remove"]);

    // Ritirato il consenso, un componente con programmi non si installa più da solo.
    assert!(consent::revoke(app.store_mut()).unwrap());
    assert!(!consent::granted(app.store().conn(), &kit).unwrap());

    // Registro: il consenso e ogni approvazione automatica.
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action = 'consent.standing_granted'"), 1);
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action = 'component.auto_decided' AND outcome = 'ok'"), 3);
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action = 'consent.standing_revoked'"), 1);
}
