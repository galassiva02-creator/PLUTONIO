//! Verifica statica dei componenti (Fase 3, `specs/phase-3-blueprint.md`).
//!
//! Questo crate non usa la rete, non avvia processi e non scrive nella base dati.
//! Riceve un componente già importato e i file della sua sorgente, e restituisce
//! un esito con motivi, condizioni e prove. Le regole sono in
//! `architecture/audit-rules.md`. Nulla di ciò che viene verificato è eseguito.
mod deps;
mod formal;
mod license;
pub mod locate;
pub mod relations;
pub mod security;

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const ANALYZER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Versione dell'insieme di regole: cambia quando cambia una regola.
pub const RULES_VERSION: &str = "2026-12-12.1";
/// Data di lettura delle fonti ufficiali.
pub const SOURCES_CHECKED_AT: &str = "2026-12-07";

/// Effetto di un motivo, dal meno al più grave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Info,
    Condition,
    NotVerifiable,
    Redundant,
    Conflict,
    Block,
}

/// Esito della verifica, dal migliore al peggiore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Compatible,
    CompatibleWithConditions,
    NotVerifiable,
    Redundant,
    Conflicting,
    Blocked,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Outcome::Compatible => "compatible",
            Outcome::CompatibleWithConditions => "compatible_with_conditions",
            Outcome::NotVerifiable => "not_verifiable",
            Outcome::Redundant => "redundant",
            Outcome::Conflicting => "conflicting",
            Outcome::Blocked => "blocked",
        }
    }
    fn of(effect: Effect) -> Outcome {
        match effect {
            Effect::Info => Outcome::Compatible,
            Effect::Condition => Outcome::CompatibleWithConditions,
            Effect::NotVerifiable => Outcome::NotVerifiable,
            Effect::Redundant => Outcome::Redundant,
            Effect::Conflict => Outcome::Conflicting,
            Effect::Block => Outcome::Blocked,
        }
    }
}

/// Una regola del catalogo.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Rule {
    pub id: &'static str,
    pub version: u32,
    pub title: &'static str,
    pub source: &'static str,
}

const HOOKS: &str = "https://code.claude.com/docs/en/hooks";
const SKILLS: &str = "https://code.claude.com/docs/en/skills";
const AGENTS: &str = "https://code.claude.com/docs/en/sub-agents";
const MCP: &str = "https://code.claude.com/docs/en/mcp";
const PLUGINS: &str = "https://code.claude.com/docs/en/plugins-reference";
const APACHE: &str = "https://www.apache.org/licenses/LICENSE-2.0";
const CATALOG: &str = "architecture/audit-rules.md";

macro_rules! rule {
    ($id:literal, $title:literal, $src:expr) => {
        Rule { id: $id, version: 1, title: $title, source: $src }
    };
    ($id:literal, $version:literal, $title:literal, $src:expr) => {
        Rule { id: $id, version: $version, title: $title, source: $src }
    };
}

/// Catalogo delle regole in vigore (`architecture/audit-rules.md`).
pub static RULES: &[Rule] = &[
    rule!("F-01", "File di descrizione del plugin leggibile e con il nome", PLUGINS),
    rule!("F-02", "Percorsi del file di descrizione corretti e dentro il plugin", PLUGINS),
    rule!("F-03", "Intestazione YAML leggibile", SKILLS),
    rule!("F-04", "Skill o comando con description", SKILLS),
    rule!("F-05", "Agente con nome e descrizione validi", AGENTS),
    rule!("F-06", "Evento di hook documentato", HOOKS),
    rule!("F-07", "Tipo di gestore di hook documentato", HOOKS),
    rule!("F-08", "Campi obbligatori del gestore di hook", HOOKS),
    rule!("F-09", "Gestori ammessi su SessionStart", HOOKS),
    rule!("F-10", "Script del plugin presenti", PLUGINS),
    rule!("F-11", "Server MCP con comando o indirizzo e tipo", MCP),
    rule!("F-12", "Server MCP di tipo sdk", MCP),
    rule!("F-13", "Server LSP con command ed extensionToLanguage", PLUGINS),
    rule!("F-14", "Campi sconosciuti ignorati", SKILLS),
    rule!("F-15", "Monitor con name, command e description", PLUGINS),
    rule!("D-01", "Programmi richiesti", CATALOG),
    rule!("D-02", "Variabili d'ambiente e credenziali richieste", CATALOG),
    rule!("D-03", "Pacchetti senza versione fissata", CATALOG),
    rule!("D-04", "Accesso alla rete", CATALOG),
    rule!("W-01", "Shell bash su Windows", PLUGINS),
    rule!("W-02", "Percorsi Unix assoluti", CATALOG),
    rule!("L-01", "Licenza ignota", CATALOG),
    rule!("L-02", "Licenza diversa da quella del repository", CATALOG),
    rule!("L-03", "NOTICE di Apache-2.0", APACHE),
    rule!("S-01", 2, "Istruzioni che cercano di comandare l'agente", CATALOG),
    rule!("S-02", 2, "Invio di dati all'esterno", CATALOG),
    rule!("S-03", 2, "Credenziale in chiaro", CATALOG),
    rule!("S-04", 2, "Autoapprovazione", CATALOG),
    rule!("S-05", 2, "Comandi distruttivi", CATALOG),
    rule!("S-06", "Cambia le impostazioni di Claude Code", CATALOG),
    rule!("S-07", 2, "Codice offuscato", CATALOG),
    rule!("S-08", 2, "Scaricare ed eseguire", CATALOG),
    rule!("S-09", "Server MCP con accesso ampio", CATALOG),
    rule!("S-10", "Radice in una cartella di prova, di esempio, di cache o nascosta", CATALOG),
    rule!("R-01", "Contenuto identico", CATALOG),
    rule!("R-02", 2, "Testo molto simile", CATALOG),
    rule!("R-03", "Stesso nome, contenuto diverso", SKILLS),
    rule!("R-04", "Trigger sovrapposti", CATALOG),
    rule!("C-01", 2, "Istruzioni opposte", CATALOG),
    rule!("C-02", "Hook sullo stesso evento e filtro", HOOKS),
];

