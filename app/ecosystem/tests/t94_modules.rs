//! T-94 (SK-01) e T-95 (blueprint 1.6.0 §3.2, §7): plugin di modulo generato e riconfezionamento.
//! Con il Claude Code vero (se c'è): `claude plugin validate` sul plugin `plutonio-mod-design-web`.
use plutonio_core::ipc::App;
use plutonio_ecosystem::modules::{self, Candidate};
use plutonio_model::find_claude;

fn skill_text(name: &str, desc: &str) -> String {
    format!("---\nname: {name}\ndescription: {desc}\n---\n\n# {name}\n\nIstruzioni originali di {name}.\n")
}

fn cand(skill: &str, license: &str, extra: Vec<(&str, &str, Option<&str>)>) -> Candidate {
    let mut files = vec![("SKILL.md".to_string(), "definition".to_string(), Some(skill_text(skill, &format!("Guida per {skill}."))))];
    for (p, r, t) in extra {
        files.push((p.to_string(), r.to_string(), t.map(str::to_string)));
    }
    Candidate { skill: skill.into(), repo_url: "https://github.com/autore/skills".into(), commit: "8191efe0000000000000000000000000000000aa".into(), license: license.into(), description: format!("Guida per {skill}."), files, drop: vec![] }
}

fn design_candidates() -> Vec<Candidate> {
    ["emil-design-eng", "animate", "animation-performance", "break-ui", "mobile-native", "react-best-practices"]
        .iter()
        .map(|s| cand(s, "MIT", vec![("references/esempi.md", "support", Some("Esempi."))]))
        .collect()
}

#[test]
fn t95_riconfezionamento() {
    assert!(modules::license_ok("MIT") && modules::license_ok("Apache-2.0") && modules::license_ok("MIT OR GPL-3.0") && modules::license_ok("CC-BY-SA-4.0"));
    assert!(!modules::license_ok("unknown") && !modules::license_ok("PolyForm-Noncommercial-1.0.0") && !modules::license_ok("MIT AND GPL-3.0") && !modules::license_ok(""));
    let m = modules::module("design-web").unwrap();
    let mut cs = design_candidates();
    cs.push(cand("con-script", "MIT", vec![("scripts/run.py", "script", Some("print(1)"))]));
    cs.push(cand("senza-licenza", "unknown", vec![]));
    cs.push(cand("con-immagine", "MIT", vec![("img/x.png", "support", None)]));
    cs.push(cand("con-licenza", "Apache-2.0", vec![("LICENSE", "license", Some("Apache License 2.0 …"))]));
    let r = modules::render(&m, &cs, "1.6.1").unwrap();
    assert_eq!(r.refused.len(), 3, "{:?}", r.refused);
    assert!(r.refused.iter().any(|x| x.contains("con-script") && x.contains("script")));
    assert!(r.refused.iter().any(|x| x.contains("senza-licenza")));
    assert!(r.refused.iter().any(|x| x.contains("con-immagine")));
    let get = |p: &str| r.files.iter().find(|(f, _)| f == p).map(|(_, c)| c.clone());
    let emil = get("skills/kit-design-web/references/emil-design-eng.md").expect("testo copiato");
    assert!(emil.starts_with("<!-- Testo riconfezionato da Plutonio") && emil.contains("commit 8191efe") && emil.contains("Licenza: MIT"));
    assert!(!emil.contains("description: Guida"), "senza intestazione YAML: non diventa una skill");
    assert!(get("skills/kit-design-web/references/emil-design-eng/references/esempi.md").is_some());
    assert!(get("skills/kit-design-web/references/con-licenza/LICENSE.txt").is_some(), "testo della licenza accanto");
    let lic = get("skills/kit-design-web/LICENSES.md").unwrap();
    assert!(lic.contains("https://github.com/autore/skills") && lic.contains("MIT") && lic.contains("Apache-2.0"));
    assert!(get("skills/kit-design-web/references/con-script.md").is_none());
    for (p, c) in &r.files {
        assert!(modules::allowed_path(p) || p.ends_with("LICENSE.txt"), "percorso non ammesso: {p}");
        assert!(!c.starts_with('\u{feff}'));
        assert!(!p.ends_with(".py") && !p.ends_with(".sh") && !p.contains("hooks"), "{p}");
    }
}

#[test]
fn t94_sk01_peso_e_validita() {
    let m = modules::module("design-web").unwrap();
    let r = modules::render(&m, &design_candidates(), "1.6.1").unwrap();
    assert!(r.refused.is_empty());
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("plutonio-mod-design-web");
    for (rel, text) in &r.files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let measured = modules::measured_listing(&dir);
    eprintln!("T-94: dichiarati {} caratteri, misurati {measured}", r.listing_chars);
    assert_eq!(measured, r.listing_chars, "peso dichiarato = peso misurato");
    assert!(measured <= modules::MAX_LISTING);
    // Una sola skill nell'elenco, anche con sei testi dentro.
    assert_eq!(plutonio_ecosystem::space::plugin_skills(&dir).len(), 1);
    let agent = std::fs::read_to_string(dir.join("agents/designer.md")).unwrap();
    assert!(agent.contains("skills: plutonio-mod-design-web:kit-design-web"));
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("T-94: Claude Code assente, validate saltato");
        return;
    };
    let out = std::process::Command::new(&claude).args(["plugin", "validate", "--strict"]).arg(&dir).env("CLAUDE_CONFIG_DIR", t.path().join("profilo")).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    eprintln!("T-94 validate: {text}");
    assert!(out.status.success(), "{text}");
}

#[test]
fn t94_generazione_dal_catalogo() {
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    // Catalogo vuoto: il plugin nasce lo stesso (specialista + kit vuoto), con l'elenco di ciò che manca.
    let g = modules::generate(app.store(), "design-web").unwrap();
    assert!(g.changed && g.version == "1.6.1");
    assert_eq!(g.missing.len(), 6, "{:?}", g.missing);
    assert!(!modules::generate(app.store(), "design-web").unwrap().changed, "senza cambiamenti la versione resta");
    let dir = modules::plugin_dir(app.store().data_dir(), "design-web");
    assert!(dir.join("agents/designer.md").is_file() && dir.join("skills/kit-design-web/SKILL.md").is_file());
    // Moduli delle 1.6.x successive: nessun plugin ancora.
    assert!(modules::generate(app.store(), "ricerca-dati").is_err());
    assert!(modules::generate(app.store(), "inesistente").is_err());
}

#[test]
fn moduli_validi_per_lo_schema() {
    let schema: serde_json::Value = serde_json::from_str(include_str!("../../../architecture/schemas/modules.schema.json")).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    let seed = modules::seed();
    assert!(v.is_valid(&seed), "{:?}", v.iter_errors(&seed).map(|e| e.to_string()).collect::<Vec<_>>());
    let ids: Vec<&str> = seed["modules"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 7, "i sette moduli del documento 05");
}
