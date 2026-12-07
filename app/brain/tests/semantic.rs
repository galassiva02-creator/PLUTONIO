//! Tappa 7.2: P7-04 (con il fornitore finto in cloud; la qualità vera è nella P7-00/P7-17),
//! P7-05 (T-15 anche per significato), P7-07 (senza modello).
use plutonio_brain::{docs, semantic};
use plutonio_core::error::ErrorCode;
use plutonio_core::store::Store;
use plutonio_embed::{EmbeddingProvider, HashingProvider};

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

fn provider(s: &Store) -> HashingProvider {
    let p = HashingProvider::new(64);
    semantic::register_test_provider(s.conn(), p.info()).unwrap();
    p
}

#[test]
fn p7_04_index_and_hybrid_search() {
    let (_d, mut s) = setup();
    docs::add_document(&mut s, A, "rimozione.md", "# Rimozione\nPer disinstallare un plugin si usa Rimuovi.".as_bytes()).unwrap();
    docs::add_document(&mut s, A, "costi.md", "# Costi\nIl consumo dell'abbonamento è stimato prima di partire.".as_bytes()).unwrap();
    let mut p = provider(&s);
    assert_eq!(semantic::pending_count(s.conn(), p.info(), A).unwrap(), 2);
    assert_eq!(semantic::index_pending(&s, &mut p, Some(A), 100).unwrap(), 2);
    assert_eq!(semantic::index_pending(&s, &mut p, Some(A), 100).unwrap(), 0, "già fatti");
    assert_eq!(semantic::pending_count(s.conn(), p.info(), A).unwrap(), 0);
    // «disinstallazione» non è nel testo come parola, ma i trigrammi sono vicini: lo trova per «significato»
    let r = semantic::search(s.conn(), Some(&mut p), A, "disinstallazione", 5).unwrap();
    assert!(r.semantic.active);
    assert_eq!(r.results[0].title, "rimozione.md");
    assert!(r.results[0].matched_by.contains(&"meaning"));
    // parola presente: trovata da entrambe
    let r = semantic::search(s.conn(), Some(&mut p), A, "abbonamento", 5).unwrap();
    assert_eq!(r.results[0].title, "costi.md");
    assert_eq!(r.results[0].matched_by, vec!["words", "meaning"]);
    // versione nuova: i suoi pezzi vanno indicizzati, la vecchia non compare più
    docs::add_document(&mut s, A, "rimozione.md", "# Rimozione\nPer disinstallare un plugin si usa Rimuovi, con copia di sicurezza.".as_bytes()).unwrap();
    assert_eq!(semantic::pending_count(s.conn(), p.info(), A).unwrap(), 1);
    semantic::index_pending(&s, &mut p, None, 100).unwrap();
    let r = semantic::search_meaning(s.conn(), &mut p, A, "disinstallazione", 10).unwrap();
    assert!(r.iter().filter(|h| h.title == "rimozione.md").all(|h| h.version == 2));
}

#[test]
fn p7_05_meaning_project_boundary() {
    let (_d, mut s) = setup();
    let a = docs::add_document(&mut s, A, "riservato.md", b"Il compenso pattuito e' di diecimila euro.").unwrap();
    docs::add_document(&mut s, B, "altro.md", b"Note sul giardino.").unwrap();
    let mut p = provider(&s);
    semantic::index_pending(&s, &mut p, None, 100).unwrap();
    let from_b = semantic::search_meaning(s.conn(), &mut p, B, "compenso pattuito diecimila euro", 10).unwrap();
    assert!(from_b.iter().all(|h| h.title != "riservato.md"), "nemmeno un pezzo, nemmeno per significato");
    let hy = semantic::search(s.conn(), Some(&mut p), B, "compenso pattuito", 10).unwrap();
    assert!(hy.results.iter().all(|h| h.title != "riservato.md"));
    s.conn().execute("INSERT INTO knowledge_share (item_id, to_project_id, shared_at) VALUES (?1, ?2, ?3)", [&a.item_id, B, T]).unwrap();
    let hy = semantic::search(s.conn(), Some(&mut p), B, "compenso pattuito", 10).unwrap();
    assert!(hy.results.iter().any(|h| h.title == "riservato.md" && h.shared));
    s.conn().execute("UPDATE knowledge_share SET revoked_at = ?1", [T]).unwrap();
    assert!(semantic::search_meaning(s.conn(), &mut p, B, "compenso pattuito diecimila euro", 10).unwrap().iter().all(|h| h.title != "riservato.md"));
    assert_eq!(semantic::search_meaning(s.conn(), &mut p, "01NOPE0000000000000000000", "x", 10).unwrap_err().code, ErrorCode::NotFound);
}

