//! Prova della tappa 9.3 (blueprint della Fase 9, §3.5 e §5.2): T-31 e T-35.
//! Catalogo sintetico scritto con SQL, rispettando i vincoli del database (approvazioni dell'utente,
//! transizioni ammesse), per avere fonti GitHub senza rete.
use plutonio_core::Store;
use plutonio_multipc::align::{plan, repo_key, seed_base, set_excluded, summary_text};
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

#[test]
fn repo_keys() {
    assert_eq!(repo_key("https://github.com/MattPocock/Skills.git/").as_deref(), Some("mattpocock/skills"));
    assert_eq!(repo_key("mattpocock/skills").as_deref(), Some("mattpocock/skills"));
    assert_eq!(repo_key("C:/dati"), None);
}

#[test]
fn t35_a_card_is_never_ready_without_a_passing_health_check() {
    let (_d, s) = pc("PC fisso");
    let n = seed_base(&s).unwrap();
    assert!(n >= 40);
    assert_eq!(seed_base(&s).unwrap(), n, "ripetere non duplica");

    // Solo schede, nulla nel catalogo: nessuna voce pronta.
    let p0 = plan(&s).unwrap();
    assert_eq!(p0["total"].as_u64().unwrap() as usize, n);
    assert!(p0["summary"].get("pronto").is_none(), "{}", p0["summary"]);
    assert_eq!(item(&p0, "mattpocock/skills")["readiness"], "da_importare");
    assert_eq!(item(&p0, "figma-mcp")["readiness"], "da_installare", "un connettore non è mai pronto prima del controllo vero");

    let url = "https://github.com/mattpocock/skills";
    let v1 = component(&s, url, "skills/a", "a", "sha256:aa", "imported", false);
    assert_eq!(item(&plan(&s).unwrap(), "mattpocock/skills")["readiness"], "da_verificare");
    let v2 = component(&s, url, "skills/b", "b", "sha256:bb", "approved", false);
    assert_eq!(item(&plan(&s).unwrap(), "mattpocock/skills")["readiness"], "da_installare");
    installed(&s, &v2, "installed", Some("not_verified"));
    assert_eq!(item(&plan(&s).unwrap(), "mattpocock/skills")["readiness"], "da_configurare", "installato senza salute: non pronto");
    installed(&s, &v2, "failed", None);
    assert_ne!(item(&plan(&s).unwrap(), "mattpocock/skills")["readiness"], "pronto");
    installed(&s, &v2, "installed", Some("ok"));
    let p = plan(&s).unwrap();
    assert_eq!(item(&p, "mattpocock/skills")["readiness"], "pronto");
    assert_eq!(item(&p, "mattpocock/skills")["local"]["ready"], 1);
    let _ = v1;

    // Approvato ma con codice eseguibile: l'installatore non lo prende.
    let curl = "https://github.com/obra/superpowers";
    if p["items"].as_array().unwrap().iter().any(|i| i["id"] == "obra/superpowers") {
        component(&s, curl, "x", "x", "sha256:cc", "approved", true);
        let q = plan(&s).unwrap();
        assert_eq!(item(&q, "obra/superpowers")["readiness"], "da_verificare");
    }

    // Esclusione reversibile.
    set_excluded(&s, "mattpocock/skills", true).unwrap();
    assert_eq!(item(&plan(&s).unwrap(), "mattpocock/skills")["readiness"], "escluso");
    set_excluded(&s, "mattpocock/skills", false).unwrap();
    assert_eq!(item(&plan(&s).unwrap(), "mattpocock/skills")["readiness"], "pronto");
    assert!(!summary_text(&plan(&s).unwrap()).is_empty());
}

