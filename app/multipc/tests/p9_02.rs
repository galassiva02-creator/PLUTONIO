//! Prova della tappa 9.2 (blueprint della Fase 9, §3 e §7): T-29 e T-30, con due PC finti
//! (due cartelle di dati con chiavi diverse) e l'ecosistema in una cartella condivisa.
use plutonio_core::{ErrorCode, Store};
use plutonio_multipc::signed::sign;
use plutonio_multipc::*;
use serde_json::json;

fn pc(name: &str) -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(ensure_device(&store, name, false).unwrap_err().code, ErrorCode::ApprovalRequired, "la chiave si crea solo con la conferma");
    ensure_device(&store, name, true).unwrap();
    (dir, store)
}

fn fp(store: &Store) -> String {
    device(store).unwrap().unwrap()["fingerprint"].as_str().unwrap().to_string()
}

#[test]
fn t29_two_pcs_share_one_ecosystem() {
    let shared = tempfile::tempdir().unwrap();
    let remote = FolderRemote::new(shared.path());
    let (_a, a) = pc("PC fisso");
    let (_b, b) = pc("Portatile");
    let loc = shared.path().to_string_lossy().to_string();

    // A crea; B prima guarda, poi si collega confermando l'impronta del fondatore.
    assert_eq!(inspect(&remote).unwrap_err().code, ErrorCode::SourceNotFound);
    let eco = create(&a, &remote, "folder", &loc, "Casa di Valerio").unwrap();
    assert_eq!(create(&b, &remote, "folder", &loc, "Altro").unwrap_err().code, ErrorCode::Conflict, "non si crea sopra un ecosistema esistente");
    let seen = inspect(&remote).unwrap();
    assert_eq!(seen["founder_fingerprint"], fp(&a));
    assert_eq!(join(&b, &remote, "folder", &loc, &format!("sha256:{}", "0".repeat(64))).unwrap_err().code, ErrorCode::ApprovalMismatch);
    let joined = join(&b, &remote, "folder", &loc, seen["founder_fingerprint"].as_str().unwrap()).unwrap();
    assert_eq!(joined["id"], eco["id"]);

    // B registra un cambio e lo invia; A lo legge ma B è ancora da accettare.
    record_change(&b, "component.wanted", json!({"base_id": "figma-mcp"})).unwrap();
    assert_eq!(outbox_count(&b).unwrap(), 1);
    let rb = sync(&b, &remote).unwrap();
    assert_eq!(rb["sent"], 1);
    assert_eq!(outbox_count(&b).unwrap(), 0);
    let ra = sync(&a, &remote).unwrap();
    assert_eq!(ra["new_members"].as_array().unwrap().len(), 1);
    assert_eq!(ra["waiting_member"], 1);
    assert!(applied_changes(&a).unwrap().is_empty(), "un PC non accettato non cambia nulla");

    // Valerio accetta B su A (solo con conferma): il cambio in attesa si applica.
    let fb = fp(&b);
    assert_eq!(decide_member(&a, &fb, true, false).unwrap_err().code, ErrorCode::ApprovalRequired);
    decide_member(&a, &fb, true, true).unwrap();
    let applied = applied_changes(&a).unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0]["payload"]["base_id"], "figma-mcp");

    // A risponde con un suo cambio; B (che ha confermato il fondatore) lo applica subito.
    record_change(&a, "component.excluded", json!({"base_id": "mirofish"})).unwrap();
    sync(&a, &remote).unwrap();
    let rb = sync(&b, &remote).unwrap();
    assert_eq!(rb["applied"], 1);
    assert!(applied_changes(&b).unwrap().iter().any(|c| c["payload"]["base_id"] == "mirofish"));

    // Una seconda lettura non ripete nulla; un PC tolto non conta più.
    let again = sync(&a, &remote).unwrap();
    assert_eq!(again["applied"], 0);
    decide_member(&a, &fb, false, true).unwrap();
    record_change(&b, "component.wanted", json!({"base_id": "n8n"})).unwrap();
    sync(&b, &remote).unwrap();
    let ra = sync(&a, &remote).unwrap();
    assert_eq!(ra["ignored"], 1);
    assert_eq!(members(&a).unwrap().iter().find(|m| m["fingerprint"] == fb.as_str()).unwrap()["state"], "revoked");
    assert_eq!(decide_member(&a, &fp(&a), false, true).unwrap_err().code, ErrorCode::InvalidTransition);
}

