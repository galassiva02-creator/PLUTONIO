//! Sessione del Builder: passi 1–3 del blueprint della Fase 4, §4 (capire, domandare, specifica).
use crate::{prompts, schemas};
use plutonio_core::audit_log::now_utc;
use plutonio_core::mask::{Masker, REDACTED};
use plutonio_core::{AppError, ErrorCode};
use plutonio_model::{ModelError, ModelProvider, ModelRequest, Outcome, Step};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;
use std::time::Duration;

type Result<T> = std::result::Result<T, AppError>;

/// Testo registrato quando l'utente risponde «non lo so, scegli tu» e il modello non ha dato una scelta.
pub const PLUTONIO_CHOICE: &str = "Scelta predefinita di Plutonio";

#[derive(Debug, Clone)]
pub struct Limits {
    /// Domande mostrate all'utente per sessione (la tabella lo vincola a 5).
    pub max_questions: u32,
    /// Chiamate al modello per sessione, riprove comprese.
    pub max_calls: u32,
    pub timeout: Duration,
    pub model: String,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_questions: 5, max_calls: 12, timeout: Duration::from_secs(180), model: "sonnet".into() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Text(String),
    /// «Non lo so, scegli tu» (T-08).
    ChooseForMe,
}

/// Che cosa mostra l'interfaccia dopo ogni passo.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum View {
    Question { session_id: String, seq: i64, question: Value, understanding: Value },
    SpecReady { session_id: String, spec_id: String, spec: Value },
    PlanReady { session_id: String, plan_id: String, plan: Value, candidates: usize },
}

pub struct Builder<'a> {
    pub(crate) conn: &'a Connection,
    pub(crate) provider: &'a dyn ModelProvider,
    pub(crate) limits: Limits,
    pub(crate) masker: Masker,
}

/// Domande tecniche che il modello non deve fare all'utente (blueprint §4). Elenco iniziale,
/// da rivedere con la prova vera P4-18; un caso isolato non lo cambia (invariante 9).
fn technical() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r"(?i)\b(nome (del|della|dei|delle) (file|cartell\w*|skill|plugin|agent\w*|comand\w*)|come (vuoi )?chiamar\w*|cartell\w*|percors\w*|directory|yaml|json|manifest\w*|frontmatter|intestazion\w*|hook|mcp|plugin\.json|skill\.md|sintassi|variabil\w* d'ambiente|formato del file|ambito di installazione|scope)\b")
            .expect("regex valida")
    })
}

pub fn is_technical(question: &Value) -> bool {
    question["text"].as_str().is_some_and(|t| technical().is_match(t))
}

/// Consenso all'invio dei dati a Claude (blueprint §2). Senza consenso il Builder non parte.
pub fn set_consent(conn: &Connection, yes: bool) -> Result<()> {
    let now = now_utc(conn)?;
    conn.execute(
        "INSERT INTO builder_setting (key, value, updated_at) VALUES ('consent_send_to_claude', ?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![if yes { "yes" } else { "no" }, now],
    )
    .map_err(AppError::storage)?;
    Ok(())
}

pub fn has_consent(conn: &Connection) -> Result<bool> {
    let v: Option<String> = conn
        .query_row("SELECT value FROM builder_setting WHERE key = 'consent_send_to_claude'", [], |r| r.get(0))
        .optional()
        .map_err(AppError::storage)?;
    Ok(v.as_deref() == Some("yes"))
}

/// Toglie i delimitatori dal testo dell'utente, così non può chiudere il blocco di dati.
pub(crate) fn fence(text: &str) -> String {
    text.replace("<dati>", "‹dati›").replace("</dati>", "‹/dati›")
}

