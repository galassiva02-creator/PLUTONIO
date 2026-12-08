//! Dati di prova comuni alle prove dell'orchestratore.
#![allow(dead_code)]
pub mod task;
use plutonio_core::{catalog, Store};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

pub const T: &str = "2026-12-07T19:00:00Z";
pub const PROFILE_SCHEMA: &str = include_str!("../../../../architecture/schemas/capability-profile.schema.json");

pub fn check_schema(doc: &Value) {
    check_against(PROFILE_SCHEMA, doc)
}

pub fn check_against(schema: &str, doc: &Value) {
    let s: Value = serde_json::from_str(schema).unwrap();
    let v = jsonschema::draft202012::new(&s).unwrap();
    let errors: Vec<String> = v.iter_errors(doc).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?} in {doc}");
}

pub fn ulid(n: u32) -> String {
    format!("01JG6R{:0>20}", n)
}

/// Un record di componente nel formato del catalogo (schema `component`).
#[allow(clippy::too_many_arguments)]
pub fn record(n: u32, name: &str, kind: &str, description: &str, tags: &[&str], perms: &[&str], exec: bool, tools: Option<&str>) -> Value {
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

pub fn version_of(c: &Connection, n: u32) -> String {
    c.query_row("SELECT id FROM component_version WHERE component_id = ?1", [ulid(n)], |r| r.get(0)).unwrap()
}

pub fn approve(c: &Connection, v: &str, decision: &str) {
    for s in ["parsed", "analyzing", "reviewed"] {
        c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [s, v]).unwrap();
    }
    let hash: String = c.query_row("SELECT content_hash FROM component_version WHERE id = ?1", [v], |r| r.get(0)).unwrap();
    c.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at) VALUES (?1, 'component_version', ?2, ?3, ?4, 'user', ?5)",
        params![format!("A{v}"), v, hash, decision, T]).unwrap();
    c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", [if decision == "approved" { "approved" } else { "restricted" }, v]).unwrap();
}

pub struct Env {
    pub _dir: tempfile::TempDir,
    pub store: Store,
}

pub fn env() -> Env {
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

