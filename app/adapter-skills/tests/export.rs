//! Prove della tappa 8.1 (blueprint della Fase 8, §9): P8-01, P8-02, P8-08.
mod common;
use common::*;
use plutonio_adapter_skills::export::{check_version, export, Format};
use plutonio_adapter_skills::portable::{check as p_check, valid_name};
use plutonio_core::ErrorCode;

const REPORT: &str = include_str!("../../../architecture/schemas/portable-skill-report.schema.json");

fn md(text: &str) -> Vec<(String, Vec<u8>)> {
    vec![("SKILL.md".to_string(), text.as_bytes().to_vec())]
}

/// P8-01 — nomi del formato aperto e regole sull'intestazione, senza catalogo.
#[test]
fn p8_01_rules() {
    for ok in ["pdf-processing", "a", "x1-y2", &"a".repeat(64)] {
        assert!(valid_name(ok), "{ok}");
    }
    for bad in ["", "PDF", "-pdf", "pdf-", "pdf--x", "pdf_x", "pdf x", &"a".repeat(65), "città"] {
        assert!(!valid_name(bad), "{bad}");
    }
    let c = p_check("ok", "MIT", &md("---\nname: ok\ndescription: Fa una cosa.\n---\nCorpo.\n"));
    assert_eq!((c.verdict, c.errors()), ("cross_agent", 0));
    assert!(String::from_utf8(c.skill_md.unwrap()).unwrap().contains("license: MIT\n---"), "licenza aggiunta in fondo all'intestazione");
    assert_eq!(c.changes.len(), 1);

    let c = p_check("ok", "MIT", &md("Solo testo, senza intestazione.\n"));
    assert!(c.findings.iter().any(|f| f.rule == "P-02" && f.severity == "error"));
    let c = p_check("ok", "MIT", &md("---\nname: ok\n---\nCorpo.\n"));
    assert!(c.findings.iter().any(|f| f.rule == "P-04"), "descrizione mancante");
    let long = format!("---\nname: ok\ndescription: {}\n---\nx\n", "d".repeat(1025));
    assert!(p_check("ok", "MIT", &md(&long)).findings.iter().any(|f| f.rule == "P-04"));
    let c = p_check("ok", "MIT", &md("---\nname: ok\ndescription: d\n---\nLeggi ../altro/file.md\n"));
    assert!(c.findings.iter().any(|f| f.rule == "P-08"));
    let c = p_check("ok", "unknown", &md("---\nname: ok\ndescription: d\n---\nx\n"));
    assert!(c.findings.iter().any(|f| f.rule == "P-05" && f.severity == "error"), "licenza ignota (L-01)");
    assert!(c.skill_md.is_none());
    // Nome valido ma diverso dalla cartella: si esporta col nome, dichiarandolo.
    let c = p_check("cartella", "MIT", &md("---\nname: altro-nome\ndescription: d\nlicense: MIT\n---\nx\n"));
    assert_eq!((c.skill_name.as_str(), c.errors()), ("altro-nome", 0));
    assert!(c.changes.iter().any(|x| x.contains("altro-nome")));
    // Nessun campo «iniettato» dal testo del file: il corpo non cambia mai.
    let c = p_check("ok", "MIT", &md("---\nname: ok\ndescription: d\nlicense: MIT\n---\nlicense: GPL\n"));
    assert_eq!(c.skill_md.unwrap(), b"---\nname: ok\ndescription: d\nlicense: MIT\n---\nlicense: GPL\n".to_vec());
}

