//! T-102 (blueprint `specs/release-1.6.1-blueprint.md` §3, §7, D-63): kit dei moduli `Sviluppo` e `Sicurezza`.
//! Solo testo, licenze (anche CC BY-SA con «condividi allo stesso modo»), peso dichiarato = misurato, specialista del
//! modulo; con il Claude Code vero (se c'è) `claude plugin validate --strict`.
use plutonio_ecosystem::modules::{self, Candidate};
use plutonio_installer::modules_plugin;
use plutonio_model::find_claude;

fn cand(skill: &str, repo: &str, license: &str, extra: Vec<(&str, &str, Option<&str>)>) -> Candidate {
    let text = format!("---\nname: {skill}\ndescription: Guida originale di {skill}.\n---\n\n# {skill}\n\nIstruzioni.\n");
    let mut files = vec![("SKILL.md".to_string(), "definition".to_string(), Some(text))];
    for (p, r, t) in extra {
        files.push((p.to_string(), r.to_string(), t.map(str::to_string)));
    }
    Candidate { skill: skill.into(), repo_url: format!("https://github.com/{repo}"), commit: "c8b882174a4a67ef0ff56ea9eb1f02fd62e764e5".into(), license: license.into(), description: format!("Guida originale di {skill}."), files, drop: vec![] }
}

fn kit(id: &str) -> Vec<Candidate> {
    let m = modules::module(id).unwrap();
    m["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let base_id = t["base_id"].as_str().unwrap();
            let repo_license = if base_id.starts_with("trailofbits") { "CC-BY-SA-4.0" } else if base_id.starts_with("supabase") { "MIT" } else { "Apache-2.0" };
            let license = modules::effective_license(t["license"].as_str(), repo_license, "unknown");
            cand(t["skill"].as_str().unwrap(), base_id, &license, vec![("references/guida.md", "support", Some("Riferimento."))])
        })
        .collect()
}

fn write(dir: &std::path::Path, files: &[(String, String)]) {
    for (rel, text) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

#[test]
fn t102_kit_sviluppo_e_sicurezza() {
    for (id, agent, tools_ro) in [("sviluppo", "sviluppatore-esperto", false), ("sicurezza", "revisore-sicurezza", true)] {
        let m = modules::module(id).unwrap();
        assert_eq!(m["plugin"], format!("plutonio-mod-{id}"));
        let r = modules::render(&m, &kit(id), "1.6.1").unwrap();
        assert!(r.refused.is_empty(), "{id}: {:?}", r.refused);
        assert!(r.listing_chars <= modules::MAX_LISTING, "{id}: {}", r.listing_chars);
        for (p, c) in &r.files {
            assert!(modules::allowed_path(p), "{id}: percorso non ammesso {p}");
            assert!(!c.starts_with('\u{feff}'));
        }
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join(format!("plutonio-mod-{id}"));
        write(&dir, &r.files);
        assert_eq!(modules::measured_listing(&dir), r.listing_chars, "{id}: peso dichiarato = misurato");
        assert_eq!(plutonio_ecosystem::space::plugin_skills(&dir).len(), 1, "{id}: una sola skill nell'elenco");
        let kit_name = m["kit"]["name"].as_str().unwrap();
        assert!(modules::module(id).unwrap()["kit"]["description"].as_str().unwrap().chars().count() <= modules::MAX_KIT_DESCRIPTION);
        let a = std::fs::read_to_string(dir.join(format!("agents/{agent}.md"))).unwrap();
        assert!(a.contains(&format!("skills: plutonio-mod-{id}:{kit_name}")));
        if tools_ro {
            assert!(a.contains("tools: Read, Glob, Grep\n"), "il revisore di sicurezza è in sola lettura: {a}");
        }
        // Controllo dell'installatore sui file generati.
        assert!(modules_plugin::check_files(&dir, &format!("plutonio-mod-{id}")).is_ok());
        let lic = std::fs::read_to_string(dir.join(format!("skills/{kit_name}/LICENSES.md"))).unwrap();
        for t in m["texts"].as_array().unwrap() {
            let skill = t["skill"].as_str().unwrap();
            let text = std::fs::read_to_string(dir.join(format!("skills/{kit_name}/references/{skill}.md"))).unwrap();
            assert!(text.starts_with("<!-- Testo riconfezionato da Plutonio") && text.contains("commit c8b8821"));
            assert!(lic.contains(skill));
        }
        if id == "sicurezza" {
            assert!(lic.contains("CC-BY-SA-4.0") && lic.contains("Condividi allo stesso modo"), "{lic}");
            let sr = std::fs::read_to_string(dir.join(format!("skills/{kit_name}/references/security-review.md"))).unwrap();
            assert!(sr.contains("Licenza: CC-BY-SA-4.0"), "materiale OWASP con la sua licenza propria");
        } else {
            assert!(!lic.contains("Condividi allo stesso modo"));
        }
        if let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) {
            let out = std::process::Command::new(&claude).args(["plugin", "validate", "--strict"]).arg(&dir).env("CLAUDE_CONFIG_DIR", t.path().join("profilo")).output().unwrap();
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success(), "{id}: {text}");
        }
    }
}

