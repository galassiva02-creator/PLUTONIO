//! Percorso dedicato per i plugin di modulo generati `plutonio-mod-<id>` (blueprint 1.6.0 §3, D-62).
//!
//! I file li scrive Plutonio stesso (specialista e kit di soli testi riconfezionati): qui si ricontrollano uno per
//! uno (solo i percorsi ammessi, solo testo, niente BOM, manifesto senza campi che aggiungano parti eseguibili),
//! poi `claude plugin validate --strict` e prova in un profilo separato, copia di `settings.json`, copia nel
//! marketplace di Plutonio e `claude plugin install` in ambito user. **Alla prima installazione il plugin si spegne
//! subito**: si accende solo dove lo chiede la persona, per tutto Claude Code o per un progetto.
//!
//! Accensione per progetto (verificata con Claude Code 2.1.346 il 2026-12-12): `claude plugin enable … --scope
//! local` lanciato dalla cartella del progetto scrive solo `<progetto>/.claude/settings.local.json`; prima Plutonio
//! ne fa una copia.
use super::{audit, err, marketplace_dir, run, write_marketplace_index, Env};
use plutonio_adapter_claude::environment;
use plutonio_adapter_claude::{trial_install, validate_with, MARKETPLACE};
use plutonio_core::audit_log::{Actor, Outcome as AuditOutcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::{CliTarget, PluginCommand, Scope};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use rusqlite::OptionalExtension;

const TEXT_EXT: [&str; 3] = ["md", "markdown", "txt"];

/// Nome ammesso per un plugin di modulo.
pub fn is_module_plugin(name: &str) -> bool {
    name.strip_prefix("plutonio-mod-").is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
}

fn allowed(rel: &str) -> bool {
    if rel == ".claude-plugin/plugin.json" {
        return true;
    }
    if let Some(r) = rel.strip_prefix("agents/") {
        return r.ends_with(".md") && !r.contains('/');
    }
    let Some(r) = rel.strip_prefix("skills/") else { return false };
    let Some((_kit, inner)) = r.split_once('/') else { return false };
    if inner == "SKILL.md" || inner == "LICENSES.md" {
        return true;
    }
    inner.strip_prefix("references/").is_some_and(|x| !x.contains("..") && Path::new(x).extension().and_then(|e| e.to_str()).is_some_and(|e| TEXT_EXT.contains(&e)))
}

/// Controlla i file del plugin di modulo generato. Restituisce (percorso, contenuto) o i problemi trovati.
pub fn check_files(dir: &Path, plugin: &str) -> std::result::Result<Vec<(String, String)>, Vec<String>> {
    let mut problems = vec![];
    let mut files = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let rel = p.strip_prefix(dir).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if !allowed(&rel) {
                problems.push(format!("File non previsto nel plugin di modulo: {rel}"));
                continue;
            }
            match std::fs::read_to_string(&p) {
                Ok(t) if t.starts_with('\u{feff}') => problems.push(format!("{rel} comincia con un BOM.")),
                Ok(t) => files.push((rel, t)),
                Err(_) => problems.push(format!("{rel} non è testo.")),
            }
        }
    }
    match files.iter().find(|(r, _)| r == ".claude-plugin/plugin.json").map(|(_, t)| serde_json::from_str::<Value>(t)) {
        Some(Ok(m)) => {
            if m["name"] != plugin {
                problems.push(format!("Il manifesto non è di {plugin}."));
            }
            for k in m.as_object().into_iter().flatten().map(|(k, _)| k).filter(|k| !matches!(k.as_str(), "name" | "version" | "description" | "author")) {
                problems.push(format!("Campo non previsto nel manifesto: {k}"));
            }
        }
        Some(Err(_)) => problems.push("Manifesto non valido.".into()),
        None => problems.push("Manca .claude-plugin/plugin.json.".into()),
    }
    if !files.iter().any(|(r, _)| r.starts_with("agents/")) {
        problems.push("Manca lo specialista del modulo.".into());
    }
    // Dalla 1.6.3 (D-65) un modulo può non avere kit; se lo specialista ne precarica uno, il kit deve esserci.
    let wants_kit = files.iter().any(|(r, t)| r.starts_with("agents/") && t.contains("\nskills: "));
    if wants_kit && !files.iter().any(|(r, _)| r.ends_with("/SKILL.md")) {
        problems.push("Manca il kit del modulo.".into());
    }
    if problems.is_empty() {
        files.sort();
        Ok(files)
    } else {
        Err(problems)
    }
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

