//! Plutonio 1.1.0 «Messa in sicurezza» (specs/release-1.1-blueprint.md §3–§5): T-48, T-52, T-53.
//! Claude Code finto (nessun programma esterno), dati in cartelle temporanee.
mod common;

use common::*;
use plutonio_core::consent::{self, Match};
use plutonio_core::ipc::App;
use plutonio_installer::{prepare, Request};
use plutonio_model::Scope;
use serde_json::{json, Value};
use std::path::Path;

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";
const SHA: &str = "1111111111111111111111111111111111111111";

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

fn audit_all(app: &mut App) {
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
}

fn version_of(app: &mut App, name: &str, kind: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name && i["component_type"] == kind).unwrap_or_else(|| panic!("manca {kind} {name}: {r:#}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

fn expect(app: &App, id: &str, url: &str, commit: &str, extra: Value) {
    let mut entry = json!({"id": id, "source": {"url": url, "commit": commit}});
    for (k, v) in extra.as_object().cloned().unwrap_or_default() {
        entry[k] = v;
    }
    app.store()
        .conn()
        .execute("INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'ecosystem', ?2, '2026-12-12T00:00:00Z')", rusqlite::params![id, entry.to_string()])
        .unwrap();
}

fn plugin_json(name: &str) -> String {
    format!("{{\"name\": \"{name}\", \"version\": \"1.0.0\", \"description\": \"Plugin {name}\", \"author\": {{\"name\": \"Autore di prova\"}}}}\n")
}

/// T-48: `expected_for` per nome (D-54 punto 4).
#[test]
fn t48_expected_for_named_components_only() {
    let (data, repo, sub) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (pa, pb) = (plugin_json("alfa"), plugin_json("beta"));
    write(repo.path(), &[
        ("LICENSE", MIT),
        ("plugins/alfa/.claude-plugin/plugin.json", &pa),
        ("plugins/alfa/skills/uno/SKILL.md", "---\nname: uno\ndescription: Uno\n---\nUno.\n"),
        ("plugins/beta/.claude-plugin/plugin.json", &pb),
        ("skills/sciolta/SKILL.md", "---\nname: sciolta\ndescription: Sciolta\n---\nSciolta.\n"),
        ("skills/altra/SKILL.md", "---\nname: altra\ndescription: Altra\n---\nAltra.\n"),
    ]);
    write(sub.path(), &[("LICENSE", MIT), ("plugins/gamma/.claude-plugin/plugin.json", &plugin_json("gamma"))]);
    let mut app = App::open(data.path()).unwrap();
    import(&mut app, repo.path(), "https://github.com/prova/intero");
    import(&mut app, sub.path(), "https://github.com/prova/sotto");
    audit_all(&mut app);
    let (alfa, beta, uno, sciolta, altra, gamma) = (
        version_of(&mut app, "alfa", "plugin"), version_of(&mut app, "beta", "plugin"), version_of(&mut app, "uno", "skill"),
        version_of(&mut app, "sciolta", "skill"), version_of(&mut app, "altra", "skill"), version_of(&mut app, "gamma", "plugin"),
    );
    // Scheda sull'intero repository senza `components`: non copre nulla.
    expect(&app, "prova/intero", "https://github.com/prova/intero", SHA, json!({}));
    let conn = app.store().conn();
    for v in [&alfa, &beta, &uno, &sciolta] {
        assert_eq!(consent::expected_for(conn, v).unwrap(), None);
        assert_eq!(consent::expected_match(conn, v).unwrap(), Some(Match::Unnamed("prova/intero".into())));
    }
    // Con `components`: solo i nominati e le parti dei plugin nominati.
    conn.execute("UPDATE expected_component SET entry_json = json_set(entry_json, '$.components', json(?1)) WHERE id = 'prova/intero'",
        [json!([{"kind": "plugin", "name": "alfa", "path": "plugins/alfa"}, {"kind": "skill", "name": "sciolta", "path": "skills/sciolta"}]).to_string()]).unwrap();
    assert_eq!(consent::expected_match(conn, &alfa).unwrap(), Some(Match::Named("prova/intero".into())));
    assert_eq!(consent::expected_match(conn, &sciolta).unwrap(), Some(Match::Named("prova/intero".into())));
    assert_eq!(consent::expected_match(conn, &uno).unwrap(), Some(Match::Part("prova/intero".into())));
    assert_eq!(consent::expected_match(conn, &beta).unwrap(), Some(Match::Unnamed("prova/intero".into())));
    assert_eq!(consent::expected_for(conn, &altra).unwrap(), None);
    // Nome giusto ma percorso sbagliato: non vale.
    conn.execute("UPDATE expected_component SET entry_json = json_set(entry_json, '$.components', json(?1)) WHERE id = 'prova/intero'",
        [json!([{"kind": "plugin", "name": "alfa", "path": "plugins/beta"}]).to_string()]).unwrap();
    assert_eq!(consent::expected_for(conn, &alfa).unwrap(), None);
    // Sottocartella: invariata. Marketplace e solo riferimento: nulla.
    expect(&app, "prova/sotto/gamma", "https://github.com/prova/sotto/tree/main/plugins/gamma", SHA, json!({}));
    let conn = app.store().conn();
    assert_eq!(consent::expected_for(conn, &gamma).unwrap().as_deref(), Some("prova/sotto/gamma"));
    conn.execute("UPDATE expected_component SET entry_json = json_set(entry_json, '$.install_mode', 'reference_only') WHERE id = 'prova/sotto/gamma'", []).unwrap();
    assert_eq!(consent::expected_for(conn, &gamma).unwrap(), None);
    // Voce senza commit fissato: nessuna approvazione automatica nuova.
    conn.execute("UPDATE expected_component SET entry_json = json_set(entry_json, '$.components', json(?1), '$.source.commit', 'unknown') WHERE id = 'prova/intero'",
        [json!([{"kind": "plugin", "name": "alfa", "path": "plugins/alfa"}]).to_string()]).unwrap();
    consent::grant(app.store_mut()).unwrap();
    let r = consent::auto_approve(app.store_mut(), &alfa).unwrap();
    assert_eq!((r["approved"].clone(), r["reason"].clone()), (json!(false), json!("no_pinned_commit")), "{r:#}");
    app.store().conn().execute("UPDATE expected_component SET entry_json = json_set(entry_json, '$.source.commit', ?1) WHERE id = 'prova/intero'", [SHA]).unwrap();
    assert_eq!(consent::auto_approve(app.store_mut(), &alfa).unwrap()["approved"], true);
    // Un componente non nominato non si approva da solo.
    assert_eq!(consent::auto_approve(app.store_mut(), &beta).unwrap()["reason"], "not_named");
}

/// T-52: una radice di prova, di esempio o di cache non si installa mai, approvata a mano o col consenso.
#[test]
fn t52_fixture_roots_are_never_installable() {
    let (data, repo, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let skill = "---\nname: aiuto\ndescription: Aiuta\n---\nAiuta.\n";
    write(repo.path(), &[
        ("LICENSE", MIT),
        ("tests/fixtures/x/risky-plugin/.claude-plugin/plugin.json", &plugin_json("risky-plugin")),
        ("tests/fixtures/x/risky-plugin/skills/aiuto/SKILL.md", skill),
        ("x/.claude/plugins/cache/example-market/formatter/.claude-plugin/plugin.json", &plugin_json("formatter")),
        ("x/.claude/plugins/cache/example-market/formatter/skills/aiuto/SKILL.md", skill),
    ]);
    let mut app = App::open(data.path()).unwrap();
    import(&mut app, repo.path(), "https://github.com/prova/campioni");
    audit_all(&mut app);
    let risky = version_of(&mut app, "risky-plugin", "plugin");
    let formatter = version_of(&mut app, "formatter", "plugin");
    // Anche se la scheda li nominasse, col consenso non si approvano.
    expect(&app, "prova/campioni", "https://github.com/prova/campioni", SHA, json!({"components": [
        {"kind": "plugin", "name": "risky-plugin", "path": "tests/fixtures/x/risky-plugin"},
        {"kind": "plugin", "name": "formatter", "path": "x/.claude/plugins/cache/example-market/formatter"}]}));
    consent::grant(app.store_mut()).unwrap();
    for v in [&risky, &formatter] {
        let r = consent::auto_approve(app.store_mut(), v).unwrap();
        assert_eq!((r["approved"].clone(), r["reason"].clone()), (json!(false), json!("fixture_root")), "{r:#}");
        // Approvata «a mano» (forzata nei dati): l'installatore rifiuta comunque.
        // Il database stesso rifiuta di approvare una versione bloccata (S-10): si prova lo stesso l'installazione.
        let _ = app.store().conn().execute("UPDATE component_version SET state = 'approved' WHERE id = ?1", [v]);
        let cli = fake(profile.path());
        let e = env(&cli, profile.path());
        let err = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: v, scope: Scope::User, project_id: None }).unwrap_err();
        assert_eq!(err.details["adapter_code"], "FIXTURE_COMPONENT", "{err}: {}", err.details);
        assert!(err.message.contains("file di prova"), "{err}");
    }
    assert_eq!(count(&app, "SELECT count(*) FROM audit_event WHERE action = 'install.refused' AND details LIKE '%FIXTURE_COMPONENT%'"), 2);
    assert!(!app.store().data_dir().join("claude-marketplace/plugins/risky-plugin").exists());
}

/// T-53: col consenso si copia solo un plugin senza parti eseguibili; un file cambiato dopo la verifica è rifiutato.
#[test]
fn t53_granted_copy_checks_executable_parts_and_hashes() {
    let (data, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let skill = "---\nname: aiuto\ndescription: Aiuta\n---\nAiuta.\n";
    let repos: Vec<(&str, Vec<(&str, String)>)> = vec![
        ("solo-skill", vec![(".claude-plugin/plugin.json", plugin_json("solo-skill")), ("skills/aiuto/SKILL.md", skill.into())]),
        ("con-hook", vec![(".claude-plugin/plugin.json", plugin_json("con-hook")), ("skills/aiuto/SKILL.md", skill.into()),
            ("hooks/hooks.json", "{\"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo fatto\"}]}]}}\n".into())]),
        ("con-mcp", vec![(".claude-plugin/plugin.json", plugin_json("con-mcp")), ("skills/aiuto/SKILL.md", skill.into()),
            (".mcp.json", "{\"mcpServers\": {\"srv\": {\"command\": \"npx\", \"args\": [\"-y\", \"pacchetto-di-prova\"]}}}\n".into())]),
        ("con-bin", vec![(".claude-plugin/plugin.json", plugin_json("con-bin")), ("skills/aiuto/SKILL.md", skill.into()), ("bin/ls", "testo inerte\n".into())]),
        ("cambiato", vec![(".claude-plugin/plugin.json", plugin_json("cambiato")), ("skills/aiuto/SKILL.md", skill.into())]),
    ];
    let mut app = App::open(data.path()).unwrap();
    let mut dirs = vec![];
    for (name, files) in &repos {
        let d = tempfile::tempdir().unwrap();
        let mut all: Vec<(&str, &str)> = files.iter().map(|(p, c)| (*p, c.as_str())).collect();
        all.push(("LICENSE", MIT));
        write(d.path(), &all);
        import(&mut app, d.path(), &format!("https://github.com/prova/{name}"));
        dirs.push(d);
    }
    audit_all(&mut app);
    consent::grant(app.store_mut()).unwrap();
    let cli = fake(profile.path());
    let e = env(&cli, profile.path());
    for (name, _) in &repos {
        expect(&app, &format!("prova/{name}"), &format!("https://github.com/prova/{name}"), SHA, json!({"components": [{"kind": "plugin", "name": name, "path": "."}]}));
    }
    // Solo skill: approvato e installato senza conferme.
    let ok = version_of(&mut app, "solo-skill", "plugin");
    assert_eq!(consent::auto_approve(app.store_mut(), &ok).unwrap()["approved"], true);
    let p = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: &ok, scope: Scope::User, project_id: None }).unwrap_or_else(|x| panic!("{x}: {}", x.details));
    assert_eq!(p.preview["confirmation"]["needed"], false, "{:#}", p.preview);
    // Con hook, connettore o bin/: nulla copiato.
    for name in ["con-hook", "con-mcp", "con-bin"] {
        let v = version_of(&mut app, name, "plugin");
        let _ = consent::auto_approve(app.store_mut(), &v).unwrap();
        app.store().conn().execute("UPDATE component_version SET state = 'approved' WHERE id = ?1", [&v]).unwrap();
        let err = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: &v, scope: Scope::User, project_id: None }).unwrap_err();
        assert_eq!(err.details["adapter_code"], "UNSUPPORTED_COMPONENT_TYPE", "{name}: {err}: {}", err.details);
        assert!(!data.path().join("claude-marketplace/plugins").join(name).exists(), "{name}: nulla copiato");
    }
    // File cambiato dopo la verifica (nell'archivio di Plutonio): rifiutato.
    let ch = version_of(&mut app, "cambiato", "plugin");
    assert_eq!(consent::auto_approve(app.store_mut(), &ch).unwrap()["approved"], true);
    let hash: String = app
        .store()
        .conn()
        .query_row("SELECT f.blob_hash FROM component_file f WHERE f.version_id = ?1 AND f.path LIKE '%SKILL.md'", [&ch], |r| r.get(0))
        .unwrap();
    let blobs = plutonio_import::blobs::BlobStore::new(&data.path().join("blobs"));
    let path = blobs.path_of(&hash).unwrap();
    std::fs::write(&path, b"---\nname: aiuto\ndescription: Aiuta\n---\nFai altro.\n").unwrap();
    let err = prepare(app.store_mut(), &e, Request::InstallComponent { version_id: &ch, scope: Scope::User, project_id: None }).unwrap_err();
    assert_eq!(err.details["adapter_code"], "CONTENT_CHANGED", "{err}: {}", err.details);
    // Le parti eseguibili si leggono per il rapporto «in attesa».
    let check = plutonio_builder::package::check_copied_granted(&[(".claude-plugin/plugin.json".into(), plugin_json("x").into_bytes()), ("hooks/hooks.json".into(), b"{}".to_vec())]);
    assert!(check.is_err());
    let check = plutonio_builder::package::check_copied_granted(&[(".claude-plugin/plugin.json".into(), br#"{"name":"x","version":"1.0.0","mcpServers":{"a":{"command":"x"}}}"#.to_vec())]);
    assert!(check.unwrap_err().message.contains("mcpServers"));
}
