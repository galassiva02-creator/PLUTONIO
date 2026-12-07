//! Prove della tappa 1.3: progetti, impostazioni, permessi e approvazioni, backup, log, confine di progetto.
use plutonio_core::audit_log::{self, ListFilter};
use plutonio_core::policy::{self, Effect, Profile};
use plutonio_core::projects::{self, ProjectInput};
use plutonio_core::store::Store;
use plutonio_core::{backup, catalog, knowledge, logs, settings, ErrorCode};
use serde_json::json;

fn open() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    (dir, store)
}

fn input(v: serde_json::Value) -> ProjectInput {
    serde_json::from_value(v).unwrap()
}

fn last_event(store: &Store) -> audit_log::AuditEvent {
    audit_log::list(store.conn(), &ListFilter::default()).unwrap().remove(0)
}

fn approve_restore(store: &mut Store, backup_id: &str) -> String {
    let preview = policy::request(store, "backup", backup_id).unwrap();
    policy::decide(store, "backup", backup_id, &preview.plan_hash, "approved").unwrap().id
}

#[test]
fn projects_crud_and_validation() {
    let (_d, mut store) = open();
    let p = projects::create(&mut store, &input(json!({ "name": "  Sito web  ", "root_path": "K:\\Lavori\\sito" }))).unwrap();
    assert_eq!((p.name.as_str(), p.autonomy_profile, p.root_path.as_deref()), ("Sito web", None, Some("K:\\Lavori\\sito")));
    assert_eq!(last_event(&store).action, "project.created");

    let p2 = projects::update(&mut store, &p.id, &input(json!({ "autonomy_profile": "assisted" }))).unwrap();
    assert_eq!((p2.name.as_str(), p2.autonomy_profile, p2.root_path.as_deref()), ("Sito web", Some(Profile::Assisted), Some("K:\\Lavori\\sito")));
    let p3 = projects::update(&mut store, &p.id, &input(json!({ "name": "Sito", "root_path": null, "autonomy_profile": null }))).unwrap();
    assert_eq!((p3.name.as_str(), p3.autonomy_profile, p3.root_path), ("Sito", None, None));

    for bad in [json!({}), json!({ "name": "   " }), json!({ "name": "x", "autonomy_profile": "totale" })] {
        assert_eq!(projects::create(&mut store, &input(bad)).unwrap_err().code, ErrorCode::ValidationFailed);
    }
    assert!(serde_json::from_value::<ProjectInput>(json!({ "name": "x", "admin": true })).is_err());
    assert_eq!(projects::update(&mut store, "NON-ESISTE", &input(json!({ "name": "x" }))).unwrap_err().code, ErrorCode::NotFound);

    projects::create(&mut store, &input(json!({ "name": "Altro" }))).unwrap();
    projects::archive(&mut store, &p.id).unwrap();
    assert_eq!(projects::list(store.conn(), false).unwrap().len(), 1);
    assert_eq!(projects::list(store.conn(), true).unwrap().len(), 2);
    assert_eq!(projects::archive(&mut store, &p.id).unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(projects::update(&mut store, &p.id, &input(json!({ "name": "y" }))).unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(store.status().unwrap().projects, 1);
}

#[test]
fn settings_defaults_and_profiles() {
    let (_d, mut store) = open();
    let s = settings::get(store.conn()).unwrap();
    assert_eq!((s.default_autonomy_profile, s.ui_language.as_str()), (Profile::ControlledAutonomy, "it"), "predefinito scelto da Valerio (D-07)");

    assert_eq!(settings::set(&mut store, "default_autonomy_profile", &json!("totale")).unwrap_err().code, ErrorCode::ValidationFailed);
    assert_eq!(settings::set(&mut store, "chiave_inventata", &json!(1)).unwrap_err().code, ErrorCode::ValidationFailed);
    let s = settings::set(&mut store, "default_autonomy_profile", &json!("balanced")).unwrap();
    assert_eq!(s.default_autonomy_profile, Profile::Balanced);
    assert_eq!(last_event(&store).action, "settings.changed");

    // Un progetto può restringere il profilo generale, mai superarlo.
    let strict = projects::create(&mut store, &input(json!({ "name": "A", "autonomy_profile": "assisted" }))).unwrap();
    let wide = projects::create(&mut store, &input(json!({ "name": "B", "autonomy_profile": "controlled_autonomy" }))).unwrap();
    let plain = projects::create(&mut store, &input(json!({ "name": "C" }))).unwrap();
    assert_eq!(policy::effective_profile(store.conn(), Some(&strict.id)).unwrap(), Profile::Assisted);
    assert_eq!(policy::effective_profile(store.conn(), Some(&wide.id)).unwrap(), Profile::Balanced);
    assert_eq!(policy::effective_profile(store.conn(), Some(&plain.id)).unwrap(), Profile::Balanced);
    assert_eq!(policy::effective_profile(store.conn(), None).unwrap(), Profile::Balanced);
}

/// T-17 — Con il profilo predefinito un'azione a basso rischio procede e viene registrata;
/// quella distruttiva attende l'approvazione. P1-10 — approvazione mancante, sbagliata, scaduta, riusata, piano cambiato.
#[test]
fn t17_p1_10_destructive_actions_always_need_a_valid_approval() {
    // Tabella dei profili.
    for p in [Profile::Assisted, Profile::Balanced, Profile::ControlledAutonomy] {
        for action in policy::NEVER_SILENT {
            assert_eq!(policy::effect_for(p, action), Effect::Ask, "{action} non è mai silenziosa");
        }
        assert_eq!(policy::effect_for(p, "catalog.search"), Effect::Allow);
    }
    assert_eq!(policy::effect_for(Profile::Assisted, "project.create"), Effect::Ask);
    assert_eq!(policy::effect_for(Profile::ControlledAutonomy, "project.create"), Effect::Allow);

    let (_d, mut store) = open();
    assert_eq!(settings::get(store.conn()).unwrap().default_autonomy_profile, Profile::ControlledAutonomy);

    // Basso rischio: procede ed è registrata.
    let p = projects::create(&mut store, &input(json!({ "name": "Prima del backup" }))).unwrap();
    let ev = last_event(&store);
    assert_eq!((ev.action.as_str(), ev.outcome.as_str(), ev.subject_id.as_deref()), ("project.created", "ok", Some(p.id.as_str())));

    let b1 = backup::create(&mut store).unwrap();
    let b2 = backup::create(&mut store).unwrap();
    projects::create(&mut store, &input(json!({ "name": "Dopo il backup" }))).unwrap();
    let before = store.content_fingerprint().unwrap();

    // Senza approvazione.
    assert_eq!(backup::restore(&mut store, &b1.id, None).unwrap_err().code, ErrorCode::ApprovalRequired);
    let ev = last_event(&store);
    assert_eq!((ev.action.as_str(), ev.outcome.as_str()), ("backup.restore", "denied"));
    // Con un identificativo inventato.
    assert_eq!(backup::restore(&mut store, &b1.id, Some("01JEK3Z8Q0R5T7V9X1B3D5F7H9")).unwrap_err().code, ErrorCode::ApprovalRequired);
    // Non si può decidere su un piano non visto.
    assert_eq!(policy::decide(&mut store, "backup", &b1.id, &format!("sha256:{}", "0".repeat(64)), "approved").unwrap_err().code, ErrorCode::ApprovalMismatch);
    // Un rifiuto non autorizza.
    let preview = policy::request(&store, "backup", &b1.id).unwrap();
    assert_eq!(preview.plan["safety_backup_first"], true);
    let rejected = policy::decide(&mut store, "backup", &b1.id, &preview.plan_hash, "rejected").unwrap();
    assert_eq!(backup::restore(&mut store, &b1.id, Some(&rejected.id)).unwrap_err().code, ErrorCode::ApprovalRequired);
    // Un'approvazione per un altro backup non vale.
    let for_b2 = approve_restore(&mut store, &b2.id);
    assert_eq!(backup::restore(&mut store, &b1.id, Some(&for_b2)).unwrap_err().code, ErrorCode::ApprovalMismatch);
    // Approvazione scaduta.
    let expired = approve_restore(&mut store, &b1.id);
    store.conn().execute("UPDATE approval SET expires_at = '2020-01-01T00:00:00.000Z' WHERE id = ?1", [&expired]).unwrap();
    assert_eq!(backup::restore(&mut store, &b1.id, Some(&expired)).unwrap_err().code, ErrorCode::ApprovalRequired);
    // Piano cambiato dopo l'approvazione: il file del backup è stato alterato.
    let ok = approve_restore(&mut store, &b1.id);
    let original = std::fs::read(&b1.path).unwrap();
    let mut tampered = original.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    std::fs::write(&b1.path, &tampered).unwrap();
    assert_eq!(backup::restore(&mut store, &b1.id, Some(&ok)).unwrap_err().code, ErrorCode::ApprovalMismatch);
    // Anche approvando il file alterato, il backup non verificato non viene usato.
    let on_tampered = approve_restore(&mut store, &b1.id);
    assert_eq!(backup::restore(&mut store, &b1.id, Some(&on_tampered)).unwrap_err().code, ErrorCode::BackupUnverified);
    std::fs::write(&b1.path, &original).unwrap();

    // Dopo tutti i rifiuti i dati dell'utente sono quelli di prima.
    assert_eq!(projects::list(store.conn(), true).unwrap().len(), 2);
    assert_ne!(store.content_fingerprint().unwrap(), before, "sono cambiati solo registro e approvazioni");
    let denied = audit_log::list(store.conn(), &ListFilter { outcome: Some("denied".into()), ..Default::default() }).unwrap();
    assert!(denied.len() >= 6, "ogni rifiuto è registrato: {}", denied.len());

    // Con l'approvazione giusta il ripristino procede; la stessa approvazione non si riusa.
    backup::restore(&mut store, &b1.id, Some(&ok)).unwrap();
    assert_eq!(projects::list(store.conn(), true).unwrap().len(), 1);
    let again = backup::restore(&mut store, &b1.id, Some(&ok)).unwrap_err();
    assert_eq!(again.code, ErrorCode::ApprovalRequired);
}

/// P1-09 — Backup, modifica dei dati, ripristino: dati uguali al momento del backup; il registro resta intero.
#[test]
fn p1_09_backup_modify_restore_roundtrip() {
    let (dir, mut store) = open();
    catalog::load_fixtures(&mut store).unwrap();
    let proj = projects::create(&mut store, &input(json!({ "name": "Progetto A" }))).unwrap();
    settings::set(&mut store, "default_autonomy_profile", &json!("balanced")).unwrap();

    let data_tables = ["component", "component_version", "component_version_host", "permission_requirement",
                       "executable_surface", "source_repository", "project", "settings", "policy", "knowledge_item"];
    let dump = |store: &Store| -> Vec<String> {
        data_tables.iter().map(|t| {
            let mut stmt = store.conn().prepare(&format!("SELECT * FROM {t} ORDER BY 1, 2")).unwrap();
            let n = stmt.column_count();
            let rows: Vec<String> = stmt.query_map([], |r| {
                Ok((0..n).map(|i| format!("{:?}", r.get_ref(i).unwrap())).collect::<Vec<_>>().join("|"))
            }).unwrap().map(|r| r.unwrap()).collect();
            format!("{t}:{}", rows.join("\n"))
        }).collect()
    };
    let at_backup = dump(&store);
    let snap = backup::create(&mut store).unwrap();
    assert!(snap.verified && snap.kind == "manual");
    assert!(snap.path.exists() && snap.path.with_extension("json").exists());
    assert!(store.status().unwrap().last_backup_at.is_some());
    let events_at_backup = store.status().unwrap().audit_events;

    // Modifiche dopo il backup.
    let first = catalog::search(&store, &Default::default()).unwrap().items[0].id.clone();
    catalog::archive(&mut store, &first).unwrap();
    projects::update(&mut store, &proj.id, &input(json!({ "name": "Rinominato" }))).unwrap();
    projects::create(&mut store, &input(json!({ "name": "Nuovo" }))).unwrap();
    settings::set(&mut store, "default_autonomy_profile", &json!("assisted")).unwrap();
    assert_ne!(dump(&store), at_backup);
    let events_before_restore = store.status().unwrap().audit_events;

    let approval = approve_restore(&mut store, &snap.id);
    backup::restore(&mut store, &snap.id, Some(&approval)).unwrap();

    assert_eq!(dump(&store), at_backup, "i dati sono quelli del momento del backup");
    assert_eq!(catalog::search(&store, &Default::default()).unwrap().total, 30);
    assert!(!catalog::search(&store, &catalog::SearchQuery { text: "sicurezza".into(), ..Default::default() }).unwrap().items.is_empty());
    assert_eq!(settings::get(store.conn()).unwrap().default_autonomy_profile, Profile::Balanced);

    // Il registro non ha perso nulla: eventi di prima + approvazione + ripristino, catena integra.
    let report = audit_log::verify(store.conn()).unwrap();
    assert!(report.intact);
    assert_eq!(report.checked, events_before_restore + 2);
    assert!(report.checked > events_at_backup);
    let ev = last_event(&store);
    assert_eq!((ev.action.as_str(), ev.outcome.as_str()), ("backup.restore", "ok"));
    let safety = ev.details["safety_backup"].as_str().unwrap().to_string();

    // È stata fatta una copia di sicurezza prima del ripristino, e contiene le modifiche annullate.
    let all = backup::list(&store).unwrap();
    let safety_snap = all.iter().find(|s| s.id == safety).expect("copia di sicurezza presente");
    assert_eq!(safety_snap.kind, "auto");
    let copy = rusqlite::Connection::open(&safety_snap.path).unwrap();
    let renamed: i64 = copy.query_row("SELECT count(*) FROM project WHERE name = 'Rinominato'", [], |r| r.get(0)).unwrap();
    assert_eq!(renamed, 1);
    drop(copy);

    // Si può tornare anche allo stato precedente al ripristino, e l'archivio si riapre regolarmente.
    let approval = approve_restore(&mut store, &safety);
    backup::restore(&mut store, &safety, Some(&approval)).unwrap();
    assert_eq!(projects::list(store.conn(), false).unwrap().len(), 2);
    assert!(audit_log::verify(store.conn()).unwrap().intact);
    drop(store);
    let reopened = Store::open(dir.path()).unwrap();
    assert!(audit_log::verify(reopened.conn()).unwrap().intact);
    let ok: String = reopened.conn().query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    assert_eq!(ok, "ok");
}

/// Un backup di altri dati non viene ripristinato sopra questi.
#[test]
fn foreign_backup_is_refused() {
    let (_d1, mut other) = open();
    projects::create(&mut other, &input(json!({ "name": "Di un altro" }))).unwrap();
    let foreign = backup::create(&mut other).unwrap();

    let (dir, mut store) = open();
    projects::create(&mut store, &input(json!({ "name": "Mio" }))).unwrap();
    for ext in ["db", "json"] {
        std::fs::copy(foreign.path.with_extension(ext), dir.path().join("backups").join(&foreign.file_name).with_extension(ext)).unwrap();
    }
    let approval = approve_restore(&mut store, &foreign.id);
    assert_eq!(backup::restore(&mut store, &foreign.id, Some(&approval)).unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(projects::list(store.conn(), false).unwrap()[0].name, "Mio");
    assert_eq!(policy::request(&store, "backup", "non-esiste.db").unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(policy::request(&store, "component", "x").unwrap_err().code, ErrorCode::ValidationFailed);
}

/// Si conservano gli ultimi 10 backup automatici; quelli manuali restano.
#[test]
fn automatic_backups_are_pruned_manual_ones_kept() {
    let (_d, mut store) = open();
    let manual = backup::create(&mut store).unwrap();
    for _ in 0..3 {
        let a = approve_restore(&mut store, &manual.id);
        backup::restore(&mut store, &manual.id, Some(&a)).unwrap(); // ogni ripristino crea un backup automatico
    }
    for _ in 0..9 {
        let a = approve_restore(&mut store, &manual.id);
        backup::restore(&mut store, &manual.id, Some(&a)).unwrap();
    }
    let all = backup::list(&store).unwrap();
    assert_eq!(all.iter().filter(|s| s.kind == "auto").count(), backup::KEEP_AUTOMATIC);
    assert!(all.iter().any(|s| s.id == manual.id));
    assert!(audit_log::verify(store.conn()).unwrap().intact);
}

/// T-15 — Confine di progetto: una ricerca dal progetto B non restituisce nulla del progetto A.
#[test]
fn t15_project_boundary_at_storage_level() {
    let (_d, mut store) = open();
    let a = projects::create(&mut store, &input(json!({ "name": "A" }))).unwrap();
    let b = projects::create(&mut store, &input(json!({ "name": "B" }))).unwrap();
    let c = store.conn();
    c.execute("INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, created_at) VALUES ('K1', ?1, 'document', 'Contratto riservato', 'verified_fact', '2026-12-07T00:00:00.000Z')", [&a.id]).unwrap();
    c.execute("INSERT INTO knowledge_version (id, item_id, version, content_ref, sha256, author, created_at) VALUES ('KV1', 'K1', 1, 'blob', 'sha256:x', 'user', '2026-12-07T00:00:00.000Z')", []).unwrap();
    c.execute("INSERT INTO chunk (id, version_id, project_id, ordinal, section, line_start, line_end, text) VALUES ('CH1', 'KV1', ?1, 0, 'Clausole', 10, 14, 'Il compenso pattuito è di diecimila euro.')", [&a.id]).unwrap();

    let from_a = knowledge::find_chunks(c, &a.id, "compenso", 10).unwrap();
    assert_eq!(from_a.len(), 1);
    assert_eq!((from_a[0].section.as_deref(), from_a[0].line_start, from_a[0].line_end), (Some("Clausole"), Some(10), Some(14)));
    assert!(knowledge::find_chunks(c, &b.id, "compenso", 10).unwrap().is_empty());
    assert!(knowledge::find_chunks(c, &b.id, "", 10).unwrap().is_empty(), "nemmeno come frammento");
    assert!(knowledge::find_chunks(c, "", "compenso", 10).unwrap().is_empty());
    assert!(knowledge::find_chunks(c, "%", "compenso", 10).unwrap().is_empty());
    // Un frammento etichettato con un progetto ma appartenente a un documento di un altro non passa:
    // dalla migrazione 0007 il database lo rifiuta già in scrittura.
    let e = c.execute("INSERT INTO chunk (id, version_id, project_id, ordinal, text) VALUES ('CH2', 'KV1', ?1, 1, 'compenso copiato per errore')", [&b.id]).unwrap_err();
    assert!(e.to_string().contains("chunk_project_mismatch"), "{e}");
    assert!(knowledge::find_chunks(c, &b.id, "compenso", 10).unwrap().is_empty());
    // Senza progetto la conoscenza non si può nemmeno scrivere.
    assert!(c.execute("INSERT INTO chunk (id, version_id, project_id, ordinal, text) VALUES ('CH3', 'KV1', NULL, 2, 'x')", []).is_err());
}

/// P1-12 (parte 2) — I log tecnici non contengono segreti e ruotano.
#[test]
fn p1_12_technical_logs_are_masked_and_rotated() {
    let (dir, mut store) = open();
    let token = format!("{}{}", "ghp_", "Z9y8".repeat(9));
    store.masker_mut().register("frase-segreta-di-prova");
    let logger = logs::Logger::new(&dir.path().join("logs")).with_max_bytes(2_000);
    logger.write(store.masker(), "ERROR", &format!("clone fallito: https://user:{token}@example.invalid/repo.git\nseconda riga con frase-segreta-di-prova"));
    for i in 0..200 {
        logger.write(store.masker(), "INFO", &format!("riga {i} password=abc123def456"));
    }
    let mut files = 0;
    for entry in std::fs::read_dir(dir.path().join("logs")).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        files += 1;
        assert!(!text.contains(&token) && !text.contains("frase-segreta-di-prova") && !text.contains("abc123def456"), "segreto nel log {path:?}");
        assert!(text.lines().all(|l| l.split(' ').count() >= 3), "una riga per evento");
        assert!(std::fs::metadata(&path).unwrap().len() < 4_000);
    }
    assert!(files > 1 && files <= logs::KEEP_FILES, "rotazione: {files} file");
}
