//! Tappa 9.5: i comandi dell'ecosistema dall'interfaccia, con due «PC» su una cartella condivisa
//! (il percorso GitHub è provato in `fetch/tests/ecosystem_repo.rs` e sul PC alla 9.8).
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::{Below, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};

type H = EcoHost<BrainHost<TaskHost>>;

fn host(dir: &std::path::Path) -> H {
    let app = App::open(dir).unwrap();
    let install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, None));
    EcoHost::new(BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing), None)
}

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

#[test]
fn two_pcs_through_the_interface() {
    let (a_dir, b_dir, shared) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (mut a, mut b) = (host(a_dir.path()), host(b_dir.path()));
    let loc = shared.path().to_string_lossy().to_string();

    // Senza identità del PC non si crea nulla.
    assert!(send(&mut a, "ecosystem_create", json!({"transport": "folder", "location": loc, "name": "Casa"})).is_err());
    send(&mut a, "ecosystem_device_create", json!({"name": "NZXT"})).unwrap();
    send(&mut b, "ecosystem_device_create", json!({"name": "Portatile"})).unwrap();
    let eco = send(&mut a, "ecosystem_create", json!({"transport": "folder", "location": loc, "name": "Casa"})).unwrap();
    assert_eq!(eco["name"], "Casa");

    // Il secondo PC vede nome e impronta del fondatore, poi si collega solo con quell'impronta.
    let info = send(&mut b, "ecosystem_inspect", json!({"transport": "folder", "location": loc})).unwrap();
    assert_eq!(info["founder_device_name"], "NZXT");
    let wrong = format!("sha256:{}", "0".repeat(64));
    assert_eq!(send(&mut b, "ecosystem_join", json!({"transport": "folder", "location": loc, "confirmed_founder": wrong})).unwrap_err().code, ErrorCode::ApprovalMismatch);
    send(&mut b, "ecosystem_join", json!({"transport": "folder", "location": loc, "confirmed_founder": info["founder_fingerprint"]})).unwrap();

    // Il primo PC lo vede in attesa e lo accetta, solo con conferma.
    send(&mut a, "ecosystem_sync", json!({})).unwrap();
    let st = send(&mut a, "ecosystem_status", json!({})).unwrap();
    let pending: Vec<&Value> = st["members"].as_array().unwrap().iter().filter(|m| m["state"] == "pending").collect();
    assert_eq!(pending.len(), 1, "{st:#}");
    let fp = pending[0]["fingerprint"].clone();
    assert_eq!(send(&mut a, "ecosystem_member_decide", json!({"fingerprint": fp, "accept": true, "confirmed": false})).unwrap_err().code, ErrorCode::ValidationFailed, "senza conferma: rifiutato dallo schema");
    send(&mut a, "ecosystem_member_decide", json!({"fingerprint": fp, "accept": true, "confirmed": true})).unwrap();
    let st = send(&mut a, "ecosystem_status", json!({})).unwrap();
    assert!(st["members"].as_array().unwrap().iter().all(|m| m["state"] == "accepted"), "{st:#}");
    send(&mut b, "ecosystem_sync", json!({})).unwrap();

    // Token: forma controllata, salvato protetto, mai nel database né nel registro.
    assert_eq!(send(&mut a, "ecosystem_token_save", json!({"token": "non-un-token"})).unwrap_err().code, ErrorCode::ValidationFailed);
    let token = format!("github_pat_{}", "A1b2C3d4".repeat(8));
    send(&mut a, "ecosystem_token_save", json!({"token": token})).unwrap();
    assert_eq!(send(&mut a, "ecosystem_status", json!({})).unwrap()["token_saved"], true);
    let conn = a.inner().store().conn();
    let leaks: i64 = conn.query_row("SELECT count(*) FROM audit_event WHERE details LIKE '%github_pat_%'", [], |r| r.get(0)).unwrap();
    assert_eq!(leaks, 0);
    let db = std::fs::read(a_dir.path().join("plutonio.db")).unwrap_or_default();
    assert!(!String::from_utf8_lossy(&db).contains(&token), "token nel database");
}