#[test]
fn p7_07_without_model_words_still_work() {
    let (_d, mut s) = setup();
    docs::add_document(&mut s, A, "guida.md", b"Si usa Rimuovi.").unwrap();
    let r = semantic::search(s.conn(), None, A, "Rimuovi", 5).unwrap();
    assert!(!r.semantic.active && r.semantic.reason.is_some());
    assert_eq!(r.results.len(), 1);
    // fornitore non registrato come pronto: stesso comportamento, nessun errore
    let mut p = HashingProvider::new(32);
    let r = semantic::search(s.conn(), Some(&mut p), A, "Rimuovi", 5).unwrap();
    assert!(!r.semantic.active);
    assert_eq!(r.results[0].matched_by, vec!["words"]);
    assert_eq!(semantic::index_pending(&s, &mut p, None, 10).unwrap_err().code, ErrorCode::ModelUnavailable);
    let st = semantic::status(s.conn()).unwrap();
    assert_eq!((st.state.as_str(), st.leaves_device, st.license.as_str()), ("absent", false, "MIT"));
}

#[test]
fn model_download_needs_consent_and_records_failure() {
    let (_d, mut s) = setup();
    let get = |_: &str, _: &str, _: u64, _: &std::path::Path| -> plutonio_core::error::Result<semantic::FileGot> {
        Err(plutonio_core::error::AppError::new(ErrorCode::NetworkUnavailable, "rete assente"))
    };
    assert_eq!(semantic::download_model(&mut s, false, &get).unwrap_err().code, ErrorCode::ApprovalRequired);
    assert_eq!(semantic::status(s.conn()).unwrap().state, "absent", "senza conferma non si registra nulla");
    assert_eq!(semantic::download_model(&mut s, true, &get).unwrap_err().code, ErrorCode::NetworkUnavailable);
    let st = semantic::status(s.conn()).unwrap();
    assert_eq!(st.state, "failed");
    assert!(st.consented_at.is_some());
    let n: i64 = s.conn().query_row("SELECT count(*) FROM audit_event WHERE action = 'brain.model.download' AND outcome = 'failed'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    // un file con impronta sbagliata non rende pronto il modello
    let bad = |_: &str, _: &str, _: u64, dest: &std::path::Path| -> plutonio_core::error::Result<semantic::FileGot> {
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(dest, b"falso").unwrap();
        Ok(semantic::FileGot { bytes: 5, final_host: "huggingface.co".into() })
    };
    assert_eq!(semantic::download_model(&mut s, true, &bad).unwrap_err().code, ErrorCode::ValidationFailed);
    assert_eq!(semantic::status(s.conn()).unwrap().state, "failed");
}

/// Con il modello vero (solo dove ci sono i file: PC o cloud con accesso a Hugging Face).
#[test]
fn real_model_when_available() {
    let (Ok(dir), Ok(lib)) = (std::env::var("PLUTONIO_E5_DIR"), std::env::var("PLUTONIO_ORT_LIB")) else { return };
    plutonio_embed::init_runtime(std::path::Path::new(&lib)).unwrap();
    let m = plutonio_embed::OnnxE5::load(std::path::Path::new(&dir), plutonio_embed::E5_SMALL, plutonio_embed::E5_SMALL.revision).unwrap();
    assert_eq!(m.info().dim, 384);
}