fn sha(text: &str) -> String {
    let d = Sha256::digest(text.as_bytes());
    format!("sha256:{}", d.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

pub(crate) fn model_error(e: &ModelError) -> AppError {
    let code = match e.outcome {
        Outcome::NotInstalled | Outcome::TooOld | Outcome::NotLoggedIn | Outcome::ApiKeyAuth => ErrorCode::ModelUnavailable,
        Outcome::LimitReached => ErrorCode::LimitExceeded,
        _ => ErrorCode::ModelFailed,
    };
    let mut err = AppError::new(code, e.message.clone()).with_details(json!({ "outcome": e.outcome, "detail": e.detail }));
    err.retryable = matches!(e.outcome, Outcome::Timeout | Outcome::Offline | Outcome::ProcessError | Outcome::Refused | Outcome::SchemaError);
    err
}

struct Turn {
    seq: i64,
    question: Value,
    answer: Option<String>,
    by: Option<String>,
}

impl<'a> Builder<'a> {
    pub fn new(conn: &'a Connection, provider: &'a dyn ModelProvider, limits: Limits) -> Self {
        Builder { conn, provider, limits, masker: Masker::default() }
    }

    /// Usa il mascheramento dell'archivio (segreti registrati dall'utente compresi).
    pub fn with_masker(mut self, masker: Masker) -> Self {
        self.masker = masker;
        self
    }

    pub(crate) fn mask(&self, text: &str) -> (String, i64) {
        // Il conteggio è sul testo che parte: comprende i segreti già mascherati al salvataggio.
        let masked = self.masker.mask_text(text);
        let n = masked.matches(REDACTED).count() as i64;
        (masked, n)
    }

    /// Passo 1: nuova sessione dalla richiesta in linguaggio naturale.
    pub fn start(&self, request: &str) -> Result<View> {
        if !has_consent(self.conn)? {
            return Err(AppError::new(
                ErrorCode::ApprovalRequired,
                "Per usare il Builder serve il tuo consenso a mandare a Claude il testo delle richieste.",
            ));
        }
        if request.trim().is_empty() {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Scrivi che cosa ti serve."));
        }
        let info = self.provider.preflight().map_err(|e| model_error(&e))?;
        let (masked, _) = self.mask(request.trim());
        let id = ulid::Ulid::generate().to_string();
        let now = now_utc(self.conn)?;
        self.conn
            .execute(
                "INSERT INTO builder_session (id, status, request_text, model, provider, cli_version, created_at, updated_at)
                 VALUES (?1, 'understanding', ?2, ?3, ?4, ?5, ?6, ?6)",
                params![id, masked, self.limits.model, self.provider.name(), info.version, now],
            )
            .map_err(AppError::storage)?;
        self.advance(&id)
    }

    /// Risposta alla domanda aperta della sessione.
    pub fn answer(&self, session_id: &str, answer: Answer) -> Result<View> {
        let status = self.status(session_id)?;
        if status != "asking" {
            return Err(AppError::new(ErrorCode::InvalidTransition, "Questa conversazione non sta aspettando una risposta."));
        }
        let open = self.turns(session_id)?.into_iter().find(|t| t.answer.is_none()).ok_or_else(|| {
            AppError::new(ErrorCode::InvalidTransition, "Non c'è una domanda aperta.")
        })?;
        let (text, by) = match answer {
            Answer::Text(t) if !t.trim().is_empty() => (self.mask(t.trim()).0, "user"),
            Answer::Text(_) => return Err(AppError::new(ErrorCode::ValidationFailed, "Scrivi una risposta oppure scegli «non lo so, scegli tu».")),
            Answer::ChooseForMe => (
                open.question["default_if_unsure"].as_str().map(str::to_string).unwrap_or_else(|| PLUTONIO_CHOICE.to_string()),
                "user_said_choose",
            ),
        };
        let now = now_utc(self.conn)?;
        self.conn
            .execute(
                "UPDATE builder_turn SET answer_text = ?1, answered_by = ?2, answered_at = ?3 WHERE session_id = ?4 AND seq = ?5",
                params![text, by, now, session_id, open.seq],
            )
            .map_err(AppError::storage)?;
        self.advance(session_id)
    }

    pub fn status(&self, session_id: &str) -> Result<String> {
        self.conn
            .query_row("SELECT status FROM builder_session WHERE id = ?1", [session_id], |r| r.get(0))
            .optional()
            .map_err(AppError::storage)?
            .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Conversazione non trovata."))
    }

    fn turns(&self, session_id: &str) -> Result<Vec<Turn>> {
        let mut st = self
            .conn
            .prepare("SELECT seq, question_json, answer_text, answered_by FROM builder_turn WHERE session_id = ?1 ORDER BY seq")
            .map_err(AppError::storage)?;
        let rows = st
            .query_map([session_id], |r| {
                let q: String = r.get(1)?;
                Ok(Turn { seq: r.get(0)?, question: serde_json::from_str(&q).unwrap_or_default(), answer: r.get(2)?, by: r.get(3)? })
            })
            .map_err(AppError::storage)?;
        rows.collect::<std::result::Result<_, _>>().map_err(AppError::storage)
    }

    pub(crate) fn set_status(&self, session_id: &str, status: &str) -> Result<()> {
        let now = now_utc(self.conn)?;
        self.conn
            .execute("UPDATE builder_session SET status = ?1, updated_at = ?2 WHERE id = ?3", params![status, now, session_id])
            .map_err(AppError::storage)?;
        Ok(())
    }

    pub(crate) fn fail(&self, session_id: &str, err: AppError) -> AppError {
        let now = now_utc(self.conn).unwrap_or_default();
        let _ = self.conn.execute(
            "UPDATE builder_session SET status = 'failed', error_json = ?1, updated_at = ?2 WHERE id = ?3",
            params![json!({"code": err.code, "message": err.message}).to_string(), now, session_id],
        );
        err
    }

    /// Testo della conversazione per il modello: richiesta, domande e risposte, tutto come dato.
    fn transcript(&self, session_id: &str) -> Result<String> {
        let request: String = self
            .conn
            .query_row("SELECT request_text FROM builder_session WHERE id = ?1", [session_id], |r| r.get(0))
            .map_err(AppError::storage)?;
        let mut out = format!("Richiesta della persona:\n<dati>{}</dati>\n", fence(&request));
        let turns = self.turns(session_id)?;
        if !turns.is_empty() {
            out.push_str("\nDomande già considerate e risposte:\n<dati>\n");
            for t in turns {
                let q = fence(t.question["text"].as_str().unwrap_or(""));
                let a = fence(t.answer.as_deref().unwrap_or(""));
                let how = match t.by.as_deref() {
                    Some("user") => "risposta della persona",
                    Some("user_said_choose") => "la persona ha detto «non lo so, scegli tu»; si usa questa scelta",
                    _ => "domanda tecnica non posta: scelta di Plutonio",
                };
                out.push_str(&format!("{}. {}\n   {}: {}\n", t.seq, q, how, a));
            }
            out.push_str("</dati>\n");
        }
        Ok(out)
    }

    fn calls(&self, session_id: &str) -> Result<u32> {
        self.conn
            .query_row("SELECT count(*) FROM model_call WHERE session_id = ?1", [session_id], |r| r.get::<_, i64>(0))
            .map(|n| n as u32)
            .map_err(AppError::storage)
    }

    /// Una chiamata al modello con controllo dello schema completo; una sola riprova se la
    /// risposta manca o non rispetta lo schema (blueprint §4).
    pub(crate) fn call_checked(&self, session_id: &str, step: Step, system: &str, prompt: &str, model_schema: Value, full_schema: &str) -> Result<Value> {
        let (prompt, masked) = self.mask(prompt);
        let mut last: Option<ModelError> = None;
        for _attempt in 0..2 {
            if self.calls(session_id)? >= self.limits.max_calls {
                let e = ModelError::new(Outcome::LimitReached, "La conversazione ha raggiunto il numero massimo di domande a Claude. Riprova con una richiesta più precisa.", format!("max_calls={}", self.limits.max_calls));
                self.record(session_id, step, &e.outcome, &prompt, masked, None, 0)?;
                return Err(self.fail(session_id, model_error(&e)));
            }
            let req = ModelRequest {
                step,
                system: system.to_string(),
                prompt: prompt.clone(),
                schema: model_schema.clone(),
                model: self.limits.model.clone(),
                timeout: self.limits.timeout,
            };
            match self.provider.call(&req) {
                Ok(reply) => match schemas::check(full_schema, &reply.structured) {
                    Ok(()) => {
                        self.record(session_id, step, &Outcome::Ok, &prompt, masked, reply.cost_usd_estimate, reply.duration_ms)?;
                        return Ok(reply.structured);
                    }
                    Err(why) => {
                        self.record(session_id, step, &Outcome::SchemaError, &prompt, masked, reply.cost_usd_estimate, reply.duration_ms)?;
                        last = Some(ModelError::new(Outcome::SchemaError, "Claude ha risposto in un formato non valido.", why));
                    }
                },
                Err(e) => {
                    self.record(session_id, step, &e.outcome, &prompt, masked, None, 0)?;
                    let retry = matches!(e.outcome, Outcome::SchemaError | Outcome::Refused);
                    last = Some(e);
                    if !retry {
                        break;
                    }
                }
            }
        }
        let e = last.expect("almeno un tentativo");
        Err(self.fail(session_id, model_error(&e)))
    }

    #[allow(clippy::too_many_arguments)]
    fn record(&self, session_id: &str, step: Step, outcome: &Outcome, prompt: &str, masked: i64, cost: Option<f64>, ms: u64) -> Result<()> {
        let now = now_utc(self.conn)?;
        let enum_text = |v: Value| v.as_str().unwrap_or_default().to_string();
        self.conn
            .execute(
                "INSERT INTO model_call (id, session_id, step, provider, model, cli_version, outcome, input_sha256, masked_secrets, cost_usd_estimate, duration_ms, started_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, (SELECT cli_version FROM builder_session WHERE id = ?2), ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    ulid::Ulid::generate().to_string(),
                    session_id,
                    enum_text(json!(step)),
                    self.provider.name(),
                    self.limits.model,
                    enum_text(json!(outcome)),
                    sha(prompt),
                    masked,
                    cost,
                    ms as i64,
                    now
                ],
            )
            .map_err(AppError::storage)?;
        Ok(())
    }

    /// Passo 2: un'altra domanda o la specifica.
    fn advance(&self, session_id: &str) -> Result<View> {
        loop {
            let asked: u32 = self
                .conn
                .query_row("SELECT questions_asked FROM builder_session WHERE id = ?1", [session_id], |r| r.get(0))
                .map_err(AppError::storage)?;
            if asked >= self.limits.max_questions {
                return self.make_spec(session_id);
            }
            let prompt = format!(
                "{}\nDomande che puoi ancora fare: {}.\nDecidi se serve una domanda funzionale in più.",
                self.transcript(session_id)?,
                self.limits.max_questions - asked
            );
            let reply = self.call_checked(session_id, Step::Ask, prompts::ASK, &prompt, schemas::question_for_model(), schemas::BUILDER_QUESTION)?;
            if reply["kind"] == "ready" {
                return self.make_spec(session_id);
            }
            let question = reply["question"].clone();
            let seq: i64 = self
                .conn
                .query_row("SELECT coalesce(max(seq), 0) + 1 FROM builder_turn WHERE session_id = ?1", [session_id], |r| r.get(0))
                .map_err(AppError::storage)?;
            let now = now_utc(self.conn)?;
            if is_technical(&question) {
                // Non si chiede: la scelta la fa Plutonio e la dichiara nel riepilogo (blueprint §4).
                let choice = question["default_if_unsure"].as_str().unwrap_or(PLUTONIO_CHOICE).to_string();
                self.conn
                    .execute(
                        "INSERT INTO builder_turn (id, session_id, seq, question_json, answer_text, answered_by, created_at, answered_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, 'default', ?6, ?6)",
                        params![ulid::Ulid::generate().to_string(), session_id, seq, question.to_string(), self.mask(&choice).0, now],
                    )
                    .map_err(AppError::storage)?;
                continue;
            }
            self.conn
                .execute(
                    "INSERT INTO builder_turn (id, session_id, seq, question_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![ulid::Ulid::generate().to_string(), session_id, seq, question.to_string(), now],
                )
                .map_err(AppError::storage)?;
            self.conn
                .execute(
                    "UPDATE builder_session SET questions_asked = questions_asked + 1, status = 'asking', updated_at = ?1 WHERE id = ?2",
                    params![now, session_id],
                )
                .map_err(AppError::storage)?;
            return Ok(View::Question { session_id: session_id.to_string(), seq, question, understanding: reply["understanding"].clone() });
        }
    }

    /// Passo 3: specifica strutturata, completata e controllata da Plutonio.
    fn make_spec(&self, session_id: &str) -> Result<View> {
        let prompt = format!("{}\nScrivi la specifica.", self.transcript(session_id)?);
        let mut spec = self.call_checked(session_id, Step::Spec, prompts::SPEC, &prompt, schemas::spec_for_model(), &spec_partial_schema())?;
        let obj = spec.as_object_mut().expect("oggetto controllato dallo schema");
        // Le assunzioni del modello sono sempre scelte predefinite; si aggiungono quelle della conversazione.
        let mut assumptions: Vec<Value> = obj
            .remove("assumptions")
            .and_then(|a| a.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|mut a| {
                a["by"] = json!("default");
                a
            })
            .collect();
        for t in self.turns(session_id)? {
            if let (Some(by @ ("default" | "user_said_choose")), Some(answer)) = (t.by.as_deref(), t.answer.as_deref()) {
                let topic: String = t.question["text"].as_str().unwrap_or("scelta").chars().take(80).collect();
                let reason = t.question["why"].as_str().unwrap_or("scelta reversibile e sicura").chars().take(300).collect::<String>();
                assumptions.insert(0, json!({ "topic": topic, "choice": answer.chars().take(300).collect::<String>(), "reason": reason, "by": by }));
            }
        }
        assumptions.truncate(20);
        let id = ulid::Ulid::generate().to_string();
        let now = now_utc(self.conn)?;
        obj.insert("assumptions".into(), Value::Array(assumptions));
        obj.insert("schema_version".into(), json!("0.1"));
        obj.insert("id".into(), json!(id));
        obj.insert("session_id".into(), json!(session_id));
        obj.insert("target_runtime".into(), json!("claude-code"));
        obj.insert("language".into(), json!("it"));
        obj.insert("created_at".into(), json!(now));
        if let Err(why) = schemas::check(schemas::BUILD_SPEC, &spec) {
            let e = ModelError::new(Outcome::SchemaError, "La specifica preparata da Claude non è valida.", why);
            return Err(self.fail(session_id, model_error(&e)));
        }
        self.conn
            .execute("INSERT INTO build_spec (id, session_id, spec_json, created_at) VALUES (?1, ?2, ?3, ?4)", params![id, session_id, spec.to_string(), now])
            .map_err(AppError::storage)?;
        self.set_status(session_id, "spec_ready")?;
        Ok(View::SpecReady { session_id: session_id.to_string(), spec_id: id, spec })
    }
}

/// Schema completo della specifica senza i campi di Plutonio: controlla la risposta del modello.
fn spec_partial_schema() -> String {
    let mut s = schemas::parse(schemas::BUILD_SPEC);
    for k in schemas::SPEC_FIELDS_BY_PLUTONIO {
        s["properties"].as_object_mut().expect("properties").remove(k);
    }
    let req: Vec<Value> = s["required"].as_array().expect("required").iter()
        .filter(|r| !schemas::SPEC_FIELDS_BY_PLUTONIO.contains(&r.as_str().unwrap_or(""))).cloned().collect();
    s["required"] = Value::Array(req);
    s.to_string()
}