fn tail(s: &str) -> String {
    let t: Vec<char> = s.chars().collect();
    t[t.len().saturating_sub(400)..].iter().collect()
}

/// Versione installata in ambito user e se è accesa lì (`None` se non c'è).
pub fn installed(env: &Env, plugin: &str) -> Result<Option<(String, bool)>> {
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let list = run(env, &PluginCommand::List, &base)?;
    let listed = environment::parse_list(&list.stdout).ok_or_else(|| err(ErrorCode::ModelFailed, "Claude Code non ha restituito l'elenco dei plugin."))?;
    let id = format!("{plugin}@{MARKETPLACE}");
    Ok(listed.into_iter().find(|p| p.id == id && p.scope == "user").map(|p| (p.version, p.enabled)))
}

/// Copie per progetto (ambito local) di un plugin di modulo rimaste a una versione diversa da `version`, con la cartella
/// del progetto (1.8.2): `claude plugin update --scope user` non tocca le copie installate in un progetto, che restano
/// alla versione di prima (provato con Claude Code 2.1.346 il 2026-12-13; su NZXT moduli a 1.6.1 contro 1.6.2).
pub fn stale_local(env: &Env, plugin: &str, version: &str) -> Result<Vec<(String, String)>> {
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let list = run(env, &PluginCommand::List, &base)?;
    let listed = environment::parse_list(&list.stdout).ok_or_else(|| err(ErrorCode::ModelFailed, "Claude Code non ha restituito l'elenco dei plugin."))?;
    Ok(stale_in(&listed, plugin, version))
}

fn stale_in(listed: &[environment::Listed], plugin: &str, version: &str) -> Vec<(String, String)> {
    let id = format!("{plugin}@{MARKETPLACE}");
    let mut out: Vec<(String, String)> = listed
        .iter()
        .filter(|p| p.id == id && p.scope == "local" && !version.is_empty() && p.version != version)
        .filter_map(|p| p.project_path.clone().map(|d| (d, p.version.clone())))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Porta alla versione `version` le copie per progetto di un plugin di modulo, dalla cartella di ciascun progetto.
/// Ogni copia è a sé: una che non si aggiorna (cartella sparita, errore) non ferma le altre.
pub fn update_local(store: &Store, env: &Env, plugin: &str, version: &str) -> Result<(Vec<String>, Vec<Value>)> {
    let mut done = vec![];
    let mut failed = vec![];
    for (dir, old) in stale_local(env, plugin, version)? {
        let root = PathBuf::from(&dir);
        if !root.is_dir() {
            failed.push(json!({"project": dir, "from": old, "reason": "La cartella del progetto non c'è su questo computer."}));
            continue;
        }
        let target = CliTarget { config_dir: env.target.config_dir.clone(), cwd: Some(root) };
        let out = run(env, &PluginCommand::Update { plugin: plugin.into(), marketplace: MARKETPLACE.into(), scope: Scope::Local }, &target)?;
        let ok = out.code == Some(0);
        audit(store, Actor::Plutonio, "module.local_updated", plugin, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"project": dir, "from": old, "to": version, "code": out.code}))?;
        if ok {
            done.push(dir);
        } else {
            failed.push(json!({"project": dir, "from": old, "reason": tail(&out.stderr)}));
        }
    }
    Ok((done, failed))
}

