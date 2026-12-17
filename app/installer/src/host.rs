//! Comandi `install_*` per l'interfaccia (blueprint della Fase 5, §5).
//!
//! `InstallHost` sta sopra l'host del Builder: i comandi dell'installatore li esegue qui, gli altri li
//! passa sotto. Ogni richiesta è controllata con lo schema `ipc-request`. I comandi `claude plugin`
//! durano pochi secondi: l'operazione si esegue subito e il risultato riporta i passi uno per uno.
use crate::{approve, check, execute, get, list_backups, list_current, prepare, run_if_allowed, Env, Request};
use plutonio_adapter_claude::environment::{self, ConfigDir, Managed};
use plutonio_builder::host::Host;
use plutonio_core::ipc::validate_request;
use plutonio_core::{AppError, ErrorCode};
use plutonio_model::{CliTarget, PluginCli, Scope};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

type Result<T> = std::result::Result<T, AppError>;

pub struct InstallHost {
    inner: Host,
    /// Solo per le prove (ponte di sviluppo): profilo di Claude Code al posto di quello vero.
    pub profile_override: Option<PathBuf>,
    pub timeout: Duration,
    /// Programmi d'installazione dei canali ufficiali (tappa 9.7). None = non disponibili (ponte di sviluppo, prove).
    pub programs: Option<Arc<dyn plutonio_model::programs::ProgramRunner + Send + Sync>>,
    /// Installazione di programma in corso, in sottofondo (una alla volta): voce prevista e, a fine lavoro, l'esito.
    program_job: Arc<std::sync::Mutex<Option<(String, Option<Value>)>>>,
    /// Connettore locale del Second Brain (tappa 9.9): programma `plutonio-mcp` e, se c'è, la libreria del modello locale.
    /// None = non disponibile (ponte di sviluppo).
    pub brain_server: Option<(PathBuf, Option<PathBuf>)>,
    /// Programma degli hook `plutonio-hook.exe` installato con Plutonio (1.5.0, D-61). None = non disponibile.
    pub hook_exe: Option<PathBuf>,
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn opt<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

impl InstallHost {
    pub fn new(inner: Host) -> InstallHost {
        InstallHost { inner, profile_override: None, timeout: Duration::from_secs(120), programs: None, program_job: Default::default(), brain_server: None, hook_exe: None }
    }

    pub fn inner(&self) -> &Host {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut Host {
        &mut self.inner
    }

    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let command = request.get("command").and_then(Value::as_str).unwrap_or("");
        if !command.starts_with("install_") {
            return self.inner.handle(request);
        }
        let result = validate_request(request).and_then(|_| self.install(command, &request["args"]));
        if let Err(e) = &result {
            self.inner.app().log("WARN", &format!("{command}: {e} {}", e.details));
        }
        result
    }

    fn config(&self) -> (CliTarget, Option<ConfigDir>, Managed) {
        match &self.profile_override {
            Some(p) => (CliTarget { config_dir: Some(p.clone()), cwd: None }, Some(ConfigDir { path: p.clone(), source: "env" }), Managed::default()),
            None => (CliTarget::default(), environment::config_dir_from_env(), environment::read_managed(&environment::managed_dir())),
        }
    }

