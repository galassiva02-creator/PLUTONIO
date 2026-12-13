//! Pulizia in blocco (1.7.0, D-67, FR-076, T-122): togliere da Claude Code, con **un solo sì** per l'elenco scelto,
//! plugin e skill che non servono. Mai Plutonio, lo Standard, i moduli e i loro plugin per progetto, i plugin di
//! claude.ai (`@synced`) o integrati (`@builtin`). Ogni voce si rimette com'era.
//!
//! - Plugin e skill **non** installati da Plutonio: si usa la rimozione della Fase 9 (D-39: `claude plugin uninstall`
//!   o skill spostata in copia, con copia delle impostazioni).
//! - Plugin installati da Plutonio: si passa dal ciclo di vita dell'installatore (azione «remove»), così la sua
//!   installazione resta coerente; «Rimetti com'era» lo reinstalla dalla stessa versione del catalogo.
use crate::prepare::Ops;
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::sha256_hex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

/// Nomi che la pulizia non tocca mai: Plutonio, plugin dei moduli e plugin per progetto dei moduli.
fn protected_name(name: &str, levels: &BTreeMap<String, String>, module_plugins: &BTreeSet<String>) -> Option<&'static str> {
    if matches!(name, "plutonio" | "plutonio-hooks") || name.starts_with("plutonio-mod-") {
        return Some("fa parte di Plutonio");
    }
    if levels.get(name).map(String::as_str) == Some("STANDARD") {
        return Some("fa parte dello Standard");
    }
    if module_plugins.contains(name) {
        return Some("si accende dai Moduli, solo nei progetti");
    }
    None
}

pub(crate) fn module_plugins() -> BTreeSet<String> {
    let mut out: BTreeSet<String> = plutonio_installer::modules_plugin::FOREIGN_PER_PROJECT.iter().map(|s| s.to_string()).collect();
    for m in crate::modules::seed()["modules"].as_array().into_iter().flatten() {
        for f in m["per_project"].as_array().into_iter().flatten() {
            if let Some(p) = f["plugin"].as_str() {
                out.insert(p.to_string());
            }
        }
    }
    out
}

/// Installazioni vive fatte da Plutonio (ultima di ogni catena), plugin per tutto Claude Code.
fn plutonio_installs(ops: &dyn Ops) -> Result<Vec<(String, String, String)>> {
    let mut q = ops
        .store()
        .conn()
        .prepare(
            "SELECT i.id, p.plugin_name, i.state FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE i.state IN ('installed','disabled') AND p.scope = 'user'
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY p.plugin_name",
        )
        .map_err(st)?;
    let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(st)?.collect::<std::result::Result<Vec<_>, _>>().map_err(st)?;
    Ok(rows)
}

/// L'elenco delle voci che si possono togliere, con il motivo per cui le altre restano fuori.
/// Chiede a Claude Code l'elenco aggiornato (stesso comando del controllo della Fase 9).
pub fn candidates(ops: &mut dyn Ops) -> Result<Value> {
    ops.call("install_existing_scan", json!({}))?;
    let levels = crate::space::base_levels();
    let mods = module_plugins();
    let mut items: Vec<Value> = vec![];
    let mut kept: Vec<Value> = vec![];
    let existing = ops.call("install_existing_list", json!({}))?;
    for r in existing["items"].as_array().into_iter().flatten() {
        let kind = r["kind"].as_str().unwrap_or("");
        if !matches!(kind, "plugin" | "skill") || r["present"] != true || r["state"] == "removed" {
            continue;
        }
        let (name, market) = match kind {
            "plugin" => (r["detail"]["plugin"].as_str().unwrap_or("").to_string(), r["detail"]["marketplace"].as_str().unwrap_or("").to_string()),
            _ => (r["name"].as_str().unwrap_or("").to_string(), String::new()),
        };
        let label = r["name"].as_str().unwrap_or(&name).to_string();
        if r["scope"] != "user" {
            kept.push(json!({"name": label, "why": "è di un progetto o dell'organizzazione"}));
            continue;
        }
        if matches!(market.as_str(), "synced" | "builtin") {
            kept.push(json!({"name": label, "why": if market == "synced" { "viene da claude.ai: si spegne su claude.ai" } else { "fa parte di Claude Code" }}));
            continue;
        }
        if let Some(why) = protected_name(&name, &levels, &mods) {
            kept.push(json!({"name": label, "why": why}));
            continue;
        }
        items.push(json!({"key": format!("existing:{}", r["id"].as_str().unwrap_or("")), "kind": kind, "name": label, "origin": "other",
            "level": levels.get(&name), "enabled": r["detail"]["enabled"], "verdict": r["verdict"]}));
    }
    for (id, name, state) in plutonio_installs(ops)? {
        if let Some(why) = protected_name(&name, &levels, &mods) {
            kept.push(json!({"name": format!("{name}@plutonio-local"), "why": why}));
            continue;
        }
        items.push(json!({"key": format!("plutonio:{id}"), "kind": "plugin", "name": format!("{name}@plutonio-local"), "origin": "plutonio",
            "level": levels.get(&name), "enabled": state == "installed"}));
    }
    items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(json!({"items": items, "kept": kept}))
}

/// Impronta dell'elenco scelto: il sì vale solo per quelle voci.
pub fn choice_hash(keys: &[String]) -> String {
    let mut k = keys.to_vec();
    k.sort();
    k.dedup();
    sha256_hex(k.join("\n").as_bytes()).trim_start_matches("sha256:").to_string()
}

