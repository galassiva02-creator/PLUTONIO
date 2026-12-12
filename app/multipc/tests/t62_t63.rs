//! Prova della tappa 1.2.5 (blueprint 1.2.0 §4, D-58): T-62 (regola S-08) e T-63 (`rollout`).
//! Schede di prova scritte con SQL; componenti importati finti come in p9_03.rs (niente rete).
use plutonio_core::consent::{entry_gate, version_lt, PLUTONIO_VERSION};
use plutonio_core::Store;
use plutonio_multipc::align::{plan, plan_at};
use plutonio_multipc::*;
use rusqlite::params;
use serde_json::{json, Value};

const NOW: &str = "2026-12-08T00:00:00.000Z";

fn pc(name: &str) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    ensure_device(&store, name, true).unwrap();
    (dir, store)
}

/// Un componente importato da GitHub; `state` = imported | approved; `exe` = ha codice eseguibile.
fn component(store: &Store, url: &str, path: &str, name: &str, hash: &str, state: &str, exe: bool) -> String {
    let c = store.conn();
    let repo: String = match c.query_row("SELECT id FROM source_repository WHERE url = ?1", [url], |r| r.get(0)) {
        Ok(id) => id,
        Err(_) => {
            let id = ulid::Ulid::generate().to_string();
            c.execute("INSERT INTO source_repository (id, kind, url, first_seen_at) VALUES (?1, 'github', ?2, ?3)", params![id, url, NOW]).unwrap();
            id
        }
    };
    let imp = ulid::Ulid::generate().to_string();
    c.execute("INSERT INTO import (id, repository_id, commit_sha, imported_at, importer_version) VALUES (?1, ?2, 'abc', ?3, 'test')", params![imp, repo, NOW]).unwrap();
    let cid = ulid::Ulid::generate().to_string();
    c.execute(
        "INSERT INTO component (id, slug, name, component_type, portability, origin_kind, source_repository_id, path_in_source, created_at) VALUES (?1, ?2, ?3, 'skill', 'unknown', 'imported', ?4, ?5, ?6)",
        params![cid, name, name, repo, path, NOW],
    )
    .unwrap();
    let vid = ulid::Ulid::generate().to_string();
    c.execute(
        "INSERT INTO component_version (id, component_id, import_id, content_hash, has_executable_surface, record_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, '{}', ?6)",
        params![vid, cid, imp, hash, exe as i64, NOW],
    )
    .unwrap();
    if state == "approved" {
        for s in ["parsed", "analyzing", "reviewed"] {
            c.execute("UPDATE component_version SET state = ?1 WHERE id = ?2", params![s, vid]).unwrap();
        }
        c.execute("INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at) VALUES (?1, 'component_version', ?2, ?3, 'approved', 'user', ?4)", params![ulid::Ulid::generate().to_string(), vid, hash, NOW]).unwrap();
        c.execute("UPDATE component_version SET state = 'approved' WHERE id = ?1", [&vid]).unwrap();
    }
    vid
}

/// Un'installazione in Claude Code (Fase 5) con lo stato e la salute dati.
fn installed(store: &Store, vid: &str, state: &str, health: Option<&str>) {
    let c = store.conn();
    let w = ulid::Ulid::generate().to_string();
    c.execute("INSERT INTO wrapped_package (id, version_id, kind, plugin_name, plugin_version, staging_path, files_json, content_hash, created_at) VALUES (?1, ?2, 'wrapped_component', 'p', '0.1.0', 'x', '[]', 'sha256:00', ?3)", params![w, vid, NOW]).unwrap();
    let p = ulid::Ulid::generate().to_string();
    c.execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, wrapped_id, plugin_name, plugin_version, scope, plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at) VALUES (?1, 'install', 'component_version', ?2, ?3, 'p', '0.1.0', 'user', '{}', '{}', 'sha256:00', 1, ?4, ?4)",
        params![p, vid, w, NOW],
    )
    .unwrap();
    let err = (state == "failed").then_some("{\"code\":\"x\"}");
    c.execute("INSERT INTO installation (id, plan_id, action, state, health_status, error_json, started_at) VALUES (?1, ?2, 'install', ?3, ?4, ?5, ?6)", params![ulid::Ulid::generate().to_string(), p, state, health, err, NOW]).unwrap();
}

fn item<'a>(p: &'a Value, id: &str) -> &'a Value {
    p["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("manca {id}"))
}

const SHA: &str = "22f0b463e7a5e579904dd6211a520321035526f7";

fn expect(store: &Store, entry: Value) {
    store
        .conn()
        .execute("INSERT INTO expected_component (id, origin, entry_json, excluded, updated_at) VALUES (?1, 'ecosystem', ?2, 0, ?3)", params![entry["id"].as_str().unwrap(), entry.to_string(), NOW])
        .unwrap();
}

fn card(id: &str, url: &str, commit: &str, license: &str, rollout: Option<&str>) -> Value {
    let mut e = json!({"id": id, "name": id, "install_mode": "skill_folder", "readiness": "da_importare", "readiness_reason": "prova",
        "license": license, "source": {"kind": "github", "url": url, "commit": commit, "checked_at": "2026-12-12"}, "level": "STANDARD"});
    if let Some(r) = rollout {
        e["rollout"] = json!(r);
    }
    e
}

