//! Programmi esterni della base (blueprint Fase 9 §5-bis, D-36, D-40; tappa 9.7).
//!
//! Solo i canali ufficiali verificati nella scheda (WinGet, npm, uv tool), versione fissata, comando
//! annotato nel registro prima di avviarlo. Con il consenso permanente (D-40) si installano senza un
//! sì per voce; una voce senza canale non si installa mai; un programma già presente non si reinstalla
//! e non si cambia di versione; la disinstallazione chiede sempre la conferma (D-40 caso B).
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome as AuditOutcome};
use plutonio_core::consent;
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::programs::{parse_find, Channel, ProgramCommand, ProgramRunner};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::time::Duration;

/// Un'installazione con WinGet o uv (con PyTorch per Whisper) può durare molti minuti.
pub const INSTALL_TIMEOUT: Duration = Duration::from_secs(40 * 60);
const FIND_TIMEOUT: Duration = Duration::from_secs(120);

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn audit(store: &Store, actor: Actor, action: &str, id: &str, outcome: AuditOutcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor, action, subject_type: Some("program"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

fn entry(store: &Store, expected_id: &str) -> Result<(Value, bool)> {
    let row: Option<(String, i64)> = store
        .conn()
        .query_row("SELECT entry_json, excluded FROM expected_component WHERE id = ?1", [expected_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(st)?;
    let Some((e, excluded)) = row else {
        return Err(AppError::new(ErrorCode::NotFound, "Questo programma non è tra i componenti previsti."));
    };
    let e: Value = serde_json::from_str(&e).unwrap_or(Value::Null);
    if !e["program"].is_object() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questa voce non è un programma esterno."));
    }
    Ok((e, excluded == 1))
}

fn command(p: &Value, install: bool) -> Option<ProgramCommand> {
    let channel = Channel::parse(p["channel"].as_str()?)?;
    let package = p["package"].as_str()?.to_string();
    Some(if install {
        ProgramCommand::Install { channel, package, version: p["version"].as_str()?.to_string() }
    } else {
        ProgramCommand::Uninstall { channel, package }
    })
}

/// Anteprima (T-38): comando esatto, licenza, requisiti, avvisi. Non avvia nulla.
pub fn preview(store: &Store, expected_id: &str) -> Result<Value> {
    let (e, excluded) = entry(store, expected_id)?;
    let p = &e["program"];
    let cmd = command(p, true);
    Ok(json!({
        "expected_id": expected_id, "name": e["name"], "license": e["license"], "requirements": e["requirements"],
        "warning": e.get("warning"), "note": p.get("note"), "channel": p["channel"], "package": p.get("package"), "version": p.get("version"),
        "requires": p.get("requires").cloned().unwrap_or(json!([])), "source_doc": p["source_doc"],
        "installable": cmd.is_some() && !excluded, "excluded": excluded,
        "why_not": if excluded { json!("Tolto da te dai componenti previsti.") } else { p.get("why_none").cloned().unwrap_or(Value::Null) },
        "command": cmd.as_ref().map(|c| c.display()),
    }))
}

fn state_of(store: &Store, expected_id: &str) -> Result<Option<String>> {
    store
        .conn()
        .query_row("SELECT state FROM program_installation WHERE expected_id = ?1", [expected_id], |r| r.get(0))
        .optional()
        .map_err(st)
}

fn record(store: &Store, expected_id: &str, p: &Value, version: &str, owned: bool, state: &str, detail: Option<&str>) -> Result<()> {
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute(
            "INSERT INTO program_installation (expected_id, channel, package, version, owned, state, detail, installed_at, checked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
             ON CONFLICT(expected_id) DO UPDATE SET channel = excluded.channel, package = excluded.package, version = excluded.version,
               owned = excluded.owned, state = excluded.state, detail = excluded.detail, checked_at = excluded.checked_at, removed_at = NULL",
            params![expected_id, p["channel"].as_str(), p["package"].as_str(), version, owned as i64, state, detail, now],
        )
        .map_err(st)?;
    Ok(())
}

/// Installa in automatico un programma previsto (D-40). Mai errori per un singolo esito: tornano nel risultato.
pub fn install(store: &Store, runner: &dyn ProgramRunner, expected_id: &str) -> Result<Value> {
    let (e, excluded) = entry(store, expected_id)?;
    let p = e["program"].clone();
    if excluded {
        return Ok(json!({"expected_id": expected_id, "state": "skipped", "reason": "excluded"}));
    }
    if consent::active(store.conn())?.is_none() {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Per installare i programmi in automatico serve prima «Prepara tutto»."));
    }
    let Some(cmd) = command(&p, true) else {
        return Ok(json!({"expected_id": expected_id, "state": "not_installable", "reason": p["why_none"]}));
    };
    // Prima le dipendenze (per esempio uv e FFmpeg per Whisper).
    for req in p["requires"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if !matches!(state_of(store, req)?.as_deref(), Some("installed" | "present")) {
            return Ok(json!({"expected_id": expected_id, "state": "waiting", "reason": "requires", "requires": req}));
        }
    }
    let channel = cmd.channel();
    if runner.locate(channel).is_none() {
        let why = match channel {
            Channel::Winget => "Su questo computer manca WinGet (App Installer di Microsoft).",
            Channel::Npm => "Su questo computer manca Node.js (npm).",
            Channel::Uv => "Manca uv: si installa prima, poi si riprova.",
        };
        return Ok(json!({"expected_id": expected_id, "state": "waiting", "reason": "missing_tool", "message": why}));
    }
    let package = p["package"].as_str().unwrap_or_default().to_string();
    let find = ProgramCommand::Find { channel, package: package.clone() };
    let found = runner.run(&find, FIND_TIMEOUT).ok().and_then(|o| parse_find(channel, &package, &o));
    if let Some(v) = found {
        let ours = matches!(state_of(store, expected_id)?.as_deref(), Some("installed"));
        record(store, expected_id, &p, &v, ours, if ours { "installed" } else { "present" }, None)?;
        audit(store, Actor::Plutonio, "program.already_present", expected_id, AuditOutcome::Ok, json!({"rule": "D-40", "version": v, "channel": channel.as_str()}))?;
        return Ok(json!({"expected_id": expected_id, "state": if ours { "installed" } else { "present" }, "version": v, "already": true}));
    }

    let shown = cmd.display();
    audit(store, Actor::Plutonio, "program.install_started", expected_id, AuditOutcome::Ok, json!({"rule": "D-40", "command": shown}))?;
    let out = runner.run(&cmd, INSTALL_TIMEOUT).map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    let after = runner.run(&find, FIND_TIMEOUT).ok().and_then(|o| parse_find(channel, &package, &o));
    let version = p["version"].as_str().unwrap_or_default();
    if out.code == Some(0) && after.is_some() {
        record(store, expected_id, &p, after.as_deref().unwrap_or(version), true, "installed", None)?;
        audit(store, Actor::Plutonio, "program.installed", expected_id, AuditOutcome::Ok, json!({"rule": "D-40", "command": shown, "version": after}))?;
        Ok(json!({"expected_id": expected_id, "state": "installed", "version": after, "command": shown}))
    } else {
        let tail: String = format!("{}\n{}", out.stdout, out.stderr).lines().rev().filter(|l| !l.trim().is_empty()).take(4).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" / ");
        let detail = if out.timed_out { "Tempo scaduto.".to_string() } else { format!("codice {:?}: {tail}", out.code) };
        record(store, expected_id, &p, version, false, "failed", Some(&detail))?;
        audit(store, Actor::Plutonio, "program.installed", expected_id, AuditOutcome::Failed, json!({"rule": "D-40", "command": shown, "detail": detail}))?;
        Ok(json!({"expected_id": expected_id, "state": "failed", "detail": detail, "command": shown}))
    }
}

/// Disinstalla: solo con la conferma della persona (D-40 caso B), e solo se l'ha installato Plutonio.
pub fn uninstall(store: &Store, runner: &dyn ProgramRunner, expected_id: &str, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Disinstallare un programma chiede sempre la tua conferma."));
    }
    let (e, _) = entry(store, expected_id)?;
    let owned: bool = store
        .conn()
        .query_row("SELECT owned FROM program_installation WHERE expected_id = ?1 AND state = 'installed'", [expected_id], |r| r.get::<_, i64>(0))
        .optional()
        .map_err(st)?
        .map(|o| o == 1)
        .unwrap_or(false);
    if !owned {
        return Err(AppError::new(ErrorCode::Conflict, "Questo programma non l'ha installato Plutonio: si disinstalla dalle impostazioni di Windows."));
    }
    let cmd = command(&e["program"], false).ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, "Programma senza canale."))?;
    let out = runner.run(&cmd, INSTALL_TIMEOUT).map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    let ok = out.code == Some(0);
    if ok {
        let now = now_utc(store.conn())?;
        store
            .conn()
            .execute("UPDATE program_installation SET state = 'removed', removed_at = ?2 WHERE expected_id = ?1", params![expected_id, now])
            .map_err(st)?;
        // Tolto per scelta della persona: «Prepara tutto» non lo rimette (si rimette con «Rimetti tra i previsti»).
        store.conn().execute("UPDATE expected_component SET excluded = 1, updated_at = ?2 WHERE id = ?1", params![expected_id, now]).map_err(st)?;
    }
    audit(store, Actor::User, "program.uninstalled", expected_id, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed },
        json!({"rule": "D-40 B", "command": cmd.display()}))?;
    Ok(json!({"expected_id": expected_id, "removed": ok}))
}

/// Programmi registrati.
pub fn list(store: &Store) -> Result<Vec<Value>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT p.expected_id, json_extract(e.entry_json, '$.name'), p.channel, p.package, p.version, p.owned, p.state, p.detail, p.checked_at
             FROM program_installation p LEFT JOIN expected_component e ON e.id = p.expected_id ORDER BY 2",
        )
        .map_err(st)?;
    let rows = q
        .query_map([], |r| {
            Ok(json!({"expected_id": r.get::<_, String>(0)?, "name": r.get::<_, Option<String>>(1)?, "channel": r.get::<_, String>(2)?,
                "package": r.get::<_, String>(3)?, "version": r.get::<_, String>(4)?, "owned": r.get::<_, i64>(5)? == 1,
                "state": r.get::<_, String>(6)?, "detail": r.get::<_, Option<String>>(7)?, "checked_at": r.get::<_, Option<String>>(8)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}