    fn install(&mut self, command: &str, args: &Value) -> Result<Value> {
        let cli: Option<Arc<dyn PluginCli + Send + Sync>> = self.inner.plugin_cli();
        let (target, config, managed) = self.config();
        let cli_ref: Option<&dyn PluginCli> = cli.as_deref().map(|c| c as &dyn PluginCli);
        let env = Env { cli: cli_ref, target, config, managed, timeout: self.timeout, fail_at: None };
        if matches!(command, "install_prepare" | "install_run" | "install_check" | "install_connector_add" | "install_connector_brain" | "install_connector_remove" | "install_existing_scan" | "install_existing_remove" | "install_existing_restore" | "install_hooks_deploy" | "install_hooks_remove" | "install_reset_apply" | "install_reset_restore") && self.inner.busy() {
            return Err(AppError::new(ErrorCode::Conflict, "«Crea» sta lavorando con Claude Code: aspetta che finisca."));
        }
        match command {
            "install_environment" => {
                let mut v = environment::inspect_environment(env.cli, env.config.as_ref(), &env.managed);
                v["config_dir"] = json!(env.config.as_ref().map(|c| c.path.display().to_string()));
                v["config_dir_source"] = json!(env.config.as_ref().map(|c| c.source));
                v["marketplace_dir"] = json!(crate::marketplace_dir(self.inner.app().store()).display().to_string());
                v["hook_exe"] = json!(self.hook_exe.as_ref().map(|p| p.display().to_string()));
                Ok(v)
            }
            "install_list" => {
                let busy = self.inner.busy();
                let store = self.inner.app().store();
                let mine = list_current(store)?;
                let mut dirs = vec![];
                {
                    let mut s = store.conn().prepare("SELECT root_path FROM project WHERE root_path IS NOT NULL AND archived_at IS NULL").map_err(AppError::storage)?;
                    let rows = s.query_map([], |r| r.get::<_, String>(0)).map_err(AppError::storage)?;
                    for r in rows.flatten() {
                        dirs.push(PathBuf::from(r));
                    }
                }
                let inventory = environment::list_installed(env.cli, &env.target, env.config.as_ref(), &dirs, env.timeout);
                let mut mine = mine;
                // `check: true`: controllo di salute di tutte le voci nello stesso giro (Claude Code letto una volta).
                if args["check"] == true && !busy {
                    let ids: Vec<String> = mine.iter().filter_map(|m| m["installation_id"].as_str().map(str::to_string)).collect();
                    for (m, (_, r)) in mine.iter_mut().zip(crate::check_all(store, &env, &ids)) {
                        m["check"] = match r {
                            Ok(h) => h,
                            Err(e) => json!({"status": "error", "code": e.code, "message": e.message}),
                        };
                    }
                }
                Ok(json!({"installed": mine, "inventory": inventory}))
            }
            "install_prepare" => {
                let scope = if arg(args, "scope") == "local" { Scope::Local } else { Scope::User };
                let current = arg(args, "installation_id");
                // Aggiornamento a una versione importata (per esempio il plugin del ponte, Fase 9): si prepara come le altre.
                let wrapped = match (arg(args, "action"), opt(args, "package_id"), opt(args, "version_id")) {
                    ("update", None, Some(v)) => format!("w:{}", crate::wrap_component(self.inner.app().store(), v)?),
                    _ => String::new(),
                };
                let request = match arg(args, "action") {
                    "install" => match (opt(args, "package_id"), opt(args, "version_id")) {
                        (Some(package_id), _) => Request::Install { package_id, scope, project_id: opt(args, "project_id") },
                        (None, Some(version_id)) => Request::InstallComponent { version_id, scope, project_id: opt(args, "project_id") },
                        _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Non hai scelto che cosa installare.")),
                    },
                    "update" => Request::Update { current, package_id: opt(args, "package_id").unwrap_or(&wrapped) },
                    "rollback_version" => Request::RollbackVersion { current },
                    "enable" => Request::Enable { current },
                    "disable" => Request::Disable { current },
                    "remove" => Request::Remove { current },
                    _ => return Err(AppError::new(ErrorCode::ValidationFailed, "Questa azione non esiste.")),
                };
                let p = prepare(self.inner.app_mut().store_mut(), &env, request)?;
                Ok(json!({"installation_id": p.installation_id, "plan_hash": p.plan["plan_hash"], "preview": p.preview,
                    "file_changes": p.file_changes, "previous_version": p.plan["plugin"]["previous_version"], "version": p.plan["plugin"]["version"]}))
            }
            "install_run" => {
                let id = arg(args, "installation_id");
                let store = self.inner.app_mut().store_mut();
                let result = match opt(args, "confirmed_plan_hash") {
                    // Conferma esplicita: l'impronta è quella dell'anteprima che la persona ha visto.
                    Some(hash) => {
                        approve(store, id, hash)?;
                        execute(store, &env, id)?
                    }
                    None => run_if_allowed(store, &env, id)?,
                };
                Ok(json!({"result": result, "installation": get(store, id)?}))
            }
            "install_get" => {
                let store = self.inner.app().store();
                let id = arg(args, "installation_id");
                let preview: Option<String> = store
                    .conn()
                    .query_row("SELECT p.preview_json FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1", [id], |r| r.get(0))
                    .optional()
                    .map_err(AppError::storage)?;
                Ok(json!({"installation": get(store, id)?, "preview": preview.and_then(|p| serde_json::from_str::<Value>(&p).ok())}))
            }
            "install_check" => check(self.inner.app().store(), &env, arg(args, "installation_id")),
            "install_outside_base" => Ok(json!({"items": crate::outside_base(self.inner.app().store())?})),
            "install_backups" => Ok(json!({"backups": list_backups(self.inner.app().store())?})),
            // Programmi esterni (Fase 9, tappa 9.7): canali ufficiali, versione fissata, D-40.
            "install_program_list" => Ok(json!({"programs": crate::program::list(self.inner.app().store())?})),
            "install_program_preview" => crate::program::preview(self.inner.app().store(), arg(args, "expected_id")),
            "install_program_install" => self.program_install(arg(args, "expected_id")),
            "install_program_uninstall" => {
                let runner = self.runner()?;
                if self.program_job.lock().map(|j| j.as_ref().is_some_and(|(_, r)| r.is_none())).unwrap_or(false) {
                    return Err(AppError::new(ErrorCode::Conflict, "Sta installando un altro programma: aspetta che finisca."));
                }
                crate::program::uninstall(self.inner.app().store(), runner.as_ref(), arg(args, "expected_id"), args["confirmed"] == true)
            }
            // Connettori remoti (Fase 9, tappa 9.6): si aggiungono in automatico solo quelli previsti (D-40).
            "install_connector_list" => Ok(json!({"connectors": crate::connector::list(self.inner.app().store())?})),
            "install_connector_url" => {
                crate::connector::set_url(self.inner.app().store(), arg(args, "expected_id"), arg(args, "url"))?;
                Ok(json!({"saved": true}))
            }
            "install_connector_add" => crate::connector::add(self.inner.app().store(), claude(&env)?, &env.target, arg(args, "expected_id")),
            "install_connector_brain" => {
                let Some((exe, runtime)) = self.brain_server.clone() else {
                    return Err(AppError::new(ErrorCode::ModelUnavailable, "Il connettore del Second Brain si registra solo dall'app installata."));
                };
                crate::connector::add_brain(self.inner.app().store(), claude(&env)?, &env.target, &exe, runtime.as_deref())
            }
            // Plugin generato degli hook (1.5.0, D-61): la cartella la scrive Plutonio nei propri dati.
            "install_hooks_status" => {
                let installed = crate::hooks_plugin::installed(&env)?;
                // 1.7.2: Claude Code può elencarlo anche se la cartella nell'elenco plutonio-local manca («failed to load»).
                let in_marketplace = crate::marketplace_dir(self.inner.app().store()).join("plugins").join(crate::hooks_plugin::PLUGIN).join(".claude-plugin/plugin.json").is_file();
                Ok(json!({"installed": installed.as_ref().map(|(v, _)| v), "enabled": installed.as_ref().map(|(_, e)| *e), "in_marketplace": in_marketplace, "hook_exe": self.hook_exe.as_ref().map(|p| p.display().to_string())}))
            }
            "install_hooks_deploy" => {
                let Some(exe) = self.hook_exe.clone() else {
                    return Err(AppError::new(ErrorCode::ModelUnavailable, "Gli hook di Plutonio si installano solo dall'app installata."));
                };
                let source = self.inner.app().store().data_dir().join(crate::hooks_plugin::SOURCE_DIR);
                crate::hooks_plugin::deploy(self.inner.app().store(), &env, &source, &exe)
            }
            "install_hooks_remove" => crate::hooks_plugin::remove(self.inner.app().store(), &env),
            // 1.6.0 (D-62): plugin di modulo generati, installati spenti e accesi per tutto Claude Code o per un progetto.
            "install_module_deploy" => {
                let plugin = arg(args, "plugin");
                let source = self.inner.app().store().data_dir().join("modules").join(plugin);
                crate::modules_plugin::deploy(self.inner.app().store(), &env, &source, plugin)
            }
            // 1.8.2: copie per progetto di un modulo rimaste indietro, portate alla versione installata per tutti.
            "install_module_update_local" => {
                let plugin = arg(args, "plugin");
                if !crate::modules_plugin::is_module_plugin(plugin) {
                    return Err(AppError::new(ErrorCode::ValidationFailed, "Nome di plugin di modulo non ammesso."));
                }
                let Some((version, _)) = crate::modules_plugin::installed(&env, plugin)? else {
                    return Err(AppError::new(ErrorCode::NotFound, "Il modulo non è installato in Claude Code."));
                };
                let (updated, failed) = crate::modules_plugin::update_local(self.inner.app().store(), &env, plugin, &version)?;
                Ok(json!({"state": if failed.is_empty() { "installed" } else { "failed" }, "version": version, "local_updated": updated, "local_failed": failed}))
            }
            "install_module_status" => {
                let plugin = arg(args, "plugin");
                let installed = crate::modules_plugin::installed(&env, plugin)?;
                let in_marketplace = !plugin.is_empty() && !plugin.contains(['/', '\\', '.']) && crate::marketplace_dir(self.inner.app().store()).join("plugins").join(plugin).join(".claude-plugin/plugin.json").is_file();
                // 1.8.2: copie nei progetti rimaste a una versione diversa da quella installata per tutti.
                let stale_local = match installed.as_ref() {
                    Some((v, _)) => crate::modules_plugin::stale_local(&env, plugin, v)?.len(),
                    None => 0,
                };
                Ok(json!({"installed": installed.as_ref().map(|(v, _)| v), "enabled_user": installed.as_ref().map(|(_, e)| *e), "in_marketplace": in_marketplace, "stale_local": stale_local}))
            }
            "install_module_toggle" => {
                let project = args["project_root"].as_str().filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
                crate::modules_plugin::set_enabled(self.inner.app().store(), &env, arg(args, "plugin"), args["enable"] == true, project.as_deref())
            }
            // 1.6.1 (D-63): plugin altrui già installati e connettore del modulo, solo in un progetto registrato.
            "install_module_foreign_toggle" => {
                let root = args["project_root"].as_str().filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
                crate::modules_plugin::set_foreign_enabled(self.inner.app().store(), &env, arg(args, "plugin"), args["enable"] == true, root.as_deref())
            }
            "install_module_connector" => {
                let root = std::path::PathBuf::from(arg(args, "project_root"));
                crate::modules_plugin::set_connector_local(self.inner.app().store(), &env, arg(args, "name"), args["enable"] == true, &root)
            }
            "install_module_foreign_status" => {
                let found = crate::modules_plugin::foreign_installed(&env, arg(args, "plugin"))?;
                Ok(json!({"installed": found.is_some(), "marketplace": found.as_ref().map(|(m, _)| m), "enabled_user": found.as_ref().map(|(_, e)| *e)}))
            }
            // Ciò che c'era già in Claude Code (Fase 9, tappa 9.10, D-39, D-40 B).
            "install_existing_scan" => crate::existing::scan_with(self.inner.app().store(), claude(&env)?, &env.target, env.config.as_ref(), args["plugins_only"] == true),
            "install_existing_list" => Ok(json!({"items": crate::existing::list(self.inner.app().store())?})),
            "install_existing_preview" => crate::existing::preview_remove(self.inner.app().store(), arg(args, "id")),
            "install_existing_remove" => crate::existing::remove(self.inner.app().store(), claude(&env)?, &env.target, env.config.as_ref(), arg(args, "id"), args["confirmed"] == true),
            // 1.3.0 (D-59): spegnere o riaccendere un plugin che non è di Plutonio, solo in ambito utente.
            "install_plugin_toggle" => crate::toggle::set_enabled(self.inner.app().store(), claude(&env)?, &env.target, arg(args, "plugin"), args["enable"] == true, args["confirmed"] == true),
            "install_existing_restore" => crate::existing::restore(self.inner.app().store(), claude(&env)?, &env.target, env.config.as_ref(), arg(args, "id")),
            "install_connector_check" => crate::connector::check(self.inner.app().store(), claude(&env)?, &env.target, arg(args, "name")),
            "install_connector_remove" => crate::connector::remove(self.inner.app().store(), claude(&env)?, &env.target, arg(args, "name"), args["confirmed"] == true),
            // ---- 1.8.7 (D-69): «Ripristina» ----
            "install_reset_preview" => crate::reset::preview(self.inner.app().store(), &env),
            "install_reset_apply" => crate::reset::apply(self.inner.app_mut().store_mut(), &env, arg(args, "confirmed_hash"), arg(args, "typed")),
            "install_reset_restore" => crate::reset::restore(self.inner.app_mut().store_mut(), &env, arg(args, "id"), args["confirmed"] == true),
            "install_reset_list" => Ok(json!({"backups": crate::reset::list(self.inner.app().store())})),
            "install_reset_delete" => crate::reset::delete(self.inner.app().store(), arg(args, "id"), args["confirmed"] == true),
            _ => Err(AppError::new(ErrorCode::ValidationFailed, "Plutonio non conosce questo comando.")),
        }
    }

