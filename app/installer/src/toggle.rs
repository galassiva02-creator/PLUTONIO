//! Spegnere e riaccendere un plugin che **non** è di Plutonio (blueprint 1.3.0 §4, D-59, FR-049, NFR-19).
//!
//! Solo i comandi ufficiali `claude plugin disable|enable <plugin>@<marketplace> --scope user --json`
//! (verificati il 2026-12-12 con Claude Code 2.1.346). I plugin installati da Plutonio passano invece dal ciclo di
//! vita dell'installatore (`install_prepare` con `disable`/`enable`), così la loro installazione resta coerente.
//! Mai: plugin integrati (`@builtin`), plugin arrivati da claude.ai (`@synced`: li spegne Valerio), il plugin
//! `plutonio`, ambiti diversi da `user`. Spegnere chiede la conferma della persona; riaccendere no (rimette com'era).
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::{CliTarget, PluginCli, PluginCommand, Scope};
use serde_json::{json, Value};
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(120);

/// Controlla che il plugin si possa spegnere o riaccendere da qui. Restituisce (plugin, marketplace).
pub fn check(plugin_id: &str) -> Result<(String, String)> {
    let refuse = |m: &str| Err(AppError::new(ErrorCode::IoDenied, m));
    let Some((plugin, marketplace)) = plugin_id.split_once('@') else {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il nome del plugin deve essere nella forma plugin@elenco."));
    };
    let ok = |s: &str| !s.is_empty() && s.len() <= 100 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !ok(plugin) || !ok(marketplace) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Il nome del plugin contiene caratteri non ammessi."));
    }
    match marketplace {
        "builtin" => refuse("Questo plugin fa parte di Claude Code: Plutonio non lo tocca."),
        "synced" => refuse("Questo plugin arriva da claude.ai: lo spegni tu, in Claude Code o su claude.ai."),
        "plutonio-local" => refuse("I plugin installati da Plutonio si spengono dalla loro installazione."),
        _ => Ok((plugin.to_string(), marketplace.to_string())),
    }
}

/// Vero se Plutonio ha un'installazione attiva o spenta di questo plugin (ciclo di vita dell'installatore).
pub fn has_installation(store: &Store, plugin: &str) -> bool {
    store
        .conn()
        .query_row(
            "SELECT count(*) FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE p.plugin_name = ?1 AND i.state IN ('installed','disabled')",
            [plugin],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)
        .unwrap_or(false)
}

/// Come [`check`], ma accetta un plugin `@plutonio-local` «orfano»: presente in Claude Code senza un'installazione
/// in Plutonio (caso remotion-upgrade sul PC, 2026-12-12; blueprint 1.4.0 §6, T-80). Il plugin `plutonio` mai.
pub fn check_in(store: &Store, plugin_id: &str) -> Result<(String, String)> {
    if let Some(plugin) = plugin_id.strip_suffix("@plutonio-local") {
        if plugin != "plutonio" && !has_installation(store, plugin) {
            check(&format!("{plugin}@plutonio-orfano"))?;
            return Ok((plugin.to_string(), "plutonio-local".to_string()));
        }
    }
    check(plugin_id)
}

/// Spegne (`enable: false`) o riaccende un plugin in ambito utente; scrive una riga nel registro attività.
pub fn set_enabled(store: &Store, cli: &dyn PluginCli, target: &CliTarget, plugin_id: &str, enable: bool, confirmed: bool) -> Result<Value> {
    let (plugin, marketplace) = check_in(store, plugin_id)?;
    if !enable && !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Spegnere un plugin chiede la tua scelta nell'elenco."));
    }
    let cmd = if enable {
        PluginCommand::Enable { plugin, marketplace, scope: Scope::User }
    } else {
        PluginCommand::Disable { plugin, marketplace, scope: Scope::User }
    };
    let out = cli.plugin_at(&cmd, target, TIMEOUT).map_err(|e| AppError::new(ErrorCode::ModelUnavailable, e.message))?;
    let ok = out.code == Some(0);
    let action = if enable { "plugin.enabled" } else { "plugin.disabled" };
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent {
        actor: Actor::User,
        action,
        subject_type: Some("plugin"),
        subject_id: Some(plugin_id),
        outcome: if ok { Outcome::Ok } else { Outcome::Failed },
        details: json!({"rule": "D-59", "command": format!("claude plugin {} {plugin_id} --scope user --json", if enable { "enable" } else { "disable" })}),
    })?;
    if !ok {
        let detail = format!("{} {}", out.stdout.trim(), out.stderr.trim());
        return Err(AppError::new(ErrorCode::ModelFailed, format!("Claude Code non ha {} il plugin: {}", if enable { "riacceso" } else { "spento" }, detail.trim())));
    }
    Ok(json!({"plugin": plugin_id, "enabled": enable}))
}
