//! Connettori remoti in Claude Code (blueprint Fase 9 §5-bis, D-36, D-37, D-40; tappa 9.6).
//!
//! Solo comandi ufficiali, verificati il 2026-12-08 con Claude Code 2.1.339:
//! `claude mcp add --transport http --scope user <nome> <indirizzo>`, `claude mcp get <nome>`,
//! `claude mcp remove --scope user <nome>`. Plutonio non scrive mai nei file di Claude Code e non
//! tocca credenziali: l'accesso all'account (OAuth) lo fa la persona in Claude con `/mcp`.
//!
//! Regole:
//! - si aggiungono in automatico solo i connettori della base o dell'ecosistema, non esclusi, con il
//!   consenso permanente attivo (D-40); un connettore nuovo chiede sempre il sì (caso A);
//! - se in Claude Code c'è già un connettore con lo stesso nome, non si sovrascrive: si registra
//!   («present» se l'indirizzo è lo stesso, «conflict» altrimenti);
//! - si toglie solo con la conferma della persona (D-40 caso B).
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome as AuditOutcome};
use plutonio_core::consent;
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::{is_safe_mcp_url, CliOutput, CliTarget, PluginCli, PluginCommand};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::time::Duration;

/// Tempo massimo di `claude mcp get`: il comando prova a collegarsi al servizio.
const GET_TIMEOUT: Duration = Duration::from_secs(90);

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn audit(store: &Store, actor: Actor, action: &str, name: &str, outcome: AuditOutcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor, action, subject_type: Some("connector"), subject_id: Some(name), outcome, details })?;
    Ok(())
}

/// Che cosa dice `claude mcp get`.
#[derive(Debug, Clone, PartialEq)]
pub struct GetInfo {
    pub exists: bool,
    pub status: &'static str,
    pub url: Option<String>,
    pub scope: Option<String>,
    /// Per i connettori locali (stdio): il programma registrato.
    pub command: Option<String>,
    /// Per i connettori locali (stdio): gli argomenti registrati, come li scrive `claude mcp get` («Args:»).
    pub args: Option<String>,
}

/// La cartella passata con `--data` negli argomenti registrati (`claude mcp get` li scrive separati da spazi,
/// quindi la cartella va fino a ` --runtime` o alla fine della riga).
pub fn data_arg(args: &str) -> Option<String> {
    let rest = args.split_once("--data ")?.1;
    let end = rest.find(" --runtime").unwrap_or(rest.len());
    let d = rest[..end].trim().trim_matches('"');
    (!d.is_empty()).then(|| d.to_string())
}

/// La libreria passata con `--runtime`, se c'è.
pub fn runtime_arg(args: &str) -> Option<String> {
    let rest = args.split_once("--runtime ")?.1;
    let end = rest.find(" --data").unwrap_or(rest.len());
    let d = rest[..end].trim().trim_matches('"');
    (!d.is_empty()).then(|| d.to_string())
}

