//! Tappa 7.1: P7-01 (aggiunta), P7-02 (pezzi), P7-03 (ricerca per parole), parte di P7-05 e P7-06.
use plutonio_brain::{docs, search};
use plutonio_core::error::ErrorCode;
use plutonio_core::store::Store;

const T: &str = "2026-12-07T21:00:00Z";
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

const GUIDE_V1: &str = "# Guida\n\nQuesta è la guida del progetto.\n\n## Rimozione\nPer togliere un plugin si usa Rimuovi.\nPrima si fa una copia di sicurezza.\n";
const GUIDE_V2: &str = "# Guida\n\nQuesta è la guida del progetto.\n\n## Rimozione\nPer togliere un plugin si usa Rimuovi.\nPrima si fa una copia di sicurezza verificata.\n\n## Perché\nCosì si può tornare indietro.\n";

/// P7-01 — originale con impronta, versione nuova se cambia, nulla se uguale; rifiuti con motivo.
#[test]
fn p7_01_add_versions_and_refusals() {
    let (_d, mut s) = setup();
    let a = docs::add_document(&mut s, A, "docs/guida.md", GUIDE_V1.as_bytes()).unwrap();
    assert_eq!((a.outcome.clone(), a.version), (docs::AddOutcome::New, 1));
    assert!(docs::blob_store(&s).contains(&a.sha256), "originale nell'archivio");
    let same = docs::add_document(&mut s, A, "docs/guida.md", GUIDE_V1.as_bytes()).unwrap();
    assert_eq!((same.outcome, same.item_id.clone(), same.version), (docs::AddOutcome::Unchanged, a.item_id.clone(), 1));
    // stesso nome con maiuscole e separatore Windows: stessa voce
    let v2 = docs::add_document(&mut s, A, "Docs\\Guida.md", GUIDE_V2.as_bytes()).unwrap();
    assert_eq!((v2.outcome, v2.item_id.clone(), v2.version), (docs::AddOutcome::NewVersion, a.item_id.clone(), 2));
    let n: i64 = s.conn().query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    // la versione 1 resta, con il suo originale
    let sup: Option<String> = s.conn().query_row("SELECT supersedes FROM knowledge_version WHERE version = 2", [], |r| r.get(0)).unwrap();
    assert!(sup.is_some());
    assert!(docs::blob_store(&s).contains(&a.sha256));
    // stesso documento in un altro progetto: voce separata
    let b = docs::add_document(&mut s, B, "docs/guida.md", GUIDE_V1.as_bytes()).unwrap();
    assert_ne!(b.item_id, a.item_id);

    for (name, bytes, reason) in [
        (".env", &b"TOKEN=abc"[..], "secret_file"),
        ("config/.env.local", &b"x"[..], "secret_file"),
        ("chiave.pem", &b"x"[..], "secret_file"),
        ("foto.png", &b"\x89PNG"[..], "format"),
        ("contratto.pdf", &b"%PDF"[..], "format"),
        ("dati.txt", &b"ab\x00cd"[..], "binary"),
    ] {
        let e = docs::add_document(&mut s, A, name, bytes).unwrap_err();
        assert_eq!(e.code, ErrorCode::ValidationFailed, "{name}");
        assert_eq!(e.details["reason"], reason, "{name}");
    }
    assert!(docs::add_document(&mut s, A, "../fuori.md", b"x").is_err());
    let big = vec![b'a'; (docs::MAX_DOC_BYTES + 1) as usize];
    assert_eq!(docs::add_document(&mut s, A, "grande.txt", &big).unwrap_err().code, ErrorCode::LimitExceeded);
    assert_eq!(docs::add_document(&mut s, "01NOPE0000000000000000000", "a.md", b"x").unwrap_err().code, ErrorCode::NotFound);
    // registro
    let n: i64 = s.conn().query_row("SELECT count(*) FROM audit_event WHERE action = 'brain.document.add'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 3);
}

/// P7-02 — pezzi con sezione e righe esatte.
#[test]
fn p7_02_chunks_have_sections_and_lines() {
    let (_d, mut s) = setup();
    docs::add_document(&mut s, A, "guida.md", GUIDE_V1.as_bytes()).unwrap();
    let rows: Vec<(Option<String>, i64, i64)> = s
        .conn()
        .prepare("SELECT section, line_start, line_end FROM chunk ORDER BY ordinal")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows, vec![(Some("Guida".into()), 1, 3), (Some("Rimozione".into()), 5, 7)]);
    // testo semplice: nessuna sezione
    docs::add_document(&mut s, A, "note.txt", b"# non titolo\nriga due").unwrap();
    let sec: Option<String> = s.conn().query_row("SELECT section FROM chunk c JOIN knowledge_version v ON v.id = c.version_id JOIN knowledge_item i ON i.id = v.item_id WHERE i.title = 'note.txt'", [], |r| r.get(0)).unwrap();
    assert_eq!(sec, None);
}

