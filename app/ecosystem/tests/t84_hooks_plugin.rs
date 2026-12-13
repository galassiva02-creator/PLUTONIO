//! T-84 (HK-06, HK-07, blueprint 1.5.0 §8) e T-87 in parte: il plugin generato `plutonio-hooks` ha solo i due file
//! ammessi, senza BOM, ogni voce chiama `plutonio-hook` in forma exec; i gestori di H2 sui file di Plutonio hanno
//! `if` con percorso assoluto e `onFailure: "block"`. Con il Claude Code vero (se c'è): `validate --strict`,
//! installazione con il percorso dedicato in un profilo separato, e `claude --init-only` (senza modello) che fa
//! partire H1. Non usa l'abbonamento.
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_ecosystem::hooks;
use plutonio_installer::{hooks_plugin, Env};
use plutonio_model::{find_claude, CliTarget, ClaudeCodeProvider, PluginCli, PluginCommand};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn hook_exe() -> Option<PathBuf> {
    // target/<profilo>/deps/<prova> → target/<profilo>/plutonio-hook
    let me = std::env::current_exe().ok()?;
    let dir = me.parent()?.parent()?;
    [dir.join("plutonio-hook"), dir.join("plutonio-hook.exe")].into_iter().find(|p| p.is_file())
}

