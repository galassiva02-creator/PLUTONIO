//! T-107…T-110 (blueprint `specs/release-1.6.2-blueprint.md` §3, §7, D-64): kit del modulo `Marketing e SEO`
//! (casi di prova dell'autore saltati, programma nominato in `drop` tolto con una nota), programma non nominato
//! rifiutato, Instagram Agent nominato nell'installatore e acceso solo per progetto, avviso dei doppioni di claude.ai.
//! Con il Claude Code vero (se c'è) `claude plugin validate --strict` e accensione per progetto in un profilo
//! separato; nessun modello, nessun programma di Instagram Agent eseguito.
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_ecosystem::modules::{self, Candidate};
use plutonio_installer::{modules_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

fn cand(skill: &str, files: Vec<(&str, &str, Option<&str>)>, drop: Vec<&str>) -> Candidate {
    let text = format!("---\nname: {skill}\ndescription: Guida originale di {skill}.\n---\n\n# {skill}\n\nIstruzioni.\n");
    let mut all = vec![("SKILL.md".to_string(), "definition".to_string(), Some(text))];
    for (p, r, t) in files {
        all.push((p.to_string(), r.to_string(), t.map(str::to_string)));
    }
    Candidate {
        skill: skill.into(),
        repo_url: "https://github.com/coreyhaines31/marketingskills".into(),
        commit: "64d38bd2457a813a7c8db1f2f7d0a0cd87bdecb1".into(),
        license: "MIT".into(),
        description: format!("Guida originale di {skill}."),
        files: all,
        drop: drop.into_iter().map(str::to_string).collect(),
    }
}

/// Come al commit fissato: riferimenti .md, `evals/evals.json`; `ai-seo` con il suo programma.
fn kit() -> Vec<Candidate> {
    let m = modules::module("marketing-seo").unwrap();
    m["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let skill = t["skill"].as_str().unwrap();
            let drop: Vec<&str> = t["drop"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let mut files = vec![("references/guida.md", "support", Some("Riferimento.")), ("evals/evals.json", "support", Some("{\"evals\":[]}"))];
            if skill == "ai-seo" {
                files.push(("scripts/check-ai-crawlers.mjs", "script", Some("console.log(1)")));
            }
            cand(skill, files, drop)
        })
        .collect()
}

fn write(dir: &Path, files: &[(String, String)]) {
    for (rel, text) in files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
}

#[test]
fn t107_kit_marketing() {
    let m = modules::module("marketing-seo").unwrap();
    assert_eq!(m["plugin"], "plutonio-mod-marketing-seo");
    assert_eq!(m["texts"].as_array().unwrap().len(), 6);
    let r = modules::render(&m, &kit(), "1.6.2").unwrap();
    assert!(r.refused.is_empty(), "{:?}", r.refused);
    assert!(r.listing_chars <= modules::MAX_LISTING, "{}", r.listing_chars);
    for (p, _) in &r.files {
        assert!(modules::allowed_path(p), "percorso non ammesso {p}");
        assert!(!p.ends_with(".json") || p == ".claude-plugin/plugin.json", "casi di prova non copiati: {p}");
        assert!(!p.ends_with(".mjs"), "programma non copiato: {p}");
    }
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join("plutonio-mod-marketing-seo");
    write(&dir, &r.files);
    assert_eq!(modules::measured_listing(&dir), r.listing_chars, "peso dichiarato = misurato");
    assert!(modules_plugin::check_files(&dir, "plutonio-mod-marketing-seo").is_ok());
    let ai = std::fs::read_to_string(dir.join("skills/kit-marketing/references/ai-seo.md")).unwrap();
    assert!(ai.contains("Nota di Plutonio") && ai.contains("`scripts/check-ai-crawlers.mjs`"), "nota al posto del programma");
    let seo = std::fs::read_to_string(dir.join("skills/kit-marketing/references/seo-audit.md")).unwrap();
    assert!(!seo.contains("Nota di Plutonio"), "la nota solo dove c'era il programma");
    let a = std::fs::read_to_string(dir.join("agents/marketing-seo.md")).unwrap();
    assert!(a.contains("tools: Read, Glob, Grep, Write, Bash, PowerShell, WebFetch, WebSearch\n") && a.contains("skills: plutonio-mod-marketing-seo:kit-marketing"), "{a}");
    let lic = std::fs::read_to_string(dir.join("skills/kit-marketing/LICENSES.md")).unwrap();
    assert!(lic.contains("MIT") && lic.contains("64d38bd"));
    if let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) {
        let out = std::process::Command::new(&claude).args(["plugin", "validate", "--strict"]).arg(&dir).env("CLAUDE_CONFIG_DIR", t.path().join("profilo")).output().unwrap();
        assert!(out.status.success(), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}

#[test]
fn t108_programma_non_nominato_rifiutato() {
    let m = modules::module("marketing-seo").unwrap();
    let mut cs = kit();
    // Un altro programma nella stessa guida, non nominato in `drop`.
    cs[1].files.push(("scripts/altro.mjs".into(), "script".into(), Some("console.log(2)".into())));
    // Un file JSON fuori da `evals/`: non è un caso di prova.
    cs[0].files.push(("config/x.json".into(), "support".into(), Some("{}".into())));
    let r = modules::render(&m, &cs, "1.6.2").unwrap();
    assert_eq!(r.refused.len(), 2, "{:?}", r.refused);
    assert!(r.files.iter().all(|(p, _)| !p.contains("references/ai-seo") && !p.contains("references/seo-audit")));
}

#[test]
fn t109_instagram_agent_nominato() {
    // Il seed e l'installatore nominano lo stesso plugin, allo stesso commit della base.
    let m = modules::module("marketing-seo").unwrap();
    let p = &m["per_project"][0];
    assert_eq!(p["plugin"], "instagram-agent");
    assert_eq!(p["install"], true);
    let (base_id, plugin, commit) = modules_plugin::FOREIGN_INSTALLABLE[0];
    assert_eq!((base_id, plugin), (p["base_id"].as_str().unwrap(), "instagram-agent"));
    assert!(modules_plugin::FOREIGN_PER_PROJECT.contains(&plugin));
    let base: Value = serde_json::from_str(plutonio_ecosystem::space::BASE).unwrap();
    let e = base["entries"].as_array().unwrap().iter().find(|e| e["id"] == base_id).unwrap();
    assert_eq!(e["source"]["commit"], commit);
    assert_eq!(e["rollout"], "1.6.2");
    assert_eq!(plutonio_core::consent::entry_gate(e, "1.6.2").map(|(c, _)| c), Some("module"), "mai con «Ripara»");
    // Nessun altro modulo installa plugin altrui.
    for o in modules::seed()["modules"].as_array().unwrap() {
        for x in o["per_project"].as_array().into_iter().flatten() {
            assert_eq!(x["install"] == true, x["plugin"] == "instagram-agent", "{x}");
        }
    }
}

#[test]
fn t109_spento_per_tutti_acceso_nel_progetto() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-109 con Claude Code vero non eseguita");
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
        list.as_array()?.iter().filter(|p| p["id"] == "instagram-agent@plutonio-local").map(|p| p["enabled"] == true).reduce(|a, b| a || b)
    };
    // Come dopo l'installazione dell'installatore: nel marketplace locale, acceso in ambito utente.
    let pl = t.path().join("plutonio-local");
    std::fs::create_dir_all(pl.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(pl.join("plugins/instagram-agent/.claude-plugin")).unwrap();
    std::fs::create_dir_all(pl.join("plugins/instagram-agent/skills/ig-plan")).unwrap();
    std::fs::write(pl.join(".claude-plugin/marketplace.json"), r#"{"name":"plutonio-local","owner":{"name":"Prova"},"plugins":[{"name":"instagram-agent","source":"./plugins/instagram-agent","description":"Prova"}]}"#).unwrap();
    std::fs::write(pl.join("plugins/instagram-agent/.claude-plugin/plugin.json"), r#"{"name":"instagram-agent","version":"1.0.0","description":"Prova"}"#).unwrap();
    std::fs::write(pl.join("plugins/instagram-agent/skills/ig-plan/SKILL.md"), "---\nname: ig-plan\ndescription: Prova.\n---\n\nTesto.\n").unwrap();
    sh(&["plugin", "marketplace", "add", pl.to_str().unwrap(), "--scope", "user"]);
    sh(&["plugin", "install", "instagram-agent@plutonio-local", "--scope", "user"]);

    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let env = Env { cli: Some(&cc), target: CliTarget { config_dir: Some(profile.clone()), cwd: None }, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    // Senza progetto si può solo spegnere.
    assert!(modules_plugin::set_foreign_enabled(app.store(), &env, "instagram-agent", true, None).is_err());
    modules_plugin::set_foreign_enabled(app.store(), &env, "instagram-agent", false, None).unwrap();
    assert_eq!(modules_plugin::foreign_installed(&env, "instagram-agent").unwrap(), Some(("plutonio-local".into(), false)), "spento per tutto Claude Code");
    app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Social', ?1, '2026-12-13T00:00:00Z')", [project.to_string_lossy()]).unwrap();
    modules_plugin::set_foreign_enabled(app.store(), &env, "instagram-agent", true, Some(&project)).unwrap();
    assert_eq!(enabled_in(&project), Some(true), "acceso nel progetto");
    assert_eq!(enabled_in(&outside), Some(false), "spento fuori");
}

#[test]
fn t110_avviso_doppioni() {
    let t = tempfile::tempdir().unwrap();
    let app = App::open(&t.path().join("dati")).unwrap();
    let s = modules::status(app.store(), None, &["marketing".into(), "small-business".into()]).unwrap();
    let mk = s["modules"].as_array().unwrap().iter().find(|m| m["id"] == "marketing-seo").unwrap();
    assert_eq!(mk["doubles_on"], serde_json::json!(["marketing"]));
    let s = modules::status(app.store(), None, &[]).unwrap();
    let mk = s["modules"].as_array().unwrap().iter().find(|m| m["id"] == "marketing-seo").unwrap();
    assert_eq!(mk["doubles_on"], serde_json::json!([]));
    assert!(mk["per_project"][0]["install"] == true);
}

/// Ops finto per `set_extra`: risponde allo stato e ai comandi di accensione, e ricorda le chiamate.
struct Ops2 {
    app: App,
    enabled_user: bool,
    calls: Vec<(String, Value)>,
}
impl plutonio_ecosystem::prepare::Ops for Ops2 {
    fn call(&mut self, command: &str, args: Value) -> Result<Value, plutonio_core::AppError> {
        self.calls.push((command.to_string(), args.clone()));
        Ok(match command {
            "install_module_foreign_status" => serde_json::json!({"installed": true, "marketplace": "plutonio-local", "enabled_user": self.enabled_user}),
            _ => serde_json::json!({"ok": true}),
        })
    }
    fn store(&self) -> &plutonio_core::Store {
        self.app.store()
    }
    fn store_mut(&mut self) -> &mut plutonio_core::Store {
        self.app.store_mut()
    }
}

/// Scostamento della 1.6.2 sul PC: Instagram Agent c'era già, acceso per tutto Claude Code. Accenderlo nel progetto
/// lo spegne in ambito utente; se era già spento non si tocca l'ambito utente.
#[test]
fn t109_gia_installato_acceso_si_spegne_per_tutti() {
    for enabled_user in [true, false] {
        let t = tempfile::tempdir().unwrap();
        let project = t.path().join("progetto");
        std::fs::create_dir_all(&project).unwrap();
        let app = App::open(&t.path().join("dati")).unwrap();
        app.store().conn().execute("INSERT INTO project (id, name, root_path, created_at) VALUES ('p1', 'Social', ?1, '2026-12-13T00:00:00Z')", [project.to_string_lossy()]).unwrap();
        let key = project.to_string_lossy().to_string();
        std::fs::write(app.store().data_dir().join(modules::STATE_FILE), serde_json::json!({"marketing-seo": {"projects": {key.clone(): true}}}).to_string()).unwrap();
        let mut ops = Ops2 { app, enabled_user, calls: vec![] };
        modules::set_extra(&mut ops, "marketing-seo", "plugin", "instagram-agent", true, "p1").unwrap();
        let toggles: Vec<&Value> = ops.calls.iter().filter(|(c, _)| c == "install_module_foreign_toggle").map(|(_, a)| a).collect();
        let user_off = toggles.iter().any(|a| a["enable"] == false && a.get("project_root").is_none());
        assert_eq!(user_off, enabled_user, "spento per tutti solo se era acceso: {toggles:?}");
        assert!(toggles.iter().any(|a| a["enable"] == true && a["project_root"] == key.as_str()), "acceso nel progetto");
        assert!(!ops.calls.iter().any(|(c, _)| c == "install_prepare"), "niente reinstallazione");
    }
}
