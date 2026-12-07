//! Tappa 7.5: P7-11 (T-24, lezioni con approvazione) e P7-15 (esportazione e ripristino).
use plutonio_brain::{docs, export, lessons, search, sources};
use plutonio_core::error::ErrorCode;
use plutonio_core::store::Store;
use serde_json::{json, Value};

const T: &str = "2026-12-07T22:00:00Z";
const A: &str = "01JG7PRJA00000000000000000";
const B: &str = "01JG7PRJB00000000000000000";

fn setup() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for (id, n) in [(A, "A"), (B, "B")] {
        store.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, ?2, ?3)", [id, n, T]).unwrap();
    }
    (dir, store)
}

fn incident(s: &Store, p: &str, n: &str) -> String {
    sources::insert_item(s, &sources::NewItem { project_id: p, kind: "incident", title: format!("Incidente {n}"), text: format!("Il passo {n} è stato fermato."),
        epistemic_status: "verified_fact", state: "published", origin: "plutonio", origin_ref: format!("incident:test:{n}"), author: "plutonio" }).unwrap().unwrap()
}

fn schema(name: &str, doc: &Value) {
    let s: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/../../architecture/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    let v = jsonschema::draft202012::new(&s).unwrap();
    let errs: Vec<String> = v.iter_errors(doc).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}");
}

fn state(s: &Store, id: &str) -> String {
    s.conn().query_row("SELECT state FROM knowledge_item WHERE id = ?1", [id], |r| r.get(0)).unwrap()
}

#[test]
fn p7_11_lessons_need_repeatability_and_approval() {
    let (_d, mut s) = setup();
    let i1 = incident(&s, A, "1");
    let i2 = incident(&s, A, "2");
    let ib = incident(&s, B, "b");
    // incidente di un altro progetto: rifiutato
    assert!(lessons::propose(&mut s, A, "lesson", "X", "Y", &[ib], true).is_err());

    // un solo incidente, proposta del modello: resta proposta, non passa la ripetibilità senza conferma
    let l1 = lessons::propose(&mut s, A, "lesson", "Controlla il percorso", "Prima di scrivere controlla il percorso.", &[i1.clone()], true).unwrap();
    assert_eq!(state(&s, &l1), "proposed");
    let ep: String = s.conn().query_row("SELECT epistemic_status FROM knowledge_item WHERE id = ?1", [&l1], |r| r.get(0)).unwrap();
    assert_eq!(ep, "hypothesis");
    assert_eq!(lessons::approve(&mut s, A, &l1).unwrap_err().code, ErrorCode::InvalidTransition);
    assert!(!lessons::check_repeatability(&mut s, A, &l1, false).unwrap());
    assert_eq!(state(&s, &l1), "proposed");
    schema("lesson", &lessons::view(s.conn(), A, &l1).unwrap());
    // il database rifiuta comunque la scorciatoia
    assert!(s.conn().execute("UPDATE knowledge_item SET state = 'published' WHERE id = ?1", [&l1]).is_err());
    assert!(s.conn().execute("UPDATE lesson_review SET stage = 'published' WHERE item_id = ?1", [&l1]).is_err());
    // con la conferma esplicita passa in revisione, poi approvazione e pubblicazione
    assert!(lessons::check_repeatability(&mut s, A, &l1, true).unwrap());
    assert_eq!(lessons::publish(&mut s, A, &l1).unwrap_err().code, ErrorCode::InvalidTransition);
    lessons::approve(&mut s, A, &l1).unwrap();
    lessons::publish(&mut s, A, &l1).unwrap();
    assert_eq!(state(&s, &l1), "published");
    let v = lessons::view(s.conn(), A, &l1).unwrap();
    schema("lesson", &v);
    assert_eq!((v["stage"].clone(), v["approved_by"].clone()), (json!("published"), json!("user")));

    // due incidenti: ripetibile senza conferma; un altro progetto non può toccarla
    let l2 = lessons::propose(&mut s, A, "sop", "Ripristino", "Come si ripristina.", &[i1.clone(), i2.clone()], false).unwrap();
    assert_eq!(lessons::check_repeatability(&mut s, B, &l2, false).unwrap_err().code, ErrorCode::NotFound);
    assert!(lessons::check_repeatability(&mut s, A, &l2, false).unwrap());
    lessons::reject(&mut s, A, &l2).unwrap();
    assert_eq!(state(&s, &l2), "archived");
    // collegamenti «imparata da»
    let n: i64 = s.conn().query_row("SELECT count(*) FROM knowledge_link WHERE type = 'learned_from' AND from_ref = ?1", [format!("item:{l2}")], |r| r.get(0)).unwrap();
    assert_eq!(n, 2);
    // registro: ogni passaggio
    let actions: Vec<String> = s.conn().prepare("SELECT action FROM audit_event WHERE action LIKE 'brain.lesson.%' ORDER BY seq").unwrap()
        .query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert!(actions.contains(&"brain.lesson.approve".to_string()) && actions.contains(&"brain.lesson.publish".to_string()) && actions.contains(&"brain.lesson.reject".to_string()));
}