fn remove_plutonio(ops: &mut dyn Ops, installation: &str) -> std::result::Result<(), String> {
    let p = ops.call("install_prepare", json!({"action": "remove", "installation_id": installation})).map_err(|e| e.message)?;
    let new_id = p["installation_id"].as_str().unwrap_or_default().to_string();
    let r = ops.call("install_run", json!({"installation_id": new_id, "confirmed_plan_hash": p["plan_hash"]})).map_err(|e| e.message)?;
    if r["installation"]["state"] == "removed" {
        Ok(())
    } else {
        Err(r["result"]["error"]["message"].as_str().unwrap_or("Claude Code non ha tolto il plugin.").to_string())
    }
}

/// «Togli quelli scelti»: un solo sì per l'elenco (D-40 caso B), un esito per voce; una voce che non riesce non
/// ferma le altre. Le chiavi devono essere ancora nell'elenco attuale (niente voci protette fatte passare a mano).
pub fn remove(ops: &mut dyn Ops, keys: &[String], confirmed_hash: &str) -> Result<Value> {
    if keys.is_empty() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Scegli nell'elenco che cosa togliere."));
    }
    if choice_hash(keys) != confirmed_hash {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Togliere qualcosa da Claude Code chiede la tua conferma sull'elenco che hai scelto."));
    }
    let list = candidates(ops)?;
    let allowed: BTreeMap<String, Value> = list["items"].as_array().into_iter().flatten().filter_map(|i| i["key"].as_str().map(|k| (k.to_string(), i.clone()))).collect();
    let mut results = vec![];
    for key in keys {
        let Some(item) = allowed.get(key) else {
            results.push(json!({"key": key, "ok": false, "message": "Non è più nell'elenco di ciò che si può togliere."}));
            continue;
        };
        let outcome = if let Some(id) = key.strip_prefix("existing:") {
            match ops.call("install_existing_remove", json!({"id": id, "confirmed": true})) {
                Ok(r) if r["removed"] == true => Ok(()),
                Ok(r) => Err(r["detail"].as_str().unwrap_or("Non riuscito.").to_string()),
                Err(e) => Err(e.message),
            }
        } else if let Some(inst) = key.strip_prefix("plutonio:") {
            remove_plutonio(ops, inst)
        } else {
            Err("Voce non riconosciuta.".into())
        };
        results.push(match outcome {
            Ok(()) => json!({"key": key, "name": item["name"], "ok": true}),
            Err(m) => json!({"key": key, "name": item["name"], "ok": false, "message": m}),
        });
    }
    let done = results.iter().filter(|r| r["ok"] == true).count();
    Ok(json!({"results": results, "removed": done, "failed": results.len() - done}))
}

/// Voci tolte (da qui o dalla Fase 9) che si possono rimettere.
pub fn removed(ops: &mut dyn Ops) -> Result<Value> {
    let mut items = vec![];
    let existing = ops.call("install_existing_list", json!({}))?;
    for r in existing["items"].as_array().into_iter().flatten().filter(|r| r["state"] == "removed" && matches!(r["kind"].as_str(), Some("plugin") | Some("skill"))) {
        items.push(json!({"key": format!("existing:{}", r["id"].as_str().unwrap_or("")), "name": r["name"], "kind": r["kind"], "removed_at": r["removed_at"]}));
    }
    let mut q = ops
        .store()
        .conn()
        .prepare(
            "SELECT i.id, p.plugin_name, i.finished_at FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE i.state = 'removed' AND p.action = 'remove' AND p.scope = 'user'
               AND NOT EXISTS (SELECT 1 FROM installation j JOIN install_plan q ON q.id = j.plan_id WHERE q.plugin_name = p.plugin_name AND j.state IN ('installed','disabled') AND j.started_at > i.started_at)
             ORDER BY i.started_at DESC",
        )
        .map_err(st)?;
    let mut seen = BTreeSet::new();
    for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?))).map_err(st)? {
        let (id, name, at) = row.map_err(st)?;
        if seen.insert(name.clone()) {
            items.push(json!({"key": format!("plutonio:{id}"), "name": format!("{name}@plutonio-local"), "kind": "plugin", "removed_at": at}));
        }
    }
    Ok(json!({"items": items}))
}

/// «Rimetti com'era» per una voce tolta.
pub fn restore(ops: &mut dyn Ops, key: &str) -> Result<Value> {
    if let Some(id) = key.strip_prefix("existing:") {
        return ops.call("install_existing_restore", json!({"id": id}));
    }
    let Some(removal) = key.strip_prefix("plutonio:") else {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Voce non riconosciuta."));
    };
    // La versione da rimettere è quella del piano di rimozione (stesso componente, stesso pacchetto).
    let (package, version): (Option<String>, String) = ops
        .store()
        .conn()
        .query_row(
            "SELECT p.package_id, p.version_id FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.id = ?1 AND i.state = 'removed'",
            [removal],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| AppError::new(ErrorCode::NotFound, "Non trovo la rimozione da annullare."))?;
    let args = match package {
        Some(p) => json!({"action": "install", "package_id": p}),
        None => json!({"action": "install", "version_id": version}),
    };
    let p = ops.call("install_prepare", args)?;
    let new_id = p["installation_id"].as_str().unwrap_or_default().to_string();
    let r = ops.call("install_run", json!({"installation_id": new_id, "confirmed_plan_hash": p["plan_hash"]}))?;
    Ok(json!({"key": key, "restored": r["installation"]["state"] == "installed"}))
}