/// Installa (spento) o aggiorna un plugin di modulo dalla cartella generata `source`.
pub fn deploy(store: &Store, env: &Env, source: &Path, plugin: &str) -> Result<Value> {
    if !is_module_plugin(plugin) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Nome di plugin di modulo non ammesso."));
    }
    let fail = |msg: String, details: Value| -> Result<Value> {
        audit(store, Actor::Plutonio, "module.deploy_failed", plugin, AuditOutcome::Failed, details.clone())?;
        Ok(json!({"state": "failed", "message": msg, "details": details}))
    };
    let files = match check_files(source, plugin) {
        Ok(f) => f,
        Err(p) => return fail(format!("Il plugin di modulo generato non è corretto: {}", p.join("; ")), json!({"reason": "BAD_FILES", "problems": p})),
    };
    let version = files.iter().find(|(r, _)| r == ".claude-plugin/plugin.json").and_then(|(_, t)| serde_json::from_str::<Value>(t).ok()).and_then(|m| m["version"].as_str().map(str::to_string)).unwrap_or_default();
    let staging = store.data_dir().join(super::STAGING_DIR).join(format!("module-{}", now_ms()));
    let staged = staging.join(plugin);
    for (rel, text) in &files {
        let p = staged.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&staged)).map_err(AppError::io)?;
        std::fs::write(&p, text).map_err(AppError::io)?;
    }
    let work = staging.join("work");
    let v = validate_with(env.cli, &staged, &work, env.timeout, true);
    let t = trial_install(env.cli, &staged, plugin, "Modulo di Plutonio", &work, env.timeout);
    let _ = std::fs::remove_dir_all(&staging);
    if v["status"] != "ok" || t["status"] != "ok" {
        return fail("Il controllo ufficiale di Claude Code o la prova nel profilo separato non sono riusciti.".into(), json!({"reason": "VALIDATION_FAILED", "validate": v, "trial_install": t}));
    }
    if let Some(cfg) = env.config.as_ref() {
        let settings = cfg.path.join("settings.json");
        if settings.is_file() {
            let dir = store.data_dir().join(super::BACKUP_DIR).join("modules");
            std::fs::create_dir_all(&dir).map_err(AppError::io)?;
            std::fs::copy(&settings, dir.join(format!("settings-{}.json", now_ms()))).map_err(AppError::io)?;
        }
    }
    let mk = marketplace_dir(store);
    let dst = mk.join("plugins").join(plugin);
    if dst.exists() {
        std::fs::remove_dir_all(&dst).map_err(AppError::io)?;
    }
    for (rel, text) in &files {
        let p = dst.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&dst)).map_err(AppError::io)?;
        std::fs::write(&p, text).map_err(AppError::io)?;
    }
    write_marketplace_index(&mk).map_err(AppError::io)?;
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let known = run(env, &PluginCommand::MarketplaceList, &base)?;
    let known: Value = serde_json::from_str(known.stdout.trim()).unwrap_or(json!([]));
    if !known.as_array().into_iter().flatten().any(|m| m["name"] == MARKETPLACE) {
        let out = run(env, &PluginCommand::MarketplaceAddUser(mk.clone()), &base)?;
        if out.code != Some(0) {
            return fail("Claude Code non ha aggiunto l'elenco dei plugin di Plutonio.".into(), json!({"reason": "MARKETPLACE_ADD_FAILED", "stderr": tail(&out.stderr)}));
        }
    }
    let before = installed(env, plugin)?;
    let cmd = match &before {
        Some(_) => PluginCommand::Update { plugin: plugin.into(), marketplace: MARKETPLACE.into(), scope: Scope::User },
        None => PluginCommand::InstallScoped { plugin: plugin.into(), marketplace: MARKETPLACE.into(), scope: Scope::User },
    };
    let out = run(env, &cmd, &base)?;
    // Prima installazione: spento in ambito user (si accende solo dove serve).
    if before.is_none() && out.code == Some(0) {
        let _ = run(env, &PluginCommand::Disable { plugin: plugin.into(), marketplace: MARKETPLACE.into(), scope: Scope::User }, &base)?;
    }
    match installed(env, plugin)? {
        Some((ver, on)) if out.code == Some(0) && ver == version => {
            audit(store, Actor::Plutonio, "module.deployed", plugin, AuditOutcome::Ok, json!({"version": version, "update": before.is_some(), "enabled_user": on, "rule": "D-62"}))?;
            // 1.8.2: anche le copie nei progetti passano alla versione nuova (restano accese o spente come prima).
            let (local_updated, local_failed) = update_local(store, env, plugin, &version)?;
            Ok(json!({"state": "installed", "version": version, "update": before.is_some(), "enabled_user": on, "local_updated": local_updated, "local_failed": local_failed}))
        }
        _ => fail("Claude Code non ha installato il plugin di modulo.".into(), json!({"reason": "INSTALL_FAILED", "code": out.code, "stderr": tail(&out.stderr), "version": version})),
    }
}