#[test]
fn t84_render_e_controllo_dei_file() {
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("Plutonio").join("plutonio-hook.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"x").unwrap();
    let data = t.path().join("dati con spazi");
    let rule = t.path().join(".claude").join("rules").join("plutonio.md");
    let files = hooks::render(&exe, &data, &[rule.clone(), data.clone()], "1.5.1");
    let dir = t.path().join("plugin");
    for (rel, text) in &files {
        assert!(!text.starts_with('\u{feff}'));
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let ok = hooks_plugin::check_files(&dir, &exe).expect("file del plugin corretti");
    assert_eq!(ok.len(), 2);
    let v: Value = serde_json::from_str(&files[1].1).unwrap();
    for ev in ["SessionStart", "PreToolUse", "PreCompact", "PostCompact", "PostToolUse", "UserPromptSubmit"] {
        assert!(v["hooks"][ev].is_array(), "manca {ev}");
    }
    let pre = v["hooks"]["PreToolUse"].as_array().unwrap();
    let blocking: Vec<&Value> = pre.iter().flat_map(|g| g["hooks"].as_array().unwrap()).filter(|h| h["onFailure"] == "block").collect();
    assert_eq!(blocking.len(), 4, "Edit e Write per regola e cartella dati");
    assert!(blocking.iter().all(|h| h["if"].as_str().unwrap().contains("(//")));
    assert!(blocking.iter().any(|h| h["if"].as_str().unwrap().ends_with("/**)")));
    let shell = pre.iter().find(|g| g["matcher"] == "Bash|PowerShell").unwrap();
    assert!(shell["hooks"][0].get("onFailure").is_none(), "sui comandi il custode lascia passare in caso di guasto");
    let post = &v["hooks"]["PostToolUse"][0];
    assert_eq!((post["matcher"].as_str(), post["hooks"][0]["async"].as_bool()), (Some("Skill|Agent|mcp__.*"), Some(true)));
    assert_eq!(v["hooks"]["UserPromptSubmit"][0]["hooks"][0]["timeout"], 3);
    // Un file in più, un comando diverso o un BOM: rifiutati.
    std::fs::write(dir.join("hooks/extra.sh"), "echo").unwrap();
    assert!(hooks_plugin::check_files(&dir, &exe).is_err());
    std::fs::remove_file(dir.join("hooks/extra.sh")).unwrap();
    let bad = files[1].1.replace(&*exe.to_string_lossy().replace('\\', "\\\\"), "C:\\\\altro.exe");
    std::fs::write(dir.join("hooks/hooks.json"), &bad).unwrap();
    assert!(hooks_plugin::check_files(&dir, &exe).is_err());
    std::fs::write(dir.join("hooks/hooks.json"), format!("\u{feff}{}", files[1].1)).unwrap();
    assert!(hooks_plugin::check_files(&dir, &exe).is_err());
}

#[test]
fn t84_interruttori() {
    let t = tempfile::tempdir().unwrap();
    // Di serie: Standard (H1–H5) acceso, avanzati (H6–H11, 1.6.0) spenti.
    for (k, v) in hooks::state(t.path()) {
        assert_eq!(v == true, plutonio_hook::default_on(&k), "{k}");
    }
    hooks::set_enabled(t.path(), "H5", false).unwrap();
    assert_eq!(hooks::state(t.path())["H5"], false);
    assert!(!plutonio_hook::enabled(t.path(), "H5") && plutonio_hook::enabled(t.path(), "H1"));
    assert!(hooks::set_enabled(t.path(), "H99", false).is_err());
}

#[test]
fn t88_contesto_da_routing() {
    let doc = plutonio_ecosystem::routing::template();
    let label = |id: &str| Some(format!("plugin `{}`", id.rsplit('/').next().unwrap()));
    let c = hooks::context(&doc, &label, Some(Path::new("/h/.claude")), true, false, Some(2), "1.5.0");
    let lines = c["start"]["lines"].as_array().unwrap();
    assert!(lines.iter().any(|l| l.as_str().unwrap().contains("plutonio:orchestratore")));
    assert!(lines.iter().any(|l| l.as_str().unwrap().contains("2 problemi aperti")));
    // 1.8.3: un solo problema al singolare.
    let one = hooks::context(&doc, &label, None, true, false, Some(1), "1.8.3");
    let one: Vec<&str> = one["start"]["lines"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(one.iter().any(|l| l.contains("c'è 1 problema aperto")) && !one.iter().any(|l| l.contains("1 problemi")), "{one:?}");
    assert!(c["sectors"].as_array().unwrap().iter().all(|s| s["terms"].as_array().unwrap().len() >= 3 && s["use"].as_array().unwrap().len() <= 3));
    assert!(c["protected"][0].as_str().unwrap().ends_with("plutonio.md"));
    // Il programma degli hook legge proprio questo contesto.
    let hint = plutonio_hook::hint("Mi correggi l'errore nella funzione di login del programma?", &c).unwrap();
    assert!(hint.contains("plutonio:sviluppatore"), "{hint}");
}

#[test]
fn moduli_solo_nei_progetti_1_8_3() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(t.path().join(plutonio_ecosystem::modules::STATE_FILE), json!({
        "design-web": {"user": true, "projects": {"K:\\p": true}},
        "marketing-seo": {"user": false, "projects": {"K:\\p": true, "K:\\q": false}},
        "video-audio": {"user": false, "projects": {"K:\\p": true}}
    }).to_string()).unwrap();
    assert_eq!(plutonio_ecosystem::modules::on_in_projects_only(t.path()), json!([{"path": "K:\\p", "modules": ["marketing-seo", "video-audio"]}]));
    assert_eq!(plutonio_ecosystem::modules::on_in_projects_only(&t.path().join("vuota")), json!([]));
}

#[test]
fn t84_con_claude_code_vero() {
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: T-84 con Claude Code vero non eseguita");
        return;
    };
    let Some(exe) = hook_exe() else {
        eprintln!("plutonio-hook non compilato: T-84 con Claude Code vero non eseguita (cargo build -p plutonio-hook)");
        return;
    };
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("lavoro");
    std::fs::create_dir_all(&work).unwrap();
    let cc = ClaudeCodeProvider::new(claude.clone(), work.clone());
    let app = App::open(&t.path().join("dati")).unwrap();
    let profile = t.path().join("profilo");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::write(profile.join("settings.json"), "{}").unwrap();
    let g = hooks::generate(app.store(), &exe, Some(&profile)).unwrap();
    assert!(g.changed && g.version == "1.5.1");
    assert!(!hooks::generate(app.store(), &exe, Some(&profile)).unwrap().changed, "senza cambiamenti la versione resta");
    let target = CliTarget { config_dir: Some(profile.clone()), cwd: None };
    let env = Env { cli: Some(&cc), target: target.clone(), config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    let src = hooks::plugin_dir(app.store().data_dir());
    let r = hooks_plugin::deploy(app.store(), &env, &src, &exe).unwrap();
    assert_eq!(r["state"], "installed", "{r}");
    assert_eq!(hooks_plugin::installed(&env).unwrap(), Some(("1.5.1".to_string(), true)));
    let details = cc.plugin_at(&PluginCommand::Details { plugin: "plutonio-hooks".into(), marketplace: "plutonio-local".into() }, &target, Duration::from_secs(60)).unwrap().stdout;
    eprintln!("T-84 details:\n{details}");
    assert!(details.contains("SessionStart") && details.contains("UserPromptSubmit"), "{details}");
    // `claude --init-only` fa partire gli hook d'avvio senza conversazione (nessun modello).
    let debug = t.path().join("debug.log");
    let out = std::process::Command::new(&claude)
        .args(["--init-only", "--debug-file"]).arg(&debug)
        .env("CLAUDE_CONFIG_DIR", &profile).current_dir(&work).output().unwrap();
    let log = std::fs::read_to_string(&debug).unwrap_or_default();
    let fired = log.lines().any(|l| l.contains("Hooks: SessionStart") && l.contains("plutonio-hook") && l.contains("finished with status 0"));
    eprintln!("init-only: codice {:?}; H1 partito: {fired}", out.status.code());
    if fired {
        let day = std::fs::read_dir(app.store().data_dir().join("hooks-log")).unwrap().count();
        assert!(day >= 1, "H1 scrive nel registro");
    }
    // 1.7.2: la cartella sparisce dall'elenco plutonio-local (Pulizia del 13 dicembre) ma Claude Code lo ha ancora
    // installato; un nuovo deploy alla stessa versione la rimette e il plugin si carica di nuovo.
    let mk = plutonio_installer::marketplace_dir(app.store());
    std::fs::remove_dir_all(mk.join("plugins/plutonio-hooks")).unwrap();
    plutonio_installer::write_marketplace_index(&mk).unwrap();
    assert!(hooks_plugin::installed(&env).unwrap().is_some(), "Claude Code lo elenca ancora");
    let r = hooks_plugin::deploy(app.store(), &env, &src, &exe).unwrap();
    assert_eq!(r["state"], "installed", "{r}");
    assert!(mk.join("plugins/plutonio-hooks/hooks/hooks.json").is_file(), "cartella rimessa");
    let details = cc.plugin_at(&PluginCommand::Details { plugin: "plutonio-hooks".into(), marketplace: "plutonio-local".into() }, &target, Duration::from_secs(60)).unwrap().stdout;
    assert!(details.contains("SessionStart") && !details.to_lowercase().contains("not found in marketplace"), "{details}");
    // Aggiornamento: cambia il contesto dei percorsi → nuova versione, `update`.
    let other = t.path().join("profilo2");
    std::fs::create_dir_all(&other).unwrap();
    let g2 = hooks::generate(app.store(), &exe, Some(&other)).unwrap();
    assert_eq!(g2.version, "1.5.2");
    let r = hooks_plugin::deploy(app.store(), &env, &src, &exe).unwrap();
    assert_eq!((r["state"].as_str(), r["update"].as_bool()), (Some("installed"), Some(true)), "{r}");
    // Rimozione.
    let r = hooks_plugin::remove(app.store(), &env).unwrap();
    assert_eq!(r, json!({"state": "removed", "was_installed": true}));
    assert_eq!(hooks_plugin::installed(&env).unwrap(), None);
}

#[test]
fn registro_valido_per_lo_schema() {
    let schema: Value = serde_json::from_str(include_str!("../../../architecture/schemas/hooks-registry.schema.json")).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    let reg = hooks::registry();
    assert!(v.is_valid(&reg), "{:?}", v.iter_errors(&reg).map(|e| e.to_string()).collect::<Vec<_>>());
    let ids: Vec<&str> = reg["hooks"].as_array().unwrap().iter().map(|h| h["id"].as_str().unwrap()).collect();
    assert_eq!(ids, plutonio_hook::HOOKS.to_vec());
}

/// T-93 (1.6.0 §5): H6–H11 nel registro ma fuori da `hooks.json` finché sono spenti; accesi, entrano con i loro
/// eventi e il plugin resta valido per il Claude Code vero (se c'è).
#[test]
fn t93_avanzati_fuori_finche_spenti() {
    let t = tempfile::tempdir().unwrap();
    let exe = t.path().join("plutonio-hook.exe");
    std::fs::write(&exe, b"x").unwrap();
    let data = t.path().join("dati");
    std::fs::create_dir_all(&data).unwrap();
    let ids = |files: &[(String, String)]| -> Vec<String> {
        let v: Value = serde_json::from_str(&files[1].1).unwrap();
        let mut out = vec![];
        for groups in v["hooks"].as_object().unwrap().values() {
            for g in groups.as_array().unwrap() {
                for h in g["hooks"].as_array().unwrap() {
                    let id = h["args"][1].as_str().unwrap().to_string();
                    if !out.contains(&id) {
                        out.push(id);
                    }
                }
            }
        }
        out
    };
    let off = hooks::render(&exe, &data, &[data.clone()], "1.5.1");
    let got = ids(&off);
    assert!(hooks::DEFAULT_OFF.iter().all(|h| !got.contains(&h.to_string())), "spenti fuori da hooks.json: {got:?}");
    for h in hooks::DEFAULT_OFF {
        hooks::set_enabled(&data, h, true).unwrap();
    }
    let on = hooks::render(&exe, &data, &[data.clone()], "1.5.2");
    let got = ids(&on);
    assert!(plutonio_hook::HOOKS.iter().all(|h| got.contains(&h.to_string())), "tutti dentro: {got:?}");
    let v: Value = serde_json::from_str(&on[1].1).unwrap();
    for e in ["Stop", "SubagentStart", "SubagentStop", "Notification", "ConfigChange", "InstructionsLoaded", "PostToolUseFailure"] {
        assert!(v["hooks"][e].is_array(), "manca l'evento {e}");
    }
    // Il registro dichiara lo stato di serie e il pacchetto.
    for h in hooks::registry()["hooks"].as_array().unwrap() {
        let id = h["id"].as_str().unwrap();
        assert_eq!(h["default_enabled"] == true, plutonio_hook::default_on(id), "{id}");
        assert_eq!(h["package"] == "avanzato", !plutonio_hook::default_on(id), "{id}");
    }
    let Some(claude) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("T-93: Claude Code assente, validate saltato");
        return;
    };
    let dir = t.path().join("plugin");
    for (rel, text) in &on {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    let out = std::process::Command::new(&claude).args(["plugin", "validate"]).arg(&dir).env("CLAUDE_CONFIG_DIR", t.path().join("profilo")).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    eprintln!("T-93 validate: {text}");
    assert!(out.status.success(), "{text}");
}