/// P7-03 + T-16 — ricerca per parole, accenti, frasi, codici; ultima versione con riferimenti.
#[test]
fn p7_03_word_search_with_provenance() {
    let (_d, mut s) = setup();
    docs::add_document(&mut s, A, "guida.md", GUIDE_V1.as_bytes()).unwrap();
    docs::add_document(&mut s, A, "guida.md", GUIDE_V2.as_bytes()).unwrap();
    docs::add_document(&mut s, A, "errori.txt", b"Codice E-0042: perche' il plugin non parte.\nAltro testo.").unwrap();
    let c = s.conn();
    let h = search::search_words(c, A, "copia sicurezza", 10).unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!((h[0].version, h[0].section.as_deref(), h[0].line_start, h[0].line_end), (2, Some("Rimozione"), 5, 7));
    assert_eq!(h[0].matched_by, vec!["words"]);
    // accenti: «perché» trova «perche'» e viceversa
    assert!(search::search_words(c, A, "perché", 10).unwrap().iter().any(|x| x.title == "errori.txt"));
    // codice
    assert_eq!(search::search_words(c, A, "E-0042", 10).unwrap()[0].title, "errori.txt");
    // frase esatta
    assert_eq!(search::search_words(c, A, "\"copia di sicurezza verificata\"", 10).unwrap().len(), 1);
    assert_eq!(search::search_words(c, A, "\"sicurezza copia\"", 10).unwrap().len(), 0);
    // tutte le parole prima; se nessun pezzo le ha tutte, almeno una
    assert!(!search::search_words(c, A, "tornare inesistente", 10).unwrap().is_empty());
    // operatori FTS non passano
    assert!(search::search_words(c, A, "NEAR(copia) OR *", 10).is_ok());
    // l'originale della versione si apre
    let orig = docs::original_text(&s, A, &h[0].version_id).unwrap();
    assert!(orig.contains("verificata"));
}

/// Parte di P7-05 (T-15) per le parole: il progetto B non vede A; condivisione esplicita sì; ritirata no.
#[test]
fn p7_05_words_project_boundary_and_sharing() {
    let (_d, mut s) = setup();
    let a = docs::add_document(&mut s, A, "riservato.md", b"Il compenso pattuito e' di diecimila euro.").unwrap();
    let c = s.conn();
    assert_eq!(search::search_words(c, A, "compenso", 10).unwrap().len(), 1);
    assert!(search::search_words(c, B, "compenso", 10).unwrap().is_empty(), "nemmeno un pezzo");
    let vid: String = c.query_row("SELECT id FROM knowledge_version WHERE item_id = ?1", [&a.item_id], |r| r.get(0)).unwrap();
    assert!(docs::original_text(&s, B, &vid).is_err());
    assert_eq!(search::search_words(c, "01NOPE0000000000000000000", "compenso", 10).unwrap_err().code, ErrorCode::NotFound);
    c.execute("INSERT INTO knowledge_share (item_id, to_project_id, shared_at) VALUES (?1, ?2, ?3)", [&a.item_id, B, T]).unwrap();
    let h = search::search_words(c, B, "compenso", 10).unwrap();
    assert_eq!((h.len(), h[0].shared), (1, true));
    assert!(docs::original_text(&s, B, &vid).is_ok());
    c.execute("UPDATE knowledge_share SET revoked_at = ?1", [T]).unwrap();
    assert!(search::search_words(c, B, "compenso", 10).unwrap().is_empty());
    // archiviata: sparisce anche per A
    c.execute("UPDATE knowledge_item SET state = 'archived'", []).unwrap();
    assert!(search::search_words(c, A, "compenso", 10).unwrap().is_empty());
}