/// Stessa cartella, dopo `canonicalize` quando si può (blueprint 1.1.0 §6.4 punto 4).
fn same_dir(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Legge l'uscita di `claude mcp get` (testo, senza `--json`). Righe «Status:», «URL:», «Scope:».
pub fn parse_get(out: &CliOutput) -> GetInfo {
    if out.code != Some(0) {
        return GetInfo { exists: false, status: "unknown", url: None, scope: None, command: None, args: None };
    }
    let mut info = GetInfo { exists: true, status: "unknown", url: None, scope: None, command: None, args: None };
    for line in out.stdout.lines().map(str::trim) {
        if let Some(v) = line.strip_prefix("Status:") {
            let v = v.to_lowercase();
            info.status = if v.contains("auth") {
                "needs_auth"
            } else if v.contains("failed") || v.contains("error") {
                "failed"
            } else if v.contains("connected") {
                "connected"
            } else {
                "unknown"
            };
        } else if let Some(v) = line.strip_prefix("URL:") {
            info.url = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Command:") {
            info.command = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Args:") {
            info.args = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("Scope:") {
            info.scope = Some(v.trim().to_string());
        }
    }
    info
}

/// Dati del connettore di una voce prevista, con l'indirizzo dato dalla persona se serve.
pub fn spec(store: &Store, expected_id: &str) -> Result<Value> {
    let row: Option<(String, i64)> = store
        .conn()
        .query_row("SELECT entry_json, excluded FROM expected_component WHERE id = ?1", [expected_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
        .map_err(st)?;
    let Some((entry, excluded)) = row else {
        return Err(AppError::new(ErrorCode::NotFound, "Questo connettore non è tra i componenti previsti."));
    };
    let entry: Value = serde_json::from_str(&entry).unwrap_or(Value::Null);
    let c = &entry["connector"];
    if !c.is_object() {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questa voce non è un connettore."));
    }
    let mut url = c["url"].as_str().unwrap_or_default().to_string();
    if url == "user_supplied" {
        url = store
            .conn()
            .query_row("SELECT url FROM connector_url WHERE expected_id = ?1", [expected_id], |r| r.get(0))
            .optional()
            .map_err(st)?
            .unwrap_or_default();
    }
    Ok(json!({
        "expected_id": expected_id, "name": c["name"], "transport": c["transport"], "url": url,
        "needs_url": url.is_empty(), "url_hint": c["url_hint"], "excluded": excluded == 1,
        "command_source": c["command_source"], "display_name": entry["name"],
    }))
}

/// Salva l'indirizzo dato dalla persona (es. il suo n8n). Solo https, senza credenziali.
pub fn set_url(store: &Store, expected_id: &str, url: &str) -> Result<()> {
    let url = url.trim();
    if !is_safe_mcp_url(url) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "L'indirizzo deve iniziare con https:// e non può contenere spazi, nomi utente o password."));
    }
    spec(store, expected_id)?;
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute(
            "INSERT INTO connector_url (expected_id, url, set_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(expected_id) DO UPDATE SET url = excluded.url, set_at = excluded.set_at",
            params![expected_id, url, now],
        )
        .map_err(st)?;
    audit(store, Actor::User, "connector.url_set", expected_id, AuditOutcome::Ok, json!({"expected_id": expected_id}))
}

fn get(cli: &dyn PluginCli, target: &CliTarget, name: &str) -> Result<GetInfo> {
    let out = cli
        .plugin_at(&PluginCommand::McpGet { name: name.into() }, target, GET_TIMEOUT)
        .map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    Ok(parse_get(&out))
}

fn upsert(store: &Store, name: &str, expected_id: Option<&str>, url: &str, owned: bool, state: &str, status: &str, detail: Option<&str>) -> Result<()> {
    let now = now_utc(store.conn())?;
    store
        .conn()
        .execute(
            "INSERT INTO connector_installation (name, expected_id, url, owned, state, status, detail, added_at, checked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)
             ON CONFLICT(name) DO UPDATE SET expected_id = excluded.expected_id, url = excluded.url, owned = excluded.owned,
               state = excluded.state, status = excluded.status, detail = excluded.detail, checked_at = excluded.checked_at, removed_at = NULL",
            params![name, expected_id, url, owned as i64, state, status, detail, now],
        )
        .map_err(st)?;
    Ok(())
}

/// Aggiunge in automatico il connettore di una voce prevista (D-40). Non sovrascrive mai.
pub fn add(store: &Store, cli: &dyn PluginCli, target: &CliTarget, expected_id: &str) -> Result<Value> {
    let s = spec(store, expected_id)?;
    let name = s["name"].as_str().unwrap_or_default().to_string();
    if s["excluded"].as_bool() == Some(true) {
        return Ok(json!({"name": name, "state": "skipped", "reason": "excluded"}));
    }
    if consent::active(store.conn())?.is_none() {
        // Senza «Prepara tutto» un connettore si aggiunge solo con il sì della persona (caso A).
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Per aggiungere i connettori in automatico serve prima «Prepara tutto»."));
    }
    if s["needs_url"].as_bool() == Some(true) {
        return Ok(json!({"name": name, "state": "needs_url", "reason": "needs_url", "url_hint": s["url_hint"]}));
    }
    let url = s["url"].as_str().unwrap_or_default().to_string();

    let before = get(cli, target, &name)?;
    if before.exists {
        let same = before.url.as_deref() == Some(url.as_str());
        let state = if same { "present" } else { "conflict" };
        let owned_before: bool = store
            .conn()
            .query_row("SELECT owned FROM connector_installation WHERE name = ?1 AND state = 'added'", [&name], |r| r.get::<_, i64>(0))
            .optional()
            .map_err(st)?
            .map(|o| o == 1)
            .unwrap_or(false);
        let state = if owned_before && same { "added" } else { state };
        upsert(store, &name, Some(expected_id), before.url.as_deref().unwrap_or(&url), owned_before && same, state, before.status, before.scope.as_deref())?;
        audit(store, Actor::Plutonio, "connector.already_present", &name, AuditOutcome::Ok,
            json!({"rule": "D-40", "expected_id": expected_id, "same_url": same, "status": before.status}))?;
        return Ok(json!({"name": name, "state": state, "status": before.status, "already": true}));
    }

    let out = cli
        .plugin_at(&PluginCommand::McpAddHttp { name: name.clone(), url: url.clone() }, target, Duration::from_secs(60))
        .map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    if out.code != Some(0) {
        let detail = format!("{} {}", out.stdout.trim(), out.stderr.trim());
        upsert(store, &name, Some(expected_id), &url, false, "failed", "unknown", Some(detail.trim()))?;
        audit(store, Actor::Plutonio, "connector.added", &name, AuditOutcome::Failed, json!({"rule": "D-40", "expected_id": expected_id, "detail": detail.trim()}))?;
        return Ok(json!({"name": name, "state": "failed", "detail": detail.trim()}));
    }
    let after = get(cli, target, &name)?;
    upsert(store, &name, Some(expected_id), &url, true, "added", after.status, None)?;
    audit(store, Actor::Plutonio, "connector.added", &name, AuditOutcome::Ok,
        json!({"rule": "D-40", "expected_id": expected_id, "url": url, "scope": "user", "status": after.status}))?;
    Ok(json!({"name": name, "state": "added", "status": after.status}))
}

/// Nome del connettore locale verso il Second Brain (D-38).
pub const BRAIN_CONNECTOR: &str = "plutonio-brain";

/// Registra in Claude Code il connettore locale `plutonio-brain` (D-38, blueprint §5-ter; automatico per D-40).
/// `exe` è il programma `plutonio-mcp` installato con Plutonio; `data_dir` la cartella dei dati; `runtime`
/// la libreria del modello locale (facoltativa: senza, la ricerca resta per parole).
/// Non sovrascrive mai un connettore con lo stesso nome che punta a un altro programma.
pub fn add_brain(store: &Store, cli: &dyn PluginCli, target: &CliTarget, exe: &std::path::Path, runtime: Option<&std::path::Path>) -> Result<Value> {
    let id = consent::BRAIN_ID;
    let excluded: Option<i64> = store
        .conn()
        .query_row("SELECT excluded FROM expected_component WHERE id = ?1", [id], |r| r.get(0))
        .optional()
        .map_err(st)?;
    match excluded {
        None => return Err(AppError::new(ErrorCode::NotFound, "Il connettore del Second Brain non è tra i componenti previsti.")),
        Some(1) => return Ok(json!({"name": BRAIN_CONNECTOR, "state": "skipped", "reason": "excluded"})),
        _ => {}
    }
    if consent::active(store.conn())?.is_none() {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Per aggiungere i connettori in automatico serve prima «Prepara tutto»."));
    }
    if !exe.is_absolute() || !exe.is_file() {
        return Ok(json!({"name": BRAIN_CONNECTOR, "state": "failed", "detail": "Il programma del connettore non è nella cartella di Plutonio: reinstalla Plutonio."}));
    }
    let data = store.data_dir().to_path_buf();
    let mut args: Vec<std::ffi::OsString> = vec!["--data".into(), data.clone().into_os_string()];
    if let Some(rt) = runtime.filter(|r| r.is_file()) {
        args.extend(["--runtime".into(), rt.as_os_str().to_owned()]);
    }
    let shown = exe.to_string_lossy().to_string();

    let mut before = get(cli, target, BRAIN_CONNECTOR)?;
    let mut reregistered = false;
    if before.exists {
        let same = before.command.as_deref() == Some(shown.as_str());
        // Blueprint 1.1.0 §6.4 punto 4: si confrontano anche gli argomenti. Un connettore di Plutonio registrato
        // con una cartella dei dati diversa è «vecchio» (stale): si registra di nuovo (rimozione e aggiunta in
        // ambito user, aggiornamento non distruttivo di un componente di Plutonio, D-38, D-40).
        // Senza la riga «Args:» non si può confrontare: non si tocca nulla.
        let args_ok = before.args.as_deref().and_then(data_arg).is_none_or(|d| same_dir(std::path::Path::new(&d), &data));
        let owned_now: bool = store
            .conn()
            .query_row("SELECT owned FROM connector_installation WHERE name = ?1 AND state IN ('added','failed') AND owned = 1", [BRAIN_CONNECTOR], |r| r.get::<_, i64>(0))
            .optional()
            .map_err(st)?
            .is_some();
        if same && !args_ok && owned_now {
            let out = cli
                .plugin_at(&PluginCommand::McpRemove { name: BRAIN_CONNECTOR.into() }, target, Duration::from_secs(60))
                .map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
            audit(store, Actor::Plutonio, "connector.stale_removed", BRAIN_CONNECTOR, if out.code == Some(0) { AuditOutcome::Ok } else { AuditOutcome::Failed },
                json!({"rule": "D-40", "expected_id": id, "registered_data": before.args.as_deref().and_then(data_arg), "reason": "argomenti vecchi"}))?;
            if out.code != Some(0) {
                return Ok(json!({"name": BRAIN_CONNECTOR, "state": "failed", "detail": "Claude Code non ha tolto la registrazione vecchia del connettore."}));
            }
            before = get(cli, target, BRAIN_CONNECTOR)?;
            reregistered = true;
        }
    }
    if before.exists {
        let same = before.command.as_deref() == Some(shown.as_str());
        let owned_before: bool = store
            .conn()
            .query_row("SELECT owned FROM connector_installation WHERE name = ?1 AND state = 'added'", [BRAIN_CONNECTOR], |r| r.get::<_, i64>(0))
            .optional()
            .map_err(st)?
            .map(|o| o == 1)
            .unwrap_or(false);
        let state = match (same, owned_before) {
            (true, true) => "added",
            (true, false) => "present",
            _ => "conflict",
        };
        upsert(store, BRAIN_CONNECTOR, Some(id), before.command.as_deref().unwrap_or(&shown), owned_before && same, state, before.status, before.scope.as_deref())?;
        audit(store, Actor::Plutonio, "connector.already_present", BRAIN_CONNECTOR, AuditOutcome::Ok,
            json!({"rule": "D-40", "expected_id": id, "same_command": same, "status": before.status}))?;
        return Ok(json!({"name": BRAIN_CONNECTOR, "state": state, "status": before.status, "already": true}));
    }
    let out = cli
        .plugin_at(&PluginCommand::McpAddStdio { name: BRAIN_CONNECTOR.into(), command: exe.to_path_buf(), args }, target, Duration::from_secs(60))
        .map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    if out.code != Some(0) {
        let detail = format!("{} {}", out.stdout.trim(), out.stderr.trim());
        upsert(store, BRAIN_CONNECTOR, Some(id), &shown, false, "failed", "unknown", Some(detail.trim()))?;
        audit(store, Actor::Plutonio, "connector.added", BRAIN_CONNECTOR, AuditOutcome::Failed, json!({"rule": "D-40", "expected_id": id, "detail": detail.trim()}))?;
        return Ok(json!({"name": BRAIN_CONNECTOR, "state": "failed", "detail": detail.trim()}));
    }
    let after = get(cli, target, BRAIN_CONNECTOR)?;
    upsert(store, BRAIN_CONNECTOR, Some(id), &shown, true, "added", after.status, None)?;
    audit(store, Actor::Plutonio, "connector.added", BRAIN_CONNECTOR, AuditOutcome::Ok,
        json!({"rule": "D-40", "expected_id": id, "transport": "stdio", "scope": "user", "status": after.status, "reregistered": reregistered}))?;
    Ok(json!({"name": BRAIN_CONNECTOR, "state": "added", "status": after.status, "reregistered": reregistered}))
}

/// Controlla lo stato di un connettore registrato.
pub fn check(store: &Store, cli: &dyn PluginCli, target: &CliTarget, name: &str) -> Result<Value> {
    let mut info = get(cli, target, name)?;
    let mut reason: Option<String> = None;
    let mut stale = false;
    // Fuori da una cartella fidata Claude Code non controlla i connettori locali («Not checked»): per il connettore
    // del Second Brain, che è un programma di Plutonio, Plutonio fa da sé la stessa prova (risposta a `initialize`).
    // Sul PC di Valerio, 2026-12-08: `claude mcp list` diceva «Connected», la panoramica «non verificabile».
    // Dalla 1.1.0 (blueprint §6.4 punto 5) la prova usa **gli argomenti registrati** in Claude Code, non la
    // cartella dei dati dell'app, e chiede anche un dato vero (modo ridotto = non collegato), con il motivo.
    if name == BRAIN_CONNECTOR && info.exists {
        let registered = info.args.as_deref().and_then(data_arg);
        if let Some(d) = &registered {
            if !same_dir(std::path::Path::new(d), store.data_dir()) {
                stale = true;
                reason = Some(format!("Il connettore è registrato con un'altra cartella dei dati ({d}): «Ripara» lo registra di nuovo."));
            }
        }
        if let Some(exe) = info.command.as_deref().map(std::path::PathBuf::from).filter(|p| p.is_absolute() && p.is_file()) {
            if info.status == "unknown" || stale {
                let data = registered.map(std::path::PathBuf::from).unwrap_or_else(|| store.data_dir().to_path_buf());
                let runtime = info.args.as_deref().and_then(runtime_arg).map(std::path::PathBuf::from);
                match brain_probe(&exe, &data, runtime.as_deref()) {
                    Ok(()) if !stale => info.status = "connected",
                    Ok(()) => info.status = "failed",
                    Err(why) => {
                        info.status = "failed";
                        reason = Some(match reason {
                            Some(r) => format!("{r} {why}"),
                            None => why,
                        });
                    }
                }
            }
        }
    }
    let now = now_utc(store.conn())?;
    let n = store
        .conn()
        .execute(
            "UPDATE connector_installation SET status = ?2, checked_at = ?3, detail = ?5,
               state = CASE WHEN ?4 = 0 AND state IN ('added','present') THEN 'removed' ELSE state END,
               removed_at = CASE WHEN ?4 = 0 AND state IN ('added','present') THEN ?3 ELSE removed_at END
             WHERE name = ?1",
            params![name, info.status, now, info.exists as i64, reason],
        )
        .map_err(st)?;
    if n == 0 {
        return Err(AppError::new(ErrorCode::NotFound, "Connettore non registrato da Plutonio."));
    }
    Ok(json!({"name": name, "exists": info.exists, "status": info.status, "url": info.url, "stale": stale, "reason": reason}))
}

/// Toglie un connettore da Claude Code: solo con la conferma della persona (D-40 caso B).
pub fn remove(store: &Store, cli: &dyn PluginCli, target: &CliTarget, name: &str, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Togliere un connettore da Claude Code chiede sempre la tua conferma."));
    }
    let out = cli
        .plugin_at(&PluginCommand::McpRemove { name: name.into() }, target, Duration::from_secs(60))
        .map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    let ok = out.code == Some(0);
    let now = now_utc(store.conn())?;
    if ok {
        store
            .conn()
            .execute("UPDATE connector_installation SET state = 'removed', removed_at = ?2 WHERE name = ?1", params![name, now])
            .map_err(st)?;
        // Tolto per scelta della persona: «Prepara tutto» non lo rimette (si rimette con «Rimetti tra i previsti»).
        store
            .conn()
            .execute(
                "UPDATE expected_component SET excluded = 1, updated_at = ?2 WHERE id = (SELECT expected_id FROM connector_installation WHERE name = ?1)",
                params![name, now],
            )
            .map_err(st)?;
    }
    audit(store, Actor::User, "connector.removed", name, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed },
        json!({"rule": "D-40 B", "scope": "user", "detail": if ok { String::new() } else { out.stdout.trim().to_string() }}))?;
    Ok(json!({"name": name, "removed": ok}))
}

