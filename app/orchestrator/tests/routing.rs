//! Tappa 6.1 del blueprint di Fase 6: profili di capacità (P6-01) e scelta dei candidati (P6-02).
use plutonio_core::{catalog, mask::Masker, Store};
use plutonio_model::{ModelProvider, ScriptedProvider};
use plutonio_orchestrator::{profile, route};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::time::Duration;

const T: &str = "2026-12-07T19:00:00Z";
const PROFILE_SCHEMA: &str = include_str!("../../../architecture/schemas/capability-profile.schema.json");

fn check_schema(doc: &Value) {
    let s: Value = serde_json::from_str(PROFILE_SCHEMA).unwrap();
    let v = jsonschema::draft202012::new(&s).unwrap();
    let errors: Vec<String> = v.iter_errors(doc).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?} in {doc}");
}

fn ulid(n: u32) -> String {
    format!("01JG6R{:0>20}", n)
}

/// Un record di componente nel formato del catalogo (schema `component`).
fn record(n: u32, name: &str, kind: &str, description: &str, tags: &[&str], perms: &[&str], exec: bool, tools: Option<&str>) -> Value {
    let mut extras = json!({});
    if let Some(t) = tools {
        extras["tools"] = json!(t);
    }
    json!({
        "schema_version": "0.1", "id": ulid(n), "slug": format!("c{n}"), "name": name, "component_type": kind,
        "functional_roles": [], "domain_tags": tags, "portability": "host_specific", "origin_kind": "imported", "parent_component_id": null,
        "source": {"kind": "github", "repository_url": "https://github.com/example-org/repo", "commit_sha": "1197955e4244c18bdb9b375076bcb6ca05414672", "path": format!("skills/c{n}"), "imported_at": T},
        "version": {
            "content_hash": format!("sha256:{:0>64}", n),
            "description": {"value": description, "origin": "declared"},
            "triggers": [], "supported_hosts": [{"value": "claude-code", "origin": "declared"}], "supported_os": "unknown",
            "license": {"value": "MIT", "evidence": "LICENSE", "scope": "repository"},
            "permissions": perms.iter().map(|a| json!({"scope": "project", "action": a, "required": true, "reason": format!("permesso {a}"), "origin": "declared"})).collect::<Vec<_>>(),
            "executable_surfaces": if exec { json!([{"kind": "hook", "event": "PreToolUse", "command": "echo", "pinned": "not_applicable", "fetches_from_network": false}]) } else { json!([]) },
            "host_extras": extras
        },
        "state": "imported", "trust_level": "untrusted"
    })
}

fn version_of(c: &Connection, n: u32) -> String {
    c.query_row("SELECT id FROM component_version WHERE component_id = ?1", [ulid(n)], |r| r.get(0)).unwrap()
}

fn approve(c: &Connection, v: &str, decision: &str) {
    for s in ["parsed", "analyzing", "reviewed"] {
        c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [s, v]).unwrap();
    }
    let hash: String = c.query_row("SELECT content_hash FROM component_version WHERE id = ?1", [v], |r| r.get(0)).unwrap();
    c.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at) VALUES (?1, 'component_version', ?2, ?3, ?4, 'user', ?5)",
        params![format!("A{v}"), v, hash, decision, T]).unwrap();
    c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [if decision == "approved" { "approved" } else { "restricted" }, v]).unwrap();
}

struct Env {
    _dir: tempfile::TempDir,
    store: Store,
}

fn env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let records = json!([
        record(1, "Revisore di progetto", "skill", "Analizza un progetto software e prepara una lista di miglioramenti", &["quality"], &["read"], false, None),
        record(2, "Lettore", "agent", "Legge i file di un progetto e riassume la struttura", &[], &["read"], false, Some("Read, Grep")),
        record(3, "Revisione automatica con hook", "skill", "Analizza il progetto a ogni modifica e prepara miglioramenti", &["quality"], &["read", "execute"], true, None),
        record(4, "Analisi non approvata", "skill", "Analizza un progetto e prepara miglioramenti", &["quality"], &["read"], false, None),
        record(5, "Miglioramenti del progetto", "skill", "Traduce documenti in inglese", &[], &["read", "write"], false, None),
        record(6, "Elenco migliorie alternativo", "skill", "Prepara una lista di miglioramenti per un progetto in ordine diverso", &["quality"], &["read"], false, None),
        record(7, "Comando di stato", "command", "Mostra lo stato del progetto", &[], &[], false, None),
        record(8, "Hook di formattazione", "hook", "Formatta i file dopo ogni modifica", &[], &["execute"], true, None),
    ]);
    let report = catalog::load_text(&mut store, &records.to_string(), "p6-01").unwrap();
    assert!(report.rejected.is_empty(), "{:?}", report.rejected);
    let c = store.conn();
    for (n, d) in [(1, "approved"), (2, "approved"), (5, "approved"), (6, "restricted"), (7, "approved")] {
        approve(c, &version_of(c, n), d);
    }
    // 3 e 8 hanno parti eseguibili: non arrivano ad «approvato» (Fase 3); 4 resta da decidere.
    Env { _dir: dir, store }
}