pub fn rule(id: &str) -> &'static Rule {
    RULES.iter().find(|r| r.id == id).unwrap_or_else(|| panic!("regola sconosciuta {id}"))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub excerpt: String,
}

impl Evidence {
    pub fn at(path: &str) -> Self {
        Evidence { path: path.to_string(), line: None, excerpt: String::new() }
    }
    pub fn excerpt(mut self, text: &str) -> Self {
        self.excerpt = plutonio_import::text::truncate(&plutonio_import::rules::mask(text), 400);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reason {
    pub rule: &'static str,
    pub rule_version: u32,
    pub effect: Effect,
    pub message: String,
    pub evidence: Vec<Evidence>,
    pub origin: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finding_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_version_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Condition {
    pub kind: &'static str,
    pub value: String,
    pub rule: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotPerformed {
    pub check: &'static str,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Redistribution {
    pub status: &'static str,
    pub reasons: Vec<String>,
}

/// File della sorgente da cui il componente è stato importato.
pub trait Source {
    /// Vero se il file esiste; con `/` finale, se la cartella contiene almeno un file.
    fn exists(&self, path: &str) -> bool;
    /// Testo del file, se è testo ed è conservato.
    fn text(&self, path: &str) -> Option<String>;
}

/// Segnalazione della Fase 2 legata alla versione.
#[derive(Debug, Clone)]
pub struct FindingIn {
    pub id: String,
    pub rule: String,
    pub severity: String,
    pub path: Option<String>,
    pub line: Option<u32>,
    pub excerpt: String,
    pub status: String,
    pub message: String,
}

/// File che compongono la versione (tabella `component_file`).
#[derive(Debug, Clone)]
pub struct FileIn {
    pub path: String,
    /// `definition`, `manifest`, `support`, `script` o `license`.
    pub role: String,
}

pub struct Input<'a> {
    pub version_id: &'a str,
    pub content_hash: &'a str,
    /// Record canonico (schema `component`).
    pub record: &'a Value,
    /// Cartella del plugin che contiene il componente ('' = radice), se c'è.
    pub plugin_root: Option<&'a str>,
    /// Licenza del repository, se nota.
    pub repository_license: Option<&'a str>,
    pub findings: &'a [FindingIn],
    pub files: &'a [FileIn],
    pub source: &'a dyn Source,
}

impl Input<'_> {
    pub fn component_type(&self) -> &str {
        self.record["component_type"].as_str().unwrap_or("unknown")
    }
    pub fn name(&self) -> &str {
        self.record["name"].as_str().unwrap_or("")
    }
    pub fn path(&self) -> &str {
        self.record["source"]["path"].as_str().unwrap_or("")
    }
}

/// Cartella di un plugin a partire dal suo record (radice = stringa vuota).
pub fn plugin_dir(plugin_record: &Value) -> String {
    let path = plugin_record["source"]["path"].as_str().unwrap_or("");
    let dir = if path.ends_with(".claude-plugin/plugin.json") {
        plutonio_import::text::dirname(plutonio_import::text::dirname(path))
    } else {
        path.trim_end_matches('/')
    };
    if dir == "." { String::new() } else { dir.to_string() }
}

/// Esito di una versione, prima di ricevere identificatori e data.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub outcome: Outcome,
    pub reasons: Vec<Reason>,
    pub conditions: Vec<Condition>,
    pub checks_performed: Vec<&'static str>,
    pub checks_not_performed: Vec<NotPerformed>,
    pub redistribution: Redistribution,
}

/// Raccoglie motivi, condizioni e controlli mentre le regole girano.
pub(crate) struct Acc {
    pub reasons: Vec<Reason>,
    pub conditions: Vec<Condition>,
    pub performed: Vec<&'static str>,
    pub redistribution: Vec<(&'static str, String)>,
}

impl Acc {
    pub fn performed(&mut self, rule: &'static str) {
        if !self.performed.contains(&rule) {
            self.performed.push(rule);
        }
    }
    pub fn reason(&mut self, rule: &'static str, effect: Effect, message: impl Into<String>, evidence: Vec<Evidence>) {
        self.performed(rule);
        self.reasons.push(Reason {
            rule,
            rule_version: crate::rule(rule).version,
            effect,
            message: message.into(),
            evidence,
            origin: "extracted",
            confidence: None,
            method: None,
            finding_id: None,
            related_version_id: None,
        });
    }
    pub fn condition(&mut self, rule: &'static str, kind: &'static str, value: impl Into<String>, message: impl Into<String>, evidence: Vec<Evidence>) {
        let value = value.into();
        let c = Condition { kind, value: value.clone(), rule };
        if self.conditions.contains(&c) {
            return;
        }
        self.conditions.push(c);
        self.reason(rule, Effect::Condition, message, evidence);
    }
}

/// Verifica una versione di componente con le regole formali, di dipendenza, Windows e licenza.
pub fn audit(input: &Input) -> Report {
    let mut acc = Acc { reasons: Vec::new(), conditions: Vec::new(), performed: Vec::new(), redistribution: Vec::new() };
    let raw = locate::definition(input);
    formal::check(input, raw.as_ref(), &mut acc);
    deps::check(input, raw.as_ref(), &mut acc);
    license::check(input, &mut acc);
    security::check(input, raw.as_ref(), &mut acc);
    finish(acc)
}

fn finish(acc: Acc) -> Report {
    let Acc { mut reasons, mut conditions, mut performed, redistribution } = acc;
    reasons.sort_by(|a, b| {
        b.effect
            .cmp(&a.effect)
            .then_with(|| a.rule.cmp(b.rule))
            .then_with(|| a.evidence.first().map(|e| (&e.path, e.line)).cmp(&b.evidence.first().map(|e| (&e.path, e.line))))
            .then_with(|| a.message.cmp(&b.message))
    });
    reasons.dedup();
    conditions.sort();
    conditions.dedup();
    performed.sort();
    let outcome = reasons.iter().map(|r| Outcome::of(r.effect)).max().unwrap_or(Outcome::Compatible);
    let mut redis_reasons: Vec<String> = redistribution.iter().map(|(_, m)| m.clone()).collect();
    redis_reasons.sort();
    redis_reasons.dedup();
    let status = if redistribution.iter().any(|(s, _)| *s == "blocked") {
        "blocked"
    } else if redis_reasons.is_empty() {
        "allowed"
    } else {
        "allowed_with_conditions"
    };
    Report {
        outcome,
        reasons,
        conditions,
        checks_performed: performed,
        checks_not_performed: vec![
            NotPerformed { check: "execution_test", reason: "Plutonio non esegue codice importato (ADR-006, D-19)." },
            NotPerformed { check: "semantic_comparison", reason: "Nessun modello linguistico in questa fase (D-19)." },
            NotPerformed { check: "security_guarantee", reason: "Nessuna analisi statica può garantire la sicurezza (master §3.3)." },
        ],
        redistribution: Redistribution { status, reasons: redis_reasons },
    }
}

impl Report {
    /// Ricalcola l'esito dopo aver aggiunto motivi (per esempio doppioni e conflitti).
    pub fn push_reason(&mut self, reason: Reason) {
        let acc = Acc {
            reasons: std::mem::take(&mut self.reasons).into_iter().chain([reason]).collect(),
            conditions: std::mem::take(&mut self.conditions),
            performed: std::mem::take(&mut self.checks_performed),
            redistribution: self.redistribution.reasons.iter().map(|r| (if self.redistribution.status == "blocked" { "blocked" } else { "conditions" }, r.clone())).collect(),
        };
        let rule = acc.reasons.last().map(|r| r.rule);
        let mut done = finish(acc);
        if let Some(r) = rule {
            if !done.checks_performed.contains(&r) {
                done.checks_performed.push(r);
                done.checks_performed.sort();
            }
        }
        *self = done;
    }

