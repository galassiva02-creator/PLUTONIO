//! Prove della tappa 5.2 (blueprint della Fase 5, §9): P5-01, P5-03, P5-04, P5-05, P5-06, P5-10.
//! Le prove con il Claude Code finto simulano le scritture di Claude Code nelle impostazioni;
//! quelle con `claude` nel PATH usano Claude Code vero, solo in un profilo separato (`CLAUDE_CONFIG_DIR`
//! temporaneo): i comandi `claude plugin` non chiamano il modello e non usano l'abbonamento.
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_installer::{approve, execute, get, prepare_install, Env};
use plutonio_model::{find_claude, ClaudeCodeProvider, CliOutput, CliTarget, ModelError, PluginCli, PluginCommand, Scope};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const INSTALLATION: &str = include_str!("../../../architecture/schemas/installation.schema.json");
const PLAN: &str = include_str!("../../../architecture/schemas/install-plan.schema.json");
const PREVIEW: &str = include_str!("../../../architecture/schemas/install-preview.schema.json");

fn check(schema: &str, v: &Value) {
    let s: Value = serde_json::from_str(schema).unwrap();
    let val = jsonschema::draft202012::new(&s).unwrap();
    let errs: Vec<String> = val.iter_errors(v).map(|e| format!("{e} @ {}", e.instance_path())).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v:#}");
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
}

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args })).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn wait(app: &mut App, status_cmd: &str, key: &str, id: &str) {
    let start = Instant::now();
    loop {
        let s = call(app, status_cmd, json!({ key: id }));
        if s["status"] != "running" {
            assert_eq!(s["status"], "completed", "{s}");
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(10));
    }
}

const PLUGIN: &str = "plutonio-riassunto";

fn plugin_files(name: &str, skill_body: &str) -> Vec<(String, String)> {
    vec![
        (".claude-plugin/plugin.json".into(), format!("{{\n  \"name\": \"{name}\",\n  \"version\": \"0.1.0\",\n  \"description\": \"Riassume un testo in cinque punti\",\n  \"author\": {{ \"name\": \"Valerio\" }}\n}}\n")),
        ("skills/riassunto/SKILL.md".into(), format!("---\nname: riassunto\ndescription: Riassume un testo in cinque punti chiari\n---\n{skill_body}\n")),
        ("README.md".into(), "# Riassunto\n\nPlugin creato con Plutonio.\n".into()),
    ]
}

fn sha(bytes: &[u8]) -> String {
    plutonio_adapter_claude::environment::sha256_hex(bytes).trim_start_matches("sha256:").to_string()
}

struct World {
    _dirs: Vec<tempfile::TempDir>,
    app: App,
    package_id: String,
    version_id: String,
    profile: PathBuf,
    project: PathBuf,
    project_id: String,
}

