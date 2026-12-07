//! Modifiche di un compito e risultato (blueprint Fase 6 §5 passi 9–10, §6; tappa 6.4).
//!
//! Le modifiche restano nella copia di lavoro finché Valerio non preme «Applica», sempre con conferma
//! esplicita (mai dal solo profilo di autonomia) e con copia di sicurezza verificata di ogni file che si
//! sovrascrive o si cancella. Se un file del progetto è cambiato nel frattempo, ci si ferma prima di toccare
//! qualsiasi cosa. «Torna indietro» rimette gli originali.
use crate::workdir::{self, Change, Snapshot};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::Result;
use plutonio_core::store::sha256_hex;
use plutonio_core::{AppError, ErrorCode, Store};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn err(code: ErrorCode, msg: &str) -> AppError {
    AppError::new(code, msg)
}

fn io(e: std::io::Error) -> AppError {
    AppError::new(ErrorCode::StorageError, "Plutonio non riesce a scrivere un file.").with_details(json!({"io": e.to_string()}))
}

fn audit(store: &Store, actor: Actor, action: &str, run_id: &str, outcome: Outcome, details: Value) -> Result<()> {
    audit_log::append(store.conn(), store.masker(), NewEvent { actor, action, subject_type: Some("task_run"), subject_id: Some(run_id), outcome, details })?;
    Ok(())
}

struct RunPaths {
    project: PathBuf,
    work: PathBuf,
    task_dir: PathBuf,
}

