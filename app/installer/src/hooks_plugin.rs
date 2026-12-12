//! Percorso dedicato per il plugin generato `plutonio-hooks` (blueprint 1.5.0 §3.2, D-61).
//!
//! È l'unico plugin con hook che Plutonio installa da sé (eccezione nominata del D-54): contiene solo
//! `.claude-plugin/plugin.json` e `hooks/hooks.json`, e ogni voce chiama `plutonio-hook.exe` installato con
//! Plutonio. Non passa dal ciclo «importa, verifica, approva» (che rifiuta le parti eseguibili per il D-56):
//! qui i file li ha scritti Plutonio stesso e si controllano uno per uno prima di copiarli.
//!
//! Passi: controllo dei file (solo i due ammessi, JSON valido, senza BOM, solo comandi verso il programma
//! di Plutonio) → `claude plugin validate --strict` e prova in un profilo separato → copia di `settings.json`
//! → copia nel marketplace di Plutonio → `claude plugin install` (o `update`) in ambito user.
use super::{audit, err, marketplace_dir, run, write_marketplace_index, Env};
use plutonio_adapter_claude::environment;
use plutonio_adapter_claude::{trial_install, validate_with, MARKETPLACE};
use plutonio_core::audit_log::{Actor, Outcome as AuditOutcome};
use plutonio_core::error::{ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::{CliTarget, PluginCommand, Scope};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const PLUGIN: &str = "plutonio-hooks";
/// Cartella, dentro i dati di Plutonio, in cui l'ecosistema genera il plugin degli hook.
pub const SOURCE_DIR: &str = "bridge/plutonio-hooks";
const ALLOWED: [&str; 2] = [".claude-plugin/plugin.json", "hooks/hooks.json"];

/// Controlla i file del plugin generato: solo i due ammessi, JSON senza BOM, ogni gestore di tipo `command`
/// in forma exec verso `exe`. Restituisce i file (percorso relativo, contenuto) o i problemi trovati.
pub fn check_files(dir: &Path, exe: &Path) -> std::result::Result<Vec<(String, String)>, Vec<String>> {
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
            if !ALLOWED.contains(&rel.as_str()) {
                problems.push(format!("File non previsto nel plugin degli hook: {rel}"));
                continue;
            }
            match std::fs::read_to_string(&p) {
                Ok(t) if t.starts_with('\u{feff}') => problems.push(format!("{rel} comincia con un BOM: Claude Code lo rifiuterebbe.")),
                Ok(t) if serde_json::from_str::<Value>(&t).is_err() => problems.push(format!("{rel} non è JSON valido.")),
                Ok(t) => files.push((rel, t)),
                Err(e) => problems.push(format!("{rel} non si legge: {e}")),
            }
        }
    }
    for need in ALLOWED {
        if !files.iter().any(|(r, _)| r == need) && !problems.iter().any(|p| p.contains(need)) {
            problems.push(format!("Manca {need}."));
        }
    }
    if let Some((_, text)) = files.iter().find(|(r, _)| r == "hooks/hooks.json") {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let exe_s = exe.to_string_lossy().to_string();
        let mut handlers = 0;
        for (event, groups) in v["hooks"].as_object().into_iter().flatten() {
            for g in groups.as_array().into_iter().flatten() {
                for h in g["hooks"].as_array().into_iter().flatten() {
                    handlers += 1;
                    let args: Vec<&str> = h["args"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                    let ok = h["type"] == "command"
                        && h["command"].as_str() == Some(exe_s.as_str())
                        && args.first() == Some(&"run")
                        && args.get(1).is_some_and(|a| ["H1", "H2", "H3", "H4", "H5"].contains(a));
                    if !ok {
                        problems.push(format!("Gestore non ammesso su {event}: ogni voce deve chiamare il programma degli hook di Plutonio."));
                    }
                }
            }
        }
        if handlers == 0 {
            problems.push("hooks.json non contiene gestori.".into());
        }
    }
    let manifest = files.iter().find(|(r, _)| r == ".claude-plugin/plugin.json").and_then(|(_, t)| serde_json::from_str::<Value>(t).ok());
    if let Some(m) = manifest.as_ref().and_then(Value::as_object) {
        if m.get("name").and_then(Value::as_str) != Some(PLUGIN) {
            problems.push("Il manifesto non ha il nome plutonio-hooks.".into());
        }
        for k in m.keys().filter(|k| !matches!(k.as_str(), "name" | "version" | "description" | "author")) {
            problems.push(format!("Campo non previsto nel manifesto: {k}"));
        }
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

/// Versione installata di `plutonio-hooks` in ambito user e se è accesa (`None` se non c'è).
pub fn installed(env: &Env) -> Result<Option<(String, bool)>> {
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let list = run(env, &PluginCommand::List, &base)?;
    let listed = environment::parse_list(&list.stdout).ok_or_else(|| err(ErrorCode::ModelFailed, "Claude Code non ha restituito l'elenco dei plugin."))?;
    let id = format!("{PLUGIN}@{MARKETPLACE}");
    Ok(listed.into_iter().find(|p| p.id == id && p.scope == "user").map(|p| (p.version, p.enabled)))
}

/// Installa o aggiorna `plutonio-hooks` dalla cartella generata `source`. `exe` è `plutonio-hook.exe`.
pub fn deploy(store: &Store, env: &Env, source: &Path, exe: &Path) -> Result<Value> {
    let fail = |msg: String, details: Value| -> Result<Value> {
        audit(store, Actor::Plutonio, "hooks.deploy_failed", PLUGIN, AuditOutcome::Failed, details.clone())?;
        Ok(json!({"state": "failed", "message": msg, "details": details}))
    };
    if !exe.is_absolute() || !exe.is_file() {
        return fail("Il programma degli hook (plutonio-hook.exe) non c'è accanto a Plutonio: reinstalla Plutonio.".into(), json!({"reason": "EXE_MISSING"}));
    }
    let files = match check_files(source, exe) {
        Ok(f) => f,
        Err(p) => return fail(format!("Il plugin degli hook generato non è corretto: {}", p.join("; ")), json!({"reason": "BAD_FILES", "problems": p})),
    };
    let version = files.iter().find(|(r, _)| r == ".claude-plugin/plugin.json").and_then(|(_, t)| serde_json::from_str::<Value>(t).ok()).and_then(|m| m["version"].as_str().map(str::to_string)).unwrap_or_default();
    // Controllo ufficiale e prova in un profilo separato.
    let staging = store.data_dir().join(super::STAGING_DIR).join(format!("hooks-{}", now_ms()));
    let staged = staging.join(PLUGIN);
    for (rel, text) in &files {
        let p = staged.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&staged)).map_err(plutonio_core::error::AppError::io)?;
        std::fs::write(&p, text).map_err(plutonio_core::error::AppError::io)?;
    }
    let work = staging.join("work");
    let v = validate_with(env.cli, &staged, &work, env.timeout, true);
    let t = trial_install(env.cli, &staged, PLUGIN, "Hook di Plutonio", &work, env.timeout);
    let _ = std::fs::remove_dir_all(&staging);
    if v["status"] != "ok" || t["status"] != "ok" {
        return fail("Il controllo ufficiale di Claude Code o la prova nel profilo separato non sono riusciti.".into(), json!({"reason": "VALIDATION_FAILED", "validate": v, "trial_install": t}));
    }
    // Copia di sicurezza delle impostazioni utente, prima che Claude Code le cambi.
    if let Some(cfg) = env.config.as_ref() {
        let settings = cfg.path.join("settings.json");
        if settings.is_file() {
            let dir = store.data_dir().join(super::BACKUP_DIR).join("hooks");
            std::fs::create_dir_all(&dir).map_err(plutonio_core::error::AppError::io)?;
            std::fs::copy(&settings, dir.join(format!("settings-{}.json", now_ms()))).map_err(plutonio_core::error::AppError::io)?;
        }
    }
    // Copia nel marketplace di Plutonio.
    let mk = marketplace_dir(store);
    let dst = mk.join("plugins").join(PLUGIN);
    if dst.exists() {
        std::fs::remove_dir_all(&dst).map_err(plutonio_core::error::AppError::io)?;
    }
    for (rel, text) in &files {
        let p = dst.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&dst)).map_err(plutonio_core::error::AppError::io)?;
        std::fs::write(&p, text).map_err(plutonio_core::error::AppError::io)?;
    }
    write_marketplace_index(&mk).map_err(plutonio_core::error::AppError::io)?;
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let known = run(env, &PluginCommand::MarketplaceList, &base)?;
    let known: Value = serde_json::from_str(known.stdout.trim()).unwrap_or(json!([]));
    if !known.as_array().into_iter().flatten().any(|m| m["name"] == MARKETPLACE) {
        let out = run(env, &PluginCommand::MarketplaceAddUser(mk.clone()), &base)?;
        if out.code != Some(0) {
            return fail("Claude Code non ha aggiunto l'elenco dei plugin di Plutonio.".into(), json!({"reason": "MARKETPLACE_ADD_FAILED", "stderr": tail(&out.stderr)}));
        }
    }
    let (plugin, marketplace) = (PLUGIN.to_string(), MARKETPLACE.to_string());
    let before = installed(env)?;
    let cmd = match &before {
        Some(_) => PluginCommand::Update { plugin, marketplace, scope: Scope::User },
        None => PluginCommand::InstallScoped { plugin, marketplace, scope: Scope::User },
    };
    let out = run(env, &cmd, &base)?;
    let after = installed(env)?;
    match after {
        Some((ver, _)) if out.code == Some(0) && ver == version => {
            audit(store, Actor::Plutonio, "hooks.deployed", PLUGIN, AuditOutcome::Ok, json!({"version": version, "update": before.is_some(), "rule": "D-61"}))?;
            Ok(json!({"state": "installed", "version": version, "update": before.is_some()}))
        }
        _ => fail("Claude Code non ha installato il plugin degli hook.".into(), json!({"reason": "INSTALL_FAILED", "code": out.code, "stderr": tail(&out.stderr), "version": version})),
    }
}