/// P6-01: campi certi dai file, campi dedotti segnati con confidenza, correzione di Valerio che prevale e resta.
#[test]
fn p6_01_profiles() {
    let e = env();
    let c = e.store.conn();
    let (total, eligible) = profile::refresh_all(c).unwrap();
    assert_eq!((total, eligible), (8, 5), "ammessi: 1, 2, 5, 6, 7");
    let v1 = version_of(c, 1);
    let p = profile::stored_profile(c, &v1).unwrap().unwrap();
    assert_eq!(p["requires"], json!([{"key": "filesystem.read.project", "origin": "declared", "evidence": "permesso read"}]));
    assert_eq!(p["provides"][0]["key"], "domain.quality");
    assert_eq!(p["provides"][0]["origin"], "inferred");
    assert_eq!(p["provides"][0]["confidence"], 0.5);
    assert_eq!((p["eligible"].as_bool(), p["approval"].as_str()), (Some(true), Some("approved")));
    // Strumenti dichiarati dall'agent.
    assert_eq!(profile::stored_profile(c, &version_of(c, 2)).unwrap().unwrap()["tools_declared"], json!(["Read", "Grep"]));
    // Esclusi, con il motivo.
    let p3 = profile::stored_profile(c, &version_of(c, 3)).unwrap().unwrap();
    assert_eq!((p3["eligible"].as_bool(), p3["ineligible_reasons"].clone()), (Some(false), json!(["not_approved", "executable_surface"])));
    let p4 = profile::stored_profile(c, &version_of(c, 4)).unwrap().unwrap();
    assert_eq!(p4["ineligible_reasons"], json!(["not_approved"]));
    let p8 = profile::stored_profile(c, &version_of(c, 8)).unwrap().unwrap();
    assert_eq!(p8["ineligible_reasons"], json!(["not_approved", "executable_surface", "unsupported_kind"]));
    assert_eq!(profile::stored_profile(c, &version_of(c, 6)).unwrap().unwrap()["approval"], "approved_with_limits");

    // Correzioni di Valerio: aggiunta e rimozione di una deduzione; restano dopo un ricalcolo completo.
    profile::set_user_capability(c, &v1, "review.project", "provides", true).unwrap();
    profile::set_user_capability(c, &v1, "domain.quality", "provides", false).unwrap();
    profile::refresh_all(c).unwrap();
    let p = profile::stored_profile(c, &v1).unwrap().unwrap();
    assert_eq!(p["provides"], json!([{"key": "review.project", "origin": "user", "evidence": "aggiunta da te"}]));
    // Un fatto scritto nei file non si toglie a mano; una chiave scritta male è rifiutata.
    assert!(profile::set_user_capability(c, &v1, "filesystem.read.project", "requires", false).is_err());
    assert!(profile::set_user_capability(c, &v1, "Review Project", "provides", true).is_err());
    // Ogni profilo rispetta lo schema `capability-profile`.
    for v in profile::latest_versions(c).unwrap() {
        let p = profile::stored_profile(c, &v).unwrap().unwrap();
        check_schema(&p);
        for e in p["provides"].as_array().unwrap().iter().chain(p["requires"].as_array().unwrap()) {
            assert_eq!(e["origin"] == "inferred", e.get("confidence").is_some(), "invariante 7: {e}");
        }
    }
}

