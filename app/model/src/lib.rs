//! Interfaccia `ModelProvider` e le sue due realizzazioni (blueprint della Fase 4, §2 e §6; ADR-011).
//!
//! - [`ClaudeCodeProvider`] avvia l'eseguibile `claude` già installato sul PC, con l'abbonamento
//!   dell'utente, senza shell, senza strumenti, in una cartella vuota e senza `ANTHROPIC_API_KEY`.
//! - [`ScriptedProvider`] restituisce risposte registrate: serve alle prove, non consuma nulla.
//!
//! Questo crate non legge credenziali, non apre connessioni di rete e non scrive fuori dalla
//! cartella di lavoro che riceve.
mod claude;
pub mod programs;
mod scripted;

pub use claude::{find_claude, is_safe_mcp_url, model_schema, step_args, ClaudeCodeProvider, CliOutput, CliTarget, PluginCli, PluginCommand, Scope, Version, MIN_VERSION};
pub use scripted::{ScriptedProvider, ScriptedStep, ScriptedStepRunner};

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
    /// Orchestratore (Fase 6): verifica indipendente di un passo.
    Verify,
    /// Second Brain (Fase 7): risposta a una domanda con i soli pezzi del progetto.
    Answer,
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
    /// Claude non è raggiungibile: nessuna risposta dalla rete (Fase 8, miglioria della P7-18).
    Offline,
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

/// Messaggio unico per l'assenza di rete, uguale in Builder, Second Brain e compiti.
pub const OFFLINE_MESSAGE: &str = "Manca la connessione a Internet: Claude non è raggiungibile. Collegati e riprova.";

/// Quanti tentativi senza risposta dalla rete aspettare prima di dire «manca la connessione».
/// Due, per non scambiare un singolo intoppo per un'assenza di rete.
pub const OFFLINE_RETRIES: u32 = 2;

/// Vero se la riga di `stream-json` è un evento `system/api_retry` di un tentativo che non ha avuto
/// nessuna risposta HTTP (`error_status` nullo) e non è solo lento (`no_response` assente).
/// Fonte: https://code.claude.com/docs/en/headless, «Handle API retries», letta il 7 dicembre 2026.
pub fn is_offline_retry(line: &str) -> bool {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return false };
    v["type"] == "system" && v["subtype"] == "api_retry" && v.get("error_status").is_some_and(Value::is_null) && v.get("no_response").is_none()
}

/// Legge la risposta di `claude -p --output-format json` o `stream-json` (pagina ufficiale «headless», letta il 7 dicembre 2026).
pub fn parse_result(stdout: &str, duration_ms: u64) -> Result<ModelReply, ModelError> {
    let whole = serde_json::from_str::<Value>(stdout.trim()).ok();
    // Con `stream-json` ogni riga è un evento: si prende l'ultima di tipo «result».
    let v: Value = match whole {
        Some(v) => v,
        None => stdout
            .lines()
            .rev()
            .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
            .find(|m| m["type"] == "result")
            .ok_or_else(|| ModelError::new(Outcome::ProcessError, "Claude Code ha risposto in un formato che Plutonio non riconosce.", "stdout non JSON"))?,
    };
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

// ---- Fase 6: sessioni dei passi di un compito (blueprint Fase 6 §2) ----

/// Una sessione `claude -p` per un passo di un compito. Tutto ciò che decide che cosa può fare la sessione è
/// qui, scritto da Plutonio; il testo della richiesta va solo nello standard input.
#[derive(Debug, Clone, PartialEq)]
pub struct StepSpec {
    /// Copia di lavoro del progetto: cartella corrente della sessione e unico posto dove `--restricted` lascia lavorare.
    pub cwd: std::path::PathBuf,
    /// Strumenti esatti (`--tools`): solo `Read, Grep, Glob, Edit, Write, Skill, Agent`.
    pub tools: Vec<String>,
    /// Regole di esclusione in più oltre a `mcp__*`, per esempio `Skill(simplify)` o `Agent(web-fetch)`.
    pub disallowed: Vec<String>,
    /// Cartelle dei plugin di Plutonio caricate solo per questa sessione (`--plugin-dir`).
    pub plugin_dirs: Vec<std::path::PathBuf>,
    pub prompt: String,
    pub model: String,
    pub max_turns: u32,
    pub max_budget_usd: f64,
    pub timeout: Duration,
    /// Oltre questa quantità di uscita la sessione viene chiusa.
    pub max_output_bytes: u64,
}

/// Che cosa fare dopo una riga di eventi: continuare o chiudere subito la sessione (guardiano).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Control {
    Continue,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepEnd {
    /// Il processo è finito da solo.
    Exited,
    /// Chiuso perché il guardiano ha detto `Stop`.
    Stopped,
    /// Chiuso da «Ferma».
    Cancelled,
    TimedOut,
    OutputTooLarge,
    /// Chiuso perché Claude Code segnala che la rete non risponde (Fase 8).
    Offline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepRun {
    pub end: StepEnd,
    pub code: Option<i32>,
    pub duration_ms: u64,
    pub output_bytes: u64,
}

/// Chi avvia le sessioni dei passi: Claude Code vero o, nelle prove, uno finto che rilegge eventi registrati.
/// `on_line` riceve ogni riga di `stream-json` appena arriva.
pub trait StepRunner: Sync {
    fn run_step(&self, spec: &StepSpec, on_line: &mut dyn FnMut(&str) -> Control) -> Result<StepRun, ModelError>;
}

/// Strumenti che una sessione di un passo può ricevere (blueprint §2): niente comandi, niente rete.
pub const STEP_TOOLS: [&str; 7] = ["Read", "Grep", "Glob", "Edit", "Write", "Skill", "Agent"];
