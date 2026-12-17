//! Installatore sicuro (blueprint della Fase 5, §2, §4, §8; tappe 5.2 e 5.3).
//!
//! Ciclo: piano → anteprima → approvazione dell'utente legata all'impronta → copia di sicurezza
//! verificata → preparazione e verifica in un profilo separato → applicazione passo per passo con i
//! comandi ufficiali di Claude Code → controllo di salute. In errore: contrari in ordine inverso,
//! confronto sul contenuto con la copia di sicurezza, ripristino solo se il file è rimasto come
//! l'ha lasciato Plutonio, altrimenti `recovery_required` con l'elenco di che cosa resta.
//!
//! Regole: Plutonio non scrive mai nei file di Claude Code (li cambia Claude Code con i suoi
//! comandi); scrive solo nel proprio marketplace (`<dati>/claude-marketplace`) e nelle proprie
//! copie di sicurezza. Unica eccezione: il ripristino di un file di impostazioni dalla copia,
//! a file invariato (blueprint §2).
use plutonio_adapter_claude::environment::{self, read_json, settings_equivalent, sha256_hex, ConfigDir, Expected, FileState, Managed};
use plutonio_adapter_claude::plan::{self, Action, Part, Permission, PlanInput};
use plutonio_adapter_claude::{trial_install, validate_with, MARKETPLACE};
pub use plutonio_adapter_claude::plan::ALREADY_INSTALLED;
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome as AuditOutcome};
use plutonio_builder::package as builder_pkg;
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::policy;
use plutonio_core::store::Store;
use plutonio_model::{CliOutput, CliTarget, PluginCli, PluginCommand, Scope};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod connector;
pub mod program;
pub mod existing;
pub mod toggle;
pub mod hooks_plugin;
pub mod modules_plugin;
pub mod reset;
pub mod host;

/// Validità di un piano e della sua approvazione (blueprint §6).
pub const PLAN_VALIDITY_MINUTES: i64 = 15;
/// Cartella del marketplace di Plutonio, dentro i suoi dati.
pub const MARKETPLACE_DIR: &str = "claude-marketplace";
const BACKUP_DIR: &str = "install-backups";
const STAGING_DIR: &str = "install-staging";

/// Dove e con che cosa lavora l'installatore.
pub struct Env<'a> {
    pub cli: Option<&'a dyn PluginCli>,
    /// Profilo su cui si opera: `config_dir: None` = profilo vero di Claude Code.
    pub target: CliTarget,
    /// Cartella di configurazione in uso (per leggere `settings.json`).
    pub config: Option<ConfigDir>,
    pub managed: Managed,
    pub timeout: Duration,
    /// Solo per le prove: fa fallire il passo indicato (tipo di operazione del piano).
    pub fail_at: Option<&'static str>,
}