fn paths(store: &Store, run_id: &str) -> Result<RunPaths> {
    let (root, work): (Option<String>, Option<String>) = store
        .conn()
        .query_row("SELECT p.root_path, r.workdir_path FROM task_run r JOIN project p ON p.id = r.project_id WHERE r.id = ?1", [run_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| err(ErrorCode::NotFound, "Compito non trovato."))?;
    let root = root.ok_or_else(|| err(ErrorCode::ValidationFailed, "Il progetto non ha una cartella sul PC."))?;
    let work = work.ok_or_else(|| err(ErrorCode::NotFound, "Questo compito non ha una copia di lavoro."))?;
    Ok(RunPaths { project: PathBuf::from(root), work: store.data_dir().join(&work), task_dir: store.data_dir().join(format!("tasks/{run_id}")) })
}

/// A fine compito: registra i file cambiati rispetto alla copia iniziale; «pronte da applicare» solo se il
/// compito è riuscito.
pub fn record(store: &Store, run_id: &str) -> Result<usize> {
    let p = paths(store, run_id)?;
    let base: Snapshot = serde_json::from_slice(&std::fs::read(p.task_dir.join("base.json")).map_err(io)?).unwrap_or_default();
    let after = workdir::snapshot(&p.work)?;
    let diff = workdir::diff(&base, &after);
    let c = store.conn();
    for (path, change, before, after) in &diff {
        let kind = match change {
            Change::Added => "added",
            Change::Modified => "modified",
            Change::Deleted => "deleted",
        };
        let after = after.as_deref().filter(|h| h.starts_with("sha256:"));
        c.execute("INSERT INTO task_change (run_id, path, change, sha_before, sha_after) VALUES (?1, ?2, ?3, ?4, ?5)", params![run_id, path, kind, before, after])?;
    }
    let state: String = c.query_row("SELECT state FROM task_run WHERE id = ?1", [run_id], |r| r.get(0))?;
    if !diff.is_empty() && state == "succeeded" {
        c.execute("UPDATE task_run SET changes_state = 'changes_ready' WHERE id = ?1", [run_id])?;
    }
    Ok(diff.len())
}

/// Risultato del compito (schema `task-result`), salvato in `task_run.result_json`.
pub fn build_result(store: &Store, run_id: &str) -> Result<Value> {
    let c = store.conn();
    let (state, cost, plan_json): (String, f64, String) = c.query_row(
        "SELECT r.state, r.cost_usd_total, p.plan_json FROM task_run r JOIN task_plan p ON p.id = r.plan_id WHERE r.id = ?1",
        [run_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let plan: Value = serde_json::from_str(&plan_json).unwrap_or_default();
    let mut st = c.prepare("SELECT step_id, state, error, output_text FROM task_step WHERE run_id = ?1 ORDER BY CAST(substr(step_id, 2) AS INTEGER)")?;
    let rows: Vec<(String, String, Option<String>, Option<String>)> = st.query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
    let mut steps = vec![];
    let (mut done, mut not_verified, mut remaining) = (vec![], vec![], vec![]);
    let mut only_unverified = true;
    for (id, s, error, _) in &rows {
        let mut vs = c.prepare("SELECT method, verdict, notes FROM task_verification WHERE run_id = ?1 AND step_id = ?2 ORDER BY method")?;
        let ver: Vec<(String, String, Option<String>)> = vs.query_map(params![run_id, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        let verdict = if !ver.is_empty() && ver.iter().all(|v| v.1 == "pass") {
            "pass"
        } else if ver.iter().any(|v| v.1 == "fail") {
            "fail"
        } else {
            "unknown"
        };
        let title = plan["steps"].as_array().into_iter().flatten().find(|x| x["id"] == id.as_str()).and_then(|x| x["title"].as_str()).unwrap_or("").to_string();
        let notes: Vec<String> = ver.iter().filter_map(|v| v.2.clone()).chain(error.clone()).collect();
        let mut sj = json!({"step_id": id, "state": s, "verdict": verdict, "method": ver.iter().map(|v| v.0.clone()).collect::<Vec<_>>()});
        if !notes.is_empty() {
            sj["notes"] = json!(notes.join(" · ").chars().take(2000).collect::<String>());
        }
        steps.push(sj);
        match s.as_str() {
            "passed" => done.push(format!("{id}: {title}")),
            "failed" if ver.iter().any(|v| v.1 != "pass") && error.as_deref() == Some("risultato non verificato") => not_verified.push(format!("{id}: {title}")),
            _ => {
                only_unverified = false;
                remaining.push(format!("{id}: {title} ({s})"));
            }
        }
    }
    let outcome = match state.as_str() {
        "succeeded" => "verified",
        "cancelled" => "cancelled",
        _ if !not_verified.is_empty() && only_unverified => "not_verified",
        _ => "failed",
    };
    let mut used = vec![];
    for s in plan["steps"].as_array().into_iter().flatten() {
        for comp in s["components"].as_array().into_iter().flatten() {
            let name = comp["invoke_as"].as_str().unwrap_or("").to_string();
            if !used.contains(&name) {
                used.push(name);
            }
        }
    }
    let mut perms: Vec<String> = vec!["Lettura dei file della copia del progetto".into()];
    if plan["writes"] == true {
        perms.push("Modifica, solo nella copia, dei file indicati nel piano".into());
    }
    let mut ch = c.prepare("SELECT path, change, sha_before, sha_after FROM task_change WHERE run_id = ?1 ORDER BY path")?;
    let changes: Vec<Value> = ch
        .query_map([run_id], |r| Ok(json!({"path": r.get::<_, String>(0)?, "change": r.get::<_, String>(1)?, "sha_before": r.get::<_, Option<String>>(2)?, "sha_after": r.get::<_, Option<String>>(3)?})))?
        .collect::<std::result::Result<_, _>>()?;
    let result = json!({
        "schema_version": "0.1", "run_id": run_id, "outcome": outcome,
        "summary": {"done": done, "used_components": used, "permissions": perms, "not_verified": not_verified, "remaining": remaining},
        "steps": steps, "changes": changes, "cost_usd_total": (cost * 10000.0).round() / 10000.0, "cost_is_estimate": true,
        "second_brain_proposals": [],
    });
    let result = store.masker().mask_value(&result);
    c.execute("UPDATE task_run SET result_json = ?1 WHERE id = ?2", params![result.to_string(), run_id])?;
    Ok(result)
}

/// Conferma esplicita di Valerio per «Applica» (blueprint §6: sempre, con qualsiasi profilo).
pub fn confirm_apply(store: &Store, run_id: &str) -> Result<String> {
    let c = store.conn();
    let (state, changes): (String, String) = c.query_row("SELECT state, changes_state FROM task_run WHERE id = ?1", [run_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or_else(|| err(ErrorCode::NotFound, "Compito non trovato."))?;
    if state != "succeeded" || changes != "changes_ready" {
        return Err(err(ErrorCode::InvalidTransition, "Non ci sono modifiche verificate da applicare."));
    }
    // L'impronta dell'approvazione è quella dell'elenco delle modifiche: se cambiasse, la conferma non varrebbe.
    let hash = changes_hash(store, run_id)?;
    let id = ulid::Ulid::generate().to_string();
    c.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at) VALUES (?1, 'task_changes', ?2, ?3, 'approved', NULL, 'user', ?4)",
        params![id, run_id, hash, now_utc(c)?],
    )?;
    audit(store, Actor::User, "task.apply_confirmed", run_id, Outcome::Ok, json!({"changes_hash": hash}))?;
    Ok(id)
}

fn changes_hash(store: &Store, run_id: &str) -> Result<String> {
    let mut st = store.conn().prepare("SELECT path, change, COALESCE(sha_before, ''), COALESCE(sha_after, '') FROM task_change WHERE run_id = ?1 ORDER BY path")?;
    let rows: Vec<String> = st.query_map([run_id], |r| Ok(format!("{}|{}|{}|{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?.collect::<std::result::Result<_, _>>()?;
    Ok(sha256_hex(rows.join("\n").as_bytes()))
}

type Row = (String, String, Option<String>, Option<String>);

fn rows(store: &Store, run_id: &str) -> Result<Vec<Row>> {
    let mut st = store.conn().prepare("SELECT path, change, sha_before, sha_after FROM task_change WHERE run_id = ?1 ORDER BY path")?;
    let r = st.query_map([run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
    Ok(r)
}

fn hash_of(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|b| sha256_hex(&b))
}

fn conflict(changed: Vec<String>) -> AppError {
    err(ErrorCode::Conflict, "Alcuni file del progetto sono cambiati dopo l'inizio del compito: Plutonio non li sovrascrive. Rifai il compito sui file nuovi.")
        .with_details(json!({"paths": changed}))
}

/// «Applica»: dopo la conferma, con copia di sicurezza verificata; se un file è cambiato nel frattempo non
/// tocca nulla; se una scrittura fallisce a metà rimette gli originali.
pub fn apply(store: &Store, run_id: &str) -> Result<usize> {
    let c = store.conn();
    let ok: bool = c
        .query_row(
            "SELECT 1 FROM approval WHERE subject_type = 'task_changes' AND subject_id = ?1 AND decision = 'approved' AND decided_by = 'user' AND conditions IS NULL AND plan_hash = ?2 AND consumed_at IS NULL",
            params![run_id, changes_hash(store, run_id)?],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if !ok {
        return Err(err(ErrorCode::ApprovalRequired, "Per applicare le modifiche serve la tua conferma."));
    }
    let p = paths(store, run_id)?;
    let list = rows(store, run_id)?;
    // 1. Il progetto è ancora com'era quando è stato copiato?
    let changed: Vec<String> = list.iter().filter(|(path, _, before, _)| hash_of(&p.project.join(path)) != *before).map(|r| r.0.clone()).collect();
    if !changed.is_empty() {
        audit(store, Actor::Plutonio, "task.apply", run_id, Outcome::Denied, json!({"conflicts": changed.len()}))?;
        return Err(conflict(changed));
    }
    // 2. Copie di sicurezza, verificate rileggendole.
    let backup = p.task_dir.join("backup");
    for (path, change, before, _) in &list {
        if change == "added" {
            continue;
        }
        let bytes = std::fs::read(p.project.join(path)).map_err(io)?;
        let to = backup.join(path);
        std::fs::create_dir_all(to.parent().unwrap_or(&backup)).map_err(io)?;
        std::fs::write(&to, &bytes).map_err(io)?;
        if hash_of(&to) != *before {
            return Err(err(ErrorCode::BackupUnverified, "La copia di sicurezza di un file non è uguale all'originale: non applico nulla."));
        }
        c.execute(
            "UPDATE task_change SET backup_path = ?1, backup_verified = 1 WHERE run_id = ?2 AND path = ?3",
            params![format!("tasks/{run_id}/backup/{path}"), run_id, path],
        )?;
    }
    // 3. Scrittura; al primo errore si torna indietro.
    let mut done: Vec<&Row> = vec![];
    for r in &list {
        let (path, change, _, after) = r;
        let target = p.project.join(path);
        let res = (|| -> std::io::Result<()> {
            if change == "deleted" {
                std::fs::remove_file(&target)
            } else {
                let bytes = std::fs::read(p.work.join(path))?;
                if Some(sha256_hex(&bytes)) != *after {
                    return Err(std::io::Error::other("copia di lavoro cambiata"));
                }
                if let Some(d) = target.parent() {
                    std::fs::create_dir_all(d)?;
                }
                std::fs::write(&target, bytes)
            }
        })();
        if let Err(e) = res {
            let _ = restore(&p, &backup, &done);
            audit(store, Actor::Plutonio, "task.apply", run_id, Outcome::Failed, json!({"error": e.to_string()}))?;
            return Err(io(e));
        }
        done.push(r);
    }
    let tx = c.unchecked_transaction()?;
    tx.execute("UPDATE approval SET consumed_at = ?1 WHERE subject_type = 'task_changes' AND subject_id = ?2 AND consumed_at IS NULL", params![now_utc(&tx)?, run_id])?;
    tx.execute("UPDATE task_run SET changes_state = 'applied' WHERE id = ?1", [run_id])?;
    tx.commit()?;
    audit(store, Actor::User, "task.apply", run_id, Outcome::Ok, json!({"files": list.len()}))?;
    Ok(list.len())
}

fn restore(p: &RunPaths, backup: &Path, done: &[&Row]) -> std::io::Result<()> {
    for (path, change, _, _) in done.iter().rev().copied() {
        let target = p.project.join(path);
        if change == "added" {
            std::fs::remove_file(&target)?;
        } else {
            std::fs::write(&target, std::fs::read(backup.join(path))?)?;
        }
    }
    Ok(())
}

/// «Torna indietro» dopo «Applica»: rimette gli originali, se nel frattempo i file non sono cambiati ancora.
pub fn revert(store: &Store, run_id: &str) -> Result<usize> {
    let c = store.conn();
    let state: String = c.query_row("SELECT changes_state FROM task_run WHERE id = ?1", [run_id], |r| r.get(0)).optional()?.ok_or_else(|| err(ErrorCode::NotFound, "Compito non trovato."))?;
    if state != "applied" {
        return Err(err(ErrorCode::InvalidTransition, "Queste modifiche non sono state applicate."));
    }
    let p = paths(store, run_id)?;
    let list = rows(store, run_id)?;
    let changed: Vec<String> = list.iter().filter(|(path, _, _, after)| hash_of(&p.project.join(path)) != *after).map(|r| r.0.clone()).collect();
    if !changed.is_empty() {
        return Err(conflict(changed));
    }
    let backup = p.task_dir.join("backup");
    for (path, change, before, _) in &list {
        let target = p.project.join(path);
        if change == "added" {
            std::fs::remove_file(&target).map_err(io)?;
        } else {
            let bytes = std::fs::read(backup.join(path)).map_err(io)?;
            if Some(sha256_hex(&bytes)) != *before {
                return Err(err(ErrorCode::BackupUnverified, "Una copia di sicurezza non è più integra."));
            }
            if let Some(d) = target.parent() {
                std::fs::create_dir_all(d).map_err(io)?;
            }
            std::fs::write(&target, bytes).map_err(io)?;
        }
    }
    c.execute("UPDATE task_run SET changes_state = 'reverted' WHERE id = ?1", [run_id])?;
    audit(store, Actor::User, "task.revert", run_id, Outcome::Ok, json!({"files": list.len()}))?;
    Ok(list.len())
}

/// «Scarta»: le modifiche restano solo nella copia, il progetto non cambia.
pub fn discard(store: &Store, run_id: &str) -> Result<()> {
    store.conn().execute("UPDATE task_run SET changes_state = 'discarded' WHERE id = ?1 AND changes_state = 'changes_ready'", [run_id]).map_err(AppError::from).and_then(|n| {
        if n == 1 { Ok(()) } else { Err(err(ErrorCode::InvalidTransition, "Non ci sono modifiche da scartare.")) }
    })?;
    audit(store, Actor::User, "task.discard", run_id, Outcome::Ok, json!({}))
}