    /// Impronta del rapporto: dipende solo dal contenuto e dalle regole (P3-02).
    pub fn report_hash(&self, content_hash: &str) -> String {
        let canonical = json!({
            "content_hash": content_hash,
            "analyzer_version": ANALYZER_VERSION,
            "rules_version": RULES_VERSION,
            "report": self,
        });
        let bytes = serde_json::to_vec(&canonical).expect("serializzabile");
        format!("sha256:{}", plutonio_import::hex(&Sha256::digest(&bytes)))
    }

    /// Esito completo nello schema `audit-result`.
    pub fn to_json(&self, id: &str, audit_run_id: &str, version_id: &str, component_id: &str, content_hash: &str, created_at: &str) -> Value {
        json!({
            "id": id,
            "audit_run_id": audit_run_id,
            "version_id": version_id,
            "component_id": component_id,
            "content_hash": content_hash,
            "analyzer_version": ANALYZER_VERSION,
            "rules_version": RULES_VERSION,
            "outcome": self.outcome,
            "reasons": self.reasons,
            "conditions": self.conditions,
            "checks_performed": self.checks_performed,
            "checks_not_performed": self.checks_not_performed,
            "redistribution": self.redistribution,
            "trust_level": "untrusted",
            "report_hash": self.report_hash(content_hash),
            "stale": false,
            "created_at": created_at,
        })
    }
}