/// Catalogo con un pacchetto generato pronto: la cartella del plugin nei dati di Plutonio,
/// la sua versione importata e verificata, e (se `approved`) approvata dall'utente.
fn world(approved: bool, skill_body: &str) -> World {
    let (data, src, profile, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let files = plugin_files(PLUGIN, skill_body);
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    write(src.path(), &refs);
    let mut app = App::open(data.path()).unwrap();
    let p = call(&mut app, "import_preview", json!({"source": {"kind": "local_dir", "path": src.path().to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(&mut app, "import_start", json!({"job_id": job}));
    wait(&mut app, "import_status", "job_id", &job);
    let run = call(&mut app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(&mut app, "audit_status", "run_id", run["id"].as_str().unwrap());
    let r = call(&mut app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == PLUGIN && i["component_type"] == "plugin").unwrap_or_else(|| panic!("{r:#}")).clone();
    let version_id = call(&mut app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string();
    if approved {
        let p = call(&mut app, "component_decide_preview", json!({"version_id": version_id}));
        call(&mut app, "component_decide", json!({"version_id": version_id, "plan_hash": p["plan_hash"], "decision": "approved"}));
    }
    // Pacchetto generato (Fase 4) costruito a mano: cartella in staging e riga in generated_package.
    let package_id = ulid::Ulid::generate().to_string();
    let staging = format!("builder/packages/{package_id}/{PLUGIN}");
    write(&data.path().join(&staging), &refs);
    let files_json: Vec<Value> = files.iter().map(|(p, c)| json!({"path": p, "sha256": sha(c.as_bytes()), "provenance": "generated"})).collect();
    let conn = app.store().conn();
    conn.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
    conn.execute(
        "INSERT INTO generated_package (id, plan_id, plugin_name, plugin_version, staging_path, file_set_json, files_json, content_hash, verify_status, verify_json, version_id, created_at)
         VALUES (?1, 'piano-di-prova', ?2, '0.1.0', ?3, '{}', ?4, 'sha256:00', 'ready', '{}', ?5, '2026-12-07T00:00:00Z')",
        rusqlite::params![package_id, PLUGIN, staging, Value::from(files_json).to_string(), version_id],
    )
    .unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    let pr = call(&mut app, "project_create", json!({"name": "Progetto di prova", "root_path": project.path().to_string_lossy()}));
    let project_id = pr["id"].as_str().unwrap().to_string();
    World { profile: profile.path().to_path_buf(), project: project.path().to_path_buf(), _dirs: vec![data, src, profile, project], app, package_id, version_id, project_id }
}

// ---------- Claude Code finto: tiene lo stato e scrive le impostazioni come fa quello vero ----------

#[derive(Default)]
struct State {
    known: bool,
    /// (ambito, cartella del progetto) → attivo
    installed: BTreeMap<(String, String), bool>,
}

struct Fake {
    profile: PathBuf,
    state: RefCell<State>,
    calls: RefCell<Vec<String>>,
    /// Comando che risponde con un errore (dopo aver comunque cambiato le impostazioni, se `partial`).
    fail_cmd: Option<&'static str>,
    partial: bool,
    /// Quando arriva il comando indicato, «qualcun altro» cambia le impostazioni dell'utente.
    meddle_on: Option<&'static str>,
}

fn fake(profile: &Path) -> Fake {
    Fake { profile: profile.into(), state: RefCell::default(), calls: RefCell::default(), fail_cmd: None, partial: false, meddle_on: None }
}

fn edit_json(path: &Path, f: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut v: Value = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
    f(v.as_object_mut().unwrap());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Claude Code riformatta il file: qui con due spazi e chiavi nell'ordine in cui arrivano.
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

const ID: &str = "plutonio-riassunto@plutonio-local";

impl Fake {
    fn settings_for(&self, scope: Scope, cwd: Option<&Path>) -> PathBuf {
        match scope {
            Scope::User => self.profile.join("settings.json"),
            Scope::Local => cwd.unwrap().join(".claude/settings.local.json"),
        }
    }
    fn reply(&self, name: &str, ok: bool, code: &str) -> CliOutput {
        let line = if ok {
            json!({"command": name, "outcome": "ok"})
        } else {
            json!({"command": name, "outcome": "failed", "failureCode": code, "message": "errore"})
        };
        CliOutput { code: Some(if ok { 0 } else { 1 }), stdout: format!("{line}\n"), stderr: String::new(), timed_out: false, duration_ms: 1 }
    }
}

impl PluginCli for Fake {
    fn version(&self) -> Option<String> {
        Some("2.1.337".into())
    }
    fn plugin(&self, cmd: &PluginCommand, dir: &Path, t: Duration) -> Result<CliOutput, ModelError> {
        self.plugin_at(cmd, &CliTarget { config_dir: Some(dir.into()), cwd: None }, t)
    }
    fn plugin_at(&self, cmd: &PluginCommand, target: &CliTarget, _: Duration) -> Result<CliOutput, ModelError> {
        let ok = |s: &str| self.reply(s, true, "");
        // Profilo separato usato per validate e trial: sempre riuscito.
        if target.config_dir.as_deref() != Some(self.profile.as_path()) {
            return Ok(match cmd {
                PluginCommand::List => CliOutput { code: Some(0), stdout: format!(r#"[{{"id":"{ID}","version":"0.1.0","scope":"user","enabled":true}}]"#), stderr: String::new(), timed_out: false, duration_ms: 1 },
                _ => CliOutput { code: Some(0), stdout: "✔ Validation passed\n".into(), stderr: String::new(), timed_out: false, duration_ms: 1 },
            });
        }
        let name = match cmd {
            PluginCommand::MarketplaceList => "marketplace-list",
            PluginCommand::MarketplaceAddUser(_) => "marketplace-add",
            PluginCommand::MarketplaceRemove(_) => "marketplace-remove",
            PluginCommand::InstallScoped { .. } => "install",
            PluginCommand::Uninstall { .. } => "uninstall",
            PluginCommand::List => "list",
            PluginCommand::Details { .. } => "details",
            _ => "other",
        };
        self.calls.borrow_mut().push(name.into());
        if self.meddle_on == Some(name) {
            edit_json(&self.profile.join("settings.json"), |m| {
                m.insert("theme".into(), json!("dark"));
            });
        }
        let failing = self.fail_cmd == Some(name);
        if failing && !self.partial {
            return Ok(self.reply(name, false, "simulated"));
        }
        let mut st = self.state.borrow_mut();
        let out = match cmd {
            PluginCommand::MarketplaceList => {
                let v = if st.known { json!([{"name": "plutonio-local", "source": "directory"}]) } else { json!([]) };
                CliOutput { code: Some(0), stdout: v.to_string(), stderr: String::new(), timed_out: false, duration_ms: 1 }
            }
            PluginCommand::MarketplaceAddUser(dir) => {
                st.known = true;
                let d = dir.display().to_string();
                edit_json(&self.profile.join("settings.json"), |m| {
                    let e = m.entry("extraKnownMarketplaces").or_insert(json!({}));
                    e["plutonio-local"] = json!({"source": {"source": "directory", "path": d}});
                });
                ok(name)
            }
            PluginCommand::MarketplaceRemove(_) => {
                st.known = false;
                edit_json(&self.profile.join("settings.json"), |m| {
                    if let Some(e) = m.get_mut("extraKnownMarketplaces").and_then(Value::as_object_mut) {
                        e.remove("plutonio-local");
                    }
                });
                ok(name)
            }
            PluginCommand::InstallScoped { scope, .. } => {
                let key = (scope.as_str().to_string(), target.cwd.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                st.installed.insert(key, true);
                edit_json(&self.settings_for(*scope, target.cwd.as_deref()), |m| {
                    let e = m.entry("enabledPlugins").or_insert(json!({}));
                    e[ID] = json!(true);
                });
                ok(name)
            }
            PluginCommand::Uninstall { scope, .. } => {
                let key = (scope.as_str().to_string(), target.cwd.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                if st.installed.remove(&key).is_none() {
                    return Ok(self.reply(name, false, "not_installed"));
                }
                edit_json(&self.settings_for(*scope, target.cwd.as_deref()), |m| {
                    if let Some(e) = m.get_mut("enabledPlugins").and_then(Value::as_object_mut) {
                        e.remove(ID);
                    }
                });
                ok(name)
            }
            PluginCommand::List => {
                let items: Vec<Value> = st
                    .installed
                    .iter()
                    .map(|((scope, proj), en)| {
                        let mut v = json!({"id": ID, "version": "0.1.0", "scope": scope, "enabled": en});
                        if !proj.is_empty() {
                            v["projectPath"] = json!(proj);
                        }
                        v
                    })
                    .collect();
                CliOutput { code: Some(0), stdout: Value::from(items).to_string(), stderr: String::new(), timed_out: false, duration_ms: 1 }
            }
            PluginCommand::Details { .. } => CliOutput { code: Some(0), stdout: "Skills (1)  riassunto\n".into(), stderr: String::new(), timed_out: false, duration_ms: 1 },
            _ => ok(name),
        };
        Ok(if failing { self.reply(name, false, "simulated") } else { out })
    }
}

fn env<'a>(cli: &'a dyn PluginCli, profile: &Path) -> Env<'a> {
    Env {
        cli: Some(cli),
        target: CliTarget { config_dir: Some(profile.into()), cwd: None },
        config: Some(ConfigDir { path: profile.into(), source: "env" }),
        managed: Managed::default(),
        timeout: Duration::from_secs(120),
        fail_at: None,
    }
}

fn settings(path: &Path) -> Option<Value> {
    std::fs::read(path).ok().map(|b| serde_json::from_slice(&b).unwrap())
}

fn count(app: &App, sql: &str) -> i64 {
    app.store().conn().query_row(sql, [], |r| r.get(0)).unwrap()
}

/// P5-01 (T-23): un componente non approvato non diventa un piano; errore tipizzato e registro.
#[test]
fn p5_01_not_approved_is_refused() {
    let mut w = world(false, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let e = env(&cli, &w.profile);
    let err = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap_err();
    assert_eq!(err.code, ErrorCode::ApprovalRequired);
    assert_eq!(err.details["adapter_code"], "COMPONENT_NOT_APPROVED");
    assert_eq!(count(&w.app, "SELECT count(*) FROM install_plan"), 0);
    assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.refused' AND outcome = 'denied'"), 1);
    assert!(cli.calls.borrow().is_empty(), "nessun comando verso Claude Code");
    // Anche scavalcando il controllo, il database rifiuta il piano.
    let r = w.app.store().conn().execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, package_id, plugin_name, plugin_version, scope, plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES ('x','install','generated_package',?1,?2,'p','0.1.0','user','{}','{}','sha256:ab',1,'t','t')",
        rusqlite::params![w.version_id, w.package_id],
    );
    assert!(r.unwrap_err().to_string().contains("component_not_approved"));
}

/// P5-03: l'approvazione è legata all'impronta, vale una volta, e un mondo cambiato dopo la conferma
/// non si applica (`PLAN_HASH_MISMATCH`).
#[test]
fn p5_03_approval_bound_to_plan() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let e = env(&cli, &w.profile);
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    check(PLAN, &p.plan);
    check(PREVIEW, &p.preview);
    check(INSTALLATION, &get(w.app.store(), &p.installation_id).unwrap());
    // Senza conferma non parte.
    assert_eq!(execute(w.app.store_mut(), &e, &p.installation_id).unwrap_err().code, ErrorCode::ApprovalRequired);
    // Impronta diversa: rifiutata.
    let err = approve(w.app.store_mut(), &p.installation_id, "sha256:0000").unwrap_err();
    assert_eq!(err.code, ErrorCode::ApprovalMismatch);
    let hash = p.plan["plan_hash"].as_str().unwrap();
    approve(w.app.store_mut(), &p.installation_id, hash).unwrap();
    assert_eq!(approve(w.app.store_mut(), &p.installation_id, hash).unwrap_err().code, ErrorCode::Conflict);
    // Un'approvazione non si riusa per un'altra installazione (trigger).
    let a: String = w.app.store().conn().query_row("SELECT approval_id FROM installation WHERE id = ?1", [&p.installation_id], |r| r.get(0)).unwrap();
    let p2 = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None);
    // Stesso mondo = stessa impronta: il secondo piano è rifiutato perché l'impronta è unica.
    assert!(p2.is_err());
    let _ = a;

    // Dopo la conferma qualcuno cambia le impostazioni di Claude Code: il piano non si applica.
    // (qui: qualcuno aggiunge a mano il marketplace di Plutonio, quindi il passo marketplace_add cambierebbe).
    cli.state.borrow_mut().known = true;
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "failed");
    assert_eq!(r["error"]["code"], "PLAN_HASH_MISMATCH");
    let calls = cli.calls.borrow().clone();
    assert!(!calls.iter().any(|c| c == "install" || c == "marketplace-add"), "{calls:?}");
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    assert_eq!(v["state"], "failed");
}

fn install_ok(w: &mut World, cli: &Fake, scope: Scope) -> Value {
    let e = env(cli, &w.profile);
    let project = (scope == Scope::Local).then_some(w.project_id.clone());
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, scope, project.as_deref()).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    json!({"result": r, "installation": v, "id": p.installation_id})
}

/// P5-04 con il Claude Code finto: passi, file posseduti, stato `installed`, registro.
#[test]
fn p5_04_install_with_fake() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let r = install_ok(&mut w, &cli, Scope::User);
    assert_eq!(r["result"]["state"], "installed", "{r:#}");
    let steps: Vec<&str> = r["installation"]["steps"].as_array().unwrap().iter().map(|s| s["kind"].as_str().unwrap()).collect();
    assert_eq!(steps, ["write_marketplace_files", "update_marketplace_index", "marketplace_add", "plugin_install"]);
    assert_eq!(count(&w.app, "SELECT count(*) FROM owned_file"), 3);
    let mk = w.app.store().data_dir().join("claude-marketplace");
    assert!(mk.join("plugins/plutonio-riassunto/skills/riassunto/SKILL.md").is_file());
    let index: Value = serde_json::from_slice(&std::fs::read(mk.join(".claude-plugin/marketplace.json")).unwrap()).unwrap();
    assert_eq!(index["plugins"][0]["name"], PLUGIN);
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert_eq!(s["enabledPlugins"][ID], true);
    assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.installed'"), 1);
    assert_eq!(count(&w.app, "SELECT count(*) FROM approval WHERE subject_type = 'install_plan' AND consumed_at IS NOT NULL"), 1);
    assert_eq!(count(&w.app, "SELECT count(*) FROM settings_backup WHERE verified = 1"), 1);
}

/// P5-05 (T-10): errore a ogni passo → contrari in ordine inverso, impostazioni equivalenti alla copia,
/// marketplace di Plutonio com'era, stato `rolled_back`.
#[test]
fn p5_05_failure_at_every_step_rolls_back() {
    for at in ["write_marketplace_files", "update_marketplace_index", "marketplace_add", "plugin_install", "health_check"] {
        let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
        // Impostazioni dell'utente preesistenti, con altre chiavi da conservare.
        let user = w.profile.join("settings.json");
        std::fs::write(&user, "{\"model\":\"opus\",\"permissions\":{\"allow\":[\"Read\"]}}").unwrap();
        let before = settings(&user);
        let cli = fake(&w.profile);
        let mut e = env(&cli, &w.profile);
        e.fail_at = Some(at);
        let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
        approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
        let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
        assert_eq!(r["state"], "rolled_back", "{at}: {r:#}");
        let v = get(w.app.store(), &p.installation_id).unwrap();
        check(INSTALLATION, &v);
        assert!(v["steps"].as_array().unwrap().iter().all(|s| s["status"] != "ok"), "{at}: {v:#}");
        let after = settings(&user).unwrap();
        assert!(plutonio_adapter_claude::environment::settings_equivalent(before.as_ref(), Some(&after)), "{at}: {after}");
        assert_eq!(after["model"], "opus");
        let mk = w.app.store().data_dir().join("claude-marketplace");
        assert!(!mk.join("plugins/plutonio-riassunto").exists(), "{at}");
        assert!(!mk.join(".claude-plugin/marketplace.json").exists(), "{at}");
        assert!(cli.state.borrow().installed.is_empty() && !cli.state.borrow().known, "{at}");
        assert_eq!(count(&w.app, "SELECT count(*) FROM audit_event WHERE action = 'install.rolled_back'"), 1, "{at}");
    }
}

/// Un comando di Claude Code che fallisce dopo aver già scritto: il tentativo prudente lo annulla.
#[test]
fn p5_05_partial_command_failure_rolls_back() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let mut cli = fake(&w.profile);
    cli.fail_cmd = Some("install");
    cli.partial = true;
    let r = install_ok(&mut w, &cli, Scope::User);
    assert_eq!(r["result"]["state"], "rolled_back", "{r:#}");
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert!(plutonio_adapter_claude::environment::settings_equivalent(None, Some(&s)), "{s}");
}

/// P5-06: le impostazioni cambiano per mano d'altri durante l'operazione → nessuna sovrascrittura,
/// `recovery_required` con l'elenco di che cosa resta.
#[test]
fn p5_06_settings_changed_by_someone_else() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let user = w.profile.join("settings.json");
    std::fs::write(&user, "{\"model\":\"opus\"}").unwrap();
    let mut cli = fake(&w.profile);
    cli.meddle_on = Some("install");
    let mut e = env(&cli, &w.profile);
    e.fail_at = Some("health_check");
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "recovery_required", "{r:#}");
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    assert!(v["remaining"].to_string().contains("non lo sovrascrive"), "{v:#}");
    // Il cambiamento altrui è rimasto: Plutonio non ha riscritto il file.
    assert_eq!(settings(&user).unwrap()["theme"], "dark");
    // La copia di sicurezza è nei dati di Plutonio, identica all'originale.
    let blob: String = w.app.store().conn().query_row("SELECT blob_path FROM settings_backup WHERE file_kind = 'user_settings'", [], |r| r.get(0)).unwrap();
    assert_eq!(std::fs::read(w.app.store().data_dir().join(blob)).unwrap(), b"{\"model\":\"opus\"}");
}

/// P5-10 con il Claude Code finto: in ambito `local` cambia solo `.claude/settings.local.json`;
/// in errore il file creato da Claude Code e rimasto vuoto sparisce.
#[test]
fn p5_10_local_scope_with_fake() {
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    write(&w.project, &[(".claude/settings.json", "{\"permissions\":{\"allow\":[\"Read\"]}}")]);
    let shared = std::fs::read(w.project.join(".claude/settings.json")).unwrap();
    let cli = fake(&w.profile);
    let r = install_ok(&mut w, &cli, Scope::Local);
    assert_eq!(r["result"]["state"], "installed", "{r:#}");
    assert_eq!(settings(&w.project.join(".claude/settings.local.json")).unwrap()["enabledPlugins"][ID], true);
    assert_eq!(std::fs::read(w.project.join(".claude/settings.json")).unwrap(), shared);
    assert!(settings(&w.profile.join("settings.json")).unwrap().get("enabledPlugins").is_none());

    // Seconda prova, con errore finale: il file locale torna assente.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let cli = fake(&w.profile);
    let mut e = env(&cli, &w.profile);
    e.fail_at = Some("health_check");
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::Local, Some(&w.project_id.clone())).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "rolled_back", "{r:#}");
    assert!(!w.project.join(".claude/settings.local.json").exists());
}

