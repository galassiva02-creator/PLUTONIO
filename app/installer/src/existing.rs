//! Ciò che c'era già in Claude Code (blueprint Fase 9 §5-quater, D-39, D-40 caso B; tappa 9.10).
//!
//! Lettura con i comandi ufficiali (verificati il 2026-12-08 con Claude Code 2.1.339): `claude plugin list --json`
//! (dà anche `installPath`), `claude mcp list` (testo: «nome: indirizzo o comando - stato»), e la cartella
//! `skills` del profilo. I connettori in ambito utente si riconoscono da `mcpServers` del file `.claude.json`.
//! Nulla si avvia e nulla cambia durante la lettura.
//!
//! Rimozione solo con la conferma della persona, solo in ambito utente, sempre con una copia:
//! plugin con `claude plugin uninstall`, connettori con `claude mcp remove` (la configurazione di prima resta nella
//! copia e si rimette con `claude mcp add-json`), skill spostate nella cartella di copia di Plutonio (mai cancellate).
//! Il marketplace del plugin non si toglie, così «Rimetti com'era» lo reinstalla con `claude plugin install`.
//! Ambiti `managed`, `project` e `local`: solo da vedere.
use plutonio_adapter_claude::environment::{read_json, ConfigDir, FileState};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome as AuditOutcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::{CliOutput, CliTarget, PluginCli, PluginCommand, Scope};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LIST_TIMEOUT: Duration = Duration::from_secs(120);
const MARKETPLACE: &str = "plutonio-local";

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn run(cli: &dyn PluginCli, cmd: &PluginCommand, target: &CliTarget, timeout: Duration) -> Result<CliOutput> {
    cli.plugin_at(cmd, target, timeout).map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))
}

fn audit(store: &Store, actor: Actor, action: &str, id: &str, outcome: AuditOutcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor, action, subject_type: Some("existing_component"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

/// Una riga di `claude mcp list`: nome, indirizzo o comando, stato.
pub fn parse_mcp_list(stdout: &str) -> Vec<(String, String, String)> {
    stdout
        .lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once(": ")?;
            if name.is_empty() || name.contains(' ') || name.starts_with("Checking") {
                return None;
            }
            let (target, status) = rest.rsplit_once(" - ").map(|(a, b)| (a, b)).unwrap_or((rest, ""));
            // «https://… (HTTP)» o «(SSE)»: il tipo non fa parte dell'indirizzo.
            let target = target.trim().trim_end_matches(" -").trim();
            let target = target.rsplit_once(" (").filter(|(_, t)| t.ends_with(')') && t.len() <= 12 && t.chars().all(|c| c.is_ascii_uppercase() || c == ')')).map(|(a, _)| a).unwrap_or(target);
            let status = status.to_lowercase();
            let status = if status.contains("needs authentication") {
                "needs_auth"
            } else if status.contains("failed") {
                "failed"
            } else if status.contains("connected") {
                "connected"
            } else {
                "unknown"
            };
            Some((name.to_string(), target.trim().to_string(), status.to_string()))
        })
        .collect()
}

fn claude_json(config: &ConfigDir) -> Option<Value> {
    match read_json(&config.path.join(".claude.json")) {
        FileState::Json { value, .. } => Some(value),
        _ => None,
    }
}

