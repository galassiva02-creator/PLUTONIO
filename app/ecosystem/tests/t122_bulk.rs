//! T-122 (1.7.0, D-67, FR-076): pulizia in blocco. Profilo separato con plugin e skill messi a mano; l'elenco mostra
//! solo ciò che si può togliere e dice perché il resto resta (Standard, moduli); senza il sì sull'elenco scelto non
//! cambia nulla; col sì toglie tutte le voci scelte con un esito per voce; «Rimetti com'era» le riporta.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::EcoHost;
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};
use std::path::Path;

type H = EcoHost<BrainHost<TaskHost>>;

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

fn claude_in(claude: &Path, profile: &Path, cwd: &Path, args: &[&str]) -> (i32, String) {
    let o = std::process::Command::new(claude).args(args).env("CLAUDE_CONFIG_DIR", profile).current_dir(cwd).output().unwrap();
    (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

fn write(p: &Path, s: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, s).unwrap();
}

fn plugin(mk: &Path, name: &str) {
    write(&mk.join(format!("plugins/{name}/.claude-plugin/plugin.json")), &format!(r#"{{"name":"{name}","version":"1.0.0","description":"prova","author":{{"name":"x"}}}}"#));
    write(&mk.join(format!("plugins/{name}/skills/s-{name}/SKILL.md")), &format!("---\nname: s-{name}\ndescription: Prova {name}\n---\nRispondi in breve.\n"));
}

#[test]
fn t122_bulk_cleanup_one_yes_for_the_chosen_list() {
    let Some(claude) = plutonio_model::find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: prova non eseguita");
        return;
    };
    let (data, profile, mk, wd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = profile.path();
    write(
        &mk.path().join(".claude-plugin/marketplace.json"),
        r#"{"name":"mano","owner":{"name":"x"},"plugins":[{"name":"foo","source":"./plugins/foo"},{"name":"ponytail","source":"./plugins/ponytail"},{"name":"impeccable","source":"./plugins/impeccable"}]}"#,
    );
    for n in ["foo", "ponytail", "impeccable"] {
        plugin(mk.path(), n);
    }
    let mkp = mk.path().to_string_lossy().to_string();
    assert_eq!(claude_in(&claude, p, wd.path(), &["plugin", "marketplace", "add", &mkp]).0, 0);
    for n in ["foo", "ponytail", "impeccable"] {
        let (code, out) = claude_in(&claude, p, wd.path(), &["plugin", "install", &format!("{n}@mano"), "--scope", "user"]);
        assert_eq!(code, 0, "{out}");
    }
    write(&p.join("skills/manuale/SKILL.md"), "---\nname: manuale\ndescription: Skill messa a mano\n---\nRispondi in breve.\n");

    let app = App::open(data.path()).unwrap();
    let engine = plutonio_builder::host::Engine::claude(claude.clone(), data.path());
    let mut install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, Some(engine)));
    install.profile_override = Some(p.to_path_buf());
    let brain = BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing);
    let mut h: H = EcoHost::new(brain, None);

    // Elenco: foo e la skill si possono togliere; Ponytail (Standard) e Impeccable (modulo) restano, con il motivo.
    let l = send(&mut h, "setup_bulk_list", json!({})).unwrap();
    let names: Vec<&str> = l["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec!["foo@mano", "manuale"], "{l:#}");
    let why = |n: &str| l["kept"].as_array().unwrap().iter().find(|k| k["name"] == n).map(|k| k["why"].as_str().unwrap().to_string()).unwrap_or_else(|| panic!("{n} non tra le tenute: {l:#}"));
    assert!(why("ponytail@mano").contains("Standard"));
    assert!(why("impeccable@mano").contains("Moduli"));
    let keys: Vec<String> = l["items"].as_array().unwrap().iter().map(|i| i["key"].as_str().unwrap().to_string()).collect();

    // Il sì vale per l'elenco scelto: impronta sbagliata = nulla cambia.
    let hash = send(&mut h, "setup_bulk_hash", json!({"keys": keys})).unwrap()["hash"].as_str().unwrap().to_string();
    let settings_before = std::fs::read(p.join("settings.json")).unwrap();
    let e = send(&mut h, "setup_bulk_remove", json!({"keys": keys, "confirmed_hash": "0".repeat(64)})).unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    assert_eq!(std::fs::read(p.join("settings.json")).unwrap(), settings_before);
    // Una voce protetta fatta passare a mano non si toglie.
    let sneaky = vec![keys[0].clone(), "existing:plugin:ponytail@mano:user".to_string()];
    let hs = send(&mut h, "setup_bulk_hash", json!({"keys": sneaky})).unwrap()["hash"].as_str().unwrap().to_string();
    let r = send(&mut h, "setup_bulk_remove", json!({"keys": sneaky, "confirmed_hash": hs})).unwrap();
    let bad = r["results"].as_array().unwrap().iter().find(|x| x["key"] == sneaky[1]).unwrap().clone();
    assert_eq!(bad["ok"], false, "{r:#}");
    let (_, list) = claude_in(&claude, p, wd.path(), &["plugin", "list", "--json"]);
    assert!(list.contains("ponytail@mano") && !list.contains("foo@mano"), "{list}");
    // Rimetto foo per provare l'elenco intero con un solo sì.
    send(&mut h, "setup_bulk_restore", json!({"key": keys[0]})).unwrap();

    let r = send(&mut h, "setup_bulk_remove", json!({"keys": keys, "confirmed_hash": hash})).unwrap();
    assert!(r["results"].as_array().unwrap().iter().all(|x| x["ok"] == true), "{r:#}");
    let (_, list) = claude_in(&claude, p, wd.path(), &["plugin", "list", "--json"]);
    assert!(!list.contains("foo@mano") && list.contains("ponytail@mano") && list.contains("impeccable@mano"), "{list}");
    assert!(!p.join("skills/manuale").exists());
    let l2 = send(&mut h, "setup_bulk_list", json!({})).unwrap();
    assert!(l2["items"].as_array().unwrap().is_empty(), "{l2:#}");
    assert_eq!(l2["removed"].as_array().unwrap().len(), 2, "{l2:#}");

    // «Rimetti com'era», voce per voce.
    for k in &keys {
        let r = send(&mut h, "setup_bulk_restore", json!({"key": k})).unwrap();
        assert_eq!(r["restored"], true, "{r:#}");
    }
    let (_, list) = claude_in(&claude, p, wd.path(), &["plugin", "list", "--json"]);
    assert!(list.contains("foo@mano"), "{list}");
    assert!(p.join("skills/manuale/SKILL.md").is_file());
}
