//! T-112…T-115 (blueprint `specs/release-1.6.3-blueprint.md` §3, §7, D-65): modulo `Video e Audio` senza guide,
//! plugin altrui accesi per tutti spenti prima di accenderli nel progetto, `HYPERFRAMES_NO_TELEMETRY` nel progetto,
//! Whisper a richiesta. Con il Claude Code vero (se c'è) `validate --strict` e accensione in un profilo separato;
//! nessun modello, nessun programma di HyperFrames o FFmpeg Skill eseguito.
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_ecosystem::modules;
use plutonio_installer::{modules_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

#[test]
fn t112_modulo_senza_guide() {
    let m = modules::module("video-audio").unwrap();
    assert_eq!(m["plugin"], "plutonio-mod-video-audio");
    assert!(m["kit"].is_null() && m["texts"].is_null());
    let r = modules::render(&m, &[], "1.6.3").unwrap();
    let paths: Vec<&str> = r.files.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(paths, vec![".claude-plugin/plugin.json", "agents/video.md"]);
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("plutonio-mod-video-audio");
    for (rel, text) in &r.files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    assert_eq!(modules::measured_listing(&dir), r.listing_chars, "peso dichiarato = misurato");
    assert!(modules_plugin::check_files(&dir, "plutonio-mod-video-audio").is_ok());
    let a = std::fs::read_to_string(dir.join("agents/video.md")).unwrap();
    assert!(a.contains("tools: Read, Glob, Grep, Write, Bash, PowerShell, WebFetch\n") && !a.contains("skills:") && a.contains("ffprobe"), "{a}");
    if let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) {
        let out = std::process::Command::new(&claude).args(["plugin", "validate", "--strict"]).arg(&dir).env("CLAUDE_CONFIG_DIR", t.path().join("profilo")).output().unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
    // I plugin per progetto sono nominati nell'installatore; le voci della base arrivano solo coi moduli.
    let base: Value = serde_json::from_str(plutonio_ecosystem::space::BASE).unwrap();
    for x in m["per_project"].as_array().unwrap() {
        assert!(modules_plugin::FOREIGN_PER_PROJECT.contains(&x["plugin"].as_str().unwrap()), "{x}");
        assert!(x["install"].is_null(), "Plutonio non li installa: ci sono già");
    }
    for id in ["heygen-com/hyperframes", "kajisho5/ffmpeg-skill", "artemnovitckii/claude-animation-skills", "openai/whisper"] {
        let e = base["entries"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap();
        assert_eq!(e["rollout"], "1.6.3", "{id}");
        assert_eq!(plutonio_core::consent::entry_gate(e, "1.6.3").map(|(c, _)| c), Some("module"), "{id}: mai con «Ripara»");
    }
}

/// Ops finto per `set_extra`: plugin già installato, acceso o no per tutti.
struct Ops2 {
    app: App,
    enabled_user: bool,
    calls: Vec<(String, Value)>,
}
impl plutonio_ecosystem::prepare::Ops for Ops2 {
    fn call(&mut self, command: &str, args: Value) -> Result<Value, plutonio_core::AppError> {
        self.calls.push((command.to_string(), args.clone()));
        Ok(match command {
            "install_module_foreign_status" => json!({"installed": true, "marketplace": "plutonio-local", "enabled_user": self.enabled_user}),
            _ => json!({"ok": true}),
        })
    }
    fn store(&self) -> &plutonio_core::Store {
        self.app.store()
    }
    fn store_mut(&mut self) -> &mut plutonio_core::Store {
        self.app.store_mut()
    }
}

#[test]
fn t113_acceso_per_tutti_si_spegne_prima() {
    for plugin in ["hyperframes", "ffmpeg-skill"] {
        let t = tempfile::tempdir().unwrap();
        let project = t.path().join("progetto");
        std::fs::create_dir_all(&project).unwrap();
        let app = App::open(&t.path().join("dati")).unwrap();
        app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Reel', ?1, '2026-12-13T00:00:00Z')", [project.to_string_lossy()]).unwrap();
        let key = project.to_string_lossy().to_string();
        std::fs::write(app.store().data_dir().join(modules::STATE_FILE), json!({"video-audio": {"projects": {key.clone(): true}}}).to_string()).unwrap();
        let mut ops = Ops2 { app, enabled_user: true, calls: vec![] };
        modules::set_extra(&mut ops, "video-audio", "plugin", plugin, true, "p1").unwrap();
        let toggles: Vec<&Value> = ops.calls.iter().filter(|(c, _)| c == "install_module_foreign_toggle").map(|(_, a)| a).collect();
        assert_eq!(toggles.len(), 2, "{toggles:?}");
        assert!(toggles[0]["enable"] == false && toggles[0].get("project_root").is_none(), "prima spento per tutti: {toggles:?}");
        assert!(toggles[1]["enable"] == true && toggles[1]["project_root"] == key.as_str(), "poi acceso nel progetto");
        assert!(!ops.calls.iter().any(|(c, _)| c == "install_prepare"), "niente installazione");
    }
}

#[test]
fn t114_variabile_hyperframes() {
    let t = tempfile::tempdir().unwrap();
    let s = t.path().join(".claude/settings.local.json");
    std::fs::create_dir_all(s.parent().unwrap()).unwrap();
    std::fs::write(&s, "{\n  \"enabledPlugins\": {\"x@y\": true},\n  \"env\": {\"ALTRO\": \"a\"}\n}\n").unwrap();
    modules_plugin::set_project_env(&s, "HYPERFRAMES_NO_TELEMETRY", Some("1")).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&s).unwrap()).unwrap();
    assert_eq!(v["env"], json!({"ALTRO": "a", "HYPERFRAMES_NO_TELEMETRY": "1"}));
    assert_eq!(v["enabledPlugins"], json!({"x@y": true}), "altre chiavi intatte");
    modules_plugin::set_project_env(&s, "HYPERFRAMES_NO_TELEMETRY", None).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&s).unwrap()).unwrap();
    assert_eq!(v["env"], json!({"ALTRO": "a"}));
    // Senza altre variabili, `env` sparisce; il file resta senza BOM.
    std::fs::write(&s, "\u{feff}{}").unwrap();
    modules_plugin::set_project_env(&s, "HYPERFRAMES_NO_TELEMETRY", Some("1")).unwrap();
    modules_plugin::set_project_env(&s, "HYPERFRAMES_NO_TELEMETRY", None).unwrap();
    let raw = std::fs::read(&s).unwrap();
    assert!(!raw.starts_with(&[0xef, 0xbb, 0xbf]));
    assert_eq!(serde_json::from_slice::<Value>(&raw).unwrap(), json!({}));
    // Un file non leggibile non si tocca.
    std::fs::write(&s, "{ rotto").unwrap();
    assert!(modules_plugin::set_project_env(&s, "HYPERFRAMES_NO_TELEMETRY", Some("1")).is_err());
    assert_eq!(std::fs::read_to_string(&s).unwrap(), "{ rotto");
}