struct Found {
    id: String,
    kind: &'static str,
    name: String,
    scope: String,
    location: Option<String>,
    detail: Value,
    verdict: Option<(&'static str, String)>,
}

fn upsert(store: &Store, f: &Found, now: &str) -> Result<()> {
    store
        .conn()
        .execute(
            "INSERT INTO existing_component (id, kind, name, scope, location, detail_json, present, verdict, verdict_note, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, COALESCE(?7, 'unknown'), ?8, ?9, ?9)
             ON CONFLICT(id) DO UPDATE SET scope = excluded.scope, location = excluded.location, detail_json = excluded.detail_json,
               present = 1, last_seen = excluded.last_seen,
               verdict = CASE WHEN ?7 IS NOT NULL THEN ?7 WHEN existing_component.location IS NOT excluded.location THEN 'unknown' ELSE existing_component.verdict END,
               verdict_note = CASE WHEN ?7 IS NOT NULL THEN ?8 ELSE existing_component.verdict_note END,
               version_id = CASE WHEN existing_component.location IS NOT excluded.location THEN NULL ELSE existing_component.version_id END,
               state = CASE WHEN existing_component.state IN ('removed') THEN 'restored' WHEN existing_component.state = 'gone' THEN 'present' ELSE existing_component.state END",
            params![f.id, f.kind, f.name, f.scope, f.location, f.detail.to_string(), f.verdict.as_ref().map(|v| v.0), f.verdict.as_ref().map(|v| v.1.clone()), now],
        )
        .map_err(st)?;
    Ok(())
}

/// Legge plugin, skill e connettori presenti in Claude Code e non installati da Plutonio.
pub fn scan(store: &Store, cli: &dyn PluginCli, target: &CliTarget, config: Option<&ConfigDir>) -> Result<Value> {
    scan_with(store, cli, target, config, false)
}

/// Come [`scan`]; con `plugins_only` legge solo `claude plugin list` (pochi secondi). `claude mcp list` prova a
/// collegarsi a ogni connettore e, con molti connettori, impiega più di un minuto: «Prepara tutto» non lo usa
/// (sul PC di Valerio, 2026-12-08, l'app restava ferma durante «Ripara»).
pub fn scan_with(store: &Store, cli: &dyn PluginCli, target: &CliTarget, config: Option<&ConfigDir>, plugins_only: bool) -> Result<Value> {
    let now = now_utc(store.conn())?;
    let mut found: Vec<Found> = vec![];

    // Plugin.
    let out = run(cli, &PluginCommand::List, target, LIST_TIMEOUT)?;
    let plugins: Vec<Value> = if out.code == Some(0) { serde_json::from_str(&out.stdout).unwrap_or_default() } else { vec![] };
    if out.code != Some(0) {
        return Err(AppError::new(ErrorCode::ModelUnavailable, "Claude Code non ha dato l'elenco dei plugin."));
    }
    for p in &plugins {
        let Some(id) = p["id"].as_str() else { continue };
        // I plugin di Plutonio e quelli che fanno parte di Claude Code stesso («@builtin», senza cartella:
        // visti sul PC di Valerio il 2026-12-08 con Claude Code 2.1.33x) non sono «altro».
        // Un plugin `@plutonio-local` senza installazione in Plutonio (orfano) invece sì: si può togliere da qui
        // (blueprint 1.4.0 §6, T-80).
        let orphan = id
            .strip_suffix(&format!("@{MARKETPLACE}"))
            .is_some_and(|name| name != "plutonio" && !crate::toggle::has_installation(store, name));
        if (id.ends_with(&format!("@{MARKETPLACE}")) && !orphan) || id.ends_with("@builtin") {
            continue;
        }
        let scope = p["scope"].as_str().unwrap_or("unknown");
        let mut scope = if matches!(scope, "user" | "local" | "project" | "managed") { scope } else { "unknown" };
        // Ambito non dichiarato ma cartella dentro il profilo di Claude Code: è dell'utente (caso ECC, 2026-12-12).
        if scope == "unknown" {
            if let (Some(c), Some(path)) = (config, p["installPath"].as_str()) {
                let norm = |p: &str| p.trim_start_matches(r"\\?\").replace('/', "\\").to_lowercase();
                let (inside, root) = (norm(path), norm(&c.path.display().to_string()));
                if inside.starts_with(&format!("{}\\", root.trim_end_matches('\\'))) {
                    scope = "user";
                }
            }
        }
        let (plugin, marketplace) = id.split_once('@').unwrap_or((id, ""));
        found.push(Found {
            id: format!("plugin:{id}:{scope}"),
            kind: "plugin",
            name: id.to_string(),
            scope: scope.to_string(),
            location: p["installPath"].as_str().map(str::to_string),
            detail: json!({"plugin": plugin, "marketplace": marketplace, "version": p["version"], "enabled": p["enabled"], "project_path": p["projectPath"]}),
            verdict: None,
        });
    }

    // Skill sciolte nel profilo (ambito utente).
    if let Some(c) = config.filter(|_| !plugins_only) {
        let dir = c.path.join("skills");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            let mut names: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.join("SKILL.md").is_file()).collect();
            names.sort();
            for p in names {
                let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                found.push(Found {
                    id: format!("skill:{name}:user"),
                    kind: "skill",
                    name,
                    scope: "user".into(),
                    location: Some(p.display().to_string()),
                    detail: json!({}),
                    verdict: None,
                });
            }
        }
    }