fn err(code: ErrorCode, msg: impl Into<String>) -> AppError {
    AppError::new(code, msg)
}

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn audit(store: &Store, actor: Actor, action: &str, id: &str, outcome: AuditOutcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor, action, subject_type: Some("installation"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

pub fn marketplace_dir(store: &Store) -> PathBuf {
    store.data_dir().join(MARKETPLACE_DIR)
}

fn scope_of(s: &str) -> Scope {
    if s == "local" {
        Scope::Local
    } else {
        Scope::User
    }
}

/// Pacchetto generato da installare, letto dal catalogo del Builder.
struct Package {
    id: String,
    version_id: String,
    plugin_name: String,
    plugin_version: String,
    root: PathBuf,
    /// (percorso relativo alla cartella del plugin, sha256 con prefisso)
    files: Vec<(String, String)>,
    description: String,
    parts: Vec<Part>,
}

fn load_package(store: &Store, package_id: &str) -> Result<Package> {
    let row: Option<(String, String, String, String, Option<String>)> = store
        .conn()
        .query_row(
            // Un identificativo «w:…» indica un pacchetto preparato da un componente importato (wrapped_package).
            if package_id.starts_with("w:") {
                "SELECT plugin_name, plugin_version, staging_path, files_json, version_id FROM wrapped_package WHERE id = ?1"
            } else {
                "SELECT plugin_name, plugin_version, staging_path, files_json, version_id FROM generated_package WHERE id = ?1"
            },
            [package_id.trim_start_matches("w:")],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(st)?;
    let (plugin_name, plugin_version, staging, files_json, version_id) =
        row.ok_or_else(|| err(ErrorCode::NotFound, "Pacchetto non trovato."))?;
    let version_id = version_id.ok_or_else(|| err(ErrorCode::ApprovalRequired, "Il pacchetto va prima salvato nel catalogo e approvato."))?;
    let files: Vec<Value> = serde_json::from_str(&files_json).unwrap_or_default();
    let files: Vec<(String, String)> = files
        .iter()
        .filter_map(|f| {
            let h = f["sha256"].as_str()?;
            Some((f["path"].as_str()?.to_string(), if h.starts_with("sha256:") { h.to_string() } else { format!("sha256:{h}") }))
        })
        .collect();
    let root = store.data_dir().join(staging);
    let manifest = read_json(&root.join(".claude-plugin/plugin.json"));
    let description = manifest.value().and_then(|m| m["description"].as_str()).unwrap_or("").to_string();
    let mut parts = vec![];
    for (p, _) in &files {
        let seg: Vec<&str> = p.split('/').collect();
        match seg.as_slice() {
            ["skills", name, "SKILL.md"] => parts.push(Part { kind: "skill".into(), name: (*name).into(), description: String::new() }),
            ["agents", f] if f.ends_with(".md") => parts.push(Part { kind: "agent".into(), name: f.trim_end_matches(".md").into(), description: String::new() }),
            ["commands", f] if f.ends_with(".md") => parts.push(Part { kind: "command".into(), name: f.trim_end_matches(".md").into(), description: String::new() }),
            _ => {}
        }
    }
    Ok(Package { id: package_id.into(), version_id, plugin_name, plugin_version, root, files, description, parts })
}

/// T-23: solo versioni approvate («approva» o «approva con limiti») e senza superfici eseguibili.
fn check_installable(store: &Store, version_id: &str, subject: &str) -> Result<(String, bool, Vec<String>)> {
    let row: Option<(String, i64, String, String)> = store
        .conn()
        .query_row(
            "SELECT state, has_executable_surface, license_value, record_json FROM component_version WHERE id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(st)?;
    let Some((state, exe, license, _record)) = row else {
        return Err(err(ErrorCode::NotFound, "Componente non trovato nel catalogo."));
    };
    // Blueprint 1.1.0 §5.1: un file di prova del suo repository non si installa mai, con o senza consenso,
    // con o senza approvazione a mano.
    if plutonio_core::consent::is_fixture_version(store.conn(), version_id).map_err(|e| err(ErrorCode::StorageError, e.message))? {
        audit(store, Actor::Plutonio, "install.refused", subject, AuditOutcome::Denied, json!({"reason": "FIXTURE_COMPONENT", "version_id": version_id}))?;
        return Err(err(ErrorCode::DecisionBlocked, "Questo plugin è un file di prova del suo repository: Plutonio non lo installa mai.")
            .with_details(json!({"adapter_code": "FIXTURE_COMPONENT"})));
    }
    // 1.6.2 (D-64, V-1): un plugin con programmi nominato in `FOREIGN_INSTALLABLE`, al suo commit fissato, si installa
    // solo se approvato da Valerio e solo dalla scheda Moduli (che lo spegne subito per tutto Claude Code).
    let named_foreign = crate::modules_plugin::foreign_installable(store, version_id).map_err(|e| err(ErrorCode::StorageError, e.message))?;
    // D-56: con o senza consenso, le parti che eseguono programmi non si installano fino al registro degli hook.
    if exe == 1 && named_foreign.is_none() {
        audit(store, Actor::Plutonio, "install.refused", subject, AuditOutcome::Denied, json!({"reason": "UNSUPPORTED_COMPONENT_TYPE", "version_id": version_id, "rule": "D-56"}))?;
        return Err(err(ErrorCode::DecisionBlocked, "Questo componente contiene parti che eseguono programmi: resta in attesa del registro degli hook (Plutonio 1.5.0).")
            .with_details(json!({"adapter_code": "UNSUPPORTED_COMPONENT_TYPE"})));
    }
    // Blueprint 1.2.0 §4 (S-08, `rollout`): una voce della base senza commit intero, con licenza sconosciuta o
    // che arriva con una versione successiva non si installa né si aggiorna, nemmeno a mano.
    if let Some((exp, code, why)) = plutonio_core::consent::gate_for_version(store.conn(), version_id, plutonio_core::consent::PLUTONIO_VERSION).map_err(|e| err(ErrorCode::StorageError, e.message))?.filter(|_| named_foreign.is_none()) {
        audit(store, Actor::Plutonio, "install.refused", subject, AuditOutcome::Denied, json!({"reason": match code { "rollout" => "ROLLOUT_LATER", "level" => "NOT_STANDARD", _ => "S08_NOT_PINNED" }, "version_id": version_id, "expected_id": exp}))?;
        return Err(err(ErrorCode::DecisionBlocked, why).with_details(json!({"adapter_code": match code { "rollout" => "ROLLOUT_LATER", "level" => "NOT_STANDARD", _ => "S08_NOT_PINNED" }, "expected_id": exp})));
    }
    if !matches!(state.as_str(), "approved" | "restricted") {
        audit(store, Actor::Plutonio, "install.refused", subject, AuditOutcome::Denied, json!({"reason": "COMPONENT_NOT_APPROVED", "version_id": version_id, "state": state}))?;
        return Err(err(ErrorCode::ApprovalRequired, "Si installano solo componenti che hai approvato.")
            .with_details(json!({"adapter_code": "COMPONENT_NOT_APPROVED", "state": state})));
    }
    let limits: Vec<String> = store
        .conn()
        .prepare("SELECT conditions FROM approval WHERE subject_type = 'component_version' AND subject_id = ?1 AND decision = 'restricted' AND conditions IS NOT NULL")
        .and_then(|mut s| s.query_map([version_id], |r| r.get::<_, String>(0))?.collect())
        .unwrap_or_default();
    Ok((state, license == "unknown", limits))
}

fn project_dir(store: &Store, project_id: &str) -> Result<(String, PathBuf)> {
    let (name, root): (String, Option<String>) = store
        .conn()
        .query_row("SELECT name, root_path FROM project WHERE id = ?1", [project_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(st)?
        .ok_or_else(|| err(ErrorCode::NotFound, "Progetto non trovato."))?;
    let root = root.ok_or_else(|| err(ErrorCode::ValidationFailed, "Il progetto non ha una cartella: si può installare solo in tutto Claude Code."))?;
    let path = PathBuf::from(root);
    if !path.is_dir() {
        return Err(err(ErrorCode::NotFound, "La cartella del progetto non esiste più."));
    }
    Ok((name, path))
}

fn target_for(env: &Env, scope: Scope, project: Option<&Path>) -> CliTarget {
    CliTarget { config_dir: env.target.config_dir.clone(), cwd: if scope == Scope::Local { project.map(Path::to_path_buf) } else { None } }
}

fn user_settings_path(env: &Env) -> Result<PathBuf> {
    env.config.as_ref().map(|c| c.path.join("settings.json")).ok_or_else(|| err(ErrorCode::NotFound, "Plutonio non trova la cartella delle impostazioni di Claude Code."))
}

fn readable(state: FileState, what: &str) -> Result<Option<Value>> {
    match state {
        FileState::Absent => Ok(None),
        FileState::Json { value, .. } => Ok(Some(value)),
        FileState::Unreadable { reason } => Err(err(ErrorCode::SourceUnreadable, format!("{what} non si legge: {reason}"))),
    }
}

fn run(env: &Env, cmd: &PluginCommand, target: &CliTarget) -> Result<CliOutput> {
    let cli = env.cli.ok_or_else(|| err(ErrorCode::ModelUnavailable, "Claude Code non è stato trovato su questo computer."))?;
    cli.plugin_at(cmd, target, env.timeout).map_err(|e| err(ErrorCode::ModelFailed, e.message))
}

/// Stato attuale di Claude Code rispetto al plugin e al marketplace di Plutonio.
struct Current {
    runtime: String,
    marketplace_known: bool,
    installed_enabled: Option<bool>,
    user_settings: Option<Value>,
    local_settings: Option<Value>,
}

fn current(env: &Env, plugin: &str, scope: Scope, project: Option<&Path>, check_policy: bool) -> Result<Current> {
    let cli = env.cli.ok_or_else(|| err(ErrorCode::ModelUnavailable, "Claude Code non è stato trovato su questo computer."))?;
    let runtime = cli.version().ok_or_else(|| err(ErrorCode::ModelUnavailable, "Claude Code non risponde."))?;
    if let Some(why) = env.managed.blocks(Some(&format!("{plugin}@{MARKETPLACE}"))).filter(|_| check_policy) {
        return Err(err(ErrorCode::DecisionBlocked, why).with_details(json!({"adapter_code": "BLOCKED_BY_MANAGED_POLICY"})));
    }
    let user_settings = readable(read_json(&user_settings_path(env)?), "Il file delle impostazioni di Claude Code")?;
    let local_settings = match project {
        Some(p) => readable(read_json(&p.join(".claude/settings.local.json")), "Il file delle impostazioni del progetto")?,
        None => None,
    };
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let mk = run(env, &PluginCommand::MarketplaceList, &base)?;
    let known: Value = serde_json::from_str(mk.stdout.trim()).unwrap_or(json!([]));
    let marketplace_known = known.as_array().into_iter().flatten().any(|m| m["name"] == MARKETPLACE);
    let list = run(env, &PluginCommand::List, &target_for(env, scope, project))?;
    let listed = environment::parse_list(&list.stdout).ok_or_else(|| err(ErrorCode::ModelFailed, "Claude Code non ha restituito l'elenco dei plugin."))?;
    let id = format!("{plugin}@{MARKETPLACE}");
    let project_real = project.and_then(|p| p.canonicalize().ok());
    let installed_enabled = listed
        .iter()
        .find(|p| p.id == id && p.scope == scope.as_str() && (scope == Scope::User || p.project_path.as_deref().map(PathBuf::from).and_then(|x| x.canonicalize().ok()) == project_real))
        .map(|p| p.enabled);
    Ok(Current { runtime, marketplace_known, installed_enabled, user_settings, local_settings })
}

/// Esito di [`prepare`].
#[derive(Debug, Clone)]
pub struct Prepared {
    pub installation_id: String,
    pub plan: Value,
    pub preview: Value,
    /// Per aggiornamenti e ritorni alla versione precedente: differenze file per file
    /// (`added`, `changed`, `removed`, `unchanged`) rispetto alla versione installata.
    pub file_changes: Value,
}

/// Che cosa chiede l'utente. `current` è l'installazione attiva (installata o disattivata).
#[derive(Debug, Clone, Copy)]
pub enum Request<'r> {
    Install { package_id: &'r str, scope: Scope, project_id: Option<&'r str> },
    /// Installa un componente importato e approvato (skill, agent, comando o plugin senza parti eseguibili):
    /// Plutonio lo prepara come plugin nel proprio marketplace.
    InstallComponent { version_id: &'r str, scope: Scope, project_id: Option<&'r str> },
    Update { current: &'r str, package_id: &'r str },
    RollbackVersion { current: &'r str },
    Enable { current: &'r str },
    Disable { current: &'r str },
    Remove { current: &'r str },
}

/// Richiesta salvata nel piano, per ricalcolarlo al momento dell'esecuzione.
#[derive(Debug, Clone)]
struct Req {
    action: Action,
    package_id: Option<String>,
    current: Option<String>,
    scope: Scope,
    project_id: Option<String>,
}

fn action_of(s: &str) -> Action {
    match s {
        "update" => Action::Update,
        "rollback_version" => Action::RollbackVersion,
        "enable" => Action::Enable,
        "disable" => Action::Disable,
        "remove" => Action::Remove,
        _ => Action::Install,
    }
}

fn writes_files(a: Action) -> bool {
    matches!(a, Action::Install | Action::Update | Action::RollbackVersion)
}

/// Installazione attiva di un plugin e installazione che ne ha portato i file («contenuto»).
#[derive(Debug, Clone)]
struct Live {
    content_id: String,
    package_id: String,
    plugin_name: String,
    plugin_version: String,
    scope: Scope,
    project_id: Option<String>,
    /// File posseduti, relativi alla cartella del plugin, con l'impronta registrata.
    owned: Vec<(String, String)>,
}

/// stato, azione, installazione precedente, versione, nome, versione del plugin, ambito, progetto, pacchetto.
type InstRow = (String, String, Option<String>, String, String, String, String, Option<String>, Option<String>);

fn row_of(store: &Store, id: &str) -> Result<InstRow> {
    store
        .conn()
        .query_row(
            "SELECT i.state, i.action, i.previous_installation_id, p.version_id, p.plugin_name, p.plugin_version, p.scope, p.project_id, COALESCE(p.package_id, 'w:' || p.wrapped_id)
             FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )
        .optional()
        .map_err(st)?
        .ok_or_else(|| err(ErrorCode::NotFound, "Installazione non trovata."))
}

/// Risale la catena fino all'installazione che ha scritto i file (install, update, rollback_version).
fn content_of(store: &Store, from: &str) -> Result<String> {
    let mut cur = from.to_string();
    for _ in 0..10_000 {
        let (_, action, prev, ..) = row_of(store, &cur)?;
        if writes_files(action_of(&action)) {
            return Ok(cur);
        }
        cur = prev.ok_or_else(|| err(ErrorCode::Internal, "Catena delle installazioni interrotta."))?;
    }
    Err(err(ErrorCode::Internal, "Catena delle installazioni troppo lunga."))
}

fn live(store: &Store, id: &str) -> Result<Live> {
    let (state, _, _, _, plugin_name, _, scope, project_id, _) = row_of(store, id)?;
    if !matches!(state.as_str(), "installed" | "disabled") {
        return Err(err(ErrorCode::Conflict, "Questo plugin non risulta installato."));
    }
    let newer: i64 = store
        .conn()
        .query_row(
            "SELECT count(*) FROM installation WHERE previous_installation_id = ?1 AND state IN ('installed','disabled','removed')",
            [id],
            |r| r.get(0),
        )
        .map_err(st)?;
    if newer > 0 {
        return Err(err(ErrorCode::Conflict, "C'è un'operazione più recente su questo plugin: ricarica l'elenco."));
    }
    let content_id = content_of(store, id)?;
    let (_, _, _, _, _, plugin_version, _, _, package_id) = row_of(store, &content_id)?;
    let prefix = format!("plugins/{plugin_name}/");
    let mut s = store.conn().prepare("SELECT path, sha256_after FROM owned_file WHERE installation_id = ?1 AND operation = 'created' ORDER BY path").map_err(st)?;
    let owned = s
        .query_map([&content_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(st)?
        .filter_map(|r| r.ok())
        .filter_map(|(p, h)| p.strip_prefix(&prefix).map(|x| (x.to_string(), h)))
        .collect();
    Ok(Live {
        content_id,
        package_id: package_id.unwrap_or_default(),
        plugin_name,
        plugin_version,
        scope: scope_of(&scope),
        project_id,
        owned,
    })
}

/// File del plugin cambiati o spariti rispetto all'impronta registrata (T-11).
fn manual_changes(plugin_dir: &Path, owned: &[(String, String)]) -> Vec<String> {
    owned
        .iter()
        .filter(|(rel, h)| std::fs::read(plugin_dir.join(rel)).map(|b| &sha256_hex(&b) != h).unwrap_or(true))
        .map(|(rel, _)| rel.clone())
        .collect()
}

/// Versione installata prima di quella attiva (per «torna alla versione precedente»).
fn previous_content(store: &Store, live: &Live) -> Result<String> {
    let (_, _, prev, ..) = row_of(store, &live.content_id)?;
    let prev = prev.ok_or_else(|| err(ErrorCode::NotFound, "Non c'è una versione precedente a cui tornare."))?;
    let c = content_of(store, &prev)?;
    let (_, _, _, _, _, _, _, _, pkg) = row_of(store, &c)?;
    pkg.ok_or_else(|| err(ErrorCode::NotFound, "Il pacchetto della versione precedente non c'è più."))
}

fn to_req(store: &Store, r: Request) -> Result<Req> {
    let from_live = |action: Action, current: &str, package: Option<String>| -> Result<Req> {
        let l = live(store, current)?;
        Ok(Req { action, package_id: package.or(Some(l.package_id.clone())), current: Some(current.into()), scope: l.scope, project_id: l.project_id })
    };
    match r {
        Request::Install { package_id, scope, project_id } => {
            Ok(Req { action: Action::Install, package_id: Some(package_id.into()), current: None, scope, project_id: project_id.map(str::to_string) })
        }
        Request::InstallComponent { version_id, scope, project_id } => {
            let wrapped = wrap_component(store, version_id)?;
            Ok(Req { action: Action::Install, package_id: Some(format!("w:{wrapped}")), current: None, scope, project_id: project_id.map(str::to_string) })
        }
        Request::Update { current, package_id } => from_live(Action::Update, current, Some(package_id.into())),
        Request::RollbackVersion { current } => {
            let l = live(store, current)?;
            let pkg = previous_content(store, &l)?;
            from_live(Action::RollbackVersion, current, Some(pkg))
        }
        Request::Enable { current } => from_live(Action::Enable, current, None),
        Request::Disable { current } => from_live(Action::Disable, current, None),
        Request::Remove { current } => from_live(Action::Remove, current, None),
    }
}

/// Prepara un componente importato e approvato come plugin installabile (blueprint §3 b, c).
/// Skill, agent e comandi: impacchettati in un plugin di Plutonio copiando i file originali al commit
/// dell'importazione, con il testo della licenza (le stesse regole del Builder in modalità «trova»).
/// Plugin: copiato com'è, solo se composto da skill, agent, comandi e documenti.
/// Restituisce l'identificativo in `wrapped_package`; se esiste già ed è integro lo riusa.
pub fn wrap_component(store: &Store, version_id: &str) -> Result<String> {
    check_installable(store, version_id, version_id)?;
    let conn = store.conn();
    let existing: Option<(String, String, String, String, String)> = conn
        .query_row(
            "SELECT id, staging_path, files_json, kind, plugin_name FROM wrapped_package WHERE version_id = ?1 ORDER BY created_at DESC LIMIT 1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(st)?;
    if let Some((id, staging, files, kind, plugin_name)) = existing {
        let files: Vec<Value> = serde_json::from_str(&files).unwrap_or_default();
        let root = store.data_dir().join(staging);
        let intact = files.iter().all(|f| std::fs::read(root.join(f["path"].as_str().unwrap_or(""))).map(|b| Some(sha256_hex(&b).as_str()) == f["sha256"].as_str()).unwrap_or(false));
        // Un pacchetto fatto con regole vecchie non si riusa: nome riservato (prima del prefisso `plutonio-`)
        // o copia di plugin senza `.claude-plugin/plugin.json` (voci strict:false prima del 2026-12-08).
        let current = !is_reserved_name(&plugin_name)
            && (kind != "plugin_copy" || files.iter().any(|f| f["path"].as_str().map(|p| p.replace('\\', "/")) == Some(".claude-plugin/plugin.json".into())));
        // Una copia di plugin fatta con le regole vecchie si ricontrolla con quelle in vigore (D-56).
        let still_ok = kind != "plugin_copy" || {
            let staged: Vec<(String, Vec<u8>)> = files.iter().filter_map(|f| f["path"].as_str().map(|p| (p.replace('\\', "/"), std::fs::read(root.join(p)).unwrap_or_default()))).collect();
            builder_pkg::check_copied_plugin(&staged).is_ok()
                || (plutonio_core::consent::granted(conn, version_id).unwrap_or(false) && builder_pkg::check_copied_granted(&staged).is_ok())
        };
        if intact && current && still_ok && !files.is_empty() {
            return Ok(id);
        }
    }
    let (kind, name, description, license, import_id, root_path, record, verified_hash): (String, String, String, String, Option<String>, Option<String>, String, String) = conn
        .query_row(
            "SELECT c.component_type, c.name, v.description, v.license_value, v.import_id, c.path_in_source, v.record_json, v.content_hash
             FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )
        .map_err(st)?;
    let unsupported = |why: &str| err(ErrorCode::DecisionBlocked, why.to_string()).with_details(json!({"adapter_code": "UNSUPPORTED_COMPONENT_TYPE"}));
    type Wrap = (&'static str, String, String, Vec<(String, Vec<u8>)>);
    let (wrap_kind, plugin_name, plugin_version, files): Wrap = match kind.as_str() {
        "skill" | "agent" | "command" => {
            let plan = json!({"reuse": [{"version_id": version_id, "role": "", "license": license}], "generate": []});
            let reused = builder_pkg::load_reused(conn, store.data_dir(), &plan)?;
            let spec = json!({"title": name, "goal": description});
            let ids = builder_pkg::BuildIds { session_id: "catalog".into(), spec_id: "catalog".into(), plan_id: version_id.into(), version: builder_pkg::FIRST_VERSION.into() };
            let built = builder_pkg::build_files(&ids, &spec, &plan, &json!({"components": []}), &reused)?;
            ("wrapped_component", built.plugin_name, builder_pkg::FIRST_VERSION.to_string(), built.files.into_iter().map(|f| (f.path, f.bytes)).collect())
        }
        "plugin" => {
            let import_id = import_id.ok_or_else(|| unsupported("Di questo plugin Plutonio non ha i file originali."))?;
            let record: Value = serde_json::from_str(&record).unwrap_or_default();
            let root = root_path.or_else(|| record["source"]["path"].as_str().map(str::to_string)).unwrap_or_default();
            let root = root.trim_end_matches(".claude-plugin/plugin.json").trim_matches('/').to_string();
            // «.» è la radice della fonte (voce di marketplace con `source: "./"`).
            let root = if root == "." { String::new() } else { root.trim_start_matches("./").to_string() };
            let prefix = if root.is_empty() { String::new() } else { format!("{root}/") };
            let mut st_ = conn.prepare("SELECT path, entry_kind, blob_hash FROM source_file WHERE import_id = ?1 ORDER BY path").map_err(st)?;
            let rows: Vec<(String, String, Option<String>)> = st_
                .query_map([&import_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(st)?
                .collect::<std::result::Result<_, _>>()
                .map_err(st)?;
            let blobs = plutonio_import::blobs::BlobStore::new(&store.data_dir().join("blobs"));
            // Blueprint 1.1.0 §5.3: i file da copiare devono essere quelli della versione verificata. L'impronta
            // della cartella del plugin si ricalcola dall'elenco dei file e si confronta con quella registrata.
            // Le voci che condividono la cartella con altre (strict: false) hanno un'impronta che include la loro
            // voce di marketplace: per loro vale il controllo file per file qui sotto.
            let shared_dir = record["version"]["host_extras"]["shared_directory"] == true;
            if !shared_dir {
                let mut acc = String::new();
                for (path, _, hash) in rows.iter() {
                    if let (Some(rel), Some(h)) = (path.strip_prefix(&prefix), hash) {
                        acc.push_str(rel);
                        acc.push('\0');
                        acc.push_str(h);
                        acc.push('\n');
                    }
                }
                if plutonio_import::sha256_tagged(acc.as_bytes()) != verified_hash {
                    audit(store, Actor::Plutonio, "install.refused", version_id, AuditOutcome::Denied, json!({"reason": "CONTENT_CHANGED", "version_id": version_id}))?;
                    return Err(err(ErrorCode::DecisionBlocked, "I file del plugin non sono quelli della versione verificata: non si copia.").with_details(json!({"adapter_code": "CONTENT_CHANGED"})));
                }
            }
            // D-40: per un plugin previsto, approvato col consenso permanente, Plutonio adatta la copia ai casi
            // comuni dei repository (collegamenti, voce di marketplace senza plugin.json, versione mancante).
            let granted = plutonio_core::consent::granted(conn, version_id)?;
            let mut files = vec![];
            for (path, entry, hash) in rows {
                let Some(rel) = path.strip_prefix(&prefix) else { continue };
                // `.git/` e le automazioni di GitHub (`.github/`): non servono a Claude Code e non si copiano
                // (insieme di regole 2026-12-08.1: la verifica non le conta tra le parti eseguite).
                if rel.starts_with(".git/") || rel.split('/').any(|d| d == ".github") {
                    continue;
                }
                let Some(hash) = hash.filter(|_| entry == "file") else {
                    if granted {
                        // Collegamenti e cartelle speciali: non servono a Claude Code e non si copiano.
                        continue;
                    }
                    return Err(unsupported(&format!("Il plugin contiene un elemento che Plutonio non ha importato ({rel}): non si può copiare com'è.")));
                };
                let bytes = blobs.read(&hash, 8 * 1024 * 1024).map_err(|_| err(ErrorCode::StorageError, "Un file del plugin non è più nell'archivio di Plutonio."))?;
                // Ogni file deve avere la stessa impronta registrata all'importazione e alla verifica.
                if plutonio_import::sha256_tagged(&bytes) != hash && sha256_hex(&bytes) != hash.trim_start_matches("sha256:") {
                    audit(store, Actor::Plutonio, "install.refused", version_id, AuditOutcome::Denied, json!({"reason": "CONTENT_CHANGED", "version_id": version_id, "path": rel}))?;
                    return Err(err(ErrorCode::DecisionBlocked, format!("Il file {rel} è cambiato dopo la verifica: il plugin non si copia.")).with_details(json!({"adapter_code": "CONTENT_CHANGED"})));
                }
                files.push((rel.to_string(), bytes));
            }
            if granted {
                files = adapt_copied_plugin(files, &name, &description, &record).map_err(|e| {
                    let dup = e.starts_with(DUPLICATE_PREFIX);
                    err(ErrorCode::DecisionBlocked, e).with_details(json!({"adapter_code": "UNSUPPORTED_COMPONENT_TYPE", "duplicate": dup}))
                })?;
                builder_pkg::check_copied_granted(&files).map_err(|e| unsupported(&e.message))?;
            } else {
                builder_pkg::check_copied_plugin(&files).map_err(|e| unsupported(&e.message))?;
            }
            let manifest: Value = files.iter().find(|(p, _)| p == ".claude-plugin/plugin.json").and_then(|(_, b)| serde_json::from_slice(b).ok())
                .ok_or_else(|| unsupported("Il plugin non ha un file .claude-plugin/plugin.json leggibile."))?;
            let pname = manifest["name"].as_str().unwrap_or("").to_string();
            let pver = manifest["version"].as_str().unwrap_or("").to_string();
            if !is_kebab_name(&pname) || !is_semver(&pver) {
                return Err(unsupported("Il plugin non dichiara un nome e una versione nel formato che serve a Plutonio (nome-con-trattini, versione x.y.z): non si può installare com'è."));
            }
            ("plugin_copy", pname, pver, files)
        }
        _ => return Err(unsupported("In questa versione Plutonio installa skill, agenti, comandi e plugin che non contengono programmi.")),
    };
    let id = ulid::Ulid::generate().to_string();
    let staging = format!("install-packages/{id}/{plugin_name}");
    let root = store.data_dir().join(&staging);
    let mut listing = vec![];
    for (rel, bytes) in &files {
        let dst = root.join(rel);
        std::fs::create_dir_all(dst.parent().unwrap()).map_err(AppError::io)?;
        std::fs::write(&dst, bytes).map_err(AppError::io)?;
        listing.push(json!({"path": rel, "sha256": sha256_hex(bytes)}));
    }
    let content_hash = sha256_hex(Value::from(listing.clone()).to_string().as_bytes());
    conn.execute(
        "INSERT INTO wrapped_package (id, version_id, kind, plugin_name, plugin_version, staging_path, files_json, content_hash, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![id, version_id, wrap_kind, plugin_name, plugin_version, staging, Value::from(listing).to_string(), content_hash, now_utc(conn)?],
    )
    .map_err(st)?;
    audit(store, Actor::Plutonio, "install.package_prepared", &id, AuditOutcome::Ok, json!({"version_id": version_id, "kind": wrap_kind, "plugin": plugin_name, "files": files.len()}))?;
    Ok(id)
}

/// Contesto di un piano: il pacchetto (nuovo o attuale), l'installazione attiva, la cartella del progetto.
struct Ctx {
    pkg: Package,
    live: Option<Live>,
    project_path: Option<PathBuf>,
    manual: Vec<String>,
}

fn plan_input(store: &Store, env: &Env, req: &Req, id: &str) -> Result<(PlanInput, Ctx)> {
    let pkg = load_package(store, req.package_id.as_deref().unwrap_or(""))?;
    let live = match &req.current {
        Some(c) => Some(live(store, c)?),
        None => None,
    };
    // T-23: ciò che mette o rimette in funzione il plugin deve essere approvato e senza parti eseguibili.
    let (license_unknown, limits) = if matches!(req.action, Action::Install | Action::Update | Action::RollbackVersion | Action::Enable) {
        let (_, lu, l) = check_installable(store, &pkg.version_id, id)?;
        (lu, l)
    } else {
        (false, vec![])
    };
    if let Some(l) = &live {
        if pkg.plugin_name != l.plugin_name {
            return Err(err(ErrorCode::ValidationFailed, "Il pacchetto nuovo ha un altro nome: non è un aggiornamento di questo plugin."));
        }
        if req.action == Action::Update && pkg.plugin_version == l.plugin_version {
            return Err(err(ErrorCode::ValidationFailed, "Il pacchetto ha la stessa versione di quello installato."));
        }
    }
    let (project_name, project_path) = match &req.project_id {
        Some(p) => {
            let (n, path) = project_dir(store, p)?;
            (Some(n), Some(path))
        }
        None => (None, None),
    };
    let check_policy = !matches!(req.action, Action::Disable | Action::Remove);
    let cur = current(env, &pkg.plugin_name, req.scope, project_path.as_deref(), check_policy)?;
    let plugin_dir = marketplace_dir(store).join("plugins").join(&pkg.plugin_name);
    let manual = live.as_ref().map(|l| manual_changes(&plugin_dir, &l.owned)).unwrap_or_default();
    let prefix = |rel: &str| format!("plugins/{}/{rel}", pkg.plugin_name);
    let files: Vec<(String, String)> = match req.action {
        Action::Install | Action::Update | Action::RollbackVersion => pkg.files.iter().map(|(p, h)| (prefix(p), h.clone())).collect(),
        Action::Remove => live.as_ref().map(|l| l.owned.iter().map(|(p, h)| (prefix(p), h.clone())).collect()).unwrap_or_default(),
        Action::Enable | Action::Disable => vec![],
    };
    let previous_permissions = match (&live, writes_files(req.action) && req.action != Action::Install) {
        (Some(l), true) => {
            let old = load_package(store, &l.package_id)?;
            Some(permissions_of(&old.root, &old.parts))
        }
        _ => None,
    };
    let now = now_utc(store.conn())?;
    let expires: String = store
        .conn()
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now', ?1)", [format!("+{PLAN_VALIDITY_MINUTES} minutes")], |r| r.get(0))
        .map_err(st)?;
    let input = PlanInput {
        id: id.into(),
        action: req.action,
        target_kind: if pkg.id.starts_with("w:") { "component_version" } else { "generated_package" },
        version_id: pkg.version_id.clone(),
        package_id: Some(pkg.id.clone()).filter(|p| !p.starts_with("w:")),
        plugin_name: pkg.plugin_name.clone(),
        plugin_version: pkg.plugin_version.clone(),
        previous_version: live.as_ref().filter(|_| matches!(req.action, Action::Update | Action::RollbackVersion)).map(|l| l.plugin_version.clone()),
        what_it_does: pkg.description.clone(),
        scope: req.scope,
        project_id: req.project_id.clone(),
        project_name,
        runtime_version: cur.runtime,
        config_dir_source: env.config.as_ref().map(|c| c.source).unwrap_or("default"),
        marketplace_path: marketplace_dir(store).display().to_string(),
        user_settings: cur.user_settings,
        local_settings: cur.local_settings,
        marketplace_known: cur.marketplace_known,
        remove_marketplace: req.action == Action::Remove && cur.marketplace_known && last_of_plutonio(store, req.current.as_deref())?,
        installed_enabled: cur.installed_enabled,
        files,
        parts: pkg.parts.clone(),
        permissions: permissions_of(&pkg.root, &pkg.parts),
        previous_permissions,
        license_unknown,
        user_limits: limits,
        manually_changed: manual.iter().map(|r| prefix(r)).collect(),
        profile_confirm: profile_confirm(store, req)?,
        standing_consent: plutonio_core::consent::granted(store.conn(), &pkg.version_id)?,
        created_at: now,
        expires_at: expires,
    };
    Ok((input, Ctx { pkg, live, project_path, manual }))
}

/// Vero se, tolta questa, non resta nessun'altra installazione di Plutonio e il marketplace l'ha aggiunto
/// Plutonio: allora la rimozione toglie anche il marketplace dalle impostazioni di Claude Code.
fn last_of_plutonio(store: &Store, current: Option<&str>) -> Result<bool> {
    let added: Option<String> = store.conn().query_row("SELECT value FROM marketplace_state WHERE key = 'added_by_plutonio'", [], |r| r.get(0)).optional().map_err(st)?;
    if added.as_deref() != Some("1") {
        return Ok(false);
    }
    Ok(list_current(store)?.iter().all(|i| i["installation_id"].as_str() == current))
}

/// Il profilo di autonomia in vigore (generale, o del progetto se più prudente) chiede una conferma
/// in più per questa azione? Rimozione e ritorno alla versione precedente la chiedono comunque.
fn profile_confirm(store: &Store, req: &Req) -> Result<bool> {
    let profile = policy::effective_profile(store.conn(), req.project_id.as_deref())?;
    Ok(match req.action {
        Action::Install | Action::Enable | Action::Update | Action::Disable => {
            policy::effect_for(profile, &format!("install.{}", req.action.as_str())) == policy::Effect::Ask
        }
        Action::Remove | Action::RollbackVersion => false,
    })
}

/// Permessi dichiarati dal pacchetto: strumenti degli agent e host di rete del manifest.
pub fn permissions_of(root: &Path, parts: &[Part]) -> Vec<Permission> {
    let mut out = vec![];
    for p in parts.iter().filter(|p| p.kind == "agent") {
        let text = std::fs::read_to_string(root.join("agents").join(format!("{}.md", p.name))).unwrap_or_default();
        if let Some(line) = text.lines().find(|l| l.trim_start().starts_with("tools:")) {
            let tools = line.trim_start().trim_start_matches("tools:").trim().trim_matches('"').to_string();
            let write = ["Write", "Edit", "Bash", "NotebookEdit"].iter().any(|t| tools.contains(t));
            out.push(Permission {
                action: if write { "write".into() } else { "read".into() },
                scope: format!("agent {}: {tools}", p.name),
                reason: "strumenti che l'agente può usare in Claude Code".into(),
            });
        }
    }
    if let Some(hosts) = read_json(&root.join(".claude-plugin/plugin.json")).value().and_then(|m| m["network"]["hosts"].as_array().cloned()) {
        for h in hosts.iter().filter_map(Value::as_str) {
            out.push(Permission { action: "network".into(), scope: h.into(), reason: "sito Internet dichiarato nel file di descrizione".into() });
        }
    }
    out
}

/// Prepara un'operazione: controlli, piano e anteprima. Non modifica nulla fuori dal database di Plutonio.
pub fn prepare(store: &mut Store, env: &Env, request: Request) -> Result<Prepared> {
    let req = to_req(store, request)?;
    let id = ulid::Ulid::generate().to_string();
    let (input, ctx) = plan_input(store, env, &req, &id)?;
    let (plan, preview) = plan::build(&input).map_err(|e| err(ErrorCode::ValidationFailed, e.message).with_details(json!({"adapter_code": e.code})))?;
    let needs = preview["confirmation"]["needed"] == true;
    let action = req.action.as_str();
    let tx = store.conn_mut().transaction().map_err(st)?;
    tx.execute(
        "INSERT INTO install_plan (id, action, target_kind, version_id, package_id, wrapped_id, plugin_name, plugin_version, scope, project_id,
           plan_json, preview_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES (?1,?2,?15,?3,?4,?16,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        params![id, action, ctx.pkg.version_id, Some(&ctx.pkg.id).filter(|p| !p.starts_with("w:")), ctx.pkg.plugin_name, ctx.pkg.plugin_version, req.scope.as_str(), req.project_id, plan.to_string(), preview.to_string(),
            plan["plan_hash"].as_str(), needs as i64, plan["created_at"].as_str(), plan["expires_at"].as_str(),
            if ctx.pkg.id.starts_with("w:") { "component_version" } else { "generated_package" }, ctx.pkg.id.strip_prefix("w:")],
    )
    .map_err(st)?;
    let inst_id = ulid::Ulid::generate().to_string();
    tx.execute(
        "INSERT INTO installation (id, plan_id, action, previous_installation_id, started_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![inst_id, id, action, req.current, plan["created_at"].as_str()],
    )
    .map_err(st)?;
    tx.execute("UPDATE installation SET state = 'awaiting_approval' WHERE id = ?1", [&inst_id]).map_err(st)?;
    tx.commit().map_err(st)?;
    audit(store, Actor::Plutonio, "install.planned", &inst_id, AuditOutcome::Ok, json!({"action": action, "plan_hash": plan["plan_hash"], "plugin": ctx.pkg.plugin_name, "scope": req.scope.as_str(), "needs_confirmation": needs, "manual_changes": ctx.manual}))?;
    let file_changes = match &ctx.live {
        Some(l) if writes_files(req.action) => {
            let mut out: Vec<Value> = ctx.pkg.files.iter().map(|(p, h)| {
                let change = match l.owned.iter().find(|(q, _)| q == p) {
                    None => "added",
                    Some((_, old)) if old != h => "changed",
                    Some(_) => "unchanged",
                };
                json!({"path": p, "change": change})
            }).collect();
            out.extend(l.owned.iter().filter(|(q, _)| !ctx.pkg.files.iter().any(|(p, _)| p == q)).map(|(q, _)| json!({"path": q, "change": "removed"})));
            json!(out)
        }
        _ => json!([]),
    };
    Ok(Prepared { installation_id: inst_id, plan, preview, file_changes })
}

/// Prepara l'installazione di un pacchetto generato (scorciatoia di [`prepare`]).
pub fn prepare_install(store: &mut Store, env: &Env, package_id: &str, scope: Scope, project_id: Option<&str>) -> Result<Prepared> {
    prepare(store, env, Request::Install { package_id, scope, project_id })
}

/// L'utente conferma il piano che ha visto (o preme il pulsante quando la conferma non serve).
/// L'approvazione è legata all'impronta, vale una volta e scade con il piano.
pub fn approve(store: &mut Store, installation_id: &str, seen_plan_hash: &str) -> Result<String> {
    let (plan_id, hash, expires, state, approval): (String, String, String, String, Option<String>) = store
        .conn()
        .query_row(
            "SELECT p.id, p.plan_hash, p.expires_at, i.state, i.approval_id FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1",
            [installation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(st)?
        .ok_or_else(|| err(ErrorCode::NotFound, "Installazione non trovata."))?;
    if approval.is_some() || state != "awaiting_approval" {
        return Err(err(ErrorCode::Conflict, "Questa operazione è già stata confermata o non aspetta conferme."));
    }
    if hash != seen_plan_hash {
        audit(store, Actor::User, "install.approval", installation_id, AuditOutcome::Denied, json!({"reason": "PLAN_HASH_MISMATCH"}))?;
        return Err(err(ErrorCode::ApprovalMismatch, "Il piano è cambiato da quando l'hai visto: rivedi l'anteprima.").with_details(json!({"adapter_code": "PLAN_HASH_MISMATCH"})));
    }
    let now = now_utc(store.conn())?;
    if now > expires {
        return Err(err(ErrorCode::ApprovalMismatch, "L'anteprima è scaduta: preparane una nuova.").with_details(json!({"adapter_code": "PLAN_HASH_MISMATCH"})));
    }
    let id = ulid::Ulid::generate().to_string();
    let tx = store.conn_mut().transaction().map_err(st)?;
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at, expires_at)
         VALUES (?1, 'install_plan', ?2, ?3, 'approved', 'user', ?4, ?5)",
        params![id, plan_id, hash, now, expires],
    )
    .map_err(st)?;
    tx.execute("UPDATE installation SET approval_id = ?1 WHERE id = ?2", params![id, installation_id]).map_err(st)?;
    tx.commit().map_err(st)?;
    audit(store, Actor::User, "install.approval", installation_id, AuditOutcome::Ok, json!({"approval_id": id, "plan_hash": hash}))?;
    Ok(id)
}

/// Dopo il gesto dell'utente («Installa», «Disattiva»…): se il piano non richiede conferme, il gesto
/// stesso vale come approvazione e l'operazione parte; altrimenti si ferma e dice quali conferme servono.
pub fn run_if_allowed(store: &mut Store, env: &Env, installation_id: &str) -> Result<Value> {
    let (hash, needs, preview): (String, i64, String) = store
        .conn()
        .query_row(
            "SELECT p.plan_hash, p.needs_confirmation, p.preview_json FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1",
            [installation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(st)?
        .ok_or_else(|| err(ErrorCode::NotFound, "Installazione non trovata."))?;
    if needs == 1 {
        let preview: Value = serde_json::from_str(&preview).unwrap_or_default();
        let reasons = preview["confirmation"]["reasons"].clone();
        audit(store, Actor::Plutonio, "install.confirmation_required", installation_id, AuditOutcome::Denied, json!({"reasons": reasons}))?;
        return Err(err(ErrorCode::ApprovalRequired, "Questa operazione aspetta la tua conferma.").with_details(json!({"reasons": reasons, "plan_hash": hash})));
    }
    approve(store, installation_id, &hash)?;
    execute(store, env, installation_id)
}

fn set_state(store: &Store, id: &str, state: &str) -> Result<()> {
    store.conn().execute("UPDATE installation SET state = ?1 WHERE id = ?2", params![state, id]).map_err(|e| {
        err(ErrorCode::InvalidTransition, format!("Passaggio di stato non ammesso verso «{state}»: {e}"))
    })?;
    Ok(())
}

fn step(store: &Store, id: &str, seq: i64, kind: &str, status: &str, out: Option<&CliOutput>) -> Result<()> {
    let masker = store.masker();
    let result = out.map(|o| {
        json_line(o).map(|v| masker.mask_value(&v).to_string()).unwrap_or_else(|| masker.mask_text(o.stdout.trim().lines().next().unwrap_or("")))
    });
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute(
            "INSERT INTO installation_step (installation_id, seq, kind, status, exit_code, result_json, started_at, finished_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?7)
             ON CONFLICT(installation_id, seq) DO UPDATE SET status = excluded.status, exit_code = COALESCE(excluded.exit_code, exit_code),
               result_json = COALESCE(excluded.result_json, result_json), finished_at = excluded.finished_at",
            params![id, seq, kind, status, out.and_then(|o| o.code), result, now],
        )
        .map_err(st)?;
    Ok(())
}

/// Copia di sicurezza di un file di impostazioni, verificata rileggendola.
struct Backup {
    kind: &'static str,
    path: PathBuf,
    before: Option<Vec<u8>>,
    before_value: Option<Value>,
}

fn backup_file(store: &Store, plan_id: &str, kind: &'static str, path: &Path) -> Result<Backup> {
    let id = ulid::Ulid::generate().to_string();
    let now = now_utc(store.conn())?;
    let (before, value) = match read_json(path) {
        FileState::Absent => (None, None),
        FileState::Json { bytes, value, .. } => (Some(bytes), Some(value)),
        FileState::Unreadable { reason } => return Err(err(ErrorCode::BackupFailed, format!("Copia di sicurezza impossibile: {reason}"))),
    };
    match &before {
        None => {
            store.conn().execute(
                "INSERT INTO settings_backup (id, plan_id, file_kind, existed, verified, created_at) VALUES (?1,?2,?3,0,1,?4)",
                params![id, plan_id, kind, now],
            ).map_err(st)?;
        }
        Some(bytes) => {
            let rel = format!("{BACKUP_DIR}/{plan_id}/{kind}.json");
            let dest = store.data_dir().join(&rel);
            std::fs::create_dir_all(dest.parent().unwrap()).map_err(AppError::io)?;
            std::fs::write(&dest, bytes).map_err(|e| err(ErrorCode::BackupFailed, e.to_string()))?;
            let again = std::fs::read(&dest).map_err(|e| err(ErrorCode::BackupFailed, e.to_string()))?;
            if &again != bytes {
                return Err(err(ErrorCode::BackupUnverified, "La copia di sicurezza non coincide con l'originale."));
            }
            store.conn().execute(
                "INSERT INTO settings_backup (id, plan_id, file_kind, existed, sha256, blob_path, verified, created_at) VALUES (?1,?2,?3,1,?4,?5,1,?6)",
                params![id, plan_id, kind, sha256_hex(bytes), rel, now],
            ).map_err(st)?;
        }
    }
    Ok(Backup { kind, path: path.to_path_buf(), before, before_value: value })
}

fn copy_tree(from: &Path, to: &Path, files: &[(String, String)]) -> std::result::Result<(), String> {
    for (rel, want) in files {
        let src = from.join(rel);
        let bytes = std::fs::read(&src).map_err(|e| format!("{rel}: {e}"))?;
        if &sha256_hex(&bytes) != want {
            return Err(format!("{rel} è cambiato dopo la verifica"));
        }
        let dst = to.join(rel);
        std::fs::create_dir_all(dst.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&dst).map_err(|e| format!("{rel}: {e}"))?;
        std::io::Write::write_all(&mut f, &bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Indice del marketplace di Plutonio: un plugin per ogni cartella in `plugins/`.
pub fn write_marketplace_index(mk: &Path) -> std::io::Result<()> {
    let mut plugins = vec![];
    if let Ok(rd) = std::fs::read_dir(mk.join("plugins")) {
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.join(".claude-plugin/plugin.json").is_file()).collect();
        dirs.sort();
        for d in dirs {
            let m = read_json(&d.join(".claude-plugin/plugin.json"));
            let Some(m) = m.value() else { continue };
            let Some(name) = m["name"].as_str() else { continue };
            let desc = m["description"].as_str().unwrap_or("Plugin creato con Plutonio");
            plugins.push(json!({"name": name, "source": format!("./plugins/{name}"), "description": desc}));
        }
    }
    std::fs::create_dir_all(mk.join(".claude-plugin"))?;
    let manifest = json!({
        "name": MARKETPLACE,
        "description": "Elenco locale dei plugin installati da Plutonio. Gestito da Plutonio: non modificare a mano.",
        "owner": {"name": "Plutonio"},
        "plugins": plugins,
    });
    std::fs::write(mk.join(".claude-plugin/marketplace.json"), serde_json::to_vec_pretty(&manifest)?)
}

/// Toglie i file con l'impronta registrata; quelli cambiati restano. Restituisce (tolti, lasciati).
fn remove_owned(dir: &Path, files: &[(String, String)]) -> (Vec<String>, Vec<String>) {
    let (mut removed, mut kept) = (vec![], vec![]);
    for (rel, want) in files {
        let p = dir.join(rel);
        match std::fs::read(&p) {
            Ok(b) if &sha256_hex(&b) == want => {
                if std::fs::remove_file(&p).is_ok() {
                    removed.push(rel.clone());
                }
            }
            Ok(_) => kept.push(rel.clone()),
            Err(_) => {}
        }
    }
    // Cartelle rimaste vuote, dalla più profonda, fino alla cartella del plugin compresa.
    let mut dirs: Vec<PathBuf> = files.iter().filter_map(|(r, _)| dir.join(r).parent().map(Path::to_path_buf)).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let mut cur = d.as_path();
        while cur.starts_with(dir) {
            if std::fs::remove_dir(cur).is_err() || cur == dir {
                break;
            }
            cur = match cur.parent() {
                Some(p) => p,
                None => break,
            };
        }
    }
    (removed, kept)
}

/// Riga `--json` della risposta di Claude Code (la prima riga di stdout che è un oggetto JSON).
fn json_line(out: &CliOutput) -> Option<Value> {
    out.stdout.lines().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok().filter(Value::is_object))
}

fn ok_json(out: &CliOutput) -> bool {
    out.code == Some(0) && !out.timed_out && json_line(out).is_some_and(|v| v["outcome"] == "ok")
}

/// Un contrario è riuscito anche se trova la cosa già fatta («not_installed», «already_in_goal_state»).
fn undone(out: &CliOutput) -> bool {
    ok_json(out)
        || (!out.timed_out && json_line(out).is_some_and(|v| matches!(v["failureCode"].as_str(), Some("not_installed" | "already_in_goal_state"))))
}

/// id, piano, impronta, azione, ambito, progetto, approvazione, stato, installazione precedente, pacchetto.
type PlanRow = (String, String, String, String, String, Option<String>, Option<String>, String, Option<String>, Option<String>);

/// Esegue un'operazione approvata. Restituisce lo stato finale e i dettagli.
pub fn execute(store: &mut Store, env: &Env, installation_id: &str) -> Result<Value> {
    let (plan_id, plan_json, hash, action, scope, project_id, approval, state, previous, package_id): PlanRow = store
        .conn()
        .query_row(
            "SELECT p.id, p.plan_json, p.plan_hash, p.action, p.scope, p.project_id, i.approval_id, i.state, i.previous_installation_id, COALESCE(p.package_id, 'w:' || p.wrapped_id)
             FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1",
            [installation_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)),
        )
        .optional()
        .map_err(st)?
        .ok_or_else(|| err(ErrorCode::NotFound, "Installazione non trovata."))?;
    if state != "awaiting_approval" {
        return Err(err(ErrorCode::Conflict, "Questa operazione non è in attesa."));
    }
    if approval.is_none() {
        return Err(err(ErrorCode::ApprovalRequired, "Serve la tua conferma."));
    }
    // Un'operazione alla volta su Claude Code (blueprint §2).
    let busy: i64 = store
        .conn()
        .query_row(
            "SELECT count(*) FROM installation WHERE id <> ?1 AND state IN ('staging','validating','applying','health_check','rollback_pending','removing')",
            [installation_id],
            |r| r.get(0),
        )
        .map_err(st)?;
    if busy > 0 {
        return Err(err(ErrorCode::Conflict, "C'è già un'altra operazione in corso su Claude Code: aspetta che finisca."));
    }
    let action = action_of(&action);
    let req = Req { action, package_id, current: previous, scope: scope_of(&scope), project_id };
    let scope = req.scope;
    let plan: Value = serde_json::from_str(&plan_json).map_err(|e| err(ErrorCode::Internal, e.to_string()))?;

    // Il mondo è ancora quello del piano? Si ricalcola il piano e si confronta l'impronta.
    let fail = |store: &mut Store, code: &str, msg: String| -> Result<Value> {
        let e = json!({"code": code, "message": msg});
        store.conn().execute("UPDATE installation SET state = 'failed', error_json = ?1, finished_at = ?2 WHERE id = ?3",
            params![e.to_string(), now_utc(store.conn())?, installation_id]).map_err(st)?;
        audit(store, Actor::Plutonio, "install.failed", installation_id, AuditOutcome::Failed, e.clone())?;
        Ok(json!({"state": "failed", "error": e}))
    };
    let ctx = match plan_input(store, env, &req, &plan_id).and_then(|(input, ctx)| {
        plan::build(&input).map(|(p, _)| (p, ctx)).map_err(|e| err(ErrorCode::ValidationFailed, e.message))
    }) {
        Ok((p, ctx)) if p["plan_hash"] == hash.as_str() => ctx,
        Ok(_) => return fail(store, "PLAN_HASH_MISMATCH", "Qualcosa è cambiato dopo la tua conferma (impostazioni di Claude Code, file del plugin o pacchetto): serve una nuova anteprima.".into()),
        Err(e) => {
            let code = e.details["adapter_code"].as_str().unwrap_or("VALIDATION_FAILED").to_string();
            return fail(store, &code, e.message);
        }
    };
    let pkg = &ctx.pkg;
    let project_path = ctx.project_path.clone();

    // Copia di sicurezza.
    set_state(store, installation_id, "staging")?;
    let mut backups = vec![backup_file(store, &plan_id, "user_settings", &user_settings_path(env)?)?];
    if let Some(p) = &project_path {
        backups.push(backup_file(store, &plan_id, "project_local_settings", &p.join(".claude/settings.local.json"))?);
    }
    store.conn().execute("UPDATE installation SET backup_verified = 1 WHERE id = ?1", [installation_id]).map_err(st)?;

    // Preparazione e verifica nel profilo separato (solo quando arrivano file nuovi).
    if writes_files(action) {
        let staging = store.data_dir().join(STAGING_DIR).join(installation_id);
        let staged = staging.join(&pkg.plugin_name);
        if let Err(e) = copy_tree(&pkg.root, &staged, &pkg.files) {
            let _ = std::fs::remove_dir_all(&staging);
            return fail_after(store, installation_id, "VALIDATION_FAILED", e, vec![]);
        }
        set_state(store, installation_id, "validating")?;
        let work = staging.join("work");
        // D-40: un plugin previsto copiato com'è passa il controllo ufficiale senza `--strict` (gli avvisi
        // dell'autore, come un `author` mancante, non lo fermano); i pacchetti di Plutonio restano severi.
        let copied: bool = store
            .conn()
            .query_row("SELECT EXISTS(SELECT 1 FROM wrapped_package WHERE version_id = ?1 AND kind = 'plugin_copy')", [&pkg.version_id], |r| r.get(0))
            .map_err(st)?;
        let strict = !(copied && plutonio_core::consent::granted(store.conn(), &pkg.version_id)?);
        let v = validate_with(env.cli, &staged, &work, env.timeout, strict);
        let t = trial_install(env.cli, &staged, &pkg.plugin_name, &pkg.description, &work, env.timeout);
        let _ = std::fs::remove_dir_all(&staging);
        if v["status"] != "ok" || t["status"] != "ok" {
            let why = failure_hint(&v, &t);
            let msg = if why.is_empty() {
                "Il controllo ufficiale o la prova nel profilo separato non sono riusciti.".to_string()
            } else {
                format!("Il controllo ufficiale o la prova nel profilo separato non sono riusciti. Claude Code dice: {why}")
            };
            let mut r = fail_after(store, installation_id, "VALIDATION_FAILED", msg, vec![])?;
            r["validation"] = json!({"validate": v, "trial_install": t});
            return Ok(r);
        }
    } else {
        set_state(store, installation_id, "validating")?;
    }

    // Applicazione passo per passo.
    set_state(store, installation_id, "applying")?;
    store.conn().execute("UPDATE approval SET consumed_at = ?1 WHERE id = ?2", params![now_utc(store.conn())?, approval]).map_err(st)?;
    let mk = marketplace_dir(store);
    let plugin_dir = mk.join("plugins").join(&pkg.plugin_name);
    // Versione precedente (aggiornamenti): spostata nei dati di Plutonio, mai cancellata durante l'operazione.
    let kept_dir = store.data_dir().join("install-versions").join(installation_id).join(&pkg.plugin_name);
    let new_files: Vec<(String, String)> = pkg.files.clone();
    let live_owned: Vec<(String, String)> = ctx.live.as_ref().map(|l| l.owned.clone()).unwrap_or_default();
    let index_before = std::fs::read(mk.join(".claude-plugin/marketplace.json")).ok();
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let scoped = target_for(env, scope, project_path.as_deref());
    let id = (pkg.plugin_name.clone(), MARKETPLACE.to_string());
    let cmd = |kind: &str| -> Option<(PluginCommand, &CliTarget)> {
        let (plugin, marketplace) = id.clone();
        Some(match kind {
            "marketplace_add" => (PluginCommand::MarketplaceAddUser(mk.clone()), &base),
            "marketplace_remove" => (PluginCommand::MarketplaceRemove(MARKETPLACE.into()), &base),
            "plugin_install" => (PluginCommand::InstallScoped { plugin, marketplace, scope }, &scoped),
            "plugin_uninstall" => (PluginCommand::Uninstall { plugin, marketplace, scope }, &scoped),
            "plugin_update" => (PluginCommand::Update { plugin, marketplace, scope }, &scoped),
            "plugin_enable" => (PluginCommand::Enable { plugin, marketplace, scope }, &scoped),
            "plugin_disable" => (PluginCommand::Disable { plugin, marketplace, scope }, &scoped),
            _ => return None,
        })
    };
    let mut done: Vec<(i64, String)> = vec![];
    let mut failure: Option<String> = None;
    let mut removed_files: Vec<String> = vec![];
    let mut left_files: Vec<String> = vec![];
    for o in plan["operations"].as_array().cloned().unwrap_or_default() {
        let seq = o["seq"].as_i64().unwrap_or(0);
        let kind = o["kind"].as_str().unwrap_or("").to_string();
        step(store, installation_id, seq, &kind, "pending", None)?;
        if env.fail_at == Some(kind.as_str()) {
            step(store, installation_id, seq, &kind, "failed", None)?;
            failure = Some(format!("errore simulato al passo {kind}"));
            break;
        }
        let res: std::result::Result<Option<CliOutput>, String> = match kind.as_str() {
            "write_marketplace_files" => {
                if plugin_dir.exists() && action == Action::Install {
                    Err("nell'elenco di plugin di Plutonio c'è già una cartella con questo nome".into())
                } else {
                    let moved = if plugin_dir.exists() {
                        std::fs::create_dir_all(kept_dir.parent().unwrap()).and_then(|_| std::fs::rename(&plugin_dir, &kept_dir)).map_err(|e| e.to_string())
                    } else {
                        Ok(())
                    };
                    moved.and_then(|_| copy_tree(&pkg.root, &plugin_dir, &new_files)).map(|_| None)
                }
            }
            "update_marketplace_index" => write_marketplace_index(&mk).map(|_| None).map_err(|e| e.to_string()),
            "remove_marketplace_files" => {
                let (removed, kept) = remove_owned(&plugin_dir, &live_owned);
                removed_files = removed;
                left_files = kept;
                write_marketplace_index(&mk).map(|_| None).map_err(|e| e.to_string())
            }
            other => match cmd(other) {
                Some((c, t)) => run(env, &c, t).map(Some).map_err(|e| e.message),
                None => Err(format!("operazione non prevista: {other}")),
            },
        };
        match res {
            Ok(Some(out)) if !ok_json(&out) => {
                step(store, installation_id, seq, &kind, "failed", Some(&out))?;
                // Il comando è fallito ma potrebbe aver lasciato qualcosa: tentativo prudente di annullarlo.
                // Che cosa resta davvero lo dice poi il confronto con la copia di sicurezza.
                let undo = match kind.as_str() {
                    "plugin_install" => cmd("plugin_uninstall"),
                    "marketplace_add" => cmd("marketplace_remove"),
                    _ => None,
                };
                if let Some((c, t)) = undo {
                    let _ = run(env, &c, t);
                }
                failure = Some(format!("{kind}: Claude Code ha risposto con un errore"));
                break;
            }
            Ok(out) => {
                step(store, installation_id, seq, &kind, "ok", out.as_ref())?;
                let now = now_utc(store.conn())?;
                if kind == "write_marketplace_files" {
                    for (rel, h) in &new_files {
                        let size = std::fs::metadata(plugin_dir.join(rel)).map(|m| m.len()).unwrap_or(0) as i64;
                        store.conn().execute(
                            "INSERT INTO owned_file (installation_id, path, operation, sha256_after, size, recorded_at) VALUES (?1,?2,'created',?3,?4,?5)",
                            params![installation_id, format!("plugins/{}/{rel}", pkg.plugin_name), h, size, now],
                        ).map_err(st)?;
                    }
                }
                if kind == "remove_marketplace_files" {
                    for rel in &removed_files {
                        let h = live_owned.iter().find(|(r, _)| r == rel).map(|(_, h)| h.clone()).unwrap_or_default();
                        store.conn().execute(
                            "INSERT INTO owned_file (installation_id, path, operation, sha256_after, size, recorded_at) VALUES (?1,?2,'removed',?3,0,?4)",
                            params![installation_id, format!("plugins/{}/{rel}", pkg.plugin_name), h, now],
                        ).map_err(st)?;
                    }
                }
                if kind == "marketplace_remove" {
                    store.conn().execute("DELETE FROM marketplace_state", []).map_err(st)?;
                }
                if kind == "marketplace_add" {
                    for (k, v) in [("added_by_plutonio", "1".to_string()), ("added_at", now.clone()), ("path", mk.display().to_string())] {
                        store.conn().execute("INSERT INTO marketplace_state (key, value, updated_at) VALUES (?1,?2,?3) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at", params![k, v, now]).map_err(st)?;
                    }
                }
                done.push((seq, kind));
            }
            Err(e) => {
                step(store, installation_id, seq, &kind, "failed", None)?;
                if kind == "write_marketplace_files" && !e.contains("esiste già") {
                    remove_owned(&plugin_dir, &new_files);
                    if kept_dir.exists() && !plugin_dir.exists() {
                        let _ = std::fs::rename(&kept_dir, &plugin_dir);
                    }
                }
                failure = Some(format!("{kind}: {e}"));
                break;
            }
        }
    }

    if failure.is_none() {
        set_state(store, installation_id, "health_check")?;
        let comps: Vec<String> = pkg.parts.iter().map(|p| p.name.clone()).collect();
        // File attesi: quelli nuovi; per riattivare e disattivare quelli registrati, tranne i cambiati a mano
        // che hai già visto nell'anteprima.
        let expected_files: Vec<(String, String)> = if writes_files(action) {
            new_files.clone()
        } else {
            live_owned.iter().filter(|(r, _)| !ctx.manual.contains(r)).cloned().collect()
        };
        let h = if env.fail_at == Some("health_check") {
            json!({"status": "failed", "data": {"checks": [{"name": "listed", "ok": false, "detail": "errore simulato"}]}})
        } else if action == Action::Remove {
            removed_check(env, &scoped, &pkg.plugin_name, scope, project_path.as_deref(), &plugin_dir, &live_owned, &left_files)
        } else {
            let want = Expected {
                plugin: &pkg.plugin_name,
                version: &pkg.plugin_version,
                scope,
                project_dir: project_path.as_deref(),
                enabled: action != Action::Disable,
                components: &comps,
                plugin_dir: &plugin_dir,
                files: &expected_files,
            };
            environment::health_check(env.cli, &scoped, &want, env.timeout)
        };
        let health = json!({"status": h["status"], "checks": h["data"]["checks"], "checked_at": now_utc(store.conn())?});
        store.conn().execute("UPDATE installation SET health_json = ?1, health_status = ?2 WHERE id = ?3",
            params![health.to_string(), h["status"].as_str(), installation_id]).map_err(st)?;
        if h["status"] == "ok" {
            let final_state = match action {
                Action::Disable => "disabled",
                Action::Remove => "removed",
                _ => "installed",
            };
            set_state(store, installation_id, final_state)?;
            store.conn().execute("UPDATE installation SET finished_at = ?1 WHERE id = ?2", params![now_utc(store.conn())?, installation_id]).map_err(st)?;
            // La versione precedente spostata si tiene solo se conteneva file cambiati a mano (T-11).
            let mut kept_note = None;
            if kept_dir.exists() {
                if ctx.manual.is_empty() {
                    let _ = std::fs::remove_dir_all(kept_dir.parent().unwrap());
                } else {
                    kept_note = Some(kept_dir.display().to_string());
                }
            }
            audit(store, Actor::Plutonio, &format!("install.{final_state}"), installation_id, AuditOutcome::Ok,
                json!({"action": action.as_str(), "plugin": pkg.plugin_name, "scope": scope.as_str(), "plan_hash": hash, "files_left": left_files}))?;
            let mut out = json!({"state": final_state, "health": health, "reload_hint": "Le sessioni di Claude Code già aperte vedono il cambiamento dopo /reload-plugins o un riavvio."});
            if !left_files.is_empty() {
                out["files_left"] = json!(left_files);
            }
            if let Some(k) = kept_note {
                out["previous_version_kept_at"] = json!(k);
            }
            return Ok(out);
        }
        failure = Some("il controllo dopo l'operazione non è riuscito".into());
    }

    // Ritorno indietro: contrari in ordine inverso.
    let reason = failure.unwrap_or_default();
    store.conn().execute("UPDATE installation SET state = 'failed', error_json = ?1 WHERE id = ?2",
        params![json!({"code": "APPLY_FAILED", "message": reason}).to_string(), installation_id]).map_err(st)?;
    set_state(store, installation_id, "rollback_pending")?;
    let mut remaining: Vec<String> = vec![];
    let mut reupdate: Option<i64> = None;
    let cli_undo = |kind: &str| -> std::result::Result<(), String> {
        let (c, t) = cmd(kind).ok_or("comando sconosciuto")?;
        run(env, &c, t).map_err(|e| e.message).and_then(|o| if undone(&o) { Ok(()) } else { Err(format!("«{kind}» non riuscito")) })
    };
    for (seq, kind) in done.iter().rev() {
        let res: std::result::Result<(), String> = match kind.as_str() {
            "plugin_install" => cli_undo("plugin_uninstall"),
            "plugin_uninstall" => cli_undo("plugin_install"),
            "plugin_enable" => cli_undo("plugin_disable"),
            "plugin_disable" => cli_undo("plugin_enable"),
            "plugin_update" => {
                // Si riallinea dopo aver rimesso i file della versione precedente.
                reupdate = Some(*seq);
                continue;
            }
            "marketplace_remove" => cli_undo("marketplace_add").map(|_| {
                let now = now_utc(store.conn()).unwrap_or_default();
                for (k, v) in [("added_by_plutonio", "1".to_string()), ("added_at", now.clone()), ("path", mk.display().to_string())] {
                    let _ = store.conn().execute("INSERT INTO marketplace_state (key, value, updated_at) VALUES (?1,?2,?3) ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at", params![k, v, now]);
                }
            }),
            "marketplace_add" => cli_undo("marketplace_remove").map(|_| {
                let _ = store.conn().execute("DELETE FROM marketplace_state", []);
            }),
            "update_marketplace_index" => match &index_before {
                Some(b) => std::fs::write(mk.join(".claude-plugin/marketplace.json"), b).map_err(|e| e.to_string()),
                None => std::fs::remove_file(mk.join(".claude-plugin/marketplace.json")).map_err(|e| e.to_string()),
            },
            "write_marketplace_files" => {
                let (_, kept) = remove_owned(&plugin_dir, &new_files);
                if !kept.is_empty() {
                    Err(format!("file lasciati: {kept:?}"))
                } else if kept_dir.exists() {
                    std::fs::rename(&kept_dir, &plugin_dir).map_err(|e| e.to_string()).map(|_| {
                        let _ = std::fs::remove_dir_all(kept_dir.parent().unwrap());
                    })
                } else {
                    Ok(())
                }
            }
            "remove_marketplace_files" => {
                // I file tolti si rimettono dal pacchetto, con l'impronta registrata.
                let back: Vec<(String, String)> = live_owned.iter().filter(|(r, _)| removed_files.contains(r)).cloned().collect();
                copy_tree(&pkg.root, &plugin_dir, &back).and_then(|_| write_marketplace_index(&mk).map_err(|e| e.to_string()))
            }
            _ => Ok(()),
        };
        match res {
            Ok(()) => step(store, installation_id, *seq, kind, "compensated", None)?,
            Err(e) => {
                step(store, installation_id, *seq, kind, "compensation_failed", None)?;
                remaining.push(format!("Non è stato possibile annullare «{kind}»: {e}"));
            }
        }
    }
    if let Some(seq) = reupdate {
        match cli_undo("plugin_update") {
            Ok(()) => step(store, installation_id, seq, "plugin_update", "compensated", None)?,
            Err(e) => {
                step(store, installation_id, seq, "plugin_update", "compensation_failed", None)?;
                remaining.push(format!("Non è stato possibile riportare Claude Code alla versione precedente: {e}"));
            }
        }
    }
    // Confronto sul contenuto con le copie di sicurezza.
    for b in &backups {
        let now_state = read_json(&b.path);
        let equivalent = settings_equivalent(b.before_value.as_ref(), now_state.value());
        if equivalent {
            // File creato da Claude Code e rimasto con il solo oggetto vuoto: torna com'era (assente).
            if b.before.is_none() && b.kind == "project_local_settings" && now_state.value() == Some(&json!({"enabledPlugins": {}})) {
                let _ = std::fs::remove_file(&b.path);
            }
            continue;
        }
        remaining.push(format!(
            "Il file {} è diverso da com'era prima dell'operazione: è stato cambiato da qualcun altro nel frattempo, quindi Plutonio non lo sovrascrive. La copia di sicurezza è nei dati di Plutonio ({BACKUP_DIR}/{plan_id}).",
            b.path.display()
        ));
    }
    let (final_state, code) = if remaining.is_empty() { ("rolled_back", "APPLY_FAILED") } else { ("recovery_required", "ROLLBACK_INCOMPLETE") };
    let e = json!({"code": code, "message": reason});
    store.conn().execute(
        "UPDATE installation SET state = ?1, error_json = ?2, remaining_json = ?3, finished_at = ?4 WHERE id = ?5",
        params![final_state, e.to_string(), if remaining.is_empty() { None } else { Some(json!(remaining).to_string()) }, now_utc(store.conn())?, installation_id],
    ).map_err(st)?;
    audit(store, Actor::Plutonio, &format!("install.{final_state}"), installation_id, AuditOutcome::Failed, json!({"action": action.as_str(), "reason": reason, "remaining": remaining}))?;
    Ok(json!({"state": final_state, "error": e, "remaining": remaining}))
}

/// Controllo dopo la rimozione: Claude Code non elenca più il plugin in quel posto e nel marketplace
/// di Plutonio non resta nessun file con l'impronta registrata (restano solo quelli cambiati a mano).
#[allow(clippy::too_many_arguments)]
fn removed_check(env: &Env, target: &CliTarget, plugin: &str, scope: Scope, project: Option<&Path>, plugin_dir: &Path, owned: &[(String, String)], left: &[String]) -> Value {
    let id = format!("{plugin}@{MARKETPLACE}");
    let listed = run(env, &PluginCommand::List, target).ok().filter(|o| o.code == Some(0)).and_then(|o| environment::parse_list(&o.stdout));
    let project_real = project.and_then(|p| p.canonicalize().ok());
    let still = listed.as_ref().map(|l| {
        l.iter().any(|p| p.id == id && p.scope == scope.as_str() && (scope == Scope::User || p.project_path.as_deref().map(PathBuf::from).and_then(|x| x.canonicalize().ok()) == project_real))
    });
    let leftovers: Vec<&String> = owned
        .iter()
        .filter(|(r, h)| std::fs::read(plugin_dir.join(r)).map(|b| &sha256_hex(&b) == h).unwrap_or(false))
        .map(|(r, _)| r)
        .collect();
    let checks = json!([
        {"name": "listed", "ok": still == Some(false), "detail": match still { Some(false) => format!("{id} non risulta più a Claude Code"), Some(true) => format!("{id} risulta ancora installato"), None => "elenco dei plugin non disponibile".into() }},
        {"name": "marketplace_hashes", "ok": leftovers.is_empty(), "detail": if leftovers.is_empty() { format!("nessun file di Plutonio rimasto; lasciati perché cambiati a mano: {}", left.len()) } else { format!("rimasti: {leftovers:?}") }},
    ]);
    let ok = still == Some(false) && leftovers.is_empty();
    json!({"status": if ok { "ok" } else { "failed" }, "data": {"checks": checks}})
}

fn fail_after(store: &mut Store, id: &str, code: &str, msg: String, remaining: Vec<String>) -> Result<Value> {
    let e = json!({"code": code, "message": msg});
    let cur: String = store.conn().query_row("SELECT state FROM installation WHERE id = ?1", [id], |r| r.get(0)).map_err(st)?;
    if cur != "failed" {
        store.conn().execute("UPDATE installation SET state = 'failed', error_json = ?1 WHERE id = ?2", params![e.to_string(), id]).map_err(st)?;
    }
    store.conn().execute("UPDATE installation SET error_json = ?1, finished_at = ?2 WHERE id = ?3", params![e.to_string(), now_utc(store.conn())?, id]).map_err(st)?;
    audit(store, Actor::Plutonio, "install.failed", id, AuditOutcome::Failed, json!({"error": e, "remaining": remaining}))?;
    Ok(json!({"state": "failed", "error": e}))
}

/// Stato di un'installazione, per l'interfaccia e le prove (schema `installation`).
pub fn get(store: &Store, installation_id: &str) -> Result<Value> {
    let row = store
        .conn()
        .query_row(
            "SELECT i.id, i.plan_id, p.plan_hash, i.action, i.state, i.approval_id, i.backup_verified, i.health_json, i.remaining_json, i.error_json, i.started_at, i.finished_at,
                    (SELECT id FROM settings_backup b WHERE b.plan_id = p.id ORDER BY created_at LIMIT 1)
             FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1",
            [installation_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?, r.get::<_, i64>(6)?, r.get::<_, Option<String>>(7)?, r.get::<_, Option<String>>(8)?,
                    r.get::<_, Option<String>>(9)?, r.get::<_, String>(10)?, r.get::<_, Option<String>>(11)?, r.get::<_, Option<String>>(12)?,
                ))
            },
        )
        .optional()
        .map_err(st)?
        .ok_or_else(|| err(ErrorCode::NotFound, "Installazione non trovata."))?;
    let mut steps = vec![];
    let mut s = store.conn().prepare("SELECT seq, kind, status, exit_code FROM installation_step WHERE installation_id = ?1 ORDER BY seq").map_err(st)?;
    let rows = s.query_map([installation_id], |r| Ok(json!({"seq": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "status": r.get::<_, String>(2)?, "exit_code": r.get::<_, Option<i64>>(3)?}))).map_err(st)?;
    for r in rows {
        steps.push(r.map_err(st)?);
    }
    let mut v = json!({
        "schema_version": "0.1", "id": row.0, "plan_id": row.1, "plan_hash": row.2, "action": row.3, "state": row.4,
        "steps": steps, "started_at": row.10,
    });
    if let Some(a) = row.5 { v["approval_id"] = json!(a); }
    if row.6 == 1 { if let Some(b) = row.12 { v["backup_id"] = json!(b); } }
    if let Some(h) = row.7.and_then(|h| serde_json::from_str::<Value>(&h).ok()) {
        let checks: Vec<Value> = h["checks"].as_array().cloned().unwrap_or_default().into_iter()
            .map(|c| json!({"name": c["name"], "ok": c["ok"], "detail": c["detail"].as_str().unwrap_or("")})).collect();
        v["health"] = json!({"status": h["status"], "checked_at": h["checked_at"], "checks": checks});
    }
    if let Some(r) = row.8.and_then(|r| serde_json::from_str::<Value>(&r).ok()) { v["remaining"] = r; }
    if let Some(e) = row.9.and_then(|e| serde_json::from_str::<Value>(&e).ok()) { v["error"] = json!({"code": e["code"], "message": e["message"]}); }
    if let Some(f) = row.11 { v["finished_at"] = json!(f); }
    Ok(v)
}

/// Che cosa ha installato Plutonio e risulta attivo o disattivato (schermata «Installati»).
pub fn list_current(store: &Store) -> Result<Vec<Value>> {
    let conn = store.conn();
    let mut s = conn
        .prepare(
            "SELECT i.id, i.state, i.health_json, i.finished_at, p.plugin_name, p.plugin_version, p.scope, p.project_id,
                    (SELECT name FROM project WHERE id = p.project_id), p.target_kind
             FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE i.state IN ('installed','disabled')
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY p.plugin_name, p.scope, i.started_at",
        )
        .map_err(st)?;
    let rows: Vec<(String, String, Option<String>, Option<String>, String, String, String, Option<String>, Option<String>, String)> = s
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?)))
        .map_err(st)?
        .collect::<std::result::Result<_, _>>()
        .map_err(st)?;
    let mut out = vec![];
    for (id, state, health, finished, name, version, scope, project_id, project_name, target_kind) in rows {
        let l = live(store, &id)?;
        let can_rollback = previous_content(store, &l).is_ok();
        // Aggiornamento disponibile: un pacchetto del Builder con lo stesso nome, approvato, di versione diversa, più recente.
        let update: Option<(String, String)> = conn
            .query_row(
                "SELECT g.id, g.plugin_version FROM generated_package g JOIN component_version v ON v.id = g.version_id
                 WHERE g.plugin_name = ?1 AND g.plugin_version <> ?2 AND v.state IN ('approved','restricted')
                   AND g.created_at > COALESCE((SELECT created_at FROM generated_package WHERE id = ?3), '')
                 ORDER BY g.created_at DESC LIMIT 1",
                params![name, version, l.package_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(st)?;
        let health: Value = health.and_then(|h| serde_json::from_str(&h).ok()).unwrap_or(Value::Null);
        out.push(json!({
            "installation_id": id, "plugin_name": name, "version": version, "scope": scope, "project_id": project_id, "project_name": project_name,
            "state": state, "health": health, "since": finished, "source": target_kind,
            "can_rollback": can_rollback,
            "update": update.map(|(p, v)| json!({"package_id": p, "version": v})),
        }));
    }
    Ok(out)
}

/// Controllo di salute in qualunque momento su un'installazione attiva. Non cambia lo stato:
/// aggiorna solo l'esito dell'ultimo controllo.
pub fn check(store: &Store, env: &Env, installation_id: &str) -> Result<Value> {
    check_with(store, env, env.cli, installation_id)
}

/// Claude Code letto una volta sola per un controllo di molti plugin: versione ed elenco dei plugin
/// restano gli stessi per tutto il giro (prima ogni plugin rilanciava `claude -v` e `claude plugin list`:
/// su Windows circa 11 secondi a plugin, 13 minuti per 60 plugin). I dettagli restano per plugin.
struct Memo<'a> {
    inner: &'a dyn PluginCli,
    version: std::cell::OnceCell<Option<String>>,
    lists: std::cell::RefCell<Vec<(CliTarget, CliOutput)>>,
}

impl PluginCli for Memo<'_> {
    fn version(&self) -> Option<String> {
        self.version.get_or_init(|| self.inner.version()).clone()
    }
    fn plugin(&self, cmd: &PluginCommand, config_dir: &Path, timeout: Duration) -> std::result::Result<CliOutput, plutonio_model::ModelError> {
        self.inner.plugin(cmd, config_dir, timeout)
    }
    fn plugin_at(&self, cmd: &PluginCommand, target: &CliTarget, timeout: Duration) -> std::result::Result<CliOutput, plutonio_model::ModelError> {
        if !matches!(cmd, PluginCommand::List) {
            return self.inner.plugin_at(cmd, target, timeout);
        }
        if let Some((_, out)) = self.lists.borrow().iter().find(|(t, _)| t == target) {
            return Ok(out.clone());
        }
        let out = self.inner.plugin_at(cmd, target, timeout)?;
        if out.code == Some(0) {
            self.lists.borrow_mut().push((target.clone(), out.clone()));
        }
        Ok(out)
    }
}

/// Controllo di salute di tutte le installazioni attive in un solo giro (per «Verifica completa» e il
/// controllo rapido della Panoramica). Un'installazione che non si può controllare (per esempio tolta nel
/// frattempo) porta il suo errore nel risultato e non ferma le altre.
pub fn check_all(store: &Store, env: &Env, ids: &[String]) -> Vec<(String, Result<Value>)> {
    let memo = env.cli.map(|inner| Memo { inner, version: Default::default(), lists: Default::default() });
    let cli = memo.as_ref().map(|m| m as &dyn PluginCli);
    ids.iter().map(|id| (id.clone(), check_with(store, env, cli, id))).collect()
}

fn check_with(store: &Store, env: &Env, cli: Option<&dyn PluginCli>, installation_id: &str) -> Result<Value> {
    let l = live(store, installation_id)?;
    let (state, ..) = row_of(store, installation_id)?;
    let pkg = load_package(store, &l.package_id)?;
    let project_path = match &l.project_id {
        Some(p) => Some(project_dir(store, p)?.1),
        None => None,
    };
    let plugin_dir = marketplace_dir(store).join("plugins").join(&l.plugin_name);
    let comps: Vec<String> = pkg.parts.iter().map(|p| p.name.clone()).collect();
    let want = Expected {
        plugin: &l.plugin_name,
        version: &l.plugin_version,
        scope: l.scope,
        project_dir: project_path.as_deref(),
        enabled: state == "installed",
        components: &comps,
        plugin_dir: &plugin_dir,
        files: &l.owned,
    };
    let h = environment::health_check(cli, &target_for(env, l.scope, project_path.as_deref()), &want, env.timeout);
    let (status, checks) = per_project_spent(&l.plugin_name, l.scope, h["status"].clone(), h["data"]["checks"].as_array().cloned().unwrap_or_default());
    let h = json!({"status": status, "data": {"checks": checks}});
    let health = json!({"status": h["status"], "checks": h["data"]["checks"].as_array().cloned().unwrap_or_default(), "checked_at": now_utc(store.conn())?});
    store
        .conn()
        .execute("UPDATE installation SET health_json = ?1, health_status = ?2 WHERE id = ?3", params![health.to_string(), h["status"].as_str(), installation_id])
        .map_err(st)?;
    audit(store, Actor::User, "install.health_check", installation_id, if h["status"] == "ok" { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"status": h["status"]}))?;
    Ok(health)
}

/// Un plugin altrui che i moduli accendono solo per progetto (`modules_plugin::FOREIGN_PER_PROJECT`, D-63…D-65) resta
/// spento per tutto Claude Code di proposito: in ambito `user` «spento» non è un guasto. Fino alla 1.7.4 il controllo lo
/// segnava «non riuscito» (security-guidance, hyperframes, ffmpeg-skill su NZXT, 2026-12-13). Solo se l'unico controllo
/// fallito è `enabled_state` con «attivo: false»: ogni altro errore resta.
fn per_project_spent(plugin: &str, scope: Scope, status: Value, mut checks: Vec<Value>) -> (Value, Vec<Value>) {
    if scope != Scope::User || !modules_plugin::FOREIGN_PER_PROJECT.contains(&plugin) || status != "failed" {
        return (status, checks);
    }
    let failed: Vec<&str> = checks.iter().filter(|c| c["ok"] == false).filter_map(|c| c["name"].as_str()).collect();
    let spent = checks.iter().any(|c| c["name"] == "enabled_state" && c["detail"] == "attivo: false");
    if failed != ["enabled_state"] || !spent {
        return (status, checks);
    }
    for c in checks.iter_mut().filter(|c| c["name"] == "enabled_state") {
        c["ok"] = json!(true);
        c["detail"] = json!("spento per tutto Claude Code: i moduli lo accendono solo nei progetti");
    }
    (json!("ok"), checks)
}

/// Copie di sicurezza delle impostazioni di Claude Code fatte da Plutonio (schermata «Impostazioni»).
pub fn list_backups(store: &Store) -> Result<Vec<Value>> {
    let mut s = store
        .conn()
        .prepare(
            "SELECT b.id, b.file_kind, b.existed, b.blob_path, b.created_at, p.action, p.plugin_name
             FROM settings_backup b JOIN install_plan p ON p.id = b.plan_id ORDER BY b.created_at DESC LIMIT 200",
        )
        .map_err(st)?;
    let rows = s
        .query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "file": r.get::<_, String>(1)?, "existed": r.get::<_, i64>(2)? == 1, "path": r.get::<_, Option<String>>(3)?,
                "created_at": r.get::<_, String>(4)?, "action": r.get::<_, String>(5)?, "plugin_name": r.get::<_, String>(6)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}

/// Prima riga utile dell'uscita di Claude Code quando il controllo o la prova falliscono (al massimo 200 caratteri),
/// così la persona vede il motivo e non solo «non riuscito».
fn failure_hint(validate: &Value, trial: &Value) -> String {
    let mut outs: Vec<&str> = vec![];
    if validate["status"] != "ok" {
        outs.extend(validate["data"]["validate"]["output"].as_str());
    }
    if trial["status"] != "ok" {
        for k in ["marketplace_add", "install", "list"] {
            if trial["data"][k]["exit_code"] != 0 {
                outs.extend(trial["data"][k]["output"].as_str());
            }
        }
    }
    for out in outs {
        let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let pick = lines
            .iter()
            .find(|l| l.starts_with('>') || l.to_ascii_lowercase().starts_with("error"))
            .or_else(|| lines.iter().find(|l| l.starts_with('×') || l.starts_with('✘')))
            .or(lines.first());
        if let Some(l) = pick {
            let l = l.trim_start_matches(['>', ' ']);
            return l.chars().take(200).collect();
        }
    }
    String::new()
}

fn is_kebab_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 64 && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !n.starts_with('-')
}

fn is_semver(v: &str) -> bool {
    v.split('.').count() == 3 && v.split('.').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
}

/// Nome in minuscolo con trattini (`Ui UX_Pro` → `ui-ux-pro`).
fn kebab(n: &str) -> String {
    let mut out = String::new();
    for c in n.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(64).collect::<String>().trim_end_matches('-').to_string()
}

/// Versione x.y.z dai numeri dichiarati (`1.2` → `1.2.0`, `v2` → `2.0.0`); senza numeri `0.0.0`.
fn semver_of(v: &str) -> String {
    let nums: Vec<String> = v
        .split(|c: char| !c.is_ascii_digit())
        .filter(|x| !x.is_empty())
        .take(3)
        .map(|x| x.trim_start_matches('0').to_string())
        .map(|x| if x.is_empty() { "0".to_string() } else { x })
        .collect();
    let mut parts = nums;
    while parts.len() < 3 {
        parts.push("0".into());
    }
    parts.join(".")
}

/// D-40, copia com'è di un plugin previsto: se manca `.claude-plugin/plugin.json` (voce di marketplace con
/// `strict: false`, come `anthropics/skills`) lo scrive Plutonio con le sole skill della voce sotto `skills/`;
/// se il nome o la versione non sono nel formato che Claude Code elenca in modo stabile, li riscrive
/// (nome con trattini, versione x.y.z). Nessun altro file cambia.
/// Inizio del messaggio con cui [`adapt_copied_plugin`] segnala una voce doppione (si salta, non è un errore).
pub const DUPLICATE_PREFIX: &str = "Doppione: ";

pub(crate) fn adapt_copied_plugin(mut files: Vec<(String, Vec<u8>)>, name: &str, description: &str, record: &Value) -> std::result::Result<Vec<(String, Vec<u8>)>, String> {
    const MANIFEST: &str = ".claude-plugin/plugin.json";
    let mut manifest: Value = match files.iter().find(|(p, _)| p == MANIFEST) {
        Some((_, b)) => {
            let m: Value = serde_json::from_slice(b).map_err(|_| "Il file .claude-plugin/plugin.json del plugin non si legge.".to_string())?;
            // Più voci di marketplace sulla stessa cartella, che ha già il suo plugin.json con un altro nome
            // (HyperFrames: `hyperframes` e la vecchia `core-skills`): la voce è un sottoinsieme del plugin vero.
            let shared = record["version"]["host_extras"]["shared_directory"] == true;
            if shared && m["name"].as_str().is_some_and(|n| n != name) {
                return Err(format!("{DUPLICATE_PREFIX}le sue skill sono già nel plugin «{}» della stessa fonte.", m["name"].as_str().unwrap_or("")));
            }
            m
        }
        None => {
            // Skill della voce: quelle elencate dal marketplace, altrimenti tutte le cartelle con SKILL.md.
            let prefix = record["source"]["path"].as_str().unwrap_or("").trim_end_matches(".claude-plugin/plugin.json").trim_matches('/').to_string();
            let prefix = if prefix == "." { String::new() } else { prefix };
            let listed: Vec<String> = record["version"]["host_extras"]["listed_skills"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|d| if prefix.is_empty() { d } else { d.strip_prefix(&format!("{prefix}/")).unwrap_or(d) }.trim_matches('/').to_string())
                .collect();
            let dirs: Vec<String> = if listed.is_empty() {
                let mut d: Vec<String> = files
                    .iter()
                    .filter(|(p, _)| p == "SKILL.md" || p.ends_with("/SKILL.md"))
                    .map(|(p, _)| p.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default())
                    .collect();
                d.sort();
                d.dedup();
                d
            } else {
                listed
            };
            if dirs.is_empty() || dirs.iter().any(String::is_empty) && dirs.len() > 1 {
                return Err("Manca il file di descrizione del plugin (.claude-plugin/plugin.json) e non ci sono skill da raccogliere.".into());
            }
            let mut picked: Vec<(String, Vec<u8>)> = vec![];
            let mut used = std::collections::BTreeSet::new();
            for dir in &dirs {
                let base = if dir.is_empty() { kebab(name) } else { dir.rsplit('/').next().unwrap_or(dir).to_string() };
                if !used.insert(base.clone()) {
                    continue;
                }
                for (p, b) in &files {
                    let inner = if dir.is_empty() { Some(p.as_str()) } else { p.strip_prefix(&format!("{dir}/")) };
                    if let Some(inner) = inner {
                        picked.push((format!("skills/{base}/{inner}"), b.clone()));
                    }
                }
            }
            if picked.is_empty() {
                return Err("Manca il file di descrizione del plugin (.claude-plugin/plugin.json) e non ci sono skill da raccogliere.".into());
            }
            files = picked;
            json!({"name": kebab(name), "version": "0.0.0", "description": description})
        }
    };
    let pname = manifest["name"].as_str().unwrap_or("").to_string();
    if !is_kebab_name(&pname) {
        let fixed = kebab(if pname.is_empty() { name } else { &pname });
        if fixed.is_empty() {
            return Err("Il plugin non ha un nome utilizzabile.".into());
        }
        manifest["name"] = json!(fixed);
    }
    // Claude Code riserva ad Anthropic i nomi «claude», «anthropic» e quelli che iniziano con «claude-»,
    // «anthropic-», «anthropics-», «cc-plugin-» (verificato il 2026-12-08 con Claude Code 2.1.339 su `claude-api`
    // di anthropics/skills): fuori dal marketplace ufficiale il nome prende il prefisso «plutonio-».
    let current = manifest["name"].as_str().unwrap_or("").to_string();
    if is_reserved_name(&current) {
        manifest["name"] = json!(format!("plutonio-{current}").chars().take(64).collect::<String>());
    }
    let pver = manifest["version"].as_str().unwrap_or("").to_string();
    if !is_semver(&pver) {
        manifest["version"] = json!(semver_of(&pver));
    }
    let bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    files.retain(|(p, _)| p != MANIFEST);
    files.push((MANIFEST.to_string(), bytes));
    Ok(files)
}

/// Installazioni fatte da «Prepara tutto» (consenso permanente) per componenti che non sono più nella base:
/// per esempio i plugin di un marketplace intero, installati per errore prima che le schede di tipo
/// «marketplace» smettessero di coprire i loro plugin. Si propongono per la rimozione, che resta col sì (caso B).
/// All'avvio: le operazioni su Claude Code rimaste a metà (Plutonio chiuso o bloccato mentre installava)
/// diventano «non riuscite», così non fermano le successive con «C'è già un'altra operazione in corso»
/// (sul PC di Valerio, 2026-12-08). Restituisce quante ne ha chiuse.
pub fn recover_interrupted(store: &Store) -> Result<usize> {
    let err = json!({"code": "INTERRUPTED", "message": "Operazione interrotta: Plutonio è stato chiuso mentre lavorava. Si può riprovare."}).to_string();
    let n = store
        .conn()
        .execute(
            "UPDATE installation SET state = 'failed', error_json = ?1, finished_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE state IN ('staging','validating','applying','health_check','removing')",
            [&err],
        )
        .map_err(st)?;
    if n > 0 {
        audit(store, Actor::Plutonio, "install.recovered", "installation", AuditOutcome::Ok, json!({"closed": n}))?;
    }
    Ok(n)
}

pub fn outside_base(store: &Store) -> Result<Vec<Value>> {
    let conn = store.conn();
    let mut s = conn
        .prepare(
            "SELECT i.id, p.plugin_name, p.plugin_version, p.version_id, p.scope
             FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE i.state IN ('installed','disabled') AND p.plugin_name <> 'plutonio'
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
               AND EXISTS (SELECT 1 FROM standing_grant g WHERE g.version_id = p.version_id)
             ORDER BY p.plugin_name",
        )
        .map_err(st)?;
    let rows: Vec<(String, String, String, String, String)> = s
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .map_err(st)?
        .collect::<std::result::Result<_, _>>()
        .map_err(st)?;
    let mut out = vec![];
    for (id, name, version, version_id, scope) in rows {
        // Doppione: lo stesso plugin c'è già in Claude Code da un altro elenco, installato fuori da Plutonio.
        let twin: Option<String> = conn
            .query_row(
                "SELECT json_extract(detail_json, '$.marketplace') FROM existing_component
                 WHERE kind = 'plugin' AND present = 1 AND state IN ('present','restored') AND json_extract(detail_json, '$.plugin') = ?1 LIMIT 1",
                [&name],
                |r| r.get(0),
            )
            .optional()
            .map_err(st)?;
        let outside = plutonio_core::consent::expected_for(conn, &version_id)?.is_none();
        if outside || twin.is_some() {
            let why = match &twin {
                Some(m) => format!("Doppione: in Claude Code c'è già «{name}» dall'elenco «{m}»."),
                None => "Non fa parte della base: viene da un elenco intero di plugin che andava solo messo nel catalogo.".to_string(),
            };
            let source: Option<String> = conn
                .query_row(
                    "SELECT s.url FROM component_version v JOIN component c ON c.id = v.component_id LEFT JOIN source_repository s ON s.id = c.source_repository_id WHERE v.id = ?1",
                    [&version_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(st)?
                .flatten();
            out.push(json!({"installation_id": id, "plugin": name, "version": version, "scope": scope, "source": source, "why": why, "duplicate": twin.is_some()}));
        }
    }
    Ok(out)
}

fn is_reserved_name(n: &str) -> bool {
    matches!(n, "claude" | "anthropic" | "anthropics") || ["claude-", "anthropic-", "anthropics-", "cc-plugin-"].iter().any(|p| n.starts_with(p))
}

#[cfg(test)]
mod per_project_tests {
    use super::*;

    fn checks(enabled_ok: bool, detail: &str, version_ok: bool) -> Vec<Value> {
        vec![
            json!({"name": "listed", "ok": true, "detail": "x"}),
            json!({"name": "version", "ok": version_ok, "detail": "x"}),
            json!({"name": "enabled_state", "ok": enabled_ok, "detail": detail}),
        ]
    }

    #[test]
    fn t146_spento_per_tutti_non_e_un_guasto() {
        let (s, c) = per_project_spent("hyperframes", Scope::User, json!("failed"), checks(false, "attivo: false", true));
        assert_eq!(s, "ok");
        assert!(c.iter().all(|c| c["ok"] == true));
    }

    #[test]
    fn t146_altri_errori_restano() {
        assert_eq!(per_project_spent("hyperframes", Scope::User, json!("failed"), checks(false, "attivo: false", false)).0, "failed", "versione sbagliata");
        assert_eq!(per_project_spent("supabase", Scope::User, json!("failed"), checks(false, "attivo: false", true)).0, "failed", "non è per progetto");
        assert_eq!(per_project_spent("hyperframes", Scope::Local, json!("failed"), checks(false, "attivo: false", true)).0, "failed", "nel progetto deve essere acceso");
        assert_eq!(per_project_spent("hyperframes", Scope::User, json!("failed"), checks(false, "attivo: true", true)).0, "failed", "acceso quando doveva essere spento");
    }
}