/// File delle impostazioni di un progetto toccato dall'accensione per progetto.
pub fn project_settings(root: &Path) -> PathBuf {
    root.join(".claude").join("settings.local.json")
}

/// Controlla che `root` sia la cartella di un progetto registrato in Plutonio e copia `settings.local.json`.
fn project_checked(store: &Store, root: &Path) -> Result<Option<PathBuf>> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(AppError::new(ErrorCode::NotFound, "La cartella del progetto non c'è su questo computer."));
    }
    // Solo la cartella di un progetto registrato in Plutonio: mai un percorso qualsiasi dall'interfaccia.
    let registered: bool = store
        .conn()
        .query_row("SELECT EXISTS(SELECT 1 FROM project WHERE root_path = ?1 AND archived_at IS NULL)", [root.to_string_lossy()], |r| r.get(0))
        .map_err(AppError::storage)?;
    if !registered {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questa cartella non è un progetto di Plutonio."));
    }
    let settings = project_settings(root);
    if !settings.is_file() {
        return Ok(None);
    }
    let dir = store.data_dir().join(super::BACKUP_DIR).join("modules-projects");
    std::fs::create_dir_all(&dir).map_err(AppError::io)?;
    let tag: String = plutonio_core::store::sha256_hex(root.to_string_lossy().as_bytes()).trim_start_matches("sha256:").chars().take(12).collect();
    let to = dir.join(format!("{tag}-{}.json", now_ms()));
    std::fs::copy(&settings, &to).map_err(AppError::io)?;
    Ok(Some(to))
}

fn toggle(store: &Store, env: &Env, plugin: &str, marketplace: &str, enable: bool, project: Option<&Path>, what: &str) -> Result<Value> {
    let (scope, target, backup) = match project {
        None => (Scope::User, CliTarget { config_dir: env.target.config_dir.clone(), cwd: None }, None),
        Some(root) => (Scope::Local, CliTarget { config_dir: env.target.config_dir.clone(), cwd: Some(root.to_path_buf()) }, project_checked(store, root)?),
    };
    let cmd = if enable {
        PluginCommand::Enable { plugin: plugin.into(), marketplace: marketplace.into(), scope }
    } else {
        PluginCommand::Disable { plugin: plugin.into(), marketplace: marketplace.into(), scope }
    };
    let out = run(env, &cmd, &target)?;
    // «già acceso/spento in quell'ambito» non è un errore.
    let already = out.stderr.contains("already") || out.stdout.contains("already");
    let ok = out.code == Some(0) || already;
    let action = format!("{what}.{}", if enable { "enabled" } else { "disabled" });
    let scope_s = if project.is_some() { "project" } else { "user" };
    audit(store, Actor::User, &action, plugin, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"scope": scope_s, "marketplace": marketplace, "backup": backup.as_ref().map(|p| p.display().to_string()), "code": out.code}))?;
    if !ok {
        return Err(AppError::new(ErrorCode::ModelFailed, format!("Claude Code non ha {} «{plugin}»: {}", if enable { "acceso" } else { "spento" }, tail(&out.stderr))));
    }
    Ok(json!({"plugin": plugin, "enabled": enable, "scope": scope_s, "backup": backup.map(|p| p.display().to_string())}))
}

