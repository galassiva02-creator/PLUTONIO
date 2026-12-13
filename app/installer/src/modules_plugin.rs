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
    if !files.iter().any(|(r, _)| r.ends_with("/SKILL.md")) {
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
            Ok(json!({"state": "installed", "version": version, "update": before.is_some(), "enabled_user": on}))
        }
        _ => fail("Claude Code non ha installato il plugin di modulo.".into(), json!({"reason": "INSTALL_FAILED", "code": out.code, "stderr": tail(&out.stderr), "version": version})),
    }
}

/// File delle impostazioni di un progetto toccato dall'accensione per progetto.
pub fn project_settings(root: &Path) -> PathBuf {
    root.join(".claude").join("settings.local.json")
}

/// Accende o spegne un plugin di modulo: `project = None` per tutto Claude Code (ambito user), altrimenti solo nel
/// progetto (ambito local, dalla sua cartella, con copia di `settings.local.json`).
pub fn set_enabled(store: &Store, env: &Env, plugin: &str, enable: bool, project: Option<&Path>) -> Result<Value> {
    if !is_module_plugin(plugin) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Nome di plugin di modulo non ammesso."));
    }
    let (scope, target, backup) = match project {
        None => (Scope::User, CliTarget { config_dir: env.target.config_dir.clone(), cwd: None }, None),
        Some(root) => {
            if !root.is_absolute() || !root.is_dir() {
                return Err(AppError::new(ErrorCode::NotFound, "La cartella del progetto non c'è su questo computer."));
            }
            // Solo la cartella di un progetto registrato in Plutonio: mai un percorso qualsiasi dall'interfaccia.
            let registered: bool = store.conn()
                .query_row("SELECT EXISTS(SELECT 1 FROM project WHERE root_path = ?1 AND archived_at IS NULL)", [root.to_string_lossy()], |r| r.get(0))
                .map_err(AppError::storage)?;
            if !registered {
                return Err(AppError::new(ErrorCode::ValidationFailed, "Questa cartella non è un progetto di Plutonio."));
            }
            let settings = project_settings(root);
            let backup = if settings.is_file() {
                let dir = store.data_dir().join(super::BACKUP_DIR).join("modules-projects");
                std::fs::create_dir_all(&dir).map_err(AppError::io)?;
                let tag: String = plutonio_core::store::sha256_hex(root.to_string_lossy().as_bytes()).trim_start_matches("sha256:").chars().take(12).collect();
                let to = dir.join(format!("{tag}-{}.json", now_ms()));
                std::fs::copy(&settings, &to).map_err(AppError::io)?;
                Some(to)
            } else {
                None
            };
            (Scope::Local, CliTarget { config_dir: env.target.config_dir.clone(), cwd: Some(root.to_path_buf()) }, backup)
        }
    };
    let cmd = if enable {
        PluginCommand::Enable { plugin: plugin.into(), marketplace: MARKETPLACE.into(), scope }
    } else {
        PluginCommand::Disable { plugin: plugin.into(), marketplace: MARKETPLACE.into(), scope }
    };
    let out = run(env, &cmd, &target)?;
    // «già acceso/spento in quell'ambito» non è un errore.
    let already = out.stderr.contains("already") || out.stdout.contains("already");
    let ok = out.code == Some(0) || already;
    let action = if enable { "module.enabled" } else { "module.disabled" };
    let scope_s = if project.is_some() { "project" } else { "user" };
    audit(store, Actor::User, action, plugin, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"scope": scope_s, "backup": backup.as_ref().map(|p| p.display().to_string()), "code": out.code}))?;
    if !ok {
        return Err(AppError::new(ErrorCode::ModelFailed, format!("Claude Code non ha {} il modulo: {}", if enable { "acceso" } else { "spento" }, tail(&out.stderr))));
    }
    Ok(json!({"plugin": plugin, "enabled": enable, "scope": scope_s, "backup": backup.map(|p| p.display().to_string())}))
}