/// Toglie `plutonio-hooks` da Claude Code e dal marketplace di Plutonio (disinstallazione di Plutonio,
/// o voce esclusa). Gli hook senza programma darebbero «failed to start» a ogni evento.
pub fn remove(store: &Store, env: &Env) -> Result<Value> {
    let base = CliTarget { config_dir: env.target.config_dir.clone(), cwd: None };
    let was = installed(env)?;
    if was.is_some() {
        let out = run(env, &PluginCommand::Uninstall { plugin: PLUGIN.into(), marketplace: MARKETPLACE.into(), scope: Scope::User }, &base)?;
        if out.code != Some(0) {
            audit(store, Actor::Plutonio, "hooks.remove_failed", PLUGIN, AuditOutcome::Failed, json!({"stderr": tail(&out.stderr)}))?;
            return Ok(json!({"state": "failed", "message": "Claude Code non ha tolto il plugin degli hook."}));
        }
    }
    let mk = marketplace_dir(store);
    let dir: PathBuf = mk.join("plugins").join(PLUGIN);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(plutonio_core::error::AppError::io)?;
        write_marketplace_index(&mk).map_err(plutonio_core::error::AppError::io)?;
    }
    audit(store, Actor::Plutonio, "hooks.removed", PLUGIN, AuditOutcome::Ok, json!({"was_installed": was.is_some()}))?;
    Ok(json!({"state": "removed", "was_installed": was.is_some()}))
}

fn tail(s: &str) -> String {
    let t: Vec<char> = s.chars().collect();
    t[t.len().saturating_sub(400)..].iter().collect()
}
