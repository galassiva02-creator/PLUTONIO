//! «Prepara tutto» sul PC (2026-12-08): forme comuni dei repository della base che la prima prova vera
//! non installava. Con il consenso permanente (D-40) Plutonio adatta la copia: voce di marketplace senza
//! plugin.json (`anthropics/skills`), versione o autore mancanti, collegamenti; una scheda «marketplace»
//! non copre più i suoi plugin, e la scheda più precisa vince.
mod common;

use common::*;
use plutonio_core::consent;
use plutonio_core::ipc::App;
use plutonio_installer::{outside_base, prepare, run_if_allowed, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};
use std::path::Path;

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

fn import(app: &mut App, dir: &Path, github: &str) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": dir.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
    app.store()
        .conn()
        .execute("UPDATE source_repository SET url = ?1 WHERE url NOT LIKE 'https://github.com/%' AND id = (SELECT source_repository_id FROM component ORDER BY rowid DESC LIMIT 1)", [github])
        .unwrap();
}

fn versions(app: &mut App, name: &str, kind: &str) -> Vec<String> {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    r["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["name"] == name && i["component_type"] == kind)
        .map(|i| call(app, "component_get", json!({"id": i["id"]}))["version_id"].as_str().unwrap().to_string())
        .collect()
}

/// Dalla 1.1.0 una scheda sull'intero repository copre solo i componenti nominati (`components`, D-54) e
/// approva in automatico solo con un commit fissato.
fn expect(app: &App, id: &str, url: &str, technical_type: &str, components: Value) {
    let mut entry = json!({"id": id, "source": {"url": url, "commit": "1111111111111111111111111111111111111111"}, "technical_type": technical_type});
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

#[test]
fn base_repository_shapes_install_with_standing_consent() {
    let (data, skills, loose, market, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // Come anthropics/skills: più voci di marketplace sulla stessa cartella, senza plugin.json.
    write(skills.path(), &[
        ("LICENSE", MIT),
        (".claude-plugin/marketplace.json", r#"{"name": "skill-di-prova", "owner": {"name": "Autore"}, "plugins": [
            {"name": "document-skills", "source": "./", "strict": false, "description": "Documenti", "skills": ["./skills/pdf", "./skills/xlsx"]},
            {"name": "example-skills", "source": "./", "strict": false, "description": "Esempi", "skills": ["./skills/arte"]},
            {"name": "claude-api", "source": "./", "strict": false, "description": "API", "skills": ["./skills/claude-api"]}]}"#),
        ("skills/claude-api/SKILL.md", "---\nname: claude-api\ndescription: Usa l'API\n---\nAPI.\n"),
        ("skills/pdf/SKILL.md", "---\nname: pdf\ndescription: Lavora con i PDF\n---\nUsa i PDF.\n"),
        ("skills/xlsx/SKILL.md", "---\nname: xlsx\ndescription: Lavora con i fogli di calcolo\n---\nUsa i fogli.\n"),
        ("skills/arte/SKILL.md", "---\nname: arte\ndescription: Disegni generativi\n---\nDisegna.\n"),
    ]);
    // Plugin senza versione e senza autore (validate --strict lo rifiuterebbe), con un collegamento.
    write(loose.path(), &[
        ("LICENSE", MIT),
        ("AGENTS.md", "Istruzioni per gli agenti.\n"),
        (".claude-plugin/plugin.json", "{\"name\": \"emil\", \"description\": \"Skill di design\"}\n"),
        ("skills/rifinitura/SKILL.md", "---\nname: rifinitura\ndescription: Rifinisce le interfacce\n---\nRifinisci.\n"),
    ]);
    #[cfg(unix)]
    std::os::unix::fs::symlink("AGENTS.md", loose.path().join("CLAUDE.md")).unwrap();
    // Un marketplace intero: i suoi plugin non sono componenti previsti, tranne quello con la sua scheda.
    write(market.path(), &[
        ("LICENSE", MIT),
        ("plugins/lsp-di-prova/.claude-plugin/plugin.json", "{\"name\": \"lsp-di-prova\", \"version\": \"1.0.0\", \"description\": \"LSP\", \"author\": {\"name\": \"A\"}}\n"),
        ("plugins/lsp-di-prova/skills/lsp/SKILL.md", "---\nname: lsp\ndescription: Un LSP\n---\nLSP.\n"),
        ("plugins/plugin-dev/.claude-plugin/plugin.json", "{\"name\": \"plugin-dev\", \"version\": \"1.0.0\", \"description\": \"Kit\", \"author\": {\"name\": \"A\"}}\n"),
        ("plugins/plugin-dev/skills/kit/SKILL.md", "---\nname: kit\ndescription: Kit per plugin\n---\nKit.\n"),
    ]);
    // Come HyperFrames: plugin.json nella radice e una seconda voce, più vecchia, sulla stessa cartella.
    let frames = tempfile::tempdir().unwrap();
    write(frames.path(), &[
        ("LICENSE", MIT),
        (".claude-plugin/plugin.json", "{\"name\": \"frames\", \"version\": \"1.0.0\", \"description\": \"Video\"}\n"),
        (".claude-plugin/marketplace.json", r#"{"name": "frames", "owner": {"name": "A"}, "plugins": [
            {"name": "frames", "source": "./", "description": "Tutto"},
            {"name": "core-frames", "source": "./", "description": "Vecchia", "skills": ["./skills/video"]}]}"#),
        ("skills/video/SKILL.md", "---\nname: video\ndescription: Video da HTML\n---\nVideo.\n"),
    ]);
    let mut app = App::open(data.path()).unwrap();
    import(&mut app, frames.path(), "https://github.com/prova/frames");
    import(&mut app, skills.path(), "https://github.com/prova/skills");
    import(&mut app, loose.path(), "https://github.com/prova/emil");
    import(&mut app, market.path(), "https://github.com/prova/official");
    let run = call(&mut app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(&mut app, "audit_status", "run_id", run["id"].as_str().unwrap());
    let plugin = |name: &str| json!({"kind": "plugin", "name": name, "path": "."});
    expect(&app, "prova/skills", "https://github.com/prova/skills", "skill_pack", json!([plugin("document-skills"), plugin("claude-api")]));
    expect(&app, "prova/frames", "https://github.com/prova/frames", "plugin", json!([plugin("frames"), plugin("core-frames")]));
    expect(&app, "prova/emil", "https://github.com/prova/emil", "plugin", json!([plugin("emil")]));
    expect(&app, "prova/official", "https://github.com/prova/official", "marketplace", Value::Null);
    expect(&app, "prova/official/plugins/plugin-dev", "https://github.com/prova/official/tree/main/plugins/plugin-dev", "plugin", Value::Null);

    let docs = versions(&mut app, "document-skills", "plugin");
    let api = versions(&mut app, "claude-api", "plugin");
    let frames_v = versions(&mut app, "frames", "plugin");
    let core = versions(&mut app, "core-frames", "plugin");
    let emil = versions(&mut app, "emil", "plugin");
    let lsp = versions(&mut app, "lsp-di-prova", "plugin");
    let dev = versions(&mut app, "plugin-dev", "plugin");
    assert_eq!((docs.len(), emil.len(), lsp.len(), dev.len()), (1, 1, 1, 1));

    // La scheda più precisa vince; la scheda «marketplace» non copre i suoi plugin.
    let conn = app.store().conn();
    assert_eq!(consent::expected_for(conn, &dev[0]).unwrap().as_deref(), Some("prova/official/plugins/plugin-dev"));
    assert_eq!(consent::expected_for(conn, &lsp[0]).unwrap(), None);
    assert_eq!(consent::expected_for(conn, &docs[0]).unwrap().as_deref(), Some("prova/skills"));
    // «example-skills» non è nominata: stessa fonte, ma resta nel catalogo (D-54 punto 4).
    let ex = versions(&mut app, "example-skills", "plugin");
    assert!(matches!(consent::expected_match(app.store().conn(), &ex[0]).unwrap(), Some(consent::Match::Unnamed(_))));

    consent::grant(app.store_mut()).unwrap();
    for v in [&docs[0], &emil[0], &dev[0], &api[0], &frames_v[0], &core[0]] {
        assert_eq!(consent::auto_approve(app.store_mut(), v).unwrap()["approved"], true);
    }
    assert_eq!(consent::auto_approve(app.store_mut(), &lsp[0]).unwrap()["reason"], "not_expected");

    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: parte d'installazione non eseguita");
        return;
    };
    let e = env(&cc, profile.path());
    for v in [&docs[0], &emil[0], &api[0], &frames_v[0]] {
        let p = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: v, scope: Scope::User, project_id: None }).unwrap_or_else(|x| panic!("{x}: {}", x.details));
        let r: Value = run_if_allowed(app.store_mut(), &e, &p.installation_id).unwrap_or_else(|x| panic!("{x}: {:?}", x.details));
        assert_eq!(r["state"], "installed", "{r:#}");
    }
    let mk = app.store().data_dir().join("claude-marketplace/plugins");
    let manifest: Value = serde_json::from_slice(&std::fs::read(mk.join("document-skills/.claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!((manifest["name"].clone(), manifest["version"].clone()), (json!("document-skills"), json!("0.0.0")));
    assert!(mk.join("document-skills/skills/pdf/SKILL.md").exists() && mk.join("document-skills/skills/xlsx/SKILL.md").exists());
    assert!(!mk.join("document-skills/skills/arte").exists(), "solo le skill della voce");
    let manifest: Value = serde_json::from_slice(&std::fs::read(mk.join("emil/.claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!(manifest["version"], "0.0.0");
    assert!(!mk.join("emil/CLAUDE.md").exists(), "i collegamenti non si copiano");

    // Nome riservato ad Anthropic: prende il prefisso «plutonio-».
    assert!(mk.join("plutonio-claude-api/skills/claude-api/SKILL.md").exists());
    // La voce vecchia sulla stessa cartella è un doppione: si salta, con il motivo.
    let e2 = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: &core[0], scope: Scope::User, project_id: None }).unwrap_err();
    assert_eq!(e2.details["duplicate"], true, "{e2}");
    assert!(e2.message.contains("«frames»"), "{e2}");

    // Fuori dalla base: niente finché la base copre tutto quello che è installato.
    assert!(outside_base(app.store()).unwrap().is_empty());
    // Se la scheda della fonte sparisce (come dopo la correzione sul marketplace intero), la proposta compare.
    app.store().conn().execute("UPDATE expected_component SET entry_json = json_set(entry_json, '$.technical_type', 'marketplace') WHERE id = 'prova/emil'", []).unwrap();
    let out = outside_base(app.store()).unwrap();
    assert_eq!(out.iter().map(|o| o["plugin"].as_str().unwrap()).collect::<Vec<_>>(), ["emil"]);
}