/// Accende o spegne un plugin di modulo: `project = None` per tutto Claude Code (ambito user), altrimenti solo nel
/// progetto (ambito local, dalla sua cartella, con copia di `settings.local.json`).
pub fn set_enabled(store: &Store, env: &Env, plugin: &str, enable: bool, project: Option<&Path>) -> Result<Value> {
    if !is_module_plugin(plugin) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Nome di plugin di modulo non ammesso."));
    }
    toggle(store, env, plugin, MARKETPLACE, enable, project, "module")
}

// ---- 1.6.1 (blueprint `specs/release-1.6.1-blueprint.md` §4, D-63): plugin altrui e connettore per progetto ----

/// Plugin di altri autori che un modulo può accendere in un progetto (devono essere già installati). Uguali ai campi
/// `per_project` di `modules.json` (lo controlla T-103).
pub const FOREIGN_PER_PROJECT: [&str; 5] = ["impeccable", "security-guidance", "instagram-agent", "hyperframes", "ffmpeg-skill"];

/// Variabili d'ambiente che Plutonio scrive in `settings.local.json` del progetto quando accende lì un plugin altrui,
/// e toglie quando lo spegne (1.6.3, D-65 V-2): le statistiche d'uso del programma `hyperframes` sono attive di serie.
pub const FOREIGN_PROJECT_ENV: [(&str, &str, &str); 1] = [("hyperframes", "HYPERFRAMES_NO_TELEMETRY", "1")];

/// Plugin di altri autori **con programmi** che Plutonio può installare (spenti) solo dalla scheda Moduli, col consenso
/// nominato di Valerio (blueprint 1.6.2 §3.3, V-1, D-64): voce della base, plugin, commit fissato.
pub const FOREIGN_INSTALLABLE: [(&str, &str, &str); 1] = [("jakeschincariol/instagram-agent-skill", "instagram-agent", "d03c56bb598be770c60b201f94237e5d1a4268a6")];

/// Connettori che un modulo può collegare in un progetto, con la versione fissata (blueprint 1.6.1 §3.3, V-2).
pub const MODULE_CONNECTORS: [(&str, &[&str]); 1] = [("playwright", &["npx", "-y", "@playwright/mcp@0.0.87", "--isolated"])];

/// Connettori **remoti** che un modulo può collegare in un progetto: indirizzo fisso, senza chiave né intestazioni
/// (blueprint 1.6.4 §3.1, V-1, D-66).
pub const MODULE_REMOTE_CONNECTORS: [(&str, &str); 2] = [("exa", "https://mcp.exa.ai/mcp"), ("firecrawl", "https://mcp.firecrawl.dev/v2/mcp")];

/// L'indirizzo fisso di un connettore remoto dei moduli.
pub fn connector_url(name: &str) -> Option<&'static str> {
    MODULE_REMOTE_CONNECTORS.iter().find(|(n, _)| *n == name).map(|(_, u)| *u)
}

/// Il comando del connettore come lo lancia Claude Code: su Windows `npx` passa da `cmd /c`.
pub fn connector_command(name: &str) -> Option<Vec<String>> {
    let (_, cmd) = MODULE_CONNECTORS.iter().find(|(n, _)| *n == name)?;
    let mut v: Vec<String> = if cfg!(windows) { vec!["cmd".into(), "/c".into()] } else { vec![] };
    v.extend(cmd.iter().map(|s| s.to_string()));
    Some(v)
}