#[test]
fn t30_tampered_or_unsigned_files_are_ignored_and_reported() {
    let shared = tempfile::tempdir().unwrap();
    let remote = FolderRemote::new(shared.path());
    let (_a, a) = pc("PC fisso");
    let (_b, b) = pc("Portatile");
    let loc = shared.path().to_string_lossy().to_string();
    create(&a, &remote, "folder", &loc, "Casa").unwrap();
    let founder = inspect(&remote).unwrap()["founder_fingerprint"].as_str().unwrap().to_string();
    join(&b, &remote, "folder", &loc, &founder).unwrap();
    sync(&a, &remote).unwrap();
    decide_member(&a, &fp(&b), true, true).unwrap();
    record_change(&b, "component.wanted", json!({"base_id": "figma-mcp"})).unwrap();
    sync(&b, &remote).unwrap();
    let fb = file_id(&fp(&b)).to_string();
    let root = shared.path();

    // 1. Cambio di B manomesso dopo la firma (stesso file, contenuto diverso).
    let p1 = root.join(format!("changes/{fb}/000002.json"));
    let good = std::fs::read_to_string(root.join(format!("changes/{fb}/000001.json"))).unwrap();
    std::fs::write(&p1, good.replace("figma-mcp", "malware").replace("\"seq\":1", "\"seq\":2")).unwrap();
    // 2. File senza firma.
    std::fs::write(root.join(format!("changes/{fb}/000003.json")), br#"{"kind":"change","seq":3}"#).unwrap();
    // 3. Cambio firmato da un estraneo e messo nella cartella di B.
    let (_c, c) = pc("Estraneo");
    let (ck, _, _) = plutonio_dist::key::load_signing(&c).unwrap();
    let eco_id = current(&a).unwrap().unwrap()["id"].clone();
    let forged = sign(json!({"schema_version": "0.1", "kind": "change", "ecosystem_id": eco_id, "seq": 4, "change_kind": "component.wanted", "payload": {"base_id": "x"}, "created_at": "2026-12-08T00:00:00Z"}), &ck);
    std::fs::write(root.join(format!("changes/{fb}/000004.json")), forged).unwrap();
    // 4. Nomi non previsti.
    std::fs::write(root.join("strano.txt"), b"?").unwrap();
    std::fs::write(root.join("members/non-una-impronta.json"), b"{}").unwrap();

    let r = sync(&a, &remote).unwrap();
    assert_eq!(r["applied"], 1, "solo il cambio buono conta");
    let applied = applied_changes(&a).unwrap();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0]["payload"]["base_id"], "figma-mcp");
    let probs = problems(&a).unwrap();
    for p in ["000002.json", "000003.json", "000004.json", "strano.txt", "non-una-impronta.json"] {
        assert!(probs.iter().any(|x| x["path"].as_str().unwrap().ends_with(p)), "manca il problema per {p}: {probs:?}");
    }

    // 5. Il file dell'ecosistema sostituito da un altro fondatore: ci si ferma.
    let (ck2, _, _) = plutonio_dist::key::load_signing(&c).unwrap();
    std::fs::write(root.join("ecosystem.json"), sign(json!({"schema_version": "0.1", "kind": "ecosystem", "id": eco_id, "name": "Falso", "created_at": "x", "founder_device_name": "Estraneo"}), &ck2)).unwrap();
    assert_eq!(sync(&b, &remote).unwrap_err().code, ErrorCode::ValidationFailed);
}

#[test]
fn token_is_stored_protected_and_never_in_the_database() {
    let (dir, mut store) = pc("PC fisso");
    let tok = format!("github_pat_{}", "A1b2".repeat(20));
    assert!(!token::looks_like_token("ghp_vecchio"));
    assert_eq!(token::save(&mut store, "non-un-token").unwrap_err().code, ErrorCode::ValidationFailed);
    let rel = token::save(&mut store, &tok).unwrap();
    assert_eq!(token::load(&mut store).unwrap(), tok);
    let raw = std::fs::read(dir.path().join(&rel)).unwrap();
    assert!(!raw.windows(tok.len()).any(|w| w == tok.as_bytes()) || !plutonio_keyprotect::is_protected(), "su Windows il file è protetto con DPAPI");
    let db = std::fs::read(dir.path().join("plutonio.db")).unwrap_or_default();
    assert!(!db.windows(tok.len()).any(|w| w == tok.as_bytes()), "il token non va nel database");
    assert!(store.masker().mask_text(&format!("x {tok} y")).contains("x "), "il mascheratore conosce il token");
    assert!(!store.masker().mask_text(&format!("x {tok} y")).contains(&tok));
}