/// Connettori registrati, per la schermata e per la preparazione.
pub fn list(store: &Store) -> Result<Vec<Value>> {
    let mut q = store
        .conn()
        .prepare("SELECT name, expected_id, url, owned, state, status, checked_at FROM connector_installation ORDER BY name")
        .map_err(st)?;
    let rows = q
        .query_map([], |r| {
            Ok(json!({"name": r.get::<_, String>(0)?, "expected_id": r.get::<_, Option<String>>(1)?, "url": r.get::<_, String>(2)?,
                "owned": r.get::<_, i64>(3)? == 1, "state": r.get::<_, String>(4)?, "status": r.get::<_, String>(5)?,
                "checked_at": r.get::<_, Option<String>>(6)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}

/// Avvia `plutonio-mcp` con gli argomenti registrati, manda `initialize` e poi una chiamata allo strumento
/// `progetti` (sola lettura), e aspetta le risposte (al massimo 10 secondi ciascuna). `Ok` se il connettore
/// lavora sui dati; altrimenti il motivo (per esempio il testo del modo ridotto, con versione e percorso).
pub fn brain_probe(exe: &std::path::Path, data: &std::path::Path, runtime: Option<&std::path::Path>) -> std::result::Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(exe);
    cmd.arg("--data").arg(data);
    if let Some(rt) = runtime {
        cmd.arg("--runtime").arg(rt);
    }
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| format!("Il programma del connettore non parte: {e}."))?;
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "plutonio-health", "version": env!("CARGO_PKG_VERSION")}}});
    let call = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "progetti", "arguments": {}}});
    let ok_write = child.stdin.as_mut().map(|i| writeln!(i, "{init}").and_then(|_| writeln!(i, "{call}")).is_ok()).unwrap_or(false);
    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            for _ in 0..2 {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let _ = tx.send(line);
            }
        });
    }
    let first = rx.recv_timeout(Duration::from_secs(20)).ok().and_then(|l| serde_json::from_str::<Value>(l.trim()).ok());
    let second = rx.recv_timeout(Duration::from_secs(10)).ok().and_then(|l| serde_json::from_str::<Value>(l.trim()).ok());
    let _ = child.kill();
    let _ = child.wait();
    if !ok_write || !first.as_ref().is_some_and(|v| v["id"] == 1 && v["result"].is_object()) {
        return Err("Il connettore non risponde alla prova di collegamento.".into());
    }
    match second {
        Some(v) if v["result"]["isError"] == true => Err(v["result"]["content"][0]["text"].as_str().unwrap_or("Il Second Brain non è disponibile.").to_string()),
        Some(v) if v["result"].is_object() => Ok(()),
        _ => Err("Il connettore risponde ma non dà i dati del Second Brain.".into()),
    }
}