    fn runner(&self) -> Result<Arc<dyn plutonio_model::programs::ProgramRunner + Send + Sync>> {
        self.programs
            .clone()
            .ok_or_else(|| AppError::new(ErrorCode::ModelUnavailable, "Qui Plutonio non può installare programmi: si fa solo sul computer, con l'app."))
    }

    /// Le installazioni possono durare minuti: girano in sottofondo, una alla volta. Si richiama lo
    /// stesso comando per sapere com'è andata («running» finché lavora, «busy» se ne sta facendo un altro).
    fn program_install(&mut self, id: &str) -> Result<Value> {
        let runner = self.runner()?;
        let id = id.to_string();
        let mut job = self.program_job.lock().map_err(|_| AppError::new(ErrorCode::Internal, "Stato interno non leggibile."))?;
        match job.as_ref() {
            Some((j, None)) if *j == id => return Ok(json!({"expected_id": id, "state": "running"})),
            Some((j, None)) => return Ok(json!({"expected_id": id, "state": "busy", "running": j})),
            Some((j, Some(result))) if *j == id => {
                let r = result.clone();
                *job = None;
                return Ok(r);
            }
            _ => {}
        }
        // Controlli veloci subito (consenso, esclusione, canale): senza programma da avviare non serve il sottofondo.
        let store = self.inner.app().store();
        let pre = crate::program::preview(store, &id)?;
        if pre["installable"] != true || plutonio_core::consent::active(store.conn())?.is_none() {
            return crate::program::install(store, runner.as_ref(), &id);
        }
        let worker = store.worker()?;
        *job = Some((id.clone(), None));
        let slot = self.program_job.clone();
        let started = id.clone();
        std::thread::spawn(move || {
            let r = crate::program::install(&worker, runner.as_ref(), &id).unwrap_or_else(|e| json!({"expected_id": id, "state": "failed", "detail": e.message}));
            if let Ok(mut j) = slot.lock() {
                *j = Some((id, Some(r)));
            }
        });
        Ok(json!({"expected_id": started, "state": "running"}))
    }
}

fn claude<'a>(env: &Env<'a>) -> Result<&'a dyn PluginCli> {
    env.cli.ok_or_else(|| AppError::new(ErrorCode::ModelUnavailable, "Claude Code non è installato su questo computer."))
}
