//! Tappa 1.2.6 (blueprint 1.2.0 §5): T-64 (RT-01, forma di `routing.json`) e T-65 (RT-02, nomi).
//! T-66 (testo identico) sta in `src/routes.rs`.
use plutonio_ecosystem::routing::{build, check_names, template, validate};
use serde_json::{json, Value};

const BASE: &str = include_str!("../../core/seed/ecosystem-base.json");
const NOW: &str = "2026-12-12T12:00:00Z";

fn schema() -> jsonschema::Validator {
    let s: Value = serde_json::from_str(include_str!("../../../architecture/schemas/routing.schema.json")).unwrap();
    jsonschema::validator_for(&s).unwrap()
}

fn base() -> Value {
    serde_json::from_str(BASE).unwrap()
}

#[test]
fn t64_generated_routing_is_valid_against_rules_and_schema() {
    let (doc, omitted) = build(BASE, &|_| true, &|_| false, NOW).unwrap();
    assert!(omitted.is_empty());
    assert!(validate(&doc).is_empty(), "{:?}", validate(&doc));
    let v = schema();
    let errors: Vec<String> = v.iter_errors(&doc).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(doc["generated_at"], NOW);
    assert_eq!(doc["generated_from"]["base_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(doc["modules_on"], json!(["standard"]));
    // La tabella della 1.1.1: 4 sezioni, 34 righe, 7 sempre attivi, nello stesso ordine.
    let rows: usize = doc["sectors"].as_array().unwrap().iter().map(|s| s["skills"].as_array().unwrap().len()).sum();
    assert_eq!((doc["sectors"].as_array().unwrap().len(), rows, doc["always"].as_array().unwrap().len()), (4, 34, 7));
}

#[test]
fn t64_example_6_6_fails_with_all_fourteen_checks() {
    let bad: Value = serde_json::from_str(include_str!("../../../architecture/schemas/examples/invalid/routing.esempio-6-6.json")).unwrap();
    let bad = &bad["doc"];
    let errors = validate(bad).join("\n");
    for (n, needle) in [
        (1, "manca generated_from"),
        (2, "generated_at non è una data-ora ISO"),
        (3, "modules_on non contiene \"standard\""),
        (4, "lanes.quick"),
        (5, "lanes.full"),
        (6, "risk_rules è vuoto"),
        (7, "settore «Video»: id solo minuscole"),
        (8, "il modulo \"video-audio\" non è in modules_on"),
        (9, "hint_terms deve avere almeno 3"),
        (10, "default_lane deve essere quick o full"),
        (11, "plutonio:montatore\" non esiste"),
        (12, "deve avere name, source, when e not_when"),
        (13, "checks vuoto"),
        (14, "manca never"),
    ] {
        assert!(errors.contains(needle), "controllo {n} ({needle}) non scattato:\n{errors}");
    }
    // (12, seconda parte) la skill solo a comando: la trova il controllo dei nomi.
    let names = check_names(bad, &base(), &|_| true, &|id| id == "mattpocock/skills");
    assert!(names.iter().any(|e| e.contains("solo a comando") && e.contains("mattpocock/skills")), "{names:?}");
    assert!(!schema().is_valid(bad));
}

#[test]
fn t65_every_name_exists_and_is_ready_or_the_generator_names_it() {
    // Una skill solo a comando nella tabella: errore del generatore con il nome.
    let err = build(BASE, &|_| true, &|id| id == "obra/superpowers", NOW).unwrap_err();
    assert!(err.message.contains("obra/superpowers") && err.message.contains("solo a comando"), "{}", err.message);
    // Una voce che non esiste nella base o è solo riferimento.
    let mut t = template();
    t["sectors"][0]["skills"][0]["source"] = json!("nessuno/inesistente");
    t["sectors"][0]["skills"][1]["with"] = json!(["lemomo-ai/lemo-opuscar-non-esiste"]);
    let errors = check_names(&t, &base(), &|_| true, &|_| false);
    assert!(errors.iter().any(|e| e.contains("nessuno/inesistente") && e.contains("non esiste nella base")), "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("lemo-opuscar-non-esiste")), "{errors:?}");
    // Una voce non installata: il controllo la nomina; il generatore la toglie e lo dice.
    let ready = |id: &str| id != "obra/superpowers" && id != "figma-mcp";
    let errors = check_names(&template(), &base(), &ready, &|_| false);
    assert!(errors.iter().any(|e| e.contains("obra/superpowers") && e.contains("non è installato")), "{errors:?}");
    let (doc, omitted) = build(BASE, &ready, &|_| false, NOW).unwrap();
    assert!(check_names(&doc, &base(), &ready, &|_| false).is_empty());
    let gone: Vec<&str> = omitted.iter().filter_map(|o| o["source"].as_str()).collect();
    assert!(gone.contains(&"obra/superpowers") && gone.contains(&"figma-mcp"), "{omitted:?}");
    let text = doc.to_string();
    assert!(!text.contains("\"obra/superpowers\"") && !text.contains("\"figma-mcp\""));
    // Nessuna voce pronta: la tabella resta valida, con settori vuoti.
    let (empty, omitted) = build(BASE, &|_| false, &|_| false, NOW).unwrap();
    assert!(validate(&empty).is_empty());
    assert_eq!(omitted.len(), 34 + 7 + 0 /* le «anche» delle righe tolte non si contano */);
}
