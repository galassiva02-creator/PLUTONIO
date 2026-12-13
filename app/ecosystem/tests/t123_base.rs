//! T-123, T-124, T-125, T-126 (1.7.0, D-67): base aggiornabile dalla cartella e firmata, basi rifiutate, base,
//! moduli e inventario condivisi fra due «PC» su una cartella condivisa (il percorso GitHub è lo stesso codice,
//! provato in `fetch/tests/ecosystem_repo.rs`). Tutto in una sola prova: la base in uso è unica nel processo.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::{base_update, Below, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};
use std::path::Path;

type H = EcoHost<BrainHost<TaskHost>>;

fn host(dir: &Path) -> H {
    let app = App::open(dir).unwrap();
    let install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, None));
    EcoHost::new(BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing), None)
}

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

const BASE: &str = include_str!("../../core/seed/ecosystem-base.json");
const MODULES: &str = include_str!("../seed/modules.json");

/// Una cartella come il repository: `app/core/seed/…` e `app/ecosystem/seed/…`.
fn repo_with(dir: &Path, base: &Value, modules: &str) {
    let b = dir.join("app/core/seed");
    let m = dir.join("app/ecosystem/seed");
    std::fs::create_dir_all(&b).unwrap();
    std::fs::create_dir_all(&m).unwrap();
    std::fs::write(b.join("ecosystem-base.json"), serde_json::to_string_pretty(base).unwrap()).unwrap();
    std::fs::write(m.join("modules.json"), modules).unwrap();
}

fn changed_base() -> Value {
    let mut b: Value = serde_json::from_str(BASE).unwrap();
    let list = b["entries"].as_array_mut().unwrap();
    list[0]["readiness_reason"] = json!("Motivo aggiornato nella base nuova.");
    let mut extra = list[1].clone();
    extra["id"] = json!("prova/voce-nuova");
    extra["name"] = json!("Voce nuova");
    extra.as_object_mut().unwrap().remove("connector");
    list.push(extra);
    b
}

