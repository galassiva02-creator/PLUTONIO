//! Comandi della Fase 8 per l'interfaccia (blueprint §6–§7, tappa 8.6).
//!
//! `EcoHost` sta sopra l'host del Second Brain: i comandi `runtime_*`, `skill_*`, `collection_*` e
//! `automation_*` li esegue qui, gli altri li passa sotto. Ogni richiesta è controllata con lo schema
//! `ipc-request`. Le automazioni girano solo ad app aperta: l'interfaccia chiama `automation_tick` circa ogni
//! minuto; i controlli usano i comandi che esistono già (sorgenti, verifica, Second Brain), i compiti
//! ricorrenti partono come compiti normali.
use plutonio_adapter_skills::export::{self as skill_export, Format};
use plutonio_adapter_skills::install::{self, Request};
use plutonio_adapter_skills::runtime::{self, Env, Runtime, Target};
use plutonio_core::audit_log::now_utc;
use plutonio_core::ipc::validate_request;
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_dist::{collection, CreateRequest};
use plutonio_orchestrator::automation::{self, NewAutomation};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

pub mod base_update;
pub mod bridge;
pub mod bulk;
pub mod cc_lock;
pub mod inventory;
pub mod cleanup;
pub mod incident;
pub mod existing;
pub mod health;
pub mod hooks;
pub mod modules;
pub mod permissions;
pub mod github_read;
pub mod prepare;
pub mod routes;
pub mod routing;
pub mod space;
pub mod probe;

/// Versione di Plutonio (tutti i crate hanno la stessa).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
use plutonio_multipc::setup::SetupProbe;

type Result<T> = std::result::Result<T, AppError>;

/// Ciò che sta sotto: l'host del Second Brain (o, nelle prove, un altro con gli stessi comandi).
pub trait Below {
    fn handle(&mut self, request: &Value) -> Result<Value>;
    fn store(&self) -> &Store;
    fn store_mut(&mut self) -> &mut Store;
    fn log(&self, level: &str, message: &str);
}

impl<I: plutonio_brain::host::Inner> Below for plutonio_brain::host::BrainHost<I> {
    fn handle(&mut self, request: &Value) -> Result<Value> {
        plutonio_brain::host::BrainHost::handle(self, request)
    }
    fn store(&self) -> &Store {
        self.inner().store()
    }
    fn store_mut(&mut self) -> &mut Store {
        self.inner_mut().store_mut()
    }
    fn log(&self, level: &str, message: &str) {
        self.inner().log(level, message)
    }
}

pub type Clock = Arc<dyn Fn(&Store) -> Result<String> + Send + Sync>;

pub const PREFIXES: [&str; 8] = ["runtime_", "skill_", "collection_", "automation_", "setup_", "consent_", "align_", "ecosystem_"];
/// Sorgenti GitHub controllate per esecuzione (GitHub concede 60 richieste l'ora senza credenziali).
pub const MAX_SOURCES_PER_CHECK: usize = 20;

/// Comandi che leggono o cambiano il lavoro in corso («Prepara tutto», «Ripara», controllo della panoramica).
/// L'app desktop tiene due istanze del core (`ui` e `work`): questi vanno sempre sull'istanza `work`, dove vive
/// lo stato del lavoro. `setup_health_last` è a parte (legge `work` se libera). 1.1.1: «Ripara» mancava
/// dall'elenco, partiva sull'istanza `ui` e il primo passo non trovava niente (PC di Valerio, 2026-12-12).
pub const WORKER_COMMANDS: [&str; 7] = [
    "setup_prepare_all",
    "setup_repair",
    "setup_prepare_tick",
    "setup_prepare_status",
    "consent_revoke",
    "setup_health_check",
    "setup_health_tick",
];

/// Vero se il comando va sull'istanza `work` del core.
pub fn on_worker(command: &str) -> bool {
    WORKER_COMMANDS.contains(&command)
}

/// 1.8.4: letture brevi (solo archivio e file della cartella dati, mai Claude Code né rete) che l'app serve da
/// un'istanza `quick` a parte. Così aprire «Moduli» non aspetta in fila dietro le richieste della Panoramica che
/// chiamano `claude plugin list` (su NZXT, 2026-12-13: la scheda restava vuota per diversi secondi; da sola risponde
/// in 0,02 s).
pub const QUICK_COMMANDS: [&str; 3] = ["setup_modules_status", "install_program_list", "project_list"];

/// Vero se il comando va sull'istanza `quick` del core.
pub fn on_quick(command: &str) -> bool {
    QUICK_COMMANDS.contains(&command)
}

