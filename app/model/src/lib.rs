//! Interfaccia `ModelProvider` e le sue due realizzazioni (blueprint della Fase 4, §2 e §6; ADR-011).
//!
//! - [`ClaudeCodeProvider`] avvia l'eseguibile `claude` già installato sul PC, con l'abbonamento
//!   dell'utente, senza shell, senza strumenti, in una cartella vuota e senza `ANTHROPIC_API_KEY`.
//! - [`ScriptedProvider`] restituisce risposte registrate: serve alle prove, non consuma nulla.
//!
//! Questo crate non legge credenziali, non apre connessioni di rete e non scrive fuori dalla
//! cartella di lavoro che riceve.
mod claude;
mod scripted;

pub use claude::{find_claude, model_schema, ClaudeCodeProvider, CliOutput, CliTarget, PluginCli, PluginCommand, Scope, Version, MIN_VERSION};
pub use scripted::ScriptedProvider;

use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// Passo del Builder che fa la chiamata (schema `model-call`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Understand,
    Ask,
    Spec,
    Plan,
    Generate,
    /// Orchestratore (Fase 6): deduzione delle capacità dei componenti.
    Profile,
}

/// Esito di una chiamata o del controllo iniziale (schema `model-call`, campo `outcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Ok,
    SchemaError,
    Timeout,
    NotInstalled,
    TooOld,
    NotLoggedIn,
    ApiKeyAuth,
    ProcessError,
    Refused,
    LimitReached,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelError {
    pub outcome: Outcome,
    /// Spiegazione in italiano semplice, da mostrare all'utente.
    pub message: String,
    /// Dettaglio tecnico breve (mai testo della richiesta).
    pub detail: String,
}

impl ModelError {
    pub fn new(outcome: Outcome, message: &str, detail: impl Into<String>) -> Self {
        ModelError { outcome, message: message.to_string(), detail: detail.into() }
    }
}

/// Che cosa si sa del motore prima di usarlo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RuntimeInfo {
    pub provider: &'static str,
    pub version: Option<String>,
    pub auth_method: Option<String>,
}

/// Una richiesta al modello. Il testo deve essere già mascherato da chi chiama.
#[derive(Debug, Clone)]
pub struct ModelRequest {
    pub step: Step,
    pub system: String,
    pub prompt: String,
    /// Schema JSON della risposta, passato a `--json-schema`.
    pub schema: Value,
    pub model: String,
    pub timeout: Duration,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelReply {
    pub structured: Value,
    /// Stima di Claude Code (`total_cost_usd`): solo informativa con l'abbonamento.
    pub cost_usd_estimate: Option<f64>,
    pub duration_ms: u64,
}

pub trait ModelProvider {
    fn name(&self) -> &'static str;
    /// Controllo prima dell'uso: presenza, versione, tipo di accesso. Non chiama il modello.
    fn preflight(&self) -> Result<RuntimeInfo, ModelError>;
    fn call(&self, request: &ModelRequest) -> Result<ModelReply, ModelError>;
}

/// Legge la risposta di `claude -p --output-format json` (pagina ufficiale «headless», letta il 7 dicembre 2026).
pub fn parse_result(stdout: &str, duration_ms: u64) -> Result<ModelReply, ModelError> {
    let v: Value = serde_json::from_str(stdout.trim()).map_err(|_| {
        ModelError::new(Outcome::ProcessError, "Claude Code ha risposto in un formato che Plutonio non riconosce.", "stdout non JSON")
    })?;
    // Con alcune opzioni l'uscita è un elenco di messaggi: si prende l'ultimo di tipo «result».
    let v = match v {
        Value::Array(items) => items.into_iter().rev().find(|m| m["type"] == "result").unwrap_or(Value::Null),
        other => other,
    };
    if v["type"] != "result" {
        return Err(ModelError::new(Outcome::ProcessError, "Claude Code non ha restituito un risultato.", "manca type=result"));
    }
    let text = v["result"].as_str().unwrap_or("");
    if v["is_error"] == true {
        if text.contains("Not logged in") || text.contains("/login") {
            return Err(ModelError::new(Outcome::NotLoggedIn, "Claude Code non ha un accesso attivo. Apri Claude Code e accedi con il tuo account, poi riprova.", "not logged in"));
        }
        let api = v["api_error_status"].as_u64();
        return Err(ModelError::new(Outcome::ProcessError, "Claude Code ha segnalato un errore durante la risposta.", format!("is_error, api_error_status={api:?}")));
    }
    let structured = match v.get("structured_output") {
        Some(s) if !s.is_null() => s.clone(),
        // La pagina ufficiale avverte che il campo può mancare, per esempio se Claude rifiuta la richiesta.
        _ => return Err(ModelError::new(Outcome::Refused, "Claude non ha dato una risposta nel formato richiesto.", "structured_output assente")),
    };
    Ok(ModelReply { structured, cost_usd_estimate: v["total_cost_usd"].as_f64(), duration_ms })
}