/// Deduzione col modello: solo componenti ammessi, solo nome e descrizione mascherati, chiavi fuori formato
/// scartate, mai sopra una correzione di Valerio.
#[test]
fn p6_01_inference_with_model() {
    let e = env();
    let c = e.store.conn();
    profile::refresh_all(c).unwrap();
    let (v1, v2, v4) = (version_of(c, 1), version_of(c, 2), version_of(c, 4));
    profile::set_user_capability(c, &v2, "summary.project", "provides", false).unwrap();
    let provider = ScriptedProvider::new([Ok(json!({"components": [
        {"version_id": v1, "provides": [{"key": "review.project", "confidence": 0.9}, {"key": "Bad Key", "confidence": 1.0}], "inputs": ["progetto"], "outputs": ["lista di miglioramenti"]},
        {"version_id": v2, "provides": [{"key": "summary.project", "confidence": 0.8}, {"key": "read.files", "confidence": 0.7}], "inputs": [], "outputs": ["riassunto"]}
    ]}))]);
    let ids = profile::latest_versions(c).unwrap();
    let n = profile::infer(c, &provider as &dyn ModelProvider, &Masker::default(), &ids, "sonnet", Duration::from_secs(30)).unwrap();
    assert_eq!(n, 2, "review.project per 1, read.files per 2; summary.project è stata tolta da Valerio");
    let req = &provider.requests()[0];
    assert!(req.prompt.contains(&v1) && !req.prompt.contains(&v4), "solo componenti ammessi");
    assert!(req.prompt.contains("<dati>") && !req.prompt.contains("permesso read"));
    assert_eq!(req.schema["properties"]["components"]["items"]["properties"]["version_id"]["enum"].as_array().unwrap().len(), 5);
    let p1 = profile::stored_profile(c, &v1).unwrap().unwrap();
    assert!(p1["provides"].as_array().unwrap().iter().any(|e| e["key"] == "review.project" && e["origin"] == "inferred" && e["confidence"] == 0.9));
    assert_eq!(p1["outputs"], json!(["lista di miglioramenti"]));
    let p2 = profile::stored_profile(c, &v2).unwrap().unwrap();
    assert!(!p2["provides"].as_array().unwrap().iter().any(|e| e["key"] == "summary.project"), "{p2}");
}

/// P6-02: candidati per profilo e per descrizione, mai per il solo nome; esclusi con il motivo; conflitti.
#[test]
fn p6_02_candidates() {
    let e = env();
    let c = e.store.conn();
    profile::refresh_all(c).unwrap();
    let (v1, v3, v4, v5, v6) = (version_of(c, 1), version_of(c, 3), version_of(c, 4), version_of(c, 5), version_of(c, 6));
    profile::set_user_capability(c, &v1, "review.project", "provides", true).unwrap();

    let need = route::Need { capabilities: vec!["review.project".into()], text: "analizza il progetto e prepara miglioramenti".into() };
    let (found, excluded) = route::candidates(c, &need).unwrap();
    let ids: Vec<&str> = found.iter().map(|f| f.version_id.as_str()).collect();
    assert_eq!(ids[0], v1, "capacità corretta da Valerio e descrizione: primo");
    assert!(ids.contains(&v6.as_str()), "descrizione pertinente");
    // Il nome «Miglioramenti del progetto» non basta: la descrizione parla di traduzioni.
    assert!(!ids.contains(&v5.as_str()), "{ids:?}");
    // Non approvato e con parti eseguibili: fuori, con il motivo.
    let reason = |v: &str| excluded.iter().find(|x| x.version_id == v).map(|x| x.reasons.clone());
    assert_eq!(reason(&v4), Some(vec!["not_approved".to_string()]));
    assert_eq!(reason(&v3), Some(vec!["not_approved".to_string(), "executable_surface".to_string()]));
    assert_eq!(found[0].matched, vec![("review.project".to_string(), "user".to_string())]);

    // Conflitto registrato dalla verifica (Fase 3): resta il più pertinente.
    c.execute(
        "INSERT INTO edge (id, type, from_ref, to_ref, origin, confidence, method, created_at) VALUES ('E1', 'conflicts_with', ?1, ?2, 'extracted', 1, 'C-01', ?3)",
        params![v1, v6, T]).unwrap();
    let (found, excluded) = route::candidates(c, &need).unwrap();
    assert!(!found.iter().any(|f| f.version_id == v6));
    assert_eq!(excluded.iter().find(|x| x.version_id == v6).unwrap().reasons, vec!["conflict".to_string()]);

    // Nessuna sintassi FTS dal testo e nessun risultato inventato.
    let (none, _) = route::candidates(c, &route::Need { capabilities: vec![], text: "\" OR * NEAR( zzzzqqq".into() }).unwrap();
    assert!(none.is_empty());
}