    // Connettori: tutti quelli che Claude Code vede, tranne quelli aggiunti da Plutonio.
    let mine: Vec<String> = {
        let mut q = store.conn().prepare("SELECT name FROM connector_installation WHERE owned = 1 AND state = 'added'").map_err(st)?;
        let r = q.query_map([], |r| r.get(0)).map_err(st)?.collect::<std::result::Result<Vec<String>, _>>().map_err(st)?;
        r
    };
    let user_servers = config.and_then(claude_json).map(|v| v["mcpServers"].clone()).unwrap_or(Value::Null);
    let mcp = if plugins_only { String::new() } else { run(cli, &PluginCommand::McpList, target, LIST_TIMEOUT)?.stdout };
    for (name, where_, status) in parse_mcp_list(&mcp) {
        if mine.contains(&name) {
            continue;
        }
        let scope = if user_servers.get(&name).is_some() { "user" } else { "unknown" };
        let transport = user_servers[&name]["type"].as_str().unwrap_or("unknown").to_string();
        found.push(Found {
            id: format!("connector:{name}:{scope}"),
            kind: "connector",
            name: name.clone(),
            scope: scope.into(),
            location: Some(where_),
            detail: json!({"status": status, "transport": transport}),
            verdict: Some(("not_verifiable", "Un connettore non ha file da verificare: Plutonio controlla solo nome, indirizzo e stato.".into())),
        });
    }

    for f in &found {
        upsert(store, f, &now)?;
    }
    // Voci viste prima e ora sparite (tolte fuori da Plutonio): restano nell'elenco come «non più presenti».
    let ids: Vec<String> = found.iter().map(|f| f.id.clone()).collect();
    let mut q = store
        .conn()
        .prepare(if plugins_only { "SELECT id FROM existing_component WHERE present = 1 AND kind = 'plugin'" } else { "SELECT id FROM existing_component WHERE present = 1" })
        .map_err(st)?;
    let before: Vec<String> = q.query_map([], |r| r.get(0)).map_err(st)?.collect::<std::result::Result<_, _>>().map_err(st)?;
    for id in before.into_iter().filter(|i| !ids.contains(i)) {
        store
            .conn()
            .execute("UPDATE existing_component SET present = 0, state = CASE WHEN state = 'removed' THEN 'removed' ELSE 'gone' END WHERE id = ?1", [&id])
            .map_err(st)?;
    }
    refresh_proposals(store)?;
    audit(store, Actor::Plutonio, "existing.scanned", "claude_code", AuditOutcome::Ok, json!({"found": found.len(), "rule": "D-39"}))?;
    Ok(json!({"found": found.len(), "items": list(store)?}))
}

/// Proposta per voce: solo da vedere fuori dall'ambito utente; togliere se la verifica la blocca;
/// tenere con avviso se ha avvisi o se è un connettore che non si collega; altrimenti tenere.
pub fn refresh_proposals(store: &Store) -> Result<()> {
    store
        .conn()
        .execute(
            "UPDATE existing_component SET proposal = CASE
               WHEN scope <> 'user' THEN 'view_only'
               WHEN verdict = 'blocked' THEN 'remove'
               WHEN verdict = 'warning' THEN 'keep_warn'
               WHEN kind = 'connector' AND json_extract(detail_json, '$.status') = 'failed' THEN 'keep_warn'
               ELSE 'keep' END",
            [],
        )
        .map_err(st)?;
    Ok(())
}

/// Esito della verifica (Fase 3) di una voce, scritto dalla preparazione dopo l'importazione in sola lettura.
pub fn set_verdict(store: &Store, id: &str, version_id: Option<&str>, verdict: &str, note: &str) -> Result<()> {
    store
        .conn()
        .execute(
            "UPDATE existing_component SET version_id = ?2, verdict = ?3, verdict_note = ?4 WHERE id = ?1",
            params![id, version_id, verdict, note],
        )
        .map_err(st)?;
    refresh_proposals(store)
}

pub fn list(store: &Store) -> Result<Vec<Value>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT id, kind, name, scope, location, detail_json, present, version_id, verdict, verdict_note, proposal, state, removed_at, restored_at, last_seen
             FROM existing_component ORDER BY kind, name",
        )
        .map_err(st)?;
    let rows = q
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "scope": r.get::<_, String>(3)?,
                "location": r.get::<_, Option<String>>(4)?, "detail": serde_json::from_str::<Value>(&r.get::<_, String>(5)?).unwrap_or(Value::Null),
                "present": r.get::<_, i64>(6)? == 1, "version_id": r.get::<_, Option<String>>(7)?, "verdict": r.get::<_, String>(8)?,
                "verdict_note": r.get::<_, Option<String>>(9)?, "proposal": r.get::<_, String>(10)?, "state": r.get::<_, String>(11)?,
                "removed_at": r.get::<_, Option<String>>(12)?, "restored_at": r.get::<_, Option<String>>(13)?, "last_seen": r.get::<_, String>(14)?,
            }))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}

