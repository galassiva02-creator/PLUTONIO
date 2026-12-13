//! T-34 (Fase 9, blueprint §5): la base dell'ecosistema distribuita con Plutonio.
//! Una scheda non dice mai che un componente è installato o pronto: quegli stati si calcolano sul PC.

use serde_json::Value;
use std::collections::HashSet;

const BASE: &str = include_str!("../seed/ecosystem-base.json");

fn entries() -> Vec<Value> {
    let doc: Value = serde_json::from_str(BASE).expect("JSON valido");
    assert_eq!(doc["schema_version"], "2.0");
    doc["entries"].as_array().expect("entries").clone()
}

#[test]
fn t34_base_has_no_installed_or_ready_entries() {
    let allowed = ["da_importare", "da_verificare", "da_installare", "solo_riferimento", "escluso"];
    let list = entries();
    assert!(list.len() >= 40, "la base deve coprire il manuale iniziale");
    for e in &list {
        let r = e["readiness"].as_str().unwrap();
        assert!(allowed.contains(&r), "{}: stato {r} non ammesso nella base", e["id"]);
        assert!(!e["readiness_reason"].as_str().unwrap().is_empty());
    }
}

#[test]
fn t34_unknowns_are_explicit_and_sources_dated() {
    let mut ids = HashSet::new();
    for e in entries() {
        let id = e["id"].as_str().unwrap().to_string();
        assert!(ids.insert(id.clone()), "id doppio {id}");
        assert!(!e["license"].as_str().unwrap().is_empty(), "{id}: licenza vuota invece di unknown");
        let src = &e["source"];
        assert!(src["url"].as_str().unwrap().starts_with("https://"), "{id}");
        let commit = src["commit"].as_str().unwrap();
        assert!(commit == "unknown" || (commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit())), "{id}: commit {commit} (S-08: solo commit interi)");
        assert!(!src["checked_at"].as_str().unwrap().is_empty(), "{id}: data del controllo mancante");
        assert!(e.get("stars").is_none() && e.get("stargazers_count").is_none(), "{id}: le stelle non entrano nella base");
    }
}

#[test]
fn t34_user_requested_cli_anything_is_present_and_not_ready() {
    let e = entries().into_iter().find(|e| e["id"] == "hkuds/cli-anything").expect("CLI-Anything nella base");
    assert_eq!(e["readiness"], "da_verificare");
    assert_eq!(e["license"], "Apache-2.0");
}

#[test]
fn d36_connectors_and_programs_are_in_the_package_with_warnings() {
    let list = entries();
    let mode = |id: &str| list.iter().find(|e| e["id"] == id).map(|e| e["install_mode"].as_str().unwrap().to_string());
    assert_eq!(mode("figma-mcp").as_deref(), Some("claude_mcp"));
    assert_eq!(mode("openai/whisper").as_deref(), Some("external_program"));
    for id in ["affaan-m/ecc", "666ghj/mirofish", "peterl1n/robustvideomatting"] {
        let e = list.iter().find(|e| e["id"] == id).unwrap();
        assert!(e["warning"].as_str().is_some_and(|w| !w.is_empty()), "{id}: manca l'avviso");
    }
    for e in &list {
        let m = e["install_mode"].as_str().unwrap();
        if m == "claude_mcp" || m == "external_program" {
            assert_eq!(e["readiness"], "da_verificare", "{}: un programma o connettore parte sempre da verificare", e["id"]);
        }
    }
}

/// T-61 (1.2.0): ogni scheda ha livello, settore, parti eseguibili, peso, uso della licenza e fiducia;
/// le voci nuove del catalogo arrivano solo con la versione del loro passo (rollout).
#[test]
fn t61_every_entry_has_level_and_new_entries_have_rollout() {
    let levels = ["STANDARD", "AVANZATO", "SPECIALISTICO", "ESCLUSO", "RIFERIMENTO"];
    for e in entries() {
        let id = e["id"].as_str().unwrap();
        let level = e["level"].as_str().unwrap_or_default();
        assert!(levels.contains(&level), "{id}: livello {level}");
        assert!(!e["sector"].as_str().unwrap_or_default().is_empty(), "{id}: settore");
        for k in ["hooks", "mcp", "programs", "network"] {
            assert!(e["executes"][k].is_string(), "{id}: executes.{k}");
        }
        assert!(e["weight"].is_object(), "{id}: peso");
        for k in ["license_use", "telemetry", "trust_tier"] {
            assert!(e[k].is_string(), "{id}: {k}");
        }
        if level == "AVANZATO" {
            assert!(e["module"].is_string(), "{id}: AVANZATO senza modulo");
        }
        if e["license_use"] == "personal_only" {
            assert!(e["level_note"].as_str().unwrap_or_default().contains("Valerio"), "{id}: uso personale senza nota");
        }
        if e["origin_catalog"] == true {
            let installable = !matches!(e["install_mode"].as_str(), Some("reference_only"));
            if installable {
                let r = e["rollout"].as_str().unwrap_or_default();
                assert!(r == "1.4.0" || r == "1.6.0" || r == "1.6.1" || r == "1.6.2" || r == "1.6.3" || r == "1.6.4", "{id}: voce nuova senza rollout ({r})");
            }
            assert_ne!(e["readiness"], "da_installare", "{id}: voce nuova già da installare");
        }
    }
}