#[test]
fn p7_15_export_and_restore() {
    let (_d, mut s) = setup();
    docs::add_document(&mut s, A, "manuale.md", "# Manuale\nIl backup si fa il venerdì.".as_bytes()).unwrap();
    docs::add_document(&mut s, A, "manuale.md", "# Manuale\nIl backup si fa il venerdì e il lunedì.".as_bytes()).unwrap();
    let i1 = incident(&s, A, "1");
    let l = lessons::propose(&mut s, A, "lesson", "Backup", "Fare il backup prima.", &[i1], false).unwrap();
    lessons::check_repeatability(&mut s, A, &l, true).unwrap();
    lessons::approve(&mut s, A, &l).unwrap();
    lessons::publish(&mut s, A, &l).unwrap();

    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("export-a");
    let r = export::export(&mut s, A, &dest).unwrap();
    assert_eq!((r.items, r.originals), (3, 4));
    let index: Value = serde_json::from_str(&std::fs::read_to_string(dest.join(export::INDEX)).unwrap()).unwrap();
    schema("brain-export", &index);
    let card = std::fs::read_to_string(dest.join(format!("items/{l}.md"))).unwrap();
    assert!(card.contains("Fare il backup prima.") && card.contains("learned_from"));
    // cartella non vuota: rifiutata
    assert!(export::export(&mut s, A, &dest).is_err());

    // ripristino senza conferma: niente
    assert_eq!(export::restore(&mut s, B, &dest, false).unwrap_err().code, ErrorCode::ApprovalRequired);
    // file alterato: rifiutato, nulla cambia
    let bad = out.path().join("export-bad");
    copy_dir(&dest, &bad);
    let victim = std::fs::read_dir(bad.join("originals")).unwrap().next().unwrap().unwrap().path();
    std::fs::write(&victim, "alterato").unwrap();
    let count = |s: &Store| -> i64 { s.conn().query_row("SELECT count(*) FROM knowledge_item WHERE project_id = ?1", [B], |r| r.get(0)).unwrap() };
    let e = export::restore(&mut s, B, &bad, true).unwrap_err();
    assert_eq!(e.code, ErrorCode::ArchiveInvalid);
    assert!(e.message.contains("modificato"), "{}", e.message);
    assert_eq!(count(&s), 0);

    // ripristino vero in B: voci, versioni, collegamenti; lezione da riapprovare; rilancio senza doppioni
    let r = export::restore(&mut s, B, &dest, true).unwrap();
    assert_eq!((r.restored, r.already_present, r.lessons_to_review), (3, 0, 1));
    assert_eq!(count(&s), 3);
    let hits = search::search_words(s.conn(), B, "lunedì", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].version, 2);
    let lb: String = s.conn().query_row("SELECT id FROM knowledge_item WHERE project_id = ?1 AND kind = 'lesson'", [B], |r| r.get(0)).unwrap();
    assert_eq!(state(&s, &lb), "proposed");
    assert_eq!(lessons::view(s.conn(), B, &lb).unwrap()["incident_refs"].as_array().unwrap().len(), 1);
    let r2 = export::restore(&mut s, B, &dest, true).unwrap();
    assert_eq!((r2.restored, r2.already_present), (0, 3));
    assert_eq!(count(&s), 3);
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}