#[test]
fn t123_t126_base_modules_inventory() {
    let (a_dir, b_dir, shared, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut a = host(a_dir.path());
    assert_eq!(send(&mut a, "setup_base_status", json!({})).unwrap()["active"], "embedded");

    // T-124: basi rifiutate, base in uso invariata.
    let bad_dir = tempfile::tempdir().unwrap();
    let cases: Vec<(&str, Box<dyn Fn(&mut Value)>, String)> = vec![
        ("commit corto", Box::new(|b: &mut Value| b["entries"][0]["source"]["commit"] = json!("abc1234")), MODULES.to_string()),
        ("schema più nuovo", Box::new(|b: &mut Value| b["schema_version"] = json!("3.0")), MODULES.to_string()),
        ("indirizzo cambiato", Box::new(|b: &mut Value| {
            let e = b["entries"].as_array_mut().unwrap().iter_mut().find(|e| e["connector"]["url"].as_str().is_some_and(|u| u.starts_with("https://"))).unwrap();
            e["connector"]["url"] = json!("https://altro.example/mcp");
        }), MODULES.to_string()),
        ("connettore del modulo non previsto", Box::new(|_| {}), MODULES.replace("\"name\": \"exa\"", "\"name\": \"altro\"")),
    ];
    for (what, f, modules) in cases {
        let mut b: Value = serde_json::from_str(BASE).unwrap();
        f(&mut b);
        repo_with(bad_dir.path(), &b, &modules);
        let pv = send(&mut a, "setup_base_preview", json!({"folder": bad_dir.path().to_string_lossy()})).unwrap();
        assert!(!pv["problems"].as_array().unwrap().is_empty(), "{what}: {pv:#}");
        let e = send(&mut a, "setup_base_apply", json!({"folder": bad_dir.path().to_string_lossy(), "confirmed_hash": pv["hash"]})).unwrap_err();
        assert_eq!(e.code, ErrorCode::ValidationFailed, "{what}");
        assert_eq!(send(&mut a, "setup_base_status", json!({})).unwrap()["active"], "embedded", "{what}");
    }
    assert!(MODULES.contains("\"name\": \"exa\""), "la prova sul connettore del modulo deve cambiare davvero il file");

    // T-123: anteprima, impronta vista, firma, base in uso; la voce nuova entra nei componenti previsti.
    repo_with(repo.path(), &changed_base(), MODULES);
    let folder = repo.path().to_string_lossy().to_string();
    let pv = send(&mut a, "setup_base_preview", json!({"folder": folder})).unwrap();
    assert_eq!(pv["problems"].as_array().unwrap().len(), 0, "{pv:#}");
    assert_eq!(pv["diff"]["added"].as_array().unwrap().len(), 1, "{pv:#}");
    assert_eq!(pv["diff"]["changed"].as_array().unwrap().len(), 1, "{pv:#}");
    assert_eq!(pv["diff"]["total"], 2);
    let wrong = "0".repeat(64);
    assert_eq!(send(&mut a, "setup_base_apply", json!({"folder": folder, "confirmed_hash": wrong})).unwrap_err().code, ErrorCode::Conflict);
    let r = send(&mut a, "setup_base_apply", json!({"folder": folder, "confirmed_hash": pv["hash"]})).unwrap();
    assert_eq!(r["updated"], true, "{r:#}");
    assert_eq!(r["shared"], false);
    let st = send(&mut a, "setup_base_status", json!({})).unwrap();
    assert_eq!(st["active"], "updated", "{st:#}");
    assert!(st["signed_by"].as_str().is_some());
    assert!(a_dir.path().join("base/base-manifest.json").is_file());
    let n: i64 = a.inner().store().conn().query_row("SELECT count(*) FROM expected_component WHERE id = 'prova/voce-nuova'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    // All'apertura la base aggiornata torna in uso; un file cambiato a mano la fa scartare.
    drop(a);
    let mut a = host(a_dir.path());
    assert_eq!(send(&mut a, "setup_base_status", json!({})).unwrap()["active"], "updated");
    let man = a_dir.path().join("base/ecosystem-base.json");
    let keep = std::fs::read(&man).unwrap();
    std::fs::write(&man, String::from_utf8(keep.clone()).unwrap().replace("Motivo aggiornato", "Motivo cambiato")).unwrap();
    let lo = base_update::load_active(a.inner().store());
    assert_eq!(lo["active"], "embedded", "{lo:#}");
    std::fs::write(&man, keep).unwrap();
    assert_eq!(base_update::load_active(a.inner().store())["active"], "updated");

    // «Rimetti la base di prima»: solo con conferma, poi torna quella interna.
    assert_eq!(send(&mut a, "setup_base_restore", json!({"confirmed": false})).unwrap_err().code, ErrorCode::ValidationFailed);
    assert_eq!(send(&mut a, "setup_base_restore", json!({"confirmed": true})).unwrap()["active"], "embedded");
    assert_eq!(send(&mut a, "setup_base_status", json!({})).unwrap()["active"], "embedded");

    // T-125: ecosistema. A crea, B si collega, A accetta B.
    let mut b = host(b_dir.path());
    let loc = shared.path().to_string_lossy().to_string();
    send(&mut a, "ecosystem_device_create", json!({"name": "NZXT"})).unwrap();
    send(&mut b, "ecosystem_device_create", json!({"name": "Vale-Lab"})).unwrap();
    send(&mut a, "ecosystem_create", json!({"transport": "folder", "location": loc, "name": "Casa"})).unwrap();
    let info = send(&mut b, "ecosystem_inspect", json!({"transport": "folder", "location": loc})).unwrap();
    send(&mut b, "ecosystem_join", json!({"transport": "folder", "location": loc, "confirmed_founder": info["founder_fingerprint"]})).unwrap();
    send(&mut a, "ecosystem_sync", json!({})).unwrap();
    let st = send(&mut a, "ecosystem_status", json!({})).unwrap();
    let fp = st["members"].as_array().unwrap().iter().find(|m| m["state"] == "pending").unwrap()["fingerprint"].clone();
    send(&mut a, "ecosystem_member_decide", json!({"fingerprint": fp, "accept": true, "confirmed": true})).unwrap();

    // A aggiorna la base: ora va anche agli altri PC.
    let pv = send(&mut a, "setup_base_preview", json!({"folder": folder})).unwrap();
    let r = send(&mut a, "setup_base_apply", json!({"folder": folder, "confirmed_hash": pv["hash"]})).unwrap();
    assert_eq!(r["shared"], true);
    // Una scelta di modulo per tutto Claude Code fatta su A (come la registra `modules::set`).
    plutonio_multipc::record_change(a.inner().store(), "module.user", json!({"module": "design-web", "enabled": true})).unwrap();
    // Inventario di A pubblicato (senza Claude Code: elenco dei plugin vuoto).
    let inv_a = send(&mut a, "setup_inventory", json!({})).unwrap();
    assert_eq!(inv_a["shared"], true, "{inv_a:#}");
    assert_eq!(send(&mut a, "setup_inventory", json!({})).unwrap()["shared"], false, "stessa impronta: non si ripubblica");
    send(&mut a, "ecosystem_sync", json!({})).unwrap();
    send(&mut b, "ecosystem_sync", json!({})).unwrap();

    // B: base arrivata, firmata da A; anteprima e uso con l'impronta vista, firma di A conservata.
    // La base attiva è una per processo: qui i due PC stanno nello stesso processo, quindi B ricarica la sua (come al proprio avvio).
    base_update::load_active(b.inner().store());
    let st_b = send(&mut b, "setup_base_status", json!({})).unwrap();
    assert_eq!(st_b["active"], "embedded");
    assert!(st_b["from_ecosystem"].is_object(), "{st_b:#}");
    let pe = send(&mut b, "setup_base_preview_ecosystem", json!({})).unwrap();
    assert_eq!(pe["problems"].as_array().unwrap().len(), 0, "{pe:#}");
    assert_eq!(pe["diff"]["total"], 2);
    let r = send(&mut b, "setup_base_apply_ecosystem", json!({"confirmed_hash": pe["hash"]})).unwrap();
    assert_eq!(r["updated"], true);
    let st_b = send(&mut b, "setup_base_status", json!({})).unwrap();
    assert_eq!(st_b["active"], "updated");
    assert_eq!(st_b["signed_by"], send(&mut a, "setup_base_status", json!({})).unwrap()["signed_by"]);
    assert!(st_b["from_ecosystem"].is_null(), "già in uso: niente più avviso");

    // B: modulo da allineare.
    let mp = send(&mut b, "setup_align_modules_preview", json!({})).unwrap();
    let m = mp["modules"].as_array().unwrap();
    assert_eq!(m.len(), 1, "{mp:#}");
    assert_eq!(m[0]["module"], "design-web");
    assert_eq!(m[0]["enabled"], true);

    // T-126: inventario di B confrontato con quello di A: uguali (stessi file vuoti), stessa impronta.
    let inv_b = send(&mut b, "setup_inventory", json!({})).unwrap();
    let others = inv_b["others"].as_array().unwrap();
    assert_eq!(others.len(), 1, "{inv_b:#}");
    assert_eq!(others[0]["device_name"], "NZXT");
    assert_eq!(others[0]["compare"]["same"], true, "{inv_b:#}");
    assert_eq!(inv_b["inventory"]["fingerprint"], inv_a["inventory"]["fingerprint"]);

    // Una base pubblicata da un PC non accettato non si usa: B toglie A e la base non passa più i controlli.
    base_update::restore(b.inner().store(), true).unwrap();
    b.inner().store().conn().execute("UPDATE ecosystem_member SET state = 'revoked' WHERE is_self = 0", []).unwrap();
    assert!(send(&mut b, "setup_base_preview_ecosystem", json!({})).is_err(), "nessuna base da un PC accettato");
    plutonio_multipc::align::set_active_base(None);
    plutonio_ecosystem::modules::set_active_seed(None);
}

#[test]
fn t126_inventory_fingerprint_changes_with_a_rule() {
    let (cfg, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::write(cfg.path().join("settings.json"), r#"{"permissions":{"allow":["Read"],"deny":[]}}"#).unwrap();
    std::fs::write(cfg.path().join(".claude.json"), r#"{"mcpServers":{"figma":{"type":"http","url":"https://x","headers":{"X":"segreto"}}}}"#).unwrap();
    let plugins = vec![json!({"id": "foo@mano", "enabled": true, "scope": "user"}), json!({"id": "bar@mano", "enabled": true, "scope": "local"})];
    let one = plutonio_ecosystem::inventory::build(&plugins, Some(cfg.path()), data.path(), "2026-12-13T00:00:00Z");
    assert_eq!(one["connectors"], json!(["figma"]));
    assert!(!one.to_string().contains("segreto"), "mai i valori dei connettori");
    assert_eq!(one["plugins"].as_array().unwrap().len(), 1, "i plugin di un progetto restano fuori");
    let same = plutonio_ecosystem::inventory::build(&plugins, Some(cfg.path()), data.path(), "2026-12-14T00:00:00Z");
    assert_eq!(one["fingerprint"], same["fingerprint"]);
    std::fs::write(cfg.path().join("settings.json"), r#"{"permissions":{"allow":["Read","Write"],"deny":[]}}"#).unwrap();
    let other = plutonio_ecosystem::inventory::build(&plugins, Some(cfg.path()), data.path(), "2026-12-14T00:00:00Z");
    assert_ne!(one["fingerprint"], other["fingerprint"]);
    let c = plutonio_ecosystem::inventory::compare(&other, &plutonio_ecosystem::inventory::summary(&one, "altro"));
    assert_eq!(c["same"], false);
    assert_eq!(c["permissions_same"], false);
}