pub struct EcoHost<B: Below> {
    inner: B,
    /// Dove stanno le cartelle degli altri programmi; `None` se la cartella dell'utente non si trova.
    pub env: Option<Env>,
    /// Ora per le automazioni; nelle prove un orologio finto.
    pub clock: Clock,
    /// Fatti del PC per il primo avvio (Fase 9); `None` dove non servono (prove dell'interfaccia).
    pub probe: Option<Box<dyn SetupProbe + Send>>,
    /// «Prepara tutto» in corso (D-40).
    prepare: Option<prepare::Prepare>,
    /// Controllo di ciò che c'era già in Claude Code (tappa 9.10).
    existing: Option<existing::Check>,
    /// Controllo dello stato reale dell'ecosistema (piano R.UI §4-bis).
    health: Option<health::Check>,
    /// 1.8.0 (FR-084): blocco di Claude Code tenuto da «Ripara» o «Prepara tutto» finché il lavoro non finisce.
    job_lock: Option<cc_lock::Guard>,
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn bad(msg: &str) -> AppError {
    AppError::new(ErrorCode::ValidationFailed, msg)
}

impl<B: Below> EcoHost<B> {
    pub fn new(inner: B, env: Option<Env>) -> Self {
        let host = EcoHost { inner, env, clock: Arc::new(|s: &Store| now_utc(s.conn())), probe: None, prepare: None, existing: None, health: None, job_lock: None };
        host.startup();
        host
    }

    /// All'apertura (1.1.0): ritiro delle voci tolte dal file della base (blueprint §3, difetto 5) ed evento
    /// d'incidente una volta sola (§9). Un errore qui non ferma l'app: si annota nel log.
    fn startup(&self) {
        let store = self.inner.store();
        // 1.7.0 (D-67): la base aggiornata e firmata, se c'è ed è ancora valida.
        let b = base_update::load_active(store);
        if let Some(p) = b["problems"].as_array() {
            self.inner.log("WARN", &format!("base aggiornata non usata: {p:?}"));
        }
        let base: Value = serde_json::from_str(&plutonio_multipc::align::base_json()).unwrap_or(Value::Null);
        if let Err(e) = plutonio_multipc::align::retire_removed(store, &base) {
            self.inner.log("WARN", &format!("ritiro delle voci tolte dalla base: {e}"));
        }
        if let Err(e) = incident::ensure_recorded(store) {
            self.inner.log("WARN", &format!("registro dell'incidente: {e}"));
        }
    }

    pub fn inner(&self) -> &B {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut B {
        &mut self.inner
    }

    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let command = request.get("command").and_then(Value::as_str).unwrap_or("");
        // 1.8.0 (FR-084): un solo cambiamento a Claude Code alla volta, anche fra le due istanze dell'app.
        let _guard = if cc_lock::is_mutating(command) {
            match cc_lock::acquire(self.inner.store().data_dir(), command) {
                Ok(g) => Some(g),
                Err(e) => {
                    self.inner.log("WARN", &format!("{command}: {e}"));
                    return Err(e);
                }
            }
        } else {
            None
        };
        if !PREFIXES.iter().any(|p| command.starts_with(p)) {
            return self.inner.handle(request);
        }
        let result = validate_request(request).and_then(|_| self.eco(command, &request["args"]));
        self.release_job_lock();
        if let Err(e) = &result {
            self.inner.log("WARN", &format!("{command}: {e} {}", e.details));
        }
        result
    }

    /// Dove sta l'ecosistema: repository GitHub privato (con il token salvato) oppure cartella condivisa.
    fn remote_for(&mut self, transport: &str, location: &str) -> Result<Box<dyn plutonio_multipc::EcoRemote>> {
        match transport {
            "github" => {
                if plutonio_multipc::align::repo_key(location).as_deref() != Some(location.to_ascii_lowercase().as_str()) {
                    return Err(bad("Scrivi il repository come «proprietario/nome»."));
                }
                let token = plutonio_multipc::token::load(self.inner.store_mut())?;
                Ok(Box::new(plutonio_fetch::ecosystem_repo::EcosystemRepo::new(location, &token)?))
            }
            "folder" => Ok(Box::new(plutonio_multipc::FolderRemote::new(location))),
            _ => Err(bad("Scegli GitHub oppure una cartella condivisa.")),
        }
    }

    /// Lascia il blocco di Claude Code quando «Ripara» / «Prepara tutto» sono finiti o annullati.
    fn release_job_lock(&mut self) {
        if self.job_lock.is_some() && self.prepare.as_ref().is_none_or(|p| p.done()) {
            self.job_lock = None;
        }
    }

    fn env(&self) -> Result<&Env> {
        self.env.as_ref().ok_or_else(|| AppError::new(ErrorCode::NotFound, "Plutonio non trova la cartella del tuo utente: le cartelle degli altri programmi non sono raggiungibili."))
    }