#[test]
fn t31_alignment_plan_between_two_pcs() {
    let shared = tempfile::tempdir().unwrap();
    let remote = FolderRemote::new(shared.path());
    let loc = shared.path().to_string_lossy().to_string();
    let (_a, a) = pc("PC fisso");
    let (_b, b) = pc("Portatile");
    create(&a, &remote, "folder", &loc, "Casa").unwrap();
    let founder = inspect(&remote).unwrap()["founder_fingerprint"].as_str().unwrap().to_string();
    join(&b, &remote, "folder", &loc, &founder).unwrap();
    seed_base(&a).unwrap();
    seed_base(&b).unwrap();

    // Sul PC A: tre parti di mattpocock/skills approvate; A le annuncia all'ecosistema.
    let url = "https://github.com/mattpocock/skills";
    for (path, hash) in [("skills/a", "sha256:aa"), ("skills/b", "sha256:bb"), ("skills/c", "sha256:cc")] {
        component(&a, url, path, path, hash, "approved", false);
        record_change(&a, "component.approved", json!({"source_url": url, "path_in_source": path, "content_hash": hash, "name": path})).unwrap();
    }
    // Un plugin del Builder: non viene da GitHub, va copiato.
    record_change(&a, "component.approved", json!({"source_url": null, "path_in_source": "builder/mio", "content_hash": "sha256:dddddddddddddddddddd", "name": "mio-plugin", "copy": true})).unwrap();
    // A esclude una voce della base.
    set_excluded(&a, "figma-mcp", true).unwrap();
    sync(&a, &remote).unwrap();

    // Sul PC B: «a» uguale e installato, «b» con impronta diversa, «c» assente.
    let va = component(&b, url, "skills/a", "a", "sha256:aa", "approved", false);
    installed(&b, &va, "installed", Some("ok"));
    component(&b, url, "skills/b", "b", "sha256:XX", "imported", false);
    sync(&b, &remote).unwrap();
    let p = plan(&b).unwrap();

    let m = item(&p, "mattpocock/skills");
    assert_eq!(m["readiness"], "da_verificare", "impronta diversa → da verificare, non installato: {m}");
    assert_eq!(m["fingerprint_mismatch"][0]["path"], "skills/b");
    assert_eq!(m["from_ecosystem"][0]["path"], "skills/c", "la parte assente si prende da GitHub");
    assert_eq!(item(&p, "figma-mcp")["readiness"], "escluso", "l'esclusione arriva dall'altro PC");
    let copy = p["items"].as_array().unwrap().iter().find(|i| i["action"] == "copy").expect("voce da copiare");
    assert_eq!(copy["name"], "mio-plugin");
    assert!(p["summary"].get("pronto").is_none(), "niente è pronto se un'impronta non torna");

    assert!(summary_text(&p).contains("da copiare"));
}

/// Correzione dopo la prova sul PC del 2026-12-08: un plugin bloccato dalla verifica non è «da riparare»
/// (azione «none»), e un plugin previsto che Claude Code ha già da un altro elenco conta come pronto.
/// (Dalla 1.2.0 ECC è «ESCLUSO» dalla base: la prova usa Superpowers, che resta installabile.)
#[test]
fn blocked_and_already_in_claude_code_elsewhere() {
    let (_d, s) = pc("pc-a");
    seed_base(&s).unwrap();
    let url = "https://github.com/obra/superpowers";
    let v = component(&s, url, "", "superpowers", "sha256:ee", "imported", false);
    let i = item(&plan(&s).unwrap(), "obra/superpowers").clone();
    assert_eq!(i["action"], "verify", "{i}");

    let c = s.conn();
    c.execute("INSERT INTO audit_run (id, scope_kind, analyzer_version, rules_version, status, started_at) VALUES ('r1', 'all', 't', 't', 'running', ?1)", [NOW]).unwrap();
    c.execute(
        "INSERT INTO audit_result (id, audit_run_id, version_id, content_hash, analyzer_version, rules_version, outcome, redistribution, report_json, report_hash, created_at)
         VALUES ('a1', 'r1', ?1, 'sha256:ee', 't', 't', 'blocked', 'allowed', '{}', 'sha256:00', ?2)",
        params![v, NOW],
    )
    .unwrap();
    let i = item(&plan(&s).unwrap(), "obra/superpowers").clone();
    assert_eq!((i["readiness"].as_str(), i["action"].as_str()), (Some("da_verificare"), Some("none")), "{i}");
    assert!(i["reason"].as_str().unwrap().contains("Bloccato"));

    c.execute(
        "INSERT INTO existing_component (id, kind, name, scope, detail_json, present, first_seen, last_seen) VALUES ('plugin:superpowers@sp:user', 'plugin', 'superpowers@sp', 'user', ?1, 1, ?2, ?2)",
        params![json!({"plugin": "superpowers", "marketplace": "sp"}).to_string(), NOW],
    )
    .unwrap();
    let i = item(&plan(&s).unwrap(), "obra/superpowers").clone();
    assert_eq!((i["readiness"].as_str(), i["action"].as_str()), (Some("pronto"), Some("none")), "{i}");
    assert!(i["reason"].as_str().unwrap().contains("«sp»"));
}