// ---------- Claude Code vero, profilo separato ----------

fn claude() -> Option<ClaudeCodeProvider> {
    let exe = find_claude(std::env::var_os("PATH").as_deref())?;
    let work = std::env::temp_dir().join(format!("plutonio-p52-{}", std::process::id()));
    std::fs::create_dir_all(&work).ok()?;
    Some(ClaudeCodeProvider::new(exe, work))
}

/// P5-04, P5-05 e P5-10 con Claude Code vero in un profilo separato (mai quello dell'utente).
#[test]
fn p5_04_p5_10_real_claude_code() {
    let Some(cc) = claude() else {
        eprintln!("claude non è nel PATH: prova con Claude Code vero non eseguita");
        return;
    };
    // P5-04: installazione in ambito user.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    let e = env(&cc, &w.profile);
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    check(INSTALLATION, &v);
    assert_eq!(r["state"], "installed", "{r:#}\n{v:#}");
    assert!(v["health"]["checks"].as_array().unwrap().iter().all(|c| c["ok"] == true));
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert_eq!(s["enabledPlugins"][ID], true, "{s}");
    assert_eq!(s["extraKnownMarketplaces"]["plutonio-local"]["source"]["source"], "directory", "{s}");

    // P5-05 con Claude Code vero: errore al controllo finale → disinstallazione e rimozione dell'elenco.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    std::fs::write(w.profile.join("settings.json"), "{\"model\":\"opus\"}").unwrap();
    let mut e = env(&cc, &w.profile);
    e.fail_at = Some("health_check");
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::User, None).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    assert_eq!(r["state"], "rolled_back", "{r:#}");
    let s = settings(&w.profile.join("settings.json")).unwrap();
    assert!(plutonio_adapter_claude::environment::settings_equivalent(Some(&json!({"model": "opus"})), Some(&s)), "{s}");

    // P5-10: ambito local, solo settings.local.json del progetto.
    let mut w = world(true, "Leggi il testo e scrivi cinque punti.");
    write(&w.project, &[(".claude/settings.json", "{\"permissions\":{\"allow\":[\"Read\"]}}")]);
    let shared = std::fs::read(w.project.join(".claude/settings.json")).unwrap();
    let e = env(&cc, &w.profile);
    let p = prepare_install(w.app.store_mut(), &e, &w.package_id, Scope::Local, Some(&w.project_id.clone())).unwrap();
    approve(w.app.store_mut(), &p.installation_id, p.plan["plan_hash"].as_str().unwrap()).unwrap();
    let r = execute(w.app.store_mut(), &e, &p.installation_id).unwrap();
    let v = get(w.app.store(), &p.installation_id).unwrap();
    assert_eq!(r["state"], "installed", "{r:#}\n{v:#}");
    assert_eq!(settings(&w.project.join(".claude/settings.local.json")).unwrap()["enabledPlugins"][ID], true);
    assert_eq!(std::fs::read(w.project.join(".claude/settings.json")).unwrap(), shared);
    let user = settings(&w.profile.join("settings.json")).unwrap();
    assert!(user["enabledPlugins"].get(ID).is_none(), "{user}");
}
