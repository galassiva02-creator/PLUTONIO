//! Prova della tappa 8.4 (blueprint della Fase 8, §9): P8-09, raccolte firmate.
#[path = "../../adapter-skills/tests/common/mod.rs"]
mod common;
use common::*;
use plutonio_core::ErrorCode;
use plutonio_dist::{collection, ensure_key, key_status, manifest, verify_folder, CreateRequest};
use std::path::Path;

const MANIFEST: &str = include_str!("../../../architecture/schemas/collection-manifest.schema.json");

fn copy_dir(src: &Path, dst: &Path) {
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&to).unwrap();
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn p8_09_signed_collections() {
    let (cat, list) = catalog();
    let store = cat.app.store();

    // Chiave: solo con conferma.
    assert_eq!(key_status(store).unwrap()["exists"], false);
    assert_eq!(ensure_key(store, false).unwrap_err().code, ErrorCode::ApprovalRequired);
    let k = ensure_key(store, true).unwrap();
    assert_eq!(k["exists"], true);
    assert_eq!(ensure_key(store, false).unwrap()["fingerprint"], k["fingerprint"], "la chiave esistente si riusa senza chiedere");

    // Regole: niente licenza nota, niente raccolta (L-01); niente componenti non approvati.
    let req = |ids: Vec<&str>| CreateRequest { name: "mia-raccolta".into(), description: "Skill di prova".into(), version_ids: ids.into_iter().map(String::from).collect() };
    let e = collection::create(store, &req(vec![v(&list, "senza-licenza")]), true).unwrap_err();
    assert_eq!(e.code, ErrorCode::DecisionBlocked, "{e}");
    let e = collection::create(store, &req(vec![v(&list, "con-script")]), true).unwrap_err();
    assert!(matches!(e.code, ErrorCode::DecisionBlocked | ErrorCode::ApprovalRequired), "{e}");
    let bad = CreateRequest { name: "Nome Sbagliato".into(), ..req(vec![v(&list, "conta-parole")]) };
    assert_eq!(collection::create(store, &bad, true).unwrap_err().code, ErrorCode::ValidationFailed);

    // Anteprima senza conferma, poi creazione.
    let ids = vec![v(&list, "conta-parole"), v(&list, "Nome-Sbagliato")];
    let e = collection::create(store, &req(ids.clone()), false).unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    assert_eq!(e.details["items"].as_array().unwrap().len(), 3, "{}", e.details);
    let made = collection::create(store, &req(ids), true).unwrap();
    let dir = Path::new(made["path"].as_str().unwrap()).to_path_buf();
    assert!(dir.join(".claude-plugin/marketplace.json").is_file());
    assert!(dir.join("skills/conta-parole/SKILL.md").is_file());
    assert!(dir.join("skills/conta-parole/LICENSE").is_file() || dir.join("skills/conta-parole/LICENSE.md").is_file(), "licenza inclusa");
    assert!(!dir.join("skills/Nome-Sbagliato").exists(), "nome non valido: solo come plugin");
    assert_eq!(made["notes"].as_array().unwrap().len(), 1);
    let m: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(manifest::MANIFEST_FILE)).unwrap()).unwrap();
    check(MANIFEST, &m);
    let ok = verify_folder(&dir);
    assert!(ok.valid, "{:?}", ok.problems);
    let index: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(".claude-plugin/marketplace.json")).unwrap()).unwrap();
    assert_eq!(index["plugins"].as_array().unwrap().len(), 2);

    // La chiave privata non è nel database, nel registro, né nella raccolta.
    let key_rel: String = store.conn().query_row("SELECT protected_path FROM signing_key", [], |r| r.get(0)).unwrap();
    let secret = plutonio_keyprotect::unprotect(&std::fs::read(cat.data().join(&key_rel)).unwrap()).unwrap();
    assert_eq!(secret.len(), 32);
    let b64 = {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(&secret)
    };
    let hexs: String = secret.iter().map(|b| format!("{b:02x}")).collect();
    store.conn().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)").unwrap();
    for entry in walk(cat.data()).into_iter().chain(walk(&dir)) {
        if entry.ends_with(key_rel.replace('/', std::path::MAIN_SEPARATOR_STR)) {
            continue;
        }
        let bytes = std::fs::read(&entry).unwrap();
        assert!(!contains(&bytes, &secret) && !contains(&bytes, b64.as_bytes()) && !contains(&bytes, hexs.as_bytes()), "chiave privata trovata in {}", entry.display());
    }

    // Reimportazione della propria raccolta: «firmata da te».
    let e = collection::import(store, &dir, false, false).unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    assert_eq!(e.details["preview"]["signature_state"], "signed_by_me");
    let imp = collection::import(store, &dir, true, false).unwrap();
    assert_eq!(imp["signature_state"], "signed_by_me");
    assert!(verify_folder(Path::new(imp["import_path"].as_str().unwrap())).valid);

    // Un byte cambiato: firma valida ma impronta no → rifiutata, niente elementi.
    let t = tempfile::tempdir().unwrap();
    copy_dir(&dir, t.path());
    let f = t.path().join("skills/conta-parole/SKILL.md");
    let mut b = std::fs::read(&f).unwrap();
    b[10] ^= 1;
    std::fs::write(&f, b).unwrap();
    let e = collection::import(store, t.path(), true, true).unwrap_err();
    assert_eq!((e.code, e.details["signature_state"].as_str()), (ErrorCode::DecisionBlocked, Some("invalid")), "{e}");
    assert!(e.details["problems"].to_string().contains("cambiato dopo la firma"));
    // Un file aggiunto, o il manifesto ritoccato: rifiutata.
    let t2 = tempfile::tempdir().unwrap();
    copy_dir(&dir, t2.path());
    std::fs::write(t2.path().join("skills/conta-parole/extra.sh"), "echo ciao\n").unwrap();
    assert!(verify_folder(t2.path()).problems.iter().any(|p| p.contains("non firmato")));
    let t3 = tempfile::tempdir().unwrap();
    copy_dir(&dir, t3.path());
    let mp = t3.path().join(manifest::MANIFEST_FILE);
    std::fs::write(&mp, std::fs::read_to_string(&mp).unwrap().replace("mia-raccolta", "altra-raccolta")).unwrap();
    assert_eq!(verify_folder(t3.path()).problems, vec!["firma non valida".to_string()]);
    let invalid: i64 = store.conn().query_row("SELECT count(*) FROM collection WHERE signature_state = 'invalid'", [], |r| r.get(0)).unwrap();
    let invalid_items: i64 = store.conn().query_row("SELECT count(*) FROM collection_item i JOIN collection c ON c.id = i.collection_id WHERE c.signature_state = 'invalid'", [], |r| r.get(0)).unwrap();
    assert_eq!((invalid, invalid_items), (1, 0));

    // Chiave sconosciuta: si decide di fidarsi, poi la stessa chiave è riconosciuta.
    let t4 = tempfile::tempdir().unwrap();
    copy_dir(&dir, t4.path());
    let other = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
    let mut m4: serde_json::Value = serde_json::from_slice(&std::fs::read(t4.path().join(manifest::MANIFEST_FILE)).unwrap()).unwrap();
    {
        use base64::Engine;
        m4["key"]["public_key"] = base64::engine::general_purpose::STANDARD.encode(other.verifying_key().as_bytes()).into();
    }
    m4["key"]["fingerprint"] = plutonio_dist::key::fingerprint(&other.verifying_key()).into();
    manifest::sign(&mut m4, &other);
    std::fs::write(t4.path().join(manifest::MANIFEST_FILE), serde_json::to_vec_pretty(&m4).unwrap()).unwrap();
    let e = collection::import(store, t4.path(), true, false).unwrap_err();
    assert_eq!((e.code, e.details["action"].as_str()), (ErrorCode::ApprovalRequired, Some("trust_key")));
    assert_eq!(e.details["preview"]["signature_state"], "unknown_key");
    let imp = collection::import(store, t4.path(), true, true).unwrap();
    assert_eq!(imp["signature_state"], "trusted");
    let (origin, appr): (String, Option<String>) = store.conn().query_row("SELECT origin, approval_id FROM trusted_key WHERE fingerprint = ?1", [m4["key"]["fingerprint"].as_str().unwrap()], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!(origin, "user_trusted");
    assert!(appr.is_some());
    assert_eq!(collection::import(store, t4.path(), true, false).unwrap()["signature_state"], "trusted");

    let all = collection::list(store).unwrap();
    assert_eq!(all["collections"].as_array().unwrap().len(), 5);

    // Il percorso controllato si importa con l'importazione normale (sola lettura).
    let path = std::path::PathBuf::from(imp["import_path"].as_str().unwrap());
    let mut app = cat.app;
    import(&mut app, &path);
    version_of(&mut app, "conta-parole", "skill");
}

fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if e.file_type().unwrap().is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}