/// Con il Claude Code vero: HyperFrames (finto, solo testo) acceso per tutti, poi acceso nel progetto con la
/// variabile; spento fuori; allo spegnimento la variabile sparisce.
#[test]
fn t114_hyperframes_nel_progetto_con_claude_vero() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-114 con Claude Code vero non eseguita");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let (work, project, outside, profile) = (t.path().join("lavoro"), t.path().join("progetto"), t.path().join("fuori"), t.path().join("profilo"));
    for d in [&work, &project, &outside, &profile] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(profile.join("settings.json"), "{}").unwrap();
    let sh = |args: &[&str]| {
        let out = std::process::Command::new(&claude).args(args).env("CLAUDE_CONFIG_DIR", &profile).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    };
    let enabled_in = |cwd: &Path| -> Option<bool> {
        let out = std::process::Command::new(&claude).args(["plugin", "list", "--json"]).env("CLAUDE_CONFIG_DIR", &profile).current_dir(cwd).output().unwrap();
        let list: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        list.as_array()?.iter().filter(|p| p["id"] == "hyperframes@plutonio-local").map(|p| p["enabled"] == true).reduce(|a, b| a || b)
    };
    let pl = t.path().join("plutonio-local");
    std::fs::create_dir_all(pl.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(pl.join("plugins/hyperframes/.claude-plugin")).unwrap();
    std::fs::create_dir_all(pl.join("plugins/hyperframes/skills/hyperframes")).unwrap();
    std::fs::write(pl.join(".claude-plugin/marketplace.json"), r#"{"name":"plutonio-local","owner":{"name":"Prova"},"plugins":[{"name":"hyperframes","source":"./plugins/hyperframes","description":"Prova"}]}"#).unwrap();
    std::fs::write(pl.join("plugins/hyperframes/.claude-plugin/plugin.json"), r#"{"name":"hyperframes","version":"0.10.21","description":"Prova"}"#).unwrap();
    std::fs::write(pl.join("plugins/hyperframes/skills/hyperframes/SKILL.md"), "---\nname: hyperframes\ndescription: Prova.\n---\n\nTesto.\n").unwrap();
    sh(&["plugin", "marketplace", "add", pl.to_str().unwrap(), "--scope", "user"]);
    sh(&["plugin", "install", "hyperframes@plutonio-local", "--scope", "user"]);
    assert_eq!(enabled_in(&outside), Some(true), "come su NZXT: acceso per tutti");

    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let env = Env { cli: Some(&cc), target: CliTarget { config_dir: Some(profile.clone()), cwd: None }, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Reel', ?1, '2026-12-13T00:00:00Z')", [project.to_string_lossy()]).unwrap();
    // Come fa `set_extra`: prima spento per tutti, poi acceso nel progetto.
    modules_plugin::set_foreign_enabled(app.store(), &env, "hyperframes", false, None).unwrap();
    let r = modules_plugin::set_foreign_enabled(app.store(), &env, "hyperframes", true, Some(&project)).unwrap();
    assert_eq!(r["env"]["HYPERFRAMES_NO_TELEMETRY"], "1");
    assert_eq!(enabled_in(&project), Some(true), "acceso nel progetto");
    assert_eq!(enabled_in(&outside), Some(false), "spento fuori");
    let local: Value = serde_json::from_str(&std::fs::read_to_string(modules_plugin::project_settings(&project)).unwrap()).unwrap();
    assert_eq!(local["env"]["HYPERFRAMES_NO_TELEMETRY"], "1");
    assert_eq!(local["enabledPlugins"]["hyperframes@plutonio-local"], true);
    modules_plugin::set_foreign_enabled(app.store(), &env, "hyperframes", false, Some(&project)).unwrap();
    let local: Value = serde_json::from_str(&std::fs::read_to_string(modules_plugin::project_settings(&project)).unwrap()).unwrap();
    assert!(local["env"].get("HYPERFRAMES_NO_TELEMETRY").is_none(), "{local}");
    assert_eq!(enabled_in(&project), Some(false), "spento anche nel progetto");
}

#[test]
fn t115_whisper_a_richiesta() {
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    let s = modules::status(app.store(), None, &[]).unwrap();
    let v = s["modules"].as_array().unwrap().iter().find(|m| m["id"] == "video-audio").unwrap();
    assert_eq!(v["available"], true);
    assert_eq!(v["programs"], json!([{"id": "openai/whisper", "label": "Whisper"}]));
    // È un programma della base con versione fissata e canale ammesso: il pulsante usa `install_program_install`.
    let base: Value = serde_json::from_str(plutonio_ecosystem::space::BASE).unwrap();
    let e = base["entries"].as_array().unwrap().iter().find(|e| e["id"] == "openai/whisper").unwrap();
    assert_eq!(e["program"]["channel"], "uv_tool");
    assert_eq!(e["program"]["version"], "20250625");
}

/// Ops finto per `modules_restage`: modulo installato e presente nell'elenco `plutonio-local`.
struct Ops3 {
    app: App,
    calls: Vec<String>,
}
impl plutonio_ecosystem::prepare::Ops for Ops3 {
    fn call(&mut self, command: &str, _args: Value) -> Result<Value, plutonio_core::AppError> {
        self.calls.push(command.to_string());
        Ok(match command {
            "install_module_status" => json!({"installed": "1.6.1", "enabled_user": false, "in_marketplace": true}),
            "install_module_deploy" => json!({"state": "installed"}),
            _ => json!({"ok": true}),
        })
    }
    fn store(&self) -> &plutonio_core::Store {
        self.app.store()
    }
    fn store_mut(&mut self) -> &mut plutonio_core::Store {
        self.app.store_mut()
    }
}

/// T-147 (1.7.6): «Ripara» aggiorna un modulo installato quando il suo testo è cambiato (per esempio lo specialista ha
/// strumenti nuovi), e non tocca nulla quando è uguale.
#[test]
fn t147_ripara_aggiorna_il_modulo_cambiato() {
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    let first = modules::generate(app.store(), "video-audio").unwrap();
    let mut ops = Ops3 { app, calls: vec![] };
    let mut log = vec![];
    plutonio_ecosystem::prepare::modules_restage(&mut ops, &mut log);
    assert!(!ops.calls.iter().any(|c| c == "install_module_deploy"), "uguale: niente da rimettere {:?}", ops.calls);
    assert!(log.is_empty(), "{log:?}");
    // Un testo diverso da quello generato (come dopo un aggiornamento dello specialista).
    let alt = ops.app.store().data_dir().join("modules").join("video-audio-state.json");
    let mut st: Value = serde_json::from_str(&std::fs::read_to_string(&alt).unwrap()).unwrap();
    st["hash"] = json!("sha256:vecchio");
    std::fs::write(&alt, st.to_string()).unwrap();
    plutonio_ecosystem::prepare::modules_restage(&mut ops, &mut log);
    assert_eq!(ops.calls.iter().filter(|c| *c == "install_module_deploy").count(), 1, "{:?}", ops.calls);
    assert_eq!(log.len(), 1);
    assert_eq!(log[0]["outcome"], "ok");
    assert!(log[0]["detail"].as_str().unwrap().starts_with("Aggiornato"), "{log:?}");
    assert_eq!(modules::generate(ops.app.store(), "video-audio").unwrap().version, "1.6.2", "versione nuova dopo {}", first.version);
}
