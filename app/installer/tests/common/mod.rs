//! Ambiente di prova comune dell'installatore: catalogo con pacchetti generati, Claude Code finto.
#![allow(dead_code, unused_imports)]
use plutonio_adapter_claude::environment::{ConfigDir, Managed};
use plutonio_core::ipc::App;

pub use plutonio_installer::{approve, execute, get, prepare_install, Env};
use plutonio_model::{find_claude, ClaudeCodeProvider, CliOutput, CliTarget, ModelError, PluginCli, PluginCommand, Scope};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const INSTALLATION: &str = include_str!("../../../../architecture/schemas/installation.schema.json");
pub const PLAN: &str = include_str!("../../../../architecture/schemas/install-plan.schema.json");
pub const PREVIEW: &str = include_str!("../../../../architecture/schemas/install-preview.schema.json");

pub fn check(schema: &str, v: &Value) {
    let s: Value = serde_json::from_str(schema).unwrap();
    let val = jsonschema::draft202012::new(&s).unwrap();
    let errs: Vec<String> = val.iter_errors(v).map(|e| format!("{e} @ {}", e.instance_path())).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v:#}");
}

pub fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
}

pub fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args })).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

pub fn wait(app: &mut App, status_cmd: &str, key: &str, id: &str) {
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

pub const PLUGIN: &str = "plutonio-riassunto";

pub fn plugin_files(name: &str, version: &str, skill_body: &str, agents: &[(&str, &str)], hosts: &[&str]) -> Vec<(String, String)> {
    let mut manifest = json!({"name": name, "version": version, "description": "Riassume un testo in cinque punti", "author": {"name": "Valerio"}});
    if !hosts.is_empty() {
        manifest["network"] = json!({"hosts": hosts});
    }
    let mut out = vec![
        (".claude-plugin/plugin.json".to_string(), serde_json::to_string_pretty(&manifest).unwrap() + "\n"),
        ("skills/riassunto/SKILL.md".into(), format!("---\nname: riassunto\ndescription: Riassume un testo in cinque punti chiari\n---\n{skill_body}\n")),
        ("README.md".into(), "# Riassunto\n\nPlugin creato con Plutonio.\n".into()),
    ];
    for (agent, tools) in agents {
        out.push((format!("agents/{agent}.md"), format!("---\nname: {agent}\ndescription: Controlla i riassunti e segnala gli errori\ntools: {tools}\n---\nControlla il riassunto e indica che cosa manca.\n")));
    }
    out
}

pub fn sha(bytes: &[u8]) -> String {
    plutonio_adapter_claude::environment::sha256_hex(bytes).trim_start_matches("sha256:").to_string()
}

pub struct World {
    pub _dirs: Vec<tempfile::TempDir>,
    pub app: App,
    pub package_id: String,
    pub version_id: String,
    pub profile: PathBuf,
    pub project: PathBuf,
    pub project_id: String,
}

/// Pacchetto generato pronto: i file importati e verificati nel catalogo, approvati (se `approved`),
/// la cartella del plugin nei dati di Plutonio e la riga in generated_package (costruita a mano).
pub fn package(app: &mut App, src: &Path, files: &[(String, String)], version: &str, approved: bool) -> (String, String) {
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    write(src, &refs);
    let before: Vec<Value> = call(app, "catalog_search", json!({"text": "", "limit": 500}))["items"].as_array().unwrap().clone();
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": src.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter()
        .find(|i| i["name"] == PLUGIN && i["component_type"] == "plugin" && !before.iter().any(|b| b["id"] == i["id"]))
        .unwrap_or_else(|| panic!("{r:#}")).clone();
    let version_id = call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string();
    if approved {
        let p = call(app, "component_decide_preview", json!({"version_id": version_id}));
        call(app, "component_decide", json!({"version_id": version_id, "plan_hash": p["plan_hash"], "decision": "approved"}));
    }
    let package_id = ulid::Ulid::generate().to_string();
    let staging = format!("builder/packages/{package_id}/{PLUGIN}");
    write(&app.store().data_dir().join(&staging), &refs);
    let files_json: Vec<Value> = files.iter().map(|(p, c)| json!({"path": p, "sha256": sha(c.as_bytes()), "provenance": "generated"})).collect();
    let conn = app.store().conn();
    conn.execute_batch("PRAGMA foreign_keys = OFF;").unwrap();
    conn.execute(
        "INSERT INTO generated_package (id, plan_id, plugin_name, plugin_version, staging_path, file_set_json, files_json, content_hash, verify_status, verify_json, version_id, created_at)
         VALUES (?1, 'piano-di-prova', ?2, ?3, ?4, '{}', ?5, 'sha256:00', 'ready', '{}', ?6, '2026-12-07T00:00:00Z')",
        rusqlite::params![package_id, PLUGIN, version, staging, Value::from(files_json).to_string(), version_id],
    )
    .unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    (package_id, version_id)
}

pub fn world(approved: bool, skill_body: &str) -> World {
    let (data, src, profile, project) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut app = App::open(data.path()).unwrap();
    let (package_id, version_id) = package(&mut app, src.path(), &plugin_files(PLUGIN, "0.1.0", skill_body, &[], &[]), "0.1.0", approved);
    let pr = call(&mut app, "project_create", json!({"name": "Progetto di prova", "root_path": project.path().to_string_lossy()}));
    let project_id = pr["id"].as_str().unwrap().to_string();
    World { profile: profile.path().to_path_buf(), project: project.path().to_path_buf(), _dirs: vec![data, src, profile, project], app, package_id, version_id, project_id }
}

/// Una nuova versione approvata dello stesso plugin, con agent e host di rete facoltativi.
pub fn new_version(w: &mut World, version: &str, agents: &[(&str, &str)], hosts: &[&str]) -> String {
    let src = tempfile::tempdir().unwrap();
    let (pkg, _) = package(&mut w.app, src.path(), &plugin_files(PLUGIN, version, "Leggi il testo e scrivi cinque punti, poi una frase finale.", agents, hosts), version, true);
    w._dirs.push(src);
    pkg
}

// ---------- Claude Code finto: tiene lo stato e scrive le impostazioni come fa quello vero ----------

#[derive(Default)]
pub struct State {
    pub known: bool,
    pub mk: Option<PathBuf>,
    /// (ambito, cartella del progetto) → (attivo, versione)
    pub installed: BTreeMap<(String, String), (bool, String)>,
}

impl State {
    fn version_on_disk(&self) -> String {
        let m = self.mk.as_ref().unwrap().join("plugins/plutonio-riassunto/.claude-plugin/plugin.json");
        let v: Value = serde_json::from_slice(&std::fs::read(m).unwrap()).unwrap();
        v["version"].as_str().unwrap().to_string()
    }
}

pub struct Fake {
    pub profile: PathBuf,
    pub state: RefCell<State>,
    pub calls: RefCell<Vec<String>>,
    /// Comando che risponde con un errore (dopo aver comunque cambiato le impostazioni, se `partial`).
    pub fail_cmd: Option<&'static str>,
    pub partial: bool,
    /// Quando arriva il comando indicato, «qualcun altro» cambia le impostazioni dell'utente.
    pub meddle_on: Option<&'static str>,
}

pub fn fake(profile: &Path) -> Fake {
    Fake { profile: profile.into(), state: RefCell::default(), calls: RefCell::default(), fail_cmd: None, partial: false, meddle_on: None }
}

pub fn edit_json(path: &Path, f: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut v: Value = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
    f(v.as_object_mut().unwrap());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Claude Code riformatta il file: qui con due spazi e chiavi nell'ordine in cui arrivano.
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

pub const ID: &str = "plutonio-riassunto@plutonio-local";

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
            PluginCommand::Update { .. } => "update",
            PluginCommand::Enable { .. } => "enable",
            PluginCommand::Disable { .. } => "disable",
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
                st.mk = Some(dir.clone());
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
                let v = st.version_on_disk();
                st.installed.insert(key, (true, v));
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
            PluginCommand::Update { scope, .. } | PluginCommand::Enable { scope, .. } | PluginCommand::Disable { scope, .. } => {
                let key = (scope.as_str().to_string(), target.cwd.as_ref().map(|p| p.display().to_string()).unwrap_or_default());
                let disk = st.version_on_disk();
                let Some(entry) = st.installed.get_mut(&key) else {
                    return Ok(self.reply(name, false, "not_installed"));
                };
                match cmd {
                    PluginCommand::Update { .. } => entry.1 = disk,
                    PluginCommand::Enable { .. } | PluginCommand::Disable { .. } => {
                        let want = matches!(cmd, PluginCommand::Enable { .. });
                        if entry.0 == want {
                            return Ok(self.reply(name, false, "already_in_goal_state"));
                        }
                        entry.0 = want;
                        edit_json(&self.settings_for(*scope, target.cwd.as_deref()), |m| {
                            let e = m.entry("enabledPlugins").or_insert(json!({}));
                            e[ID] = json!(want);
                        });
                    }
                    _ => {}
                }
                ok(name)
            }
            PluginCommand::List => {
                let items: Vec<Value> = st
                    .installed
                    .iter()
                    .map(|((scope, proj), (en, ver))| {
                        let mut v = json!({"id": ID, "version": ver, "scope": scope, "enabled": en});
                        if !proj.is_empty() {
                            v["projectPath"] = json!(proj);
                        }
                        v
                    })
                    .collect();
                CliOutput { code: Some(0), stdout: Value::from(items).to_string(), stderr: String::new(), timed_out: false, duration_ms: 1 }
            }
            PluginCommand::Details { .. } => CliOutput { code: Some(0), stdout: "Skills (1)  riassunto\nAgents (1)  controllore\n".into(), stderr: String::new(), timed_out: false, duration_ms: 1 },
            _ => ok(name),
        };
        Ok(if failing { self.reply(name, false, "simulated") } else { out })
    }
}

pub fn env<'a>(cli: &'a dyn PluginCli, profile: &Path) -> Env<'a> {
    Env {
        cli: Some(cli),
        target: CliTarget { config_dir: Some(profile.into()), cwd: None },
        config: Some(ConfigDir { path: profile.into(), source: "env" }),
        managed: Managed::default(),
        timeout: Duration::from_secs(120),
        fail_at: None,
    }
}

pub fn settings(path: &Path) -> Option<Value> {
    std::fs::read(path).ok().map(|b| serde_json::from_slice(&b).unwrap())
}

pub fn count(app: &App, sql: &str) -> i64 {
    app.store().conn().query_row(sql, [], |r| r.get(0)).unwrap()
}

// ---------- Claude Code vero, profilo separato ----------

pub fn claude() -> Option<ClaudeCodeProvider> {
    let exe = find_claude(std::env::var_os("PATH").as_deref())?;
    let work = std::env::temp_dir().join(format!("plutonio-p52-{}", std::process::id()));
    std::fs::create_dir_all(&work).ok()?;
    Some(ClaudeCodeProvider::new(exe, work))
}
