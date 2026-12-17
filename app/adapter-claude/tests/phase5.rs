//! Tappa 5.1 del blueprint di Fase 5: rilevamento, inventario, piano, anteprima, controllo di salute.
//! Prove con un Claude Code finto e, se presente nel PATH, con Claude Code vero in un profilo separato.
use plutonio_adapter_claude::environment::{self, config_dir, read_json, read_managed, settings_equivalent, sha256_hex, Expected, FileState};
use plutonio_adapter_claude::plan::{build, plan_hash, Action, Part, Permission, PlanInput};
use plutonio_adapter_claude::MARKETPLACE;
use plutonio_model::{find_claude, ClaudeCodeProvider, CliOutput, CliTarget, ModelError, PluginCli, PluginCommand, Scope};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn validator(name: &str) -> jsonschema::Validator {
    let path = format!("{}/../../architecture/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"));
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    jsonschema::options().should_validate_formats(true).build(&schema).unwrap()
}

fn check(name: &str, v: &Value) {
    let errors: Vec<String> = validator(name).iter_errors(v).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{name}: {errors:?}\n{v:#}");
}

const ULID1: &str = "01JG0000000000000000000001";

fn input(action: Action) -> PlanInput {
    PlanInput {
        id: ULID1.into(),
        action,
        target_kind: "generated_package",
        version_id: "01JG0000000000000000000002".into(),
        package_id: Some("01JG0000000000000000000003".into()),
        plugin_name: "plutonio-riassunto".into(),
        plugin_version: "0.1.0".into(),
        previous_version: None,
        what_it_does: "Riassume una riunione.".into(),
        scope: Scope::User,
        project_id: None,
        project_name: None,
        runtime_version: "2.1.332".into(),
        config_dir_source: "default",
        marketplace_path: "/dati/claude-marketplace".into(),
        user_settings: Some(json!({"theme": "dark"})),
        local_settings: None,
        marketplace_known: false,
        remove_marketplace: false,
        installed_enabled: None,
        files: vec![
            ("plugins/plutonio-riassunto/.claude-plugin/plugin.json".into(), sha256_hex(b"a")),
            ("plugins/plutonio-riassunto/skills/riassunto/SKILL.md".into(), sha256_hex(b"b")),
        ],
        parts: vec![Part { kind: "skill".into(), name: "riassunto".into(), description: "Riassume".into() }],
        permissions: vec![Permission { action: "read".into(), scope: "file indicati".into(), reason: "legge gli appunti".into() }],
        previous_permissions: None,
        license_unknown: true,
        user_limits: vec!["Solo per progetti personali".into()],
        manually_changed: vec![],
        profile_confirm: false,
        standing_consent: false,
        created_at: "2026-12-07T17:00:00Z".into(),
        expires_at: "2026-12-07T17:15:00Z".into(),
    }
}

/// P5-02: piano e anteprima conformi agli schemi, cambi attesi nelle impostazioni,
/// stessa impronta a parità di dati, impronta diversa se cambia qualcosa.
#[test]
fn p5_02_plan_and_preview() {
    let (plan, preview) = build(&input(Action::Install)).unwrap();
    check("install-plan", &plan);
    check("install-preview", &preview);
    let kinds: Vec<&str> = plan["operations"].as_array().unwrap().iter().map(|o| o["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["write_marketplace_files", "update_marketplace_index", "marketplace_add", "plugin_install"]);
    assert_eq!(plan["required_approvals"], json!(["first_install"]));
    let keys: Vec<&str> = plan["settings_changes"].as_array().unwrap().iter().map(|c| c["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["extraKnownMarketplaces.plutonio-local", "enabledPlugins.plutonio-riassunto@plutonio-local"]);
    assert_eq!(preview["confirmation"]["needed"], true);
    assert!(preview["warnings"].to_string().contains("Licenza sconosciuta"));
    assert!(preview["warnings"].to_string().contains("Solo per progetti personali"));

    // Stessa impronta con un altro identificativo e altri orari.
    let mut again = input(Action::Install);
    again.id = "01JG0000000000000000000009".into();
    again.created_at = "2026-12-07T18:00:00Z".into();
    again.expires_at = "2026-12-07T18:15:00Z".into();
    assert_eq!(build(&again).unwrap().0["plan_hash"], plan["plan_hash"]);
    assert_eq!(plan_hash(&plan), plan["plan_hash"].as_str().unwrap());
    // Impronta diversa se cambia un file, l'ambito o lo stato delle impostazioni.
    let mut other = input(Action::Install);
    other.files[1].1 = sha256_hex(b"c");
    assert_ne!(build(&other).unwrap().0["plan_hash"], plan["plan_hash"]);
    let mut other = input(Action::Install);
    other.marketplace_known = true;
    let (p2, v2) = build(&other).unwrap();
    assert_ne!(p2["plan_hash"], plan["plan_hash"]);
    assert_eq!(p2["required_approvals"], json!([]), "marketplace già noto: niente conferma della prima installazione");
    assert_eq!(v2["confirmation"]["needed"], false);
    check("install-plan", &p2);
}

/// Ambito local, rimozione, aggiornamento con permesso nuovo, disattivazione: schemi e conferme.
#[test]
fn p5_02_other_actions() {
    let mut local = input(Action::Install);
    local.scope = Scope::Local;
    local.project_id = Some("01JG0000000000000000000005".into());
    local.project_name = Some("Sito".into());
    local.marketplace_known = true;
    let (plan, preview) = build(&local).unwrap();
    check("install-plan", &plan);
    check("install-preview", &preview);
    assert_eq!(plan["settings_changes"][0]["file"], "project_local_settings");
    assert!(plan["operations"][2]["args"].to_string().contains("\"local\""));
    assert!(preview["where"].as_str().unwrap().contains("Sito"));

    let mut no_project = input(Action::Install);
    no_project.scope = Scope::Local;
    assert_eq!(build(&no_project).unwrap_err().code, "PATH_NOT_AUTHORIZED");

    let mut rem = input(Action::Remove);
    rem.installed_enabled = Some(true);
    rem.marketplace_known = true;
    rem.user_settings = Some(json!({"enabledPlugins": {"plutonio-riassunto@plutonio-local": true}}));
    let (plan, preview) = build(&rem).unwrap();
    check("install-plan", &plan);
    check("install-preview", &preview);
    assert_eq!(plan["required_approvals"], json!(["remove"]));
    assert_eq!(plan["settings_changes"][0]["after"], Value::Null);

    let mut upd = input(Action::Update);
    upd.installed_enabled = Some(true);
    upd.marketplace_known = true;
    upd.plugin_version = "0.2.0".into();
    upd.previous_version = Some("0.1.0".into());
    upd.previous_permissions = Some(upd.permissions.clone());
    upd.permissions.push(Permission { action: "network".into(), scope: "api.example.com".into(), reason: "dichiarato in plugin.json".into() });
    let (plan, preview) = build(&upd).unwrap();
    check("install-plan", &plan);
    assert_eq!(plan["required_approvals"], json!(["new_permission"]), "T-12");
    assert!(preview["permissions"].to_string().contains("NUOVO: api.example.com"));

    let mut dis = input(Action::Disable);
    dis.installed_enabled = Some(true);
    dis.marketplace_known = true;
    let (plan, _) = build(&dis).unwrap();
    check("install-plan", &plan);
    assert_eq!(plan["settings_changes"][0]["after"], false);
    assert_eq!(plan["operations"][0]["compensate"], "plugin_enable");

    // T-11 nel piano: un file cambiato a mano chiede conferma.
    let mut manual = rem.clone();
    manual.manually_changed = vec!["plugins/plutonio-riassunto/skills/riassunto/SKILL.md".into()];
    let (plan, _) = build(&manual).unwrap();
    assert_eq!(plan["required_approvals"], json!(["remove", "manual_change"]));

    // Errori: già installato, non installato, percorsi che escono, nome non ammesso.
    let mut twice = input(Action::Install);
    twice.installed_enabled = Some(true);
    assert!(build(&twice).is_err());
    assert!(build(&input(Action::Remove)).is_err());
    for bad in ["../x", "/abs", "C:/x", "a\\b", "a//b"] {
        let mut b = input(Action::Install);
        b.files[0].0 = bad.into();
        assert_eq!(build(&b).unwrap_err().code, "PATH_NOT_AUTHORIZED", "{bad}");
    }
    let mut b = input(Action::Install);
    b.plugin_name = "Plutonio X".into();
    assert!(build(&b).is_err());
}

/// Cartella di configurazione: `CLAUDE_CONFIG_DIR` se impostata, altrimenti `~/.claude`.
#[test]
fn config_dir_rule() {
    let home = Path::new("/home/v");
    assert_eq!(config_dir(None, Some(home)).unwrap().path, home.join(".claude"));
    assert_eq!(config_dir(Some(OsStr::new("")), Some(home)).unwrap().source, "default");
    let c = config_dir(Some(OsStr::new("/altro")), Some(home)).unwrap();
    assert_eq!((c.path, c.source), (PathBuf::from("/altro"), "env"));
    assert!(config_dir(None, None).is_none());
}

/// Confronto sul contenuto: formattazione, ordine e oggetti vuoti lasciati da Claude Code non contano.
#[test]
fn settings_equivalence() {
    let before = json!({"theme": "dark", "permissions": {"allow": ["Read"]}});
    let after = json!({"permissions": {"allow": ["Read"]}, "enabledPlugins": {}, "extraKnownMarketplaces": {}, "theme": "dark"});
    assert!(settings_equivalent(Some(&before), Some(&after)));
    assert!(settings_equivalent(None, Some(&json!({"enabledPlugins": {}}))));
    assert!(!settings_equivalent(Some(&before), Some(&json!({"theme": "dark", "permissions": {"allow": ["Read"]}, "enabledPlugins": {"x@y": true}}))));
    assert!(!settings_equivalent(Some(&before), Some(&json!({"theme": "light", "permissions": {"allow": ["Read"]}}))));

    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read_json(&dir.path().join("no.json")), FileState::Absent);
    std::fs::write(dir.path().join("bad.json"), "{non json").unwrap();
    assert!(matches!(read_json(&dir.path().join("bad.json")), FileState::Unreadable { .. }));
    std::fs::write(dir.path().join("bom.json"), "\u{feff}{\"a\":1}").unwrap();
    assert_eq!(read_json(&dir.path().join("bom.json")).value(), Some(&json!({"a": 1})));
}

/// P5-12 (parte): impostazioni gestite dall'organizzazione che bloccano il marketplace di Plutonio.
#[test]
fn p5_12_managed_settings() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read_managed(dir.path()).blocks(None), None, "nessun file, nessun blocco");
    std::fs::write(dir.path().join("managed-settings.json"), r#"{"strictKnownMarketplaces":[{"source":"github","repo":"acme/plugins"}]}"#).unwrap();
    assert!(read_managed(dir.path()).blocks(None).unwrap().contains("strictKnownMarketplaces"));
    std::fs::write(dir.path().join("managed-settings.json"), r#"{"strictKnownMarketplaces":[{"source":"directory","path":"/x"}]}"#).unwrap();
    assert_eq!(read_managed(dir.path()).blocks(None), None);
    std::fs::create_dir(dir.path().join("managed-settings.d")).unwrap();
    std::fs::write(dir.path().join("managed-settings.d/10.json"), r#"{"enabledPlugins":{"plutonio-x@plutonio-local":false}}"#).unwrap();
    let m = read_managed(dir.path());
    assert_eq!(m.files.len(), 2);
    assert!(m.blocks(Some("plutonio-x@plutonio-local")).is_some());
    assert!(m.blocks(Some("plutonio-y@plutonio-local")).is_none());
    std::fs::write(dir.path().join("managed-settings.d/20.json"), "{rotto").unwrap();
    assert!(read_managed(dir.path()).blocks(None).is_some(), "file illeggibile: ci si ferma");
}

/// Claude Code finto per il profilo vero: annota comandi e destinazione.
struct Fake {
    version: Option<String>,
    list: String,
    details: String,
    calls: RefCell<Vec<(PluginCommand, CliTarget)>>,
}

impl PluginCli for Fake {
    fn version(&self) -> Option<String> {
        self.version.clone()
    }
    fn plugin(&self, cmd: &PluginCommand, dir: &Path, t: Duration) -> Result<CliOutput, ModelError> {
        self.plugin_at(cmd, &CliTarget { config_dir: Some(dir.into()), cwd: None }, t)
    }
    fn plugin_at(&self, cmd: &PluginCommand, target: &CliTarget, _: Duration) -> Result<CliOutput, ModelError> {
        self.calls.borrow_mut().push((cmd.clone(), target.clone()));
        let stdout = match cmd {
            PluginCommand::List => self.list.clone(),
            PluginCommand::Details { .. } => self.details.clone(),
            _ => String::new(),
        };
        Ok(CliOutput { code: Some(0), stdout, stderr: String::new(), timed_out: false, duration_ms: 1 })
    }
}

fn fake(version: Option<&str>, list: &str) -> Fake {
    Fake { version: version.map(str::to_string), list: list.into(), details: "Skills (1)  riassunto\nAgents (0)".into(), calls: RefCell::new(vec![]) }
}

/// P5-12 e P5-13: senza Claude Code «non verificato»; impostazioni lette ma solo le chiavi dei plugin
/// escono dall'ispezione (un token finto nelle impostazioni non compare).
#[test]
fn p5_12_p5_13_inspect_environment() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = environment::ConfigDir { path: dir.path().to_path_buf(), source: "default" };
    let token = "ghp_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    std::fs::write(dir.path().join("settings.json"), json!({"env": {"GITHUB_TOKEN": token}, "enabledPlugins": {"altro@mk": true}}).to_string()).unwrap();
    let none = environment::inspect_environment(None, Some(&cfg), &Default::default());
    assert_eq!(none["status"], "not_verified");
    check("adapter-result", &none);
    let cli = fake(Some("2.1.332"), "[]");
    let r = environment::inspect_environment(Some(&cli), Some(&cfg), &Default::default());
    check("adapter-result", &r);
    assert_eq!(r["status"], "ok", "{r:#}");
    assert_eq!(r["data"]["user_settings"]["plugin_keys"], json!({"enabledPlugins": {"altro@mk": true}}));
    assert!(!r.to_string().contains(token), "T-14");
    assert!(cli.calls.borrow().is_empty(), "l'ispezione non avvia comandi oltre alla versione");

    std::fs::write(dir.path().join("settings.json"), "{rotto").unwrap();
    let r = environment::inspect_environment(Some(&cli), Some(&cfg), &Default::default());
    assert_eq!(r["status"], "failed");
    check("adapter-result", &r);

    let mdir = tempfile::tempdir().unwrap();
    std::fs::write(mdir.path().join("managed-settings.json"), r#"{"blockedMarketplaces":[{"source":"directory"}]}"#).unwrap();
    std::fs::write(dir.path().join("settings.json"), "{}").unwrap();
    let r = environment::inspect_environment(Some(&cli), Some(&cfg), &read_managed(mdir.path()));
    assert_eq!(r["errors"][0]["code"], "BLOCKED_BY_MANAGED_POLICY");
    check("adapter-result", &r);
}

/// Inventario: plugin di Plutonio riconosciuti, gli altri con provenienza `unknown`; skill sciolte.
#[test]
fn list_installed_marks_provenance() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("skills/mia")).unwrap();
    std::fs::write(dir.path().join("skills/mia/SKILL.md"), "---\nname: mia\n---\n").unwrap();
    let cfg = environment::ConfigDir { path: dir.path().to_path_buf(), source: "default" };
    let list = r#"[{"id":"plutonio-riassunto@plutonio-local","version":"0.1.0","scope":"user","enabled":true},
                  {"id":"altro@mk","version":"1.0.0","scope":"local","enabled":false,"projectPath":"/p"}]"#;
    let cli = fake(Some("2.1.332"), list);
    let r = environment::list_installed(Some(&cli), &CliTarget::default(), Some(&cfg), &[], Duration::from_secs(5));
    check("adapter-result", &r);
    assert_eq!(r["data"]["plugins"][0]["provenance"], "plutonio");
    assert_eq!(r["data"]["plugins"][1]["provenance"], "unknown");
    assert_eq!(r["data"]["loose_skills"][0]["name"], "mia");
    assert_eq!(cli.calls.borrow()[0].1, CliTarget::default(), "profilo vero: nessun CLAUDE_CONFIG_DIR imposto da Plutonio");
}

/// Controllo di salute: versione, stato, componenti, impronte del marketplace (T-11 lo rileva).
#[test]
fn health_check_checks() {
    let dir = tempfile::tempdir().unwrap();
    let plugin_dir = dir.path().join("plugins/plutonio-riassunto");
    std::fs::create_dir_all(plugin_dir.join("skills/riassunto")).unwrap();
    std::fs::write(plugin_dir.join("skills/riassunto/SKILL.md"), "testo").unwrap();
    let files = vec![("skills/riassunto/SKILL.md".to_string(), sha256_hex(b"testo"))];
    let comps = vec!["riassunto".to_string()];
    let want = Expected { plugin: "plutonio-riassunto", version: "0.1.0", scope: Scope::User, project_dir: None, enabled: true, components: &comps, plugin_dir: &plugin_dir, files: &files };
    let cli = fake(Some("2.1.332"), r#"[{"id":"plutonio-riassunto@plutonio-local","version":"0.1.0","scope":"user","enabled":true}]"#);
    let r = environment::health_check(Some(&cli), &CliTarget::default(), &want, Duration::from_secs(5));
    check("adapter-result", &r);
    assert_eq!(r["status"], "ok", "{r:#}");

    std::fs::write(plugin_dir.join("skills/riassunto/SKILL.md"), "cambiato a mano").unwrap();
    let r = environment::health_check(Some(&cli), &CliTarget::default(), &want, Duration::from_secs(5));
    assert_eq!(r["status"], "failed");
    assert!(r["data"]["checks"].to_string().contains("modificato"));
    check("adapter-result", &r);

    std::fs::write(plugin_dir.join("skills/riassunto/SKILL.md"), "testo").unwrap();
    let old = fake(Some("2.1.332"), r#"[{"id":"plutonio-riassunto@plutonio-local","version":"0.0.9","scope":"user","enabled":false}]"#);
    let r = environment::health_check(Some(&old), &CliTarget::default(), &want, Duration::from_secs(5));
    assert_eq!(r["status"], "failed");
    let failed: Vec<&str> = r["data"]["checks"].as_array().unwrap().iter().filter(|c| c["ok"] == false).map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(failed, ["version", "enabled_state"]);

    let r = environment::health_check(None, &CliTarget::default(), &want, Duration::from_secs(5));
    assert_eq!(r["status"], "not_verified");
}

/// Elenco chiuso ampliato (blueprint §2): argomenti fissi con `--json`, ambiti solo user/local.
#[test]
fn closed_command_list_phase5() {
    let args = |c: PluginCommand| c.args().map(|a| a.into_iter().map(|s| s.into_string().unwrap()).collect::<Vec<_>>());
    let p = || ("plutonio-x".to_string(), MARKETPLACE.to_string());
    let (pl, mk) = p();
    assert_eq!(args(PluginCommand::InstallScoped { plugin: pl.clone(), marketplace: mk.clone(), scope: Scope::Local }).unwrap(),
        ["plugin", "install", "plutonio-x@plutonio-local", "--scope", "local", "--json"]);
    assert_eq!(args(PluginCommand::Uninstall { plugin: pl.clone(), marketplace: mk.clone(), scope: Scope::User }).unwrap(),
        ["plugin", "uninstall", "plutonio-x@plutonio-local", "--scope", "user", "--json"]);
    assert_eq!(args(PluginCommand::Enable { plugin: pl.clone(), marketplace: mk.clone(), scope: Scope::User }).unwrap()[1], "enable");
    assert_eq!(args(PluginCommand::Disable { plugin: pl.clone(), marketplace: mk.clone(), scope: Scope::User }).unwrap()[1], "disable");
    assert_eq!(args(PluginCommand::Update { plugin: pl.clone(), marketplace: mk.clone(), scope: Scope::User }).unwrap()[1], "update");
    assert_eq!(args(PluginCommand::Details { plugin: pl.clone(), marketplace: mk.clone() }).unwrap(), ["plugin", "details", "plutonio-x@plutonio-local"]);
    assert_eq!(args(PluginCommand::MarketplaceAddUser("/m".into())).unwrap(), ["plugin", "marketplace", "add", "/m", "--scope", "user", "--json"]);
    assert_eq!(args(PluginCommand::MarketplaceRemove(mk.clone())).unwrap(), ["plugin", "marketplace", "remove", "plutonio-local", "--scope", "user", "--json"]);
    assert_eq!(args(PluginCommand::MarketplaceList).unwrap(), ["plugin", "marketplace", "list", "--json"]);
    for bad in ["x --scope project", "a@b", "-x", ""] {
        assert!(args(PluginCommand::Uninstall { plugin: bad.into(), marketplace: mk.clone(), scope: Scope::User }).is_err(), "{bad}");
        assert!(args(PluginCommand::MarketplaceRemove(bad.into())).is_err(), "{bad}");
    }
    // 1.8.7 (D-69): per togliere valgono anche nomi messi da altri programmi (maiuscole, `_`, `.`); per installare o
    // accendere no.
    assert!(args(PluginCommand::Uninstall { plugin: "Old_Plugin.v2".into(), marketplace: "Vecchio".into(), scope: Scope::User }).is_ok());
    assert!(args(PluginCommand::MarketplaceRemove("Vecchio_Elenco".into())).is_ok());
    assert!(args(PluginCommand::InstallScoped { plugin: "X".into(), marketplace: mk.clone(), scope: Scope::User }).is_err());
    assert!(args(PluginCommand::Enable { plugin: "X".into(), marketplace: mk.clone(), scope: Scope::User }).is_err());
}

/// Con Claude Code vero (se nel PATH), in un profilo separato: marketplace locale, installazione
/// in ambito `local` lanciata dalla cartella del progetto, inventario e controllo di salute.
/// Nessuna chiamata al modello.
#[test]
fn real_claude_code_inventory_and_health() {
    let Some(exe) = find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("Claude Code non nel PATH: prova saltata (dichiarato)");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let cli = ClaudeCodeProvider::new(exe, dir.path().join("work"));
    let profile = dir.path().join("profile");
    let project = dir.path().join("progetto");
    let market = dir.path().join("market");
    let plugin_dir = market.join("plugins/plutonio-salute");
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(market.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(plugin_dir.join(".claude-plugin")).unwrap();
    std::fs::create_dir_all(plugin_dir.join("skills/controllo")).unwrap();
    std::fs::write(market.join(".claude-plugin/marketplace.json"), json!({"name": MARKETPLACE, "description": "prova", "owner": {"name": "Plutonio"},
        "plugins": [{"name": "plutonio-salute", "source": "./plugins/plutonio-salute", "description": "prova"}]}).to_string()).unwrap();
    std::fs::write(plugin_dir.join(".claude-plugin/plugin.json"), r#"{"name":"plutonio-salute","version":"0.1.0","description":"prova","author":{"name":"Plutonio"}}"#).unwrap();
    let skill = "---\nname: controllo\ndescription: \"Skill di prova\"\n---\nRispondi ok.\n";
    std::fs::write(plugin_dir.join("skills/controllo/SKILL.md"), skill).unwrap();

    let at_profile = CliTarget { config_dir: Some(profile.clone()), cwd: None };
    let at_project = CliTarget { config_dir: Some(profile.clone()), cwd: Some(project.clone()) };
    let t = Duration::from_secs(60);
    let out = cli.plugin_at(&PluginCommand::MarketplaceAddUser(market.clone()), &at_profile, t).unwrap();
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = cli.plugin_at(&PluginCommand::InstallScoped { plugin: "plutonio-salute".into(), marketplace: MARKETPLACE.into(), scope: Scope::Local }, &at_project, t).unwrap();
    assert_eq!(out.code, Some(0), "{} {}", out.stdout, out.stderr);
    let line: Value = serde_json::from_str(out.stdout.trim().lines().last().unwrap()).unwrap();
    assert_eq!((line["outcome"].as_str(), line["scope"].as_str()), (Some("ok"), Some("local")));
    assert!(project.join(".claude/settings.local.json").is_file());
    assert!(!project.join(".claude/settings.json").exists(), "l'ambito local non tocca il file condiviso");

    let cfg = environment::ConfigDir { path: profile.clone(), source: "env" };
    let inv = environment::list_installed(Some(&cli), &at_profile, Some(&cfg), std::slice::from_ref(&project), t);
    check("adapter-result", &inv);
    assert_eq!(inv["data"]["plugins"][0]["provenance"], "plutonio");

    let files = vec![("skills/controllo/SKILL.md".to_string(), sha256_hex(skill.as_bytes()))];
    let comps = vec!["controllo".to_string()];
    let project_real = project.canonicalize().unwrap();
    let want = Expected { plugin: "plutonio-salute", version: "0.1.0", scope: Scope::Local, project_dir: Some(&project_real), enabled: true, components: &comps, plugin_dir: &plugin_dir, files: &files };
    let r = environment::health_check(Some(&cli), &at_project, &want, t);
    check("adapter-result", &r);
    assert_eq!(r["status"], "ok", "{r:#}");

    let env = environment::inspect_environment(Some(&cli), Some(&cfg), &Default::default());
    check("adapter-result", &env);
    assert!(env["data"]["user_settings"]["plugin_keys"]["extraKnownMarketplaces"][MARKETPLACE].is_object());
}

/// Su Windows Claude Code riporta la cartella del progetto come `C:\…`, mentre `canonicalize` dà
/// `\\?\C:\…`: il controllo di salute deve riconoscerle come la stessa cartella (difetto visto sul PC,
/// prova `real_claude_code_inventory_and_health`, 7 dicembre 2026).
#[test]
fn same_dir_accepts_different_spellings() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().canonicalize().unwrap();
    assert!(environment::same_dir(dir.path(), &real));
    assert!(environment::same_dir(&real.join("."), dir.path()));
    assert!(!environment::same_dir(dir.path(), &dir.path().join("altra")));
}
