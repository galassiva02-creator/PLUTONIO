//! Tappa 1.4.2 (blueprint 1.4.0 §3): il generatore del plugin `plutonio` 1.4 su un database vero.
//! Versione `1.4.N` che cresce solo se cambia il contenuto, il vecchio `controllore` tolto, skill mancanti
//! registrate (T-77), regole di Ponytail prese dal plugin installato solo con la loro licenza.
use plutonio_core::ipc::App;
use plutonio_ecosystem::bridge;
use serde_json::Value;
use std::collections::BTreeSet;

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|s| s.to_string()).collect()
}

#[test]
fn generate_writes_plugin_1_4_and_grows_version_only_on_change() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path()).unwrap();
    let store = app.store();
    let plugin = plutonio_core::consent::bridge_dir(store.data_dir());
    // Il plugin della 1.0.9 com'era: con il controllore.
    std::fs::create_dir_all(plugin.join("agents")).unwrap();
    std::fs::write(plugin.join("agents/controllore.md"), "vecchio").unwrap();
    std::fs::create_dir_all(store.data_dir().join("bridge")).unwrap();
    std::fs::write(store.data_dir().join("bridge/state.json"), r#"{"n": 9, "hash": "x"}"#).unwrap();

    let g = bridge::generate(store, &set(&["mattpocock-skills:tdd"]), None).unwrap();
    assert_eq!((g.version.as_str(), g.changed), ("1.4.10", true));
    assert!(!plugin.join("agents/controllore.md").exists(), "il controllore non c'è più");
    for f in ["skills/orchestratore/SKILL.md", "skills/orchestratore/references/generale.md", "agents/revisore.md", "agents/sviluppatore.md", "agents/frontend.md", "agents/ricercatore.md", "agents/debugger.md", "agents/pianificatore.md"] {
        assert!(plugin.join(f).is_file(), "{f}");
    }
    let manifest: Value = serde_json::from_str(&std::fs::read_to_string(plugin.join(".claude-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!(manifest["version"], "1.4.10");
    // Nessun componente pronto: nessuna tabella di settore, solo quella generale.
    assert!(!plugin.join("skills/orchestratore/references/codice.md").exists());
    assert!(std::fs::read_to_string(plugin.join("agents/sviluppatore.md")).unwrap().contains("skills:\n  - mattpocock-skills:tdd\n"));
    assert!(g.missing.contains(&("plutonio:sviluppatore".to_string(), "mattpocock-skills:codebase-design".to_string())));
    let state: Value = serde_json::from_str(&std::fs::read_to_string(store.data_dir().join("bridge/state.json")).unwrap()).unwrap();
    assert_eq!(state["line"], "1.4");
    assert!(state["missing"].as_array().unwrap().iter().any(|m| m["skill"] == "mattpocock-skills:codebase-design"));

    // Stesso contenuto: stessa versione, niente riscrittura.
    let again = bridge::generate(store, &set(&["mattpocock-skills:tdd"]), None).unwrap();
    assert_eq!((again.version.as_str(), again.changed), ("1.4.10", false));
    // Compare una skill: la versione cresce.
    let more = bridge::generate(store, &set(&["mattpocock-skills:tdd", "mattpocock-skills:codebase-design"]), None).unwrap();
    assert_eq!((more.version.as_str(), more.changed), ("1.4.11", true));
    assert!(!more.missing.iter().any(|(a, _)| a == "plutonio:sviluppatore"));
}

#[test]
fn ponytail_rules_only_with_their_license() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(bridge::ponytail_rules(root.path()), None, "cartella vuota");
    std::fs::create_dir_all(root.path().join("skills/ponytail")).unwrap();
    std::fs::write(root.path().join("skills/ponytail/SKILL.md"), "---\nname: ponytail\ndescription: Principi di engineering.\n---\n\n# Ponytail\n\nScrivi il minimo codice che funziona.\n").unwrap();
    assert_eq!(bridge::ponytail_rules(root.path()), None, "senza licenza le regole non si copiano");
    std::fs::write(root.path().join("LICENSE"), "Licenza propria: tutti i diritti riservati.\n").unwrap();
    assert_eq!(bridge::ponytail_rules(root.path()), None, "licenza che non è MIT");
    std::fs::write(root.path().join("LICENSE"), "MIT License\n\nCopyright (c) 2026 Gli autori\n\nPermission is hereby granted, free of charge, ...\n").unwrap();
    let rules = bridge::ponytail_rules(root.path()).expect("regole con licenza");
    assert!(rules.starts_with("# Ponytail\n\nScrivi il minimo codice che funziona."), "{rules}");
    assert!(!rules.contains("description:"), "senza intestazione");
    assert!(rules.contains("Copyright (c) 2026 Gli autori") && rules.contains("Permission is hereby granted"), "{rules}");
    // Negli agenti che scrivono codice, con la licenza.
    let (doc, _) = plutonio_ecosystem::routing::build(plutonio_ecosystem::routing::BASE_TEXT, &|_| true, &|_| false, "2026-12-12T00:00:00Z").unwrap();
    let out = bridge::render(&doc, &|id| Some(format!("`{id}`")), &BTreeSet::new(), &[], &[], Some(&rules), "1.4.1");
    let dev = &out.files.iter().find(|(p, _)| p == "agents/sviluppatore.md").unwrap().1;
    assert!(dev.contains("Scrivi il minimo codice") && dev.contains("Copyright (c) 2026 Gli autori"));
}
