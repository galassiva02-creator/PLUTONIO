//! T-149…T-153 (1.8.7, D-69, FR-088…FR-090): «Ripristina» con Claude Code vero, in un profilo separato.
//!
//! Profilo con: plugin per tutti e in un progetto (elenco `mano`), un plugin con l'elenco sparito e rimasto solo in
//! `settings.json` (il caso delle 54 voci di Vale-Lab), connettori dell'utente e del progetto, skill, agente,
//! `CLAUDE.md` personale, hook in `settings.json`, più accesso e cronologia finti che devono restare.
//! L'anteprima non cambia nulla; senza parola o con un elenco diverso non parte; col sì toglie tutto e il controllo
//! finale è vuoto; «Rimetti com'era» riporta gli stessi plugin, connettori e file.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::{cc_lock, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};
use std::collections::BTreeSet;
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

fn plugin_ids(claude: &Path, profile: &Path, cwd: &Path) -> BTreeSet<String> {
    let (code, out) = claude_in(claude, profile, cwd, &["plugin", "list", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: Value = serde_json::from_str(out.trim()).unwrap_or_else(|_| panic!("{out}"));
    v.as_array().unwrap().iter().map(|p| format!("{}:{}", p["scope"].as_str().unwrap(), p["id"].as_str().unwrap())).collect()
}

fn read(p: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

#[test]
fn t150_reset_empties_claude_code_and_puts_it_back() {
    let Some(claude) = plutonio_model::find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: prova non eseguita");
        return;
    };
    let (data, profile, mk, old, wd, proj) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let p = profile.path();
    write(&mk.path().join(".claude-plugin/marketplace.json"), r#"{"name":"mano","owner":{"name":"x"},"plugins":[{"name":"foo","source":"./plugins/foo"},{"name":"bar","source":"./plugins/bar"}]}"#);
    plugin(mk.path(), "foo");
    plugin(mk.path(), "bar");
    write(&old.path().join(".claude-plugin/marketplace.json"), r#"{"name":"vecchio","owner":{"name":"x"},"plugins":[{"name":"vecchio-plug","source":"./plugins/vecchio-plug"}]}"#);
    plugin(old.path(), "vecchio-plug");
    let ok = |r: (i32, String)| assert_eq!(r.0, 0, "{}", r.1);
    ok(claude_in(&claude, p, wd.path(), &["plugin", "marketplace", "add", &mk.path().to_string_lossy()]));
    ok(claude_in(&claude, p, wd.path(), &["plugin", "marketplace", "add", &old.path().to_string_lossy()]));
    ok(claude_in(&claude, p, wd.path(), &["plugin", "install", "foo@mano", "--scope", "user"]));
    ok(claude_in(&claude, p, wd.path(), &["plugin", "install", "vecchio-plug@vecchio", "--scope", "user"]));
    ok(claude_in(&claude, p, proj.path(), &["plugin", "install", "bar@mano", "--scope", "local"]));
    ok(claude_in(&claude, p, wd.path(), &["mcp", "add", "--scope", "user", "finto", "--", "echo", "ciao"]));
    ok(claude_in(&claude, p, proj.path(), &["mcp", "add", "--scope", "local", "finto-progetto", "--", "echo", "ciao"]));
    // Caso Vale-Lab (T-151): l'elenco «vecchio» sparisce dal disco e dalla registrazione, ma resta in settings.json.
    let km = p.join("plugins/known_marketplaces.json");
    let mut k = read(&km);
    k.as_object_mut().unwrap().remove("vecchio");
    std::fs::write(&km, serde_json::to_vec(&k).unwrap()).unwrap();
    std::fs::remove_dir_all(old.path().join("plugins")).unwrap();
    // Skill, agente, CLAUDE.md, hook; accesso e cronologia finti.
    write(&p.join("skills/manuale/SKILL.md"), "---\nname: manuale\ndescription: Skill messa a mano\n---\nRispondi.\n");
    write(&p.join("agents/aiutante.md"), "---\nname: aiutante\ndescription: Agente\n---\nAiuta.\n");
    write(&p.join("CLAUDE.md"), "Rispondi in italiano.\n");
    let mut s = read(&p.join("settings.json"));
    s["hooks"] = json!({"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo"}]}]});
    s["model"] = json!("opus");
    std::fs::write(p.join("settings.json"), serde_json::to_vec_pretty(&s).unwrap()).unwrap();
    write(&p.join(".credentials.json"), r#"{"finto":true}"#);
    write(&p.join("projects/x/sessione.jsonl"), "{}\n");
    let before_ids = plugin_ids(&claude, p, wd.path());
    assert_eq!(before_ids.len(), 3, "{before_ids:?}");
    let settings_before = std::fs::read(p.join("settings.json")).unwrap();

    let app = App::open(data.path()).unwrap();
    let engine = plutonio_builder::host::Engine::claude(claude.clone(), data.path());
    let mut install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, Some(engine)));
    install.profile_override = Some(p.to_path_buf());
    let brain = BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing);
    let mut h: H = EcoHost::new(brain, None);

    // T-149: anteprima completa, nessun file cambiato.
    let snap = |p: &Path| -> Vec<Vec<u8>> { ["settings.json", ".claude.json", "plugins/installed_plugins.json", "plugins/known_marketplaces.json"].iter().map(|f| std::fs::read(p.join(f)).unwrap_or_default()).collect() };
    let files_before = snap(p);
    let pv = send(&mut h, "install_reset_preview", json!({})).unwrap();
    assert_eq!(snap(p), files_before, "l'anteprima non deve cambiare nulla");
    let c = &pv["counts"];
    assert_eq!((c["plugins"].as_u64(), c["marketplaces"].as_u64(), c["connectors"].as_u64(), c["skills"].as_u64(), c["hooks"].as_u64()), (Some(3), Some(2), Some(2), Some(1), Some(1)), "{pv:#}");
    assert_eq!(c["other_files"], 2, "agente e CLAUDE.md: {pv:#}");
    let vecchio = pv["items"]["marketplaces"].as_array().unwrap().iter().find(|m| m["name"] == "vecchio").unwrap();
    assert_eq!(vecchio["only_in_settings"], true, "{pv:#}");
    let hash = pv["hash"].as_str().unwrap().to_string();

    // T-153: senza la parola, con un elenco diverso o con Claude Code occupato non parte nulla.
    let e = send(&mut h, "install_reset_apply", json!({"confirmed_hash": hash, "typed": "ripristino"})).unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    let e = send(&mut h, "install_reset_apply", json!({"confirmed_hash": "0".repeat(64), "typed": "RIPRISTINA"})).unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    {
        let _g = cc_lock::acquire(data.path(), "setup_repair").unwrap();
        let e = send(&mut h, "install_reset_apply", json!({"confirmed_hash": hash, "typed": "RIPRISTINA"})).unwrap_err();
        assert_eq!(e.code, ErrorCode::Conflict);
    }
    assert_eq!(snap(p), files_before);
    assert!(send(&mut h, "install_reset_list", json!({})).unwrap()["backups"].as_array().unwrap().is_empty());

    // T-150 e T-151: col sì, tutto tolto; restano accesso, cronologia e preferenze.
    let r = send(&mut h, "install_reset_apply", json!({"confirmed_hash": hash, "typed": "RIPRISTINA"})).unwrap();
    assert_eq!(r["ok"], true, "{r:#}");
    assert!(plugin_ids(&claude, p, wd.path()).is_empty());
    let cj = read(&p.join(".claude.json"));
    assert!(keys(&cj["mcpServers"]).is_empty(), "{cj:#}");
    assert!(cj["projects"].as_object().unwrap().values().all(|v| keys(&v["mcpServers"]).is_empty()));
    let s = read(&p.join("settings.json"));
    assert!(s.get("hooks").is_none() && keys(&s["extraKnownMarketplaces"]).is_empty() && keys(&s["enabledPlugins"]).is_empty(), "{s:#}");
    assert_eq!(s["model"], "opus");
    for gone in ["skills", "agents", "CLAUDE.md", "plugins/cache"] {
        assert!(!p.join(gone).exists(), "{gone} ancora presente");
    }
    assert!(p.join(".credentials.json").is_file() && p.join("projects/x/sessione.jsonl").is_file());
    let local = read(&proj.path().join(".claude/settings.local.json"));
    assert!(keys(&local["enabledPlugins"]).is_empty(), "{local:#}");
    assert!(send(&mut h, "install_reset_preview", json!({})).unwrap()["total"] == 0);

    // T-152: «Rimetti com'era».
    let id = r["id"].as_str().unwrap().to_string();
    assert_eq!(send(&mut h, "install_reset_restore", json!({"id": id, "confirmed": false})).unwrap_err().code, ErrorCode::ApprovalRequired);
    let back = send(&mut h, "install_reset_restore", json!({"id": id, "confirmed": true})).unwrap();
    assert_eq!(back["ok"], true, "{back:#}");
    assert_eq!(plugin_ids(&claude, p, wd.path()), before_ids);
    assert_eq!(std::fs::read(p.join("settings.json")).unwrap(), settings_before);
    let cj = read(&p.join(".claude.json"));
    assert_eq!(keys(&cj["mcpServers"]), vec!["finto"]);
    assert!(p.join("skills/manuale/SKILL.md").is_file() && p.join("agents/aiutante.md").is_file() && p.join("CLAUDE.md").is_file());
    // Due copie: quella del ripristino e quella fatta prima di rimettere; si eliminano solo con la conferma.
    let l = send(&mut h, "install_reset_list", json!({})).unwrap();
    let b = l["backups"].as_array().unwrap();
    assert_eq!(b.len(), 2, "{l:#}");
    assert!(b.iter().any(|x| x["kind"] == "pre-restore" && x["of"] == id.as_str()));
    let pre = back["pre_restore"].as_str().unwrap();
    assert_eq!(send(&mut h, "install_reset_delete", json!({"id": pre, "confirmed": false})).unwrap_err().code, ErrorCode::ApprovalRequired);
    assert!(send(&mut h, "install_reset_delete", json!({"id": "../x", "confirmed": true})).is_err());
    send(&mut h, "install_reset_delete", json!({"id": pre, "confirmed": true})).unwrap();
    assert_eq!(send(&mut h, "install_reset_list", json!({})).unwrap()["backups"].as_array().unwrap().len(), 1);
}