/// Parte di P7-14 (T-14): segreto nel testo → mascherato nell'indice, voce in revisione.
#[test]
fn p7_14_secret_masked_in_index() {
    let (_d, mut s) = setup();
    let token = format!("{}{}", "ghp_", "Z9y8".repeat(9));
    let text = format!("Configurazione\npassword={token}\nfine");
    let a = docs::add_document(&mut s, A, "conf.txt", text.as_bytes()).unwrap();
    assert!(a.held_for_secret);
    let c = s.conn();
    let st: String = c.query_row("SELECT state FROM knowledge_item WHERE id = ?1", [&a.item_id], |r| r.get(0)).unwrap();
    assert_eq!(st, "under_review");
    let indexed: String = c.query_row("SELECT group_concat(text) FROM chunk_fts", [], |r| r.get(0)).unwrap();
    assert!(!indexed.contains(&token), "{indexed}");
    assert!(search::search_words(c, A, &token, 10).unwrap().is_empty());
    let log: String = c.query_row("SELECT group_concat(details) FROM audit_event", [], |r| r.get(0)).unwrap();
    assert!(!log.contains(&token));
}

/// Cartella: file ammessi aggiunti, gli altri rifiutati con il motivo; .git e simili saltati.
#[test]
fn add_folder_reports_each_file() {
    let (_d, mut s) = setup();
    let src = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(src.path().join("sub")).unwrap();
    std::fs::create_dir_all(src.path().join(".git")).unwrap();
    std::fs::write(src.path().join("a.md"), "# A\nuno").unwrap();
    std::fs::write(src.path().join("sub/b.txt"), "due").unwrap();
    std::fs::write(src.path().join(".env"), "X=1").unwrap();
    std::fs::write(src.path().join(".git/config"), "x").unwrap();
    let r = docs::add_folder(&mut s, A, src.path()).unwrap();
    let mut added: Vec<&str> = r.added.iter().map(|(n, _)| n.as_str()).collect();
    added.sort();
    assert_eq!(added, vec!["a.md", "sub/b.txt"]);
    assert_eq!(r.refused.len(), 1);
    assert_eq!(r.refused[0].0, ".env");
}

/// Il risultato della ricerca rispetta lo schema `search-result`.
#[test]
fn search_result_matches_schema() {
    let (_d, mut s) = setup();
    docs::add_document(&mut s, A, "guida.md", GUIDE_V1.as_bytes()).unwrap();
    let hits = search::search_words(s.conn(), A, "plugin", 10).unwrap();
    let doc = serde_json::json!({"schema_version": "0.1", "project_id": A, "query": "plugin",
        "semantic": {"active": false, "model": null, "reason": "modello non scaricato"}, "results": hits});
    let schema: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../architecture/schemas/search-result.schema.json")).unwrap()).unwrap();
    let v = jsonschema::draft202012::new(&schema).unwrap();
    let errs: Vec<String> = v.iter_errors(&doc).map(|e| e.to_string()).collect();
    assert!(errs.is_empty(), "{errs:?}");
}