/// P8-01 sul catalogo: verdetti, rapporto conforme allo schema, esito conservato.
#[test]
fn p8_01_catalog_reports() {
    let (cat, vs) = catalog();
    let store = cat.app.store();
    let (_, c, r) = check_version(store, v(&vs, "conta-parole")).unwrap();
    check(REPORT, &r);
    assert_eq!(c.verdict, "cross_agent");
    assert_eq!(r["runtimes"]["gemini_cli"], "works");

    let (_, c, r) = check_version(store, v(&vs, "usa-claude")).unwrap();
    check(REPORT, &r);
    assert_eq!(c.verdict, "unknown", "con avvisi la portabilità resta da confermare");
    let rules: Vec<&str> = c.findings.iter().filter(|f| f.severity == "warning").map(|f| f.rule).collect();
    assert!(rules.contains(&"P-06") && rules.contains(&"P-07"), "{:?}", c.findings);
    assert_eq!(r["runtimes"]["codex"], "works_with_limits");

    let (_, c, r) = check_version(store, v(&vs, "Nome-Sbagliato")).unwrap();
    check(REPORT, &r);
    assert_eq!(c.verdict, "host_specific");
    assert!(c.findings.iter().any(|f| f.rule == "P-03"));

    let (_, c, _) = check_version(store, v(&vs, "senza-nome")).unwrap();
    assert_eq!((c.verdict, c.skill_name.as_str()), ("cross_agent", "senza-nome"));
    assert!(c.changes.iter().any(|x| x.contains("aggiunto il campo name")));

    let n: i64 = store.conn().query_row("SELECT count(*) FROM portability_finding", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 4);
}

/// P8-02 e P8-08 — esportazione nei tre formati; licenza ignota, script e componenti non approvati rifiutati.
#[test]
fn p8_02_export() {
    let (cat, vs) = catalog();
    let store = cat.app.store();
    let e = export(store, v(&vs, "conta-parole"), Format::AgentSkill).unwrap();
    let root = std::path::PathBuf::from(e["path"].as_str().unwrap());
    let skill = std::fs::read_to_string(root.join("SKILL.md")).unwrap();
    assert!(skill.starts_with("---\nname: conta-parole\n") && skill.contains("license: MIT"), "{skill}");
    assert!(root.join("esempi.md").is_file() && root.join("LICENSE").is_file(), "file e licenza copiati");
    assert!(root.starts_with(cat.data()), "solo nella cartella dati di Plutonio");
    // Rileggo l'esportazione con le stesse regole: è conforme.
    let files: Vec<(String, Vec<u8>)> = vec![("SKILL.md".into(), skill.clone().into_bytes())];
    assert_eq!(p_check("conta-parole", "MIT", &files).verdict, "cross_agent");
    for f in e["files"].as_array().unwrap() {
        let p = root.parent().unwrap().join(f["path"].as_str().unwrap());
        assert_eq!(plutonio_core::store::sha256_hex(&std::fs::read(p).unwrap()), f["sha256"].as_str().unwrap());
    }

    let g = export(store, v(&vs, "conta-parole"), Format::GeminiExtension).unwrap();
    let groot = std::path::PathBuf::from(g["path"].as_str().unwrap());
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(groot.join("gemini-extension.json")).unwrap()).unwrap();
    assert_eq!((manifest["name"].as_str(), manifest["version"].as_str()), (Some("conta-parole"), Some("0.1.0")));
    assert!(groot.join("skills/conta-parole/SKILL.md").is_file());
    assert!(g["not_ported"].as_array().unwrap().iter().any(|x| x["what"] == "installazione"));

    let c = export(store, v(&vs, "usa-claude"), Format::CodexPlugin).unwrap();
    let croot = std::path::PathBuf::from(c["path"].as_str().unwrap());
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(croot.join(".codex-plugin/plugin.json")).unwrap()).unwrap();
    assert_eq!(manifest["skills"], "./skills/");
    assert!(croot.join("skills/usa-claude/SKILL.md").is_file());
    assert!(c["not_ported"].as_array().unwrap().len() >= 3, "le parti solo Claude Code sono elencate");

    for (name, code) in [("senza-licenza", ErrorCode::DecisionBlocked), ("Nome-Sbagliato", ErrorCode::DecisionBlocked), ("con-script", ErrorCode::DecisionBlocked)] {
        let err = export(store, v(&vs, name), Format::AgentSkill).unwrap_err();
        assert_eq!(err.code, code, "{name}: {err:?}");
    }
    let n: i64 = store.conn().query_row("SELECT count(*) FROM export_bundle", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 3);
    let n: i64 = store.conn().query_row("SELECT count(*) FROM audit_event WHERE action = 'export.created'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 3);
}
