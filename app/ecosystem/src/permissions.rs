//! Regole di permesso approvate (risposta 11, D-61; blueprint 1.5.0 §1 punto 4): `deny` sulla lettura e sulla
//! modifica di `~/.ssh` e `~/.aws`, `ask` su `git push` (Bash e PowerShell). Si scrivono in `settings.json` di
//! Claude Code solo se mancano, dopo una copia del file; il ripristino rimette la copia identica se nessuno ha
//! cambiato il file dopo, altrimenti toglie solo le regole aggiunte da Plutonio. Sintassi verificata il
//! 2026-12-12 su https://code.claude.com/docs/en/permissions (`~/` = cartella personale, `Bash(git push *)`).

use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::sha256_hex;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const DENY: [&str; 4] = ["Read(~/.ssh/**)", "Edit(~/.ssh/**)", "Read(~/.aws/**)", "Edit(~/.aws/**)"];
pub const ASK: [&str; 2] = ["Bash(git push *)", "PowerShell(git push *)"];
const STATE: &str = "permission-rules-state.json";

fn rules() -> Vec<(&'static str, &'static str)> {
    DENY.iter().map(|r| ("deny", *r)).chain(ASK.iter().map(|r| ("ask", *r))).collect()
}

fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

fn read_settings(path: &Path) -> Result<Option<(Vec<u8>, Value)>> {
    let Ok(bytes) = std::fs::read(path) else { return Ok(None) };
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\u{feff}');
    if text.trim().is_empty() {
        return Ok(Some((bytes, json!({}))));
    }
    let v: Value = serde_json::from_str(text).map_err(|_| AppError::new(ErrorCode::ValidationFailed, "Il file settings.json di Claude Code non è leggibile: Plutonio non lo cambia."))?;
    if !v.is_object() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il file settings.json di Claude Code non ha la forma attesa: Plutonio non lo cambia."));
    }
    Ok(Some((bytes, v)))
}

fn has(v: &Value, kind: &str, rule: &str) -> bool {
    v["permissions"][kind].as_array().is_some_and(|a| a.iter().any(|x| x.as_str() == Some(rule)))
}

fn state(data: &Path) -> Value {
    std::fs::read_to_string(data.join(STATE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

/// Quali regole ci sono e quali mancano.
pub fn status(config_dir: Option<&Path>, data: &Path) -> Value {
    let Some(c) = config_dir else { return json!({"checked": false}) };
    match read_settings(&settings_path(c)) {
        Ok(found) => {
            let v = found.map(|f| f.1).unwrap_or(json!({}));
            let missing: Vec<&str> = rules().into_iter().filter(|(k, r)| !has(&v, k, r)).map(|(_, r)| r).collect();
            let st = state(data);
            json!({"checked": true, "ok": missing.is_empty(), "missing": missing, "added_by_plutonio": st["added"], "backup": st["backup"]})
        }
        Err(e) => json!({"checked": true, "ok": false, "error": e.message}),
    }
}

/// Aggiunge le regole che mancano (nient'altro cambia), dopo la copia del file in `install-backups/permissions`.
pub fn apply(config_dir: &Path, data: &Path, now_ms: u128) -> Result<Value> {
    let path = settings_path(config_dir);
    let found = read_settings(&path)?;
    let mut v = found.as_ref().map(|f| f.1.clone()).unwrap_or(json!({}));
    let add: Vec<(&str, &str)> = rules().into_iter().filter(|(k, r)| !has(&v, k, r)).collect();
    if add.is_empty() {
        return Ok(json!({"changed": false, "added": []}));
    }
    let dir = data.join("install-backups").join("permissions");
    std::fs::create_dir_all(&dir).map_err(AppError::io)?;
    let backup = match &found {
        Some((bytes, _)) => {
            let b = dir.join(format!("settings-{now_ms}.json"));
            std::fs::write(&b, bytes).map_err(AppError::io)?;
            Some(b)
        }
        None => None,
    };
    if !v["permissions"].is_object() {
        v["permissions"] = json!({});
    }
    for (k, r) in &add {
        if !v["permissions"][*k].is_array() {
            v["permissions"][*k] = json!([]);
        }
        v["permissions"][*k].as_array_mut().expect("array").push(json!(r));
    }
    let text = serde_json::to_string_pretty(&v).unwrap_or_default() + "\n";
    std::fs::create_dir_all(config_dir).map_err(AppError::io)?;
    let tmp = path.with_extension("json.plutonio-tmp");
    std::fs::write(&tmp, &text).map_err(AppError::io)?;
    std::fs::rename(&tmp, &path).map_err(AppError::io)?;
    let added: Vec<Value> = add.iter().map(|(k, r)| json!({"kind": k, "rule": r})).collect();
    let prev = state(data);
    // Se c'era già una copia (regole aggiunte prima), si tiene la più vecchia: è quella da rimettere.
    let backup_s = prev["backup"].as_str().map(String::from).or(backup.map(|b| b.to_string_lossy().into_owned()));
    let mut all_added: Vec<Value> = prev["added"].as_array().cloned().unwrap_or_default();
    all_added.extend(added.clone());
    let st = json!({"backup": backup_s, "file_existed": prev.get("file_existed").cloned().unwrap_or(json!(found.is_some())), "added": all_added, "after_hash": sha256_hex(text.as_bytes())});
    std::fs::write(data.join(STATE), st.to_string()).map_err(AppError::io)?;
    Ok(json!({"changed": true, "added": added, "backup": st["backup"]}))
}

/// Ripristino: copia identica se il file non è cambiato dopo Plutonio, altrimenti toglie solo le regole di Plutonio.
pub fn restore(config_dir: &Path, data: &Path, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Conferma per togliere le regole di permesso aggiunte da Plutonio."));
    }
    let st = state(data);
    let Some(added) = st["added"].as_array().filter(|a| !a.is_empty()) else {
        return Ok(json!({"restored": false, "message": "Plutonio non ha aggiunto regole di permesso."}));
    };
    let path = settings_path(config_dir);
    let current = std::fs::read(&path).ok();
    let untouched = current.as_ref().map(|b| sha256_hex(b)) == st["after_hash"].as_str().map(String::from);
    let how = if untouched {
        match st["backup"].as_str() {
            Some(b) => std::fs::copy(b, &path).map(|_| ()).map_err(AppError::io)?,
            None if st["file_existed"] == false => std::fs::remove_file(&path).map_err(AppError::io)?,
            None => return Err(AppError::new(ErrorCode::NotFound, "Manca la copia di settings.json.")),
        }
        "copia"
    } else {
        let Some((_, mut v)) = read_settings(&path)? else { return Ok(json!({"restored": false, "message": "settings.json non c'è più."})) };
        for a in added {
            let (k, r) = (a["kind"].as_str().unwrap_or(""), a["rule"].as_str().unwrap_or(""));
            if let Some(arr) = v["permissions"][k].as_array_mut() {
                arr.retain(|x| x.as_str() != Some(r));
            }
        }
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap_or_default() + "\n").map_err(AppError::io)?;
        "solo_regole"
    };
    let _ = std::fs::remove_file(data.join(STATE));
    Ok(json!({"restored": true, "how": how}))
}