/// La voce di `FOREIGN_INSTALLABLE` di una versione del catalogo, se è proprio quella: scheda della base con il blocco
/// `module`, plugin con lo stesso nome, importato dal commit fissato.
pub fn foreign_installable(store: &Store, version_id: &str) -> Result<Option<&'static str>> {
    let Some((exp, code, _)) = plutonio_core::consent::gate_for_version(store.conn(), version_id, plutonio_core::consent::PLUTONIO_VERSION)? else { return Ok(None) };
    if code != "module" {
        return Ok(None);
    }
    let Some((_, plugin, commit)) = FOREIGN_INSTALLABLE.iter().find(|(id, _, _)| *id == exp) else { return Ok(None) };
    let row: Option<(String, String, Option<String>)> = store
        .conn()
        .query_row(
            "SELECT c.component_type, c.name, i.commit_sha FROM component_version v JOIN component c ON c.id = v.component_id
             LEFT JOIN import i ON i.id = v.import_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(AppError::storage)?;
    Ok(row.filter(|(kind, name, sha)| kind == "plugin" && name == plugin && sha.as_deref() == Some(*commit)).map(|_| *plugin))
}

/// Elenco in cui Claude Code ha installato in ambito user un plugin di un altro autore, e se è acceso lì.
pub fn foreign_installed(env: &Env, name: &str) -> Result<Option<(String, bool)>> {
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let list = run(env, &PluginCommand::List, &base)?;
    let listed = environment::parse_list(&list.stdout).ok_or_else(|| err(ErrorCode::ModelFailed, "Claude Code non ha restituito l'elenco dei plugin."))?;
    // Anche dall'elenco di Plutonio: security-guidance sul PC di Valerio l'ha installato Plutonio stesso (D-44).
    // I nomi ammessi non sono mai plugin generati (`plutonio`, `plutonio-mod-*`).
    Ok(listed.into_iter().find(|p| p.scope == "user" && p.id.split_once('@').is_some_and(|(n, _)| n == name)).map(|p| (p.id.split_once('@').map(|(_, m)| m.to_string()).unwrap_or_default(), p.enabled)))
}

/// Accende o spegne **solo in un progetto** un plugin già installato di un altro autore (Impeccable,
/// security-guidance). Chi chiama controlla che il nome sia nel campo `per_project` del modulo; qui si controlla che
/// sia installato. Non installa né disinstalla nulla.
/// Senza progetto: solo spegnimento per tutto Claude Code (dopo l'installazione di un plugin di `FOREIGN_INSTALLABLE`).
pub fn set_foreign_enabled(store: &Store, env: &Env, name: &str, enable: bool, project: Option<&Path>) -> Result<Value> {
    if !FOREIGN_PER_PROJECT.contains(&name) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questo plugin non si accende per progetto dai Moduli."));
    }
    if project.is_none() && enable {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Dai Moduli un plugin di un altro autore si accende solo in un progetto."));
    }
    let Some((marketplace, _)) = foreign_installed(env, name)? else {
        return Err(AppError::new(ErrorCode::NotFound, format!("«{name}» non è installato in Claude Code: Plutonio non lo installa da qui.")));
    };
    let mut out = toggle(store, env, name, &marketplace, enable, project, "module.foreign")?;
    if let Some(root) = project {
        for (_, key, value) in FOREIGN_PROJECT_ENV.iter().filter(|(p, _, _)| *p == name) {
            set_project_env(&project_settings(root), key, enable.then_some(*value))?;
            out["env"] = json!({*key: enable.then_some(*value)});
        }
    }
    Ok(out)
}