fn row(store: &Store, id: &str) -> Result<Value> {
    list(store)?
        .into_iter()
        .find(|r| r["id"] == id)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Voce non trovata: rifai il controllo di Claude Code."))
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = e.file_type()?;
        let dest = to.join(e.file_name());
        if t.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else if t.is_file() {
            std::fs::copy(e.path(), dest)?;
        }
    }
    Ok(())
}

/// Sposta una cartella: prima prova a rinominarla, se è su un altro disco la copia e poi toglie l'originale.
fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to)?;
    std::fs::remove_dir_all(from)
}

/// Che cosa cambia togliendo questa voce: da mostrare prima del sì.
pub fn preview_remove(store: &Store, id: &str) -> Result<Value> {
    let r = row(store, id)?;
    let what = match r["kind"].as_str() {
        Some("plugin") => "Claude Code non userà più questo plugin e le sue skill, i suoi agenti e i suoi comandi, in tutti i progetti. Il marketplace resta, così si può rimettere.",
        Some("skill") => "Claude Code non vedrà più questa skill. La cartella non si cancella: si sposta nella copia di Plutonio.",
        _ => "Claude Code non userà più questo connettore. La sua configurazione resta nella copia di Plutonio, con le eventuali chiavi: si può rimettere com'era.",
    };
    Ok(json!({"item": r, "consequence": what, "reversible": true, "allowed": r["scope"] == "user" && r["present"] == true && r["state"] != "removed"}))
}

/// Toglie una voce da Claude Code (D-40 caso B): solo con la conferma, solo in ambito utente, con copia.
pub fn remove(store: &Store, cli: &dyn PluginCli, target: &CliTarget, config: Option<&ConfigDir>, id: &str, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Togliere qualcosa da Claude Code chiede sempre la tua conferma."));
    }
    let r = row(store, id)?;
    if r["scope"] != "user" {
        return Err(AppError::new(ErrorCode::IoDenied, "Plutonio toglie solo ciò che è installato per l'utente: questa voce è dell'organizzazione o di un progetto."));
    }
    if r["present"] != true || r["state"] == "removed" {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Questa voce non è più in Claude Code."));
    }
    let config = config.ok_or_else(|| AppError::new(ErrorCode::ModelUnavailable, "Non trovo la cartella delle impostazioni di Claude Code."))?;
    let now = now_utc(store.conn())?;
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let stamp: String = now.chars().filter(char::is_ascii_digit).collect();
    let backup = store.data_dir().join("existing-backup").join(format!("{stamp}-{safe}"));
    std::fs::create_dir_all(&backup).map_err(AppError::io)?;
    for f in ["settings.json", ".claude.json"] {
        let p = config.path.join(f);
        if p.is_file() {
            std::fs::copy(&p, backup.join(f)).map_err(AppError::io)?;
        }
    }
    let name = r["name"].as_str().unwrap_or_default().to_string();
    let result: std::result::Result<(), String> = match r["kind"].as_str() {
        Some("plugin") => {
            let d = &r["detail"];
            let cmd = PluginCommand::Uninstall {
                plugin: d["plugin"].as_str().unwrap_or_default().into(),
                marketplace: d["marketplace"].as_str().unwrap_or_default().into(),
                scope: Scope::User,
            };
            match run(cli, &cmd, target, LIST_TIMEOUT) {
                Ok(o) if o.code == Some(0) => Ok(()),
                Ok(o) => Err(format!("{} {}", o.stdout.trim(), o.stderr.trim())),
                Err(e) => Err(e.message),
            }
        }
        Some("connector") => {
            let cfg = claude_json(config).map(|v| v["mcpServers"][&name].clone()).unwrap_or(Value::Null);
            if !cfg.is_object() {
                Err("Configurazione del connettore non trovata: non lo tolgo, non potrei rimetterlo.".into())
            } else {
                std::fs::write(backup.join("connector.json"), serde_json::to_vec_pretty(&cfg).unwrap_or_default()).map_err(AppError::io)?;
                match run(cli, &PluginCommand::McpRemove { name: name.clone() }, target, Duration::from_secs(60)) {
                    Ok(o) if o.code == Some(0) => Ok(()),
                    Ok(o) => Err(format!("{} {}", o.stdout.trim(), o.stderr.trim())),
                    Err(e) => Err(e.message),
                }
            }
        }
        _ => {
            let from = PathBuf::from(r["location"].as_str().unwrap_or_default());
            move_dir(&from, &backup.join("skill").join(&name)).map_err(|e| e.to_string())
        }
    };
    // Dopo: Claude Code risponde ancora?
    let claude_ok = run(cli, &PluginCommand::List, target, LIST_TIMEOUT).map(|o| o.code == Some(0)).unwrap_or(false);
    match result {
        Ok(()) => {
            store
                .conn()
                .execute(
                    "UPDATE existing_component SET state = 'removed', present = 0, backup_path = ?2, removed_at = ?3 WHERE id = ?1",
                    params![id, backup.display().to_string(), now],
                )
                .map_err(st)?;
            audit(store, Actor::User, "existing.removed", id, AuditOutcome::Ok, json!({"rule": "D-40 B", "kind": r["kind"], "name": name, "claude_ok": claude_ok}))?;
            Ok(json!({"id": id, "removed": true, "backup": backup.display().to_string(), "claude_ok": claude_ok}))
        }
        Err(detail) => {
            let _ = std::fs::remove_dir_all(&backup);
            audit(store, Actor::User, "existing.removed", id, AuditOutcome::Failed, json!({"rule": "D-40 B", "kind": r["kind"], "name": name}))?;
            Ok(json!({"id": id, "removed": false, "detail": detail.trim(), "claude_ok": claude_ok}))
        }
    }
}