#[test]
fn versions_compare_by_number() {
    assert!(version_lt("1.2.0", "1.4.0") && version_lt("1.2.0", "1.10.0") && !version_lt("1.4.0", "1.4.0") && !version_lt("1.6.1", "1.4.0"));
    assert!(PLUTONIO_VERSION.split('.').count() == 3);
}

#[test]
fn t62_s08_no_full_commit_or_unknown_license_is_not_installed() {
    let (_d, s) = pc("PC fisso");
    expect(&s, card("o/corto", "https://github.com/o/corto", "22f0b46", "MIT", None));
    expect(&s, card("o/senza", "https://github.com/o/senza", "unknown", "MIT", None));
    expect(&s, card("o/licenza", "https://github.com/o/licenza", SHA, "unknown", None));
    expect(&s, card("o/buona", "https://github.com/o/buona", SHA, "MIT", None));
    // Una voce senza commit ma già installata e in salute: non si tocca.
    expect(&s, card("o/installata", "https://github.com/o/installata", "unknown", "unknown", None));
    let v = component(&s, "https://github.com/o/installata", "skills/a", "a", "sha256:aa", "approved", false);
    installed(&s, &v, "installed", Some("ok"));
    // Una voce senza commit con una versione approvata ma non installata: nessuna installazione nuova.
    expect(&s, card("o/approvata", "https://github.com/o/approvata", "unknown", "MIT", None));
    component(&s, "https://github.com/o/approvata", "skills/b", "b", "sha256:bb", "approved", false);

    let p = plan(&s).unwrap();
    for id in ["o/corto", "o/senza", "o/licenza", "o/approvata"] {
        let it = item(&p, id);
        assert_eq!(it["action"], "none", "{id}: {it}");
        assert_eq!(it["readiness"], "da_verificare", "{id}");
        assert_eq!(it["gate"], "s08", "{id}");
        assert!(it["reason"].as_str().unwrap().contains("S-08"), "{id}: {}", it["reason"]);
    }
    assert_eq!(item(&p, "o/buona")["action"], "import");
    assert!(item(&p, "o/buona").get("gate").is_none());
    let it = item(&p, "o/installata");
    assert_eq!(it["readiness"], "pronto", "una voce già installata resta com'è: {it}");
    assert!(it.get("gate").is_none());
    // La stessa regola vale fuori dal piano.
    assert_eq!(entry_gate(&card("x", "https://github.com/x/y", "abc1234", "MIT", None), "1.2.0").map(|g| g.0), Some("s08"));
    assert_eq!(entry_gate(&json!({"install_mode": "reference_only", "source": {"commit": "unknown"}, "license": "unknown"}), "1.2.0"), None);
    // Livelli «su richiesta» ed «escluso»: fuori dalla configurazione standard, anche con commit e licenza.
    for level in ["SPECIALISTICO", "ESCLUSO"] {
        let mut c = card("x", "https://github.com/x/y", SHA, "MIT", None);
        c["level"] = json!(level);
        assert_eq!(entry_gate(&c, "1.2.0").map(|g| g.0), Some("level"), "{level}");
    }
    let mut c = card("o/su-richiesta", "https://github.com/o/su-richiesta", SHA, "MIT", None);
    c["level"] = json!("SPECIALISTICO");
    expect(&s, c);
    let it = item(&plan(&s).unwrap(), "o/su-richiesta").clone();
    assert_eq!((it["readiness"].as_str(), it["action"].as_str(), it["gate"].as_str()), (Some("solo_riferimento"), Some("none"), Some("level")), "{it}");
}

#[test]
fn t63_rollout_entries_are_shown_never_queued_until_their_version() {
    let (_d, s) = pc("PC fisso");
    expect(&s, card("o/nuova", "https://github.com/o/nuova", SHA, "MIT", Some("1.4.0")));
    let mut conn = card("o/connettore", "https://github.com/o/connettore", "unknown", "MIT", Some("1.4.0"));
    conn["install_mode"] = json!("claude_mcp");
    conn["readiness"] = json!("da_verificare");
    conn["connector"] = json!({"transport": "http", "url": "https://example.org/mcp", "name": "prova"});
    expect(&s, conn);

    let p = plan_at(&s, "1.2.0").unwrap();
    for id in ["o/nuova", "o/connettore"] {
        let it = item(&p, id);
        assert_eq!(it["action"], "none", "{id}: {it}");
        assert_eq!(it["gate"], "rollout", "{id}");
        assert!(it["reason"].as_str().unwrap().contains("1.4.0"), "{id}");
        assert_eq!(it["rollout"], "1.4.0");
    }
    let p = plan_at(&s, "1.4.0").unwrap();
    assert_eq!(item(&p, "o/nuova")["action"], "import", "con la 1.4.0 la voce entra in coda");
    assert_eq!(item(&p, "o/connettore")["action"], "add_connector");
    assert!(item(&p, "o/nuova").get("gate").is_none());
}