/// Scrive o toglie una variabile in `env` di `settings.local.json` (la copia l'ha già fatta `toggle`). Le altre chiavi
/// restano com'erano; senza BOM, come lo legge Claude Code.
pub fn set_project_env(settings: &Path, key: &str, value: Option<&str>) -> Result<()> {
    let text = std::fs::read_to_string(settings).unwrap_or_default();
    let mut v: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| AppError::new(ErrorCode::ValidationFailed, "settings.local.json del progetto non è leggibile: non lo tocco."))?
    };
    let Some(obj) = v.as_object_mut() else {
        return Err(AppError::new(ErrorCode::ValidationFailed, "settings.local.json del progetto non è un oggetto: non lo tocco."));
    };
    match value {
        Some(val) => {
            let e = obj.entry("env").or_insert_with(|| json!({}));
            if let Some(m) = e.as_object_mut() {
                m.insert(key.to_string(), json!(val));
            }
        }
        None => {
            if let Some(m) = obj.get_mut("env").and_then(Value::as_object_mut) {
                m.remove(key);
                if m.is_empty() {
                    obj.remove("env");
                }
            }
        }
    }
    if let Some(dir) = settings.parent() {
        std::fs::create_dir_all(dir).map_err(AppError::io)?;
    }
    std::fs::write(settings, serde_json::to_string_pretty(&v).unwrap_or_default() + "\n").map_err(AppError::io)
}

/// Il file `.claude.json` del profilo (in `CLAUDE_CONFIG_DIR` se indicata, altrimenti accanto a `~/.claude`).
pub fn claude_json_path(env: &Env) -> Option<PathBuf> {
    let cfg = env.config.as_ref()?;
    Some(if cfg.source == "env" { cfg.path.join(".claude.json") } else { cfg.path.parent()?.join(".claude.json") })
}

/// Collega o scollega un connettore **solo in un progetto**, con `claude mcp add|remove
/// --scope local` dalla sua cartella. Prima copia `.claude.json` intero, senza leggerlo.
pub fn set_connector_local(store: &Store, env: &Env, name: &str, enable: bool, project: &Path) -> Result<Value> {
    let full = connector_command(name);
    let url = connector_url(name);
    if full.is_none() && url.is_none() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questo connettore non fa parte dei moduli."));
    }
    let settings_backup = project_checked(store, project)?;
    let backup = match claude_json_path(env).filter(|p| p.is_file()) {
        Some(p) => {
            let dir = store.data_dir().join(super::BACKUP_DIR).join("modules-connectors");
            std::fs::create_dir_all(&dir).map_err(AppError::io)?;
            let to = dir.join(format!("claude-json-{}.json", now_ms()));
            std::fs::copy(&p, &to).map_err(AppError::io)?;
            Some(to)
        }
        None => None,
    };
    let target = CliTarget { config_dir: env.target.config_dir.clone(), cwd: Some(project.to_path_buf()) };
    let cmd = match (enable, full, url) {
        (true, Some(c), _) => PluginCommand::McpAddLocal { name: name.into(), command: c },
        (true, None, Some(u)) => PluginCommand::McpAddHttpLocal { name: name.into(), url: u.into() },
        _ => PluginCommand::McpRemoveLocal { name: name.into() },
    };
    let out = run(env, &cmd, &target)?;
    let text = format!("{}{}", out.stdout, out.stderr);
    // Già collegato o già tolto in quel progetto non è un errore.
    let ok = out.code == Some(0) || (enable && text.contains("already exists")) || (!enable && text.contains("No ") && text.contains("found"));
    audit(store, Actor::User, if enable { "module.connector_added" } else { "module.connector_removed" }, name, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"scope": "project", "backup": backup.as_ref().map(|p| p.display().to_string()), "settings_backup": settings_backup.as_ref().map(|p| p.display().to_string()), "code": out.code, "url": url, "rule": if url.is_some() { "D-66" } else { "D-63" }}))?;
    if !ok {
        return Err(AppError::new(ErrorCode::ModelFailed, format!("Claude Code non ha {} il connettore «{name}»: {}", if enable { "collegato" } else { "scollegato" }, tail(&text))));
    }
    Ok(json!({"connector": name, "enabled": enable, "scope": "project", "backup": backup.map(|p| p.display().to_string())}))
}