/// «Rimetti com'era»: reinstalla il plugin, rimette il connettore con la configurazione di prima o riporta la skill.
pub fn restore(store: &Store, cli: &dyn PluginCli, target: &CliTarget, config: Option<&ConfigDir>, id: &str) -> Result<Value> {
    let r = row(store, id)?;
    if r["state"] != "removed" {
        return Err(AppError::new(ErrorCode::InvalidTransition, "Questa voce non è stata tolta da Plutonio."));
    }
    let backup: Option<String> = store.conn().query_row("SELECT backup_path FROM existing_component WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(st)?.flatten();
    let backup = PathBuf::from(backup.unwrap_or_default());
    let name = r["name"].as_str().unwrap_or_default().to_string();
    let result: std::result::Result<(), String> = match r["kind"].as_str() {
        Some("plugin") => {
            let d = &r["detail"];
            let cmd = PluginCommand::InstallScoped {
                plugin: d["plugin"].as_str().unwrap_or_default().into(),
                marketplace: d["marketplace"].as_str().unwrap_or_default().into(),
                scope: Scope::User,
            };
            match run(cli, &cmd, target, LIST_TIMEOUT) {
                Ok(o) if o.code == Some(0) => Ok(()),
                Ok(o) => Err(format!("{} {}", o.stdout.trim(), o.stderr.trim())),
                Err(e) => Err(e.message),
            }
        }
        Some("connector") => match std::fs::read_to_string(backup.join("connector.json")) {
            Ok(json) => match run(cli, &PluginCommand::McpAddJson { name: name.clone(), json }, target, Duration::from_secs(60)) {
                Ok(o) if o.code == Some(0) => Ok(()),
                Ok(o) => Err(format!("{} {}", o.stdout.trim(), o.stderr.trim())),
                Err(e) => Err(e.message),
            },
            Err(_) => Err("La copia del connettore non c'è più.".into()),
        },
        _ => {
            let to = config.map(|c| c.path.join("skills").join(&name)).ok_or_else(|| "Cartella delle impostazioni di Claude Code non trovata.".to_string());
            match to {
                Ok(to) if to.exists() => Err("C'è già una skill con questo nome: non la sovrascrivo.".into()),
                Ok(to) => move_dir(&backup.join("skill").join(&name), &to).map_err(|e| e.to_string()),
                Err(e) => Err(e),
            }
        }
    };
    let now = now_utc(store.conn())?;
    match result {
        Ok(()) => {
            store
                .conn()
                .execute("UPDATE existing_component SET state = 'restored', present = 1, restored_at = ?2 WHERE id = ?1", params![id, now])
                .map_err(st)?;
            audit(store, Actor::User, "existing.restored", id, AuditOutcome::Ok, json!({"kind": r["kind"], "name": name}))?;
            Ok(json!({"id": id, "restored": true}))
        }
        Err(detail) => {
            audit(store, Actor::User, "existing.restored", id, AuditOutcome::Failed, json!({"kind": r["kind"], "name": name}))?;
            Ok(json!({"id": id, "restored": false, "detail": detail.trim()}))
        }
    }
}