    fn eco(&mut self, command: &str, args: &Value) -> Result<Value> {
        match command {
            "runtime_list" => {
                let env = self.env()?.clone();
                let runtimes = runtime::detect_all(self.inner.store(), &env)?;
                Ok(json!({"runtimes": runtimes, "skill_sources": runtime::skill_sources(&env)}))
            }
            "skill_check" => {
                let (_, _, report) = skill_export::check_version(self.inner.store(), arg(args, "version_id"))?;
                Ok(report)
            }
            "skill_export" => {
                let f = Format::parse(arg(args, "format")).ok_or_else(|| bad("Formato non previsto."))?;
                skill_export::export(self.inner.store(), arg(args, "version_id"), f)
            }
            "skill_plan" => {
                let req = match arg(args, "action") {
                    "install" => Request::Install {
                        version_id: arg(args, "version_id").into(),
                        runtime: Runtime::parse(arg(args, "runtime")).ok_or_else(|| bad("Programma non previsto."))?,
                        target: Target::parse(arg(args, "target")).ok_or_else(|| bad("Cartella non prevista."))?,
                        project_id: args.get("project_id").and_then(Value::as_str).map(String::from),
                    },
                    "disable" => Request::Disable { installation_id: arg(args, "installation_id").into() },
                    "enable" => Request::Enable { installation_id: arg(args, "installation_id").into() },
                    "remove" => Request::Remove { installation_id: arg(args, "installation_id").into() },
                    _ => return Err(bad("Operazione non prevista.")),
                };
                let env = self.env()?.clone();
                install::plan(self.inner.store(), &env, &req)
            }
            "skill_apply" => install::apply(self.inner.store_mut(), arg(args, "plan_id"), arg(args, "plan_hash"), args["confirmed"] == true),
            "skill_installations" => Ok(json!({"installations": install::list(self.inner.store())?})),
            "skill_installation_check" => install::check(self.inner.store(), arg(args, "installation_id")),
            "collection_key" => plutonio_dist::key_status(self.inner.store()),
            "collection_key_create" => plutonio_dist::ensure_key(self.inner.store(), args["confirmed"] == true),
            "collection_list" => collection::list(self.inner.store()),
            "collection_create" => {
                let req = CreateRequest {
                    name: arg(args, "name").into(),
                    description: arg(args, "description").into(),
                    version_ids: args["version_ids"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect(),
                };
                collection::create(self.inner.store(), &req, args["confirmed"] == true)
            }
            "collection_import" => collection::import(self.inner.store(), Path::new(arg(args, "path")), args["confirmed"] == true, args["trust_new_key"] == true),
            "automation_list" => automation::list(self.inner.store()),
            "automation_runs" => automation::runs(self.inner.store(), arg(args, "automation_id"), args.get("limit").and_then(Value::as_i64).unwrap_or(50)),
            "automation_create" => {
                let a = NewAutomation {
                    kind: arg(args, "kind").into(),
                    label: arg(args, "label").into(),
                    every_minutes: args.get("every_minutes").and_then(Value::as_i64).unwrap_or(0),
                    template_run_id: args.get("template_run_id").and_then(Value::as_str).map(String::from),
                    max_usd_per_run: args.get("max_usd_per_run").and_then(Value::as_f64),
                    max_usd_per_month: args.get("max_usd_per_month").and_then(Value::as_f64),
                };
                automation::create(self.inner.store(), &a, args["confirmed"] == true)
            }
            "automation_update" => automation::update(self.inner.store(), arg(args, "automation_id"), &args["changes"], args["confirmed"] == true),
            "automation_tick" => self.tick(),
            // ---- Fase 9: primo avvio, piano dei componenti previsti, regola D-40 ----
            "setup_run" => {
                let probe = self.probe.as_deref().ok_or_else(|| AppError::new(ErrorCode::NotFound, "Il controllo del computer non è disponibile in questa versione."))?;
                plutonio_multipc::setup::run(self.inner.store(), probe)
            }
            "setup_action" => {
                let probe = self.probe.as_deref().ok_or_else(|| AppError::new(ErrorCode::NotFound, "Il controllo del computer non è disponibile in questa versione."))?;
                let action = arg(args, "action");
                if !matches!(action, "claude_login" | "install_claude_winget") {
                    return Err(AppError::new(ErrorCode::ValidationFailed, "Questa azione non esiste."));
                }
                match probe.start_action(action) {
                    Ok(message) => Ok(json!({"started": true, "message": message})),
                    Err(why) => Ok(json!({"started": false, "message": why})),
                }
            }
            "setup_report" => Ok(json!({"report": plutonio_multipc::setup::last_report(self.inner.store())?, "new_pc": plutonio_multipc::setup::is_new_pc(self.inner.store())?})),
            "align_plan" => {
                plutonio_multipc::align::seed_base(self.inner.store())?;
                plutonio_multipc::align::plan(self.inner.store())
            }
            "align_exclude" => plutonio_multipc::align::set_excluded(self.inner.store(), arg(args, "id"), args["excluded"].as_bool().unwrap_or(true)),
            "consent_status" => Ok(json!({"active": plutonio_core::consent::active(self.inner.store().conn())?})),
            "consent_revoke" => {
                let revoked = plutonio_core::consent::revoke(self.inner.store_mut())?;
                self.prepare = None;
                Ok(json!({"revoked": revoked}))
            }
            "setup_prepare_all" => {
                // Il gesto della persona: vale come consenso permanente (D-40), poi il lavoro avanza con i tick.
                let consent = plutonio_core::consent::grant(self.inner.store_mut())?;
                if self.prepare.as_ref().is_none_or(|p| p.done()) {
                    // 1.8.0: se un'altra operazione sta cambiando Claude Code, non si parte.
                    self.job_lock = None;
                    self.job_lock = Some(cc_lock::acquire(self.inner.store().data_dir(), "setup_prepare_all")?);
                    self.prepare = Some(prepare::Prepare::default());
                }
                let mut status = self.prepare.as_ref().map(|p| p.status()).unwrap_or_default();
                status["consent"] = consent;
                Ok(status)
            }
            "setup_repair" => {
                // «Ripara» 1.1.0 (D-55): connettori e controlli, nessuna installazione nuova; avanza con setup_prepare_tick.
                let consent = plutonio_core::consent::grant(self.inner.store_mut())?;
                if self.prepare.as_ref().is_none_or(|p| p.done()) {
                    // 1.8.0: se un'altra operazione sta cambiando Claude Code, non si parte.
                    self.job_lock = None;
                    self.job_lock = Some(cc_lock::acquire(self.inner.store().data_dir(), "setup_repair")?);
                    self.prepare = Some(prepare::Prepare::repair());
                }
                let mut status = self.prepare.as_ref().map(|p| p.status()).unwrap_or_default();
                status["consent"] = consent;
                Ok(status)
            }
            "setup_cleanup_preview" => {
                let mut r = cleanup::preview(&mut OpsOf(&mut self.inner), args["count_only"] != true)?;
                r["reports"] = json!(cleanup::reports(self.inner.store()));
                Ok(r)
            }
            "setup_cleanup_apply" => {
                let files: Vec<String> = args["files"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
                cleanup::apply(&mut OpsOf(&mut self.inner), args["confirmed"] == true, args["data"] == true, &files)
            }
            // ---- 1.3.0 (D-59): spegnere e riaccendere ciò che occupa spazio in Claude Code ----
            "setup_space_disable" => {
                let plugins: Vec<String> = args["plugins"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
                space::disable(&mut OpsOf(&mut self.inner), &plugins, args["confirmed"] == true)
            }
            "setup_space_enable" => space::enable(&mut OpsOf(&mut self.inner), arg(args, "plugin")),
            // ---- 1.7.0 (D-67): pulizia in blocco, base aggiornabile, inventario ----
            "setup_bulk_list" => {
                let mut ops = OpsOf(&mut self.inner);
                let mut r = bulk::candidates(&mut ops)?;
                r["removed"] = bulk::removed(&mut ops)?["items"].clone();
                Ok(r)
            }
            "setup_bulk_hash" => {
                let keys: Vec<String> = args["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect();
                Ok(json!({"hash": bulk::choice_hash(&keys)}))
            }
            "setup_bulk_remove" => {
                let keys: Vec<String> = args["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect();
                bulk::remove(&mut OpsOf(&mut self.inner), &keys, arg(args, "confirmed_hash"))
            }
            "setup_bulk_restore" => bulk::restore(&mut OpsOf(&mut self.inner), arg(args, "key")),
            "setup_base_status" => base_update::status(self.inner.store()),
            "setup_base_preview" => base_update::preview(Path::new(arg(args, "folder"))),
            "setup_base_apply" => base_update::apply(self.inner.store(), Path::new(arg(args, "folder")), arg(args, "confirmed_hash")),
            "setup_base_preview_ecosystem" => base_update::preview_ecosystem(self.inner.store()),
            "setup_base_apply_ecosystem" => base_update::apply_ecosystem(self.inner.store(), arg(args, "confirmed_hash")),
            "setup_base_restore" => base_update::restore(self.inner.store(), args["confirmed"] == true),
            "setup_inventory" => {
                let mut ops = OpsOf(&mut self.inner);
                let ops: &mut dyn prepare::Ops = &mut ops;
                let plugins: Vec<Value> = ops
                    .call("install_list", json!({"check": false}))
                    .ok()
                    .filter(|l| l["inventory"]["status"] == "ok")
                    .and_then(|l| l["inventory"]["data"]["plugins"].as_array().cloned())
                    .unwrap_or_default();
                let config = bridge::claude_config_dir(ops);
                let store = self.inner.store();
                let now = now_utc(store.conn())?;
                let inv = inventory::build(&plugins, config.as_deref(), store.data_dir(), &now);
                let shared = plutonio_multipc::ecosystem_sync::publish_inventory(store, &inv)?;
                let others = plutonio_multipc::ecosystem_sync::other_inventories(store)?
                    .into_iter()
                    .map(|o| json!({"device_name": o["device_name"], "generated_at": o["generated_at"], "short": o["fingerprint"].as_str().map(|f| &f[..f.len().min(12)]), "compare": inventory::compare(&inv, &o)}))
                    .collect::<Vec<_>>();
                Ok(json!({"inventory": inv, "shared": shared, "others": others}))
            }
            "setup_align_modules_preview" => plutonio_multipc::ecosystem_sync::module_choices(self.inner.store()).map(|v| json!({"modules": modules::align_preview(self.inner.store(), &v)})),
            "setup_align_modules_apply" => {
                let wanted = plutonio_multipc::ecosystem_sync::module_choices(self.inner.store())?;
                let todo = modules::align_preview(self.inner.store(), &wanted);
                let mut results = vec![];
                for m in todo {
                    let id = m["module"].as_str().unwrap_or_default().to_string();
                    let on = m["enabled"] == true;
                    results.push(match modules::set_from_ecosystem(&mut OpsOf(&mut self.inner), &id, on) {
                        Ok(_) => json!({"module": id, "enabled": on, "ok": true}),
                        Err(e) => json!({"module": id, "enabled": on, "ok": false, "message": e.message}),
                    });
                }
                Ok(json!({"results": results}))
            }
            // ---- 1.6.0 (D-62): moduli Avanzati, accesi per tutto Claude Code o per un progetto ----
            "setup_modules_status" => {
                let last = health::last(self.inner.store());
                let chars = last.as_ref().and_then(|r| r["space"]["rows"]["descriptions"]["raw"].as_u64());
                // Plugin di claude.ai accesi (nomi senza «@…»), per l'avviso dei doppioni dei moduli.
                let claude_ai_on: Vec<String> = last.as_ref().map(|r| r["space"]["breakdown"].as_array().into_iter().flatten()
                    .filter(|b| b["origin"] == "claude_ai" && b["enabled"] == true)
                    .filter_map(|b| b["id"].as_str().map(|i| i.split('@').next().unwrap_or(i).to_string())).collect()).unwrap_or_default();
                modules::status(self.inner.store(), chars, &claude_ai_on)
            }
            "setup_modules_set" => {
                let project = args["project_id"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
                modules::set(&mut OpsOf(&mut self.inner), arg(args, "module"), args["enabled"] == true, project.as_deref())
            }
            "setup_modules_extra" => modules::set_extra(&mut OpsOf(&mut self.inner), arg(args, "module"), arg(args, "kind"), arg(args, "name"), args["enabled"] == true, arg(args, "project_id")),
            // ---- 1.5.0 (D-61): scheda «Hook», accettazione per plugin, regole di permesso ----
            "setup_hooks_status" => {
                let mut ops = OpsOf(&mut self.inner);
                let ops: &mut dyn prepare::Ops = &mut ops;
                let plugins: Vec<Value> = ops
                    .call("install_list", json!({"check": false}))
                    .ok()
                    .filter(|l| l["inventory"]["status"] == "ok")
                    .and_then(|l| l["inventory"]["data"]["plugins"].as_array().cloned())
                    .unwrap_or_default();
                let config = bridge::claude_config_dir(ops);
                Ok(hooks::panel(&plugins, config.as_deref(), self.inner.store().data_dir()))
            }
            "setup_hooks_toggle" => hooks::set_enabled(self.inner.store().data_dir(), arg(args, "hook"), args["enabled"].as_bool().unwrap_or(true)),
            "setup_hooks_accept" => {
                let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
                hooks::accept(self.inner.store().data_dir(), arg(args, "plugin"), arg(args, "fingerprint"), &plutonio_hook::iso(ms).1)
            }
            "setup_permissions_apply" => {
                let config = bridge::claude_config_dir(&mut OpsOf(&mut self.inner)).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Cartella di Claude Code non trovata."))?;
                let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                permissions::apply(&config, self.inner.store().data_dir(), ms)
            }
            "setup_permissions_restore" => {
                let config = bridge::claude_config_dir(&mut OpsOf(&mut self.inner)).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Cartella di Claude Code non trovata."))?;
                permissions::restore(&config, self.inner.store().data_dir(), args["confirmed"] == true)
            }
            "setup_cleanup_restore" => cleanup::restore(&mut OpsOf(&mut self.inner), arg(args, "report_id"), args["confirmed"] == true),
            "setup_prepare_tick" => {
                let mut p = self.prepare.take().ok_or_else(|| AppError::new(ErrorCode::NotFound, "Non c'è una preparazione in corso: premi «Prepara tutto»."))?;
                let r = p.tick(&mut OpsOf(&mut self.inner));
                self.prepare = Some(p);
                r
            }
            // ---- D-41: token GitHub di sola lettura per prendere i componenti ----
            "setup_github_token_save" => {
                github_read::save(self.inner.store_mut(), arg(args, "token"))?;
                Ok(json!({"saved": true}))
            }
            "setup_github_token_status" => Ok(json!({"saved": github_read::saved(self.inner.store())})),
            "setup_github_token_remove" => Ok(json!({"removed": github_read::remove(self.inner.store())?})),
            // ---- Stato reale dell'ecosistema per la dashboard (piano R.UI §4-bis, D-42, D-43) ----
            "setup_health_check" => {
                if let Some(h) = self.health.as_mut().filter(|h| !h.done()) {
                    // «Verifica completa» premuta mentre gira il controllo rapido: lo stesso giro diventa completo
                    // e fa anche la prova pratica (prima la richiesta si perdeva).
                    if args["full"] == true {
                        h.upgrade_to_full();
                    }
                    return Ok(h.status());
                }
                let mut h = health::Check::new(args["full"] == true);
                let probe = self.probe.as_deref().map(|p| p as &dyn SetupProbe);
                let r = h.tick(&mut OpsOf(&mut self.inner), probe);
                self.health = Some(h);
                r
            }
            "setup_health_tick" => {
                let mut h = self.health.take().ok_or_else(|| AppError::new(ErrorCode::NotFound, "Non c'è un controllo in corso: premi «Verifica completa»."))?;
                let probe = self.probe.as_deref().map(|p| p as &dyn SetupProbe);
                let r = h.tick(&mut OpsOf(&mut self.inner), probe);
                self.health = Some(h);
                r
            }
            "setup_health_last" => Ok(json!({
                "report": health::last(self.inner.store()),
                // 1.3.0 (FR-050): se il rapporto è di un'altra versione, la Panoramica rifà subito il controllo.
                "version": env!("CARGO_PKG_VERSION"),
                "running": self.health.as_ref().is_some_and(|h| !h.done()),
                "status": self.health.as_ref().filter(|h| !h.done()).map(|h| h.status()),
            })),
            // ---- Fase 9, tappa 9.10: ciò che c'era già in Claude Code (D-39) ----
            "setup_existing_check" => {
                if self.existing.as_ref().is_none_or(|c| c.done()) {
                    self.existing = Some(existing::Check::default());
                }
                let mut c = self.existing.take().unwrap_or_default();
                let r = c.tick(&mut OpsOf(&mut self.inner));
                self.existing = Some(c);
                r
            }
            "setup_existing_tick" => {
                let mut c = self.existing.take().ok_or_else(existing::not_started)?;
                let r = c.tick(&mut OpsOf(&mut self.inner));
                self.existing = Some(c);
                r
            }
            // ---- Fase 9: più computer nello stesso ecosistema (§3) ----
            "ecosystem_status" => {
                let store = self.inner.store();
                let saved = store.data_dir().join("keys/ecosystem-token").is_file();
                Ok(json!({
                    "device": plutonio_multipc::device(store)?, "ecosystem": plutonio_multipc::current(store)?,
                    "members": plutonio_multipc::members(store)?, "outbox": plutonio_multipc::outbox_count(store)?,
                    "problems": plutonio_multipc::problems(store)?, "token_saved": saved,
                }))
            }
            "ecosystem_device_create" => plutonio_multipc::ensure_device(self.inner.store(), arg(args, "name"), true),
            "ecosystem_token_save" => {
                let rel = plutonio_multipc::token::save(self.inner.store_mut(), arg(args, "token"))?;
                if plutonio_multipc::current(self.inner.store())?.is_some() {
                    plutonio_multipc::token::attach(self.inner.store(), &rel)?;
                }
                Ok(json!({"saved": true}))
            }
            "ecosystem_inspect" => {
                let remote = self.remote_for(arg(args, "transport"), arg(args, "location"))?;
                plutonio_multipc::inspect(remote.as_ref())
            }
            "ecosystem_create" => {
                let (t, l) = (arg(args, "transport").to_string(), arg(args, "location").to_string());
                let remote = self.remote_for(&t, &l)?;
                let r = plutonio_multipc::create(self.inner.store(), remote.as_ref(), &t, &l, arg(args, "name"))?;
                if t == "github" {
                    plutonio_multipc::token::attach(self.inner.store(), "keys/ecosystem-token")?;
                }
                Ok(r)
            }
            "ecosystem_join" => {
                let (t, l) = (arg(args, "transport").to_string(), arg(args, "location").to_string());
                let remote = self.remote_for(&t, &l)?;
                let r = plutonio_multipc::join(self.inner.store(), remote.as_ref(), &t, &l, arg(args, "confirmed_founder"))?;
                if t == "github" {
                    plutonio_multipc::token::attach(self.inner.store(), "keys/ecosystem-token")?;
                }
                Ok(r)
            }
            "ecosystem_member_decide" => plutonio_multipc::decide_member(self.inner.store(), arg(args, "fingerprint"), args["accept"].as_bool().unwrap_or(false), args["confirmed"] == true),
            "ecosystem_sync" => {
                let remote = plutonio_multipc::token::open_remote(self.inner.store_mut())?;
                plutonio_multipc::sync(self.inner.store(), remote.as_ref())
            }
            "setup_prepare_status" => Ok(self.prepare.as_ref().map(|p| p.status()).unwrap_or(json!({"phase": "none", "done": false, "log": []}))),
            _ => Err(bad("Plutonio non conosce questo comando.")),
        }
    }

    fn call(&mut self, command: &str, args: Value) -> Result<Value> {
        self.inner.handle(&json!({"command": command, "args": args}))
    }

    /// Un giro delle automazioni: chiude i compiti ricorrenti finiti, poi esegue ciò che è in orario.
    fn tick(&mut self) -> Result<Value> {
        ensure_default_automations(self.inner.store())?;
        let now = (self.clock)(self.inner.store())?;
        let mut notices = vec![];
        for done in automation::settle(self.inner.store())? {
            notices.push(json!({"kind": "recurring_task", "outcome": done["outcome"], "task_run_id": done["task_run_id"], "cost_usd": done["cost_usd"]}));
        }
        let due = automation::tick(self.inner.store(), &now)?;
        let mut ran = vec![];
        for d in due {
            let label = self.inner.store().conn().query_row("SELECT label FROM automation WHERE id = ?1", [&d.automation_id], |r| r.get::<_, String>(0)).unwrap_or_default();
            let result = match d.kind.as_str() {
                "source_updates" => self.check_sources(),
                "reaudit" => self.reaudit(),
                "brain_reindex" => self.call("brain_sync", json!({})).map(|v| (true, json!({"synced": v}))),
                "recurring_task" => match automation::prepare_task(self.inner.store(), &d.automation_run_id)? {
                    None => {
                        let r = automation::runs(self.inner.store(), &d.automation_id, 1)?;
                        notices.push(json!({"kind": d.kind, "automation_id": d.automation_id, "label": label, "outcome": r["runs"][0]["outcome"], "summary": r["runs"][0]["summary"]}));
                        continue;
                    }
                    Some(run) => match self.call("task_start", json!({"run_id": run})) {
                        Ok(_) => {
                            ran.push(json!({"automation_id": d.automation_id, "kind": d.kind, "label": label, "task_run_id": run, "outcome": "running"}));
                            continue;
                        }
                        Err(e) => {
                            automation::abandon(self.inner.store(), &d.automation_run_id, &e.message)?;
                            notices.push(json!({"kind": d.kind, "automation_id": d.automation_id, "label": label, "outcome": "failed", "summary": {"reason": e.message}}));
                            continue;
                        }
                    },
                },
                _ => Err(bad("Tipo di automazione non previsto.")),
            };
            let (ok, summary) = match result {
                Ok(x) => x,
                Err(e) => (false, json!({"error": e.message})),
            };
            automation::finish_check(self.inner.store(), &d.automation_run_id, ok, &summary)?;
            let n = json!({"automation_id": d.automation_id, "kind": d.kind, "label": label, "outcome": if ok { "ok" } else { "failed" }, "summary": summary});
            ran.push(n.clone());
            notices.push(n);
        }
        Ok(json!({"now": now, "ran": ran, "notices": notices}))
    }

    /// Aggiornamenti delle sorgenti GitHub: solo lettura, come «Controlla aggiornamenti» della Fase 2.
    fn check_sources(&mut self) -> Result<(bool, Value)> {
        let list = self.call("source_list", json!({}))?;
        let github: Vec<(String, String)> = list["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["kind"] == "github")
            .map(|s| (s["id"].as_str().unwrap_or_default().to_string(), s["display_name"].as_str().or(s["url"].as_str()).unwrap_or_default().to_string()))
            .collect();
        let (mut updates, mut errors) = (vec![], vec![]);
        for (id, name) in github.iter().take(MAX_SOURCES_PER_CHECK) {
            match self.call("source_check_update", json!({"id": id})) {
                Ok(v) if v["update_available"] == true => updates.push(json!({"id": id, "name": name})),
                Ok(_) => {}
                Err(e) => errors.push(json!({"id": id, "name": name, "error": e.message})),
            }
        }
        let skipped = github.len().saturating_sub(MAX_SOURCES_PER_CHECK);
        Ok((errors.is_empty(), json!({"checked": github.len() - skipped, "skipped": skipped, "updates": updates, "errors": errors})))
    }

    /// Nuova verifica solo se le regole sono cambiate da quella fatta (esiti «superati»).
    fn reaudit(&mut self) -> Result<(bool, Value)> {
        let stale: i64 = self.inner.store().conn().query_row("SELECT count(*) FROM audit_result WHERE stale = 1", [], |r| r.get(0)).map_err(AppError::storage)?;
        if stale == 0 {
            return Ok((true, json!({"stale": 0, "started": false})));
        }
        let run = self.call("audit_start", json!({"scope": {"kind": "all"}}))?;
        Ok((true, json!({"stale": stale, "started": true, "audit_run_id": run["id"]})))
    }
}

/// Le operazioni di «Prepara tutto» passano dai comandi già esistenti dell'host sottostante.
/// Controlli ricorrenti senza costi, attivati da Plutonio (piano R.UI, D-42, regola D-40): aggiornamenti delle
/// fonti, nuova verifica quando cambiano le regole, Second Brain aggiornato; una volta al giorno, ad app aperta.
/// Se un controllo di quel tipo c'è già (anche messo in pausa dalla persona) non se ne crea un altro.
/// I compiti ricorrenti, che usano l'abbonamento, restano solo su richiesta.
pub const DEFAULT_AUTOMATIONS: [(&str, &str); 3] = [
    ("source_updates", "Cerca aggiornamenti delle fonti su GitHub"),
    ("reaudit", "Verifica di nuovo quando cambiano le regole"),
    ("brain_reindex", "Tieni aggiornato il Second Brain"),
];

pub fn ensure_default_automations(store: &Store) -> Result<()> {
    for (kind, label) in DEFAULT_AUTOMATIONS {
        let exists: bool = store.conn().query_row("SELECT EXISTS(SELECT 1 FROM automation WHERE kind = ?1)", [kind], |r| r.get(0)).map_err(AppError::storage)?;
        if !exists {
            let a = NewAutomation { kind: kind.into(), label: label.into(), every_minutes: 1440, template_run_id: None, max_usd_per_run: None, max_usd_per_month: None };
            automation::create(store, &a, false)?;
        }
    }
    Ok(())
}

struct OpsOf<'a, B: Below>(&'a mut B);

impl<B: Below> prepare::Ops for OpsOf<'_, B> {
    fn call(&mut self, command: &str, args: Value) -> Result<Value> {
        self.0.handle(&json!({"command": command, "args": args}))
    }
    fn store(&self) -> &Store {
        self.0.store()
    }
    fn store_mut(&mut self) -> &mut Store {
        self.0.store_mut()
    }
}

#[cfg(test)]
mod worker_routing {
    /// 1.8.4: le letture brevi non cambiano nulla, non stanno sull'istanza `work` e non toccano lo stato dei lavori.
    #[test]
    fn quick_commands_are_plain_reads() {
        for c in crate::QUICK_COMMANDS {
            assert!(!crate::on_worker(c), "{c}");
            assert!(!crate::cc_lock::is_mutating(c), "{c}");
        }
    }

    /// Ogni comando che tocca `self.prepare` o `self.health` deve stare in `WORKER_COMMANDS`
    /// (o essere `setup_health_last`, che l'app gestisce a parte).
    #[test]
    fn commands_with_job_state_run_on_worker() {
        let src = include_str!("lib.rs");
        let mut current: Option<String> = None;
        let mut missing = vec![];
        for line in src.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix('"') {
                if let Some(end) = rest.find("\" =>") {
                    let name = &rest[..end];
                    // Solo i comandi (con i prefissi dell'host), non i rami interni come i tipi di automazione.
                    if super::PREFIXES.iter().any(|p| name.starts_with(p)) {
                        current = Some(name.to_string());
                    }
                }
            }
            if t.contains("self.prepare") || t.contains("self.health") {
                if let Some(c) = &current {
                    if c != "setup_health_last" && !super::on_worker(c) && !missing.contains(c) {
                        missing.push(c.clone());
                    }
                }
            }
        }
        assert!(missing.is_empty(), "comandi con stato del lavoro fuori dall'istanza work: {missing:?}");
        assert!(super::on_worker("setup_repair"));
    }
}