#[test]
fn t102_testi_con_codice_esclusi() {
    // Come supply-chain-risk-auditor (script Python): resta fuori dal kit.
    let m = modules::module("sicurezza").unwrap();
    let mut cs = kit("sicurezza");
    cs.push(cand("supply-chain-risk-auditor", "trailofbits/skills", "CC-BY-SA-4.0", vec![("scripts/audit.py", "script", Some("print(1)"))]));
    let r = modules::render(&m, &cs, "1.6.1").unwrap();
    assert_eq!(r.refused.len(), 1);
    assert!(r.files.iter().all(|(p, _)| !p.contains("supply-chain")));
}

#[test]
fn t102_scheda_codex_e_logo_ignorati() {
    // Come differential-review e sharp-edges di Trail of Bits: `agents/openai.yaml` e un logo SVG in `assets/`.
    let m = modules::module("sicurezza").unwrap();
    let mut cs = kit("sicurezza");
    cs[0].files.push(("agents/openai.yaml".into(), "support".into(), Some("interface:\n  display_name: \"X\"\n".into())));
    cs[0].files.push(("assets/logo.svg".into(), "support".into(), Some("<svg/>".into())));
    let r = modules::render(&m, &cs, "1.6.1").unwrap();
    assert!(r.refused.is_empty(), "{:?}", r.refused);
    assert!(r.files.iter().all(|(p, _)| !p.ends_with(".yaml") && !p.ends_with(".svg")), "non copiati");
    assert!(r.files.iter().all(|(p, _)| modules::allowed_path(p)));
    // Altri YAML o immagini fuori da quei posti restano rifiutati.
    let mut bad = kit("sicurezza");
    bad[0].files.push(("config/x.yaml".into(), "support".into(), Some("a: 1".into())));
    assert_eq!(modules::render(&m, &bad, "1.6.1").unwrap().refused.len(), 1);
}

#[test]
fn t102_licenza_propria_del_testo() {
    assert_eq!(modules::effective_license(Some("CC-BY-SA-4.0"), "Apache-2.0", "Apache-2.0"), "CC-BY-SA-4.0");
    assert_eq!(modules::effective_license(None, "unknown", "MIT"), "MIT");
    assert_eq!(modules::effective_license(None, "Apache-2.0", "MIT"), "Apache-2.0");
}

#[test]
fn t103_seed_uguale_all_installatore() {
    // I plugin altrui e i connettori nominati nei moduli sono esattamente quelli che l'installatore accetta.
    let seed = modules::seed();
    let mut plugins: Vec<String> = vec![];
    let mut connectors: Vec<String> = vec![];
    for m in seed["modules"].as_array().unwrap() {
        plugins.extend(m["per_project"].as_array().into_iter().flatten().map(|p| p["plugin"].as_str().unwrap().to_string()));
        connectors.extend(m["connectors"].as_array().into_iter().flatten().map(|c| c["name"].as_str().unwrap().to_string()));
    }
    plugins.sort();
    connectors.sort();
    let mut fixed: Vec<String> = modules_plugin::FOREIGN_PER_PROJECT.iter().map(|s| s.to_string()).collect();
    fixed.sort();
    assert_eq!(plugins, fixed);
    let mut named: Vec<String> = modules_plugin::MODULE_CONNECTORS.iter().map(|(n, _)| n.to_string()).chain(modules_plugin::MODULE_REMOTE_CONNECTORS.iter().map(|(n, _)| n.to_string())).collect();
    named.sort();
    assert_eq!(connectors, named);
    let cmd = modules_plugin::connector_command("playwright").unwrap();
    assert!(cmd.iter().any(|a| a == "@playwright/mcp@0.0.87") && cmd.iter().any(|a| a == "--isolated"), "versione fissata e profilo temporaneo");
    assert!(modules_plugin::connector_command("altro").is_none());
}
