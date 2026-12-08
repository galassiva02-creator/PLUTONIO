//! Automazioni (blueprint della Fase 8 §3–§5, FR-026): girano **solo mentre Plutonio è aperto**.
//!
//! Niente servizi di Windows, niente attività pianificate del sistema, niente porte: l'app chiama [`tick`]
//! a intervalli mentre è aperta. Le esecuzioni perse quando il PC era spento (o l'app chiusa) si registrano
//! come «saltate» e **non** si recuperano da sole.
//!
//! - Controlli (`source_updates`, `reaudit`, `brain_reindex`): non cambiano nulla; l'esito è un avviso.
//!   Li esegue chi chiama `tick` con i comandi già esistenti, poi registra l'esito con [`finish_check`].
//! - Compiti ricorrenti (`recurring_task`): ripetono un piano già approvato ed eseguito una volta, con un
//!   tetto per esecuzione e per mese. Prima di ogni esecuzione [`prepare_task`] ricostruisce il piano e lo
//!   confronta con quello approvato: se è cambiato (un componente non è più ammesso, il consenso del progetto
//!   è stato ritirato) o il tetto del mese sarebbe superato, si ferma e chiede.
use crate::plan::{consent_ok, hash_of, insert_plan, ulid_new, PLAN_TTL_MIN};
use crate::profile;
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::{AppError, ErrorCode, Store};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

type Result<T> = std::result::Result<T, AppError>;

pub const KINDS: [&str; 4] = ["source_updates", "reaudit", "brain_reindex", "recurring_task"];
/// Ritardo oltre il quale un'esecuzione si considera persa (l'app chiama `tick` ogni minuto quando è aperta).
pub const GRACE_MINUTES: f64 = 10.0;
/// Esecuzioni saltate registrate una per una, al massimo; le altre si contano.
pub const MAX_MISSED_ROWS: usize = 20;

fn bad(msg: &str) -> AppError {
    AppError::new(ErrorCode::ValidationFailed, msg)
}

fn audit(conn: &Connection, store: &Store, actor: Actor, action: &str, id: &str, outcome: Outcome, details: Value) -> Result<()> {
    audit_log::append(conn, store.masker(), NewEvent { actor, action, subject_type: Some("automation"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

fn add_minutes(conn: &Connection, t: &str, m: f64) -> Result<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1, ?2)", params![t, format!("{m:+} minutes")], |r| r.get(0))?)
}

fn minutes_between(conn: &Connection, a: &str, b: &str) -> Result<f64> {
    Ok(conn.query_row("SELECT (julianday(?2) - julianday(?1)) * 1440.0", params![a, b], |r| r.get(0))?)
}

fn check_time(conn: &Connection, t: &str) -> Result<()> {
    let ok: Option<String> = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', ?1)", [t], |r| r.get(0))?;
    if ok.is_none() || !t.ends_with('Z') {
        return Err(bad("Ora non valida (serve un orario UTC)."));
    }
    Ok(())
}

/// Richiesta di una nuova automazione.
#[derive(Debug, Clone, Default)]
pub struct NewAutomation {
    pub kind: String,
    pub label: String,
    pub every_minutes: i64,
    /// Solo per i compiti ricorrenti: il compito già eseguito da ripetere.
    pub template_run_id: Option<String>,
    pub max_usd_per_run: Option<f64>,
    pub max_usd_per_month: Option<f64>,
}

/// Piano da ripetere: quello del modello, con i limiti di spesa ridotti al tetto dell'automazione.
/// L'impronta di questo piano è quella approvata da Valerio.
fn capped_plan(conn: &Connection, template_plan_id: &str, max_run: f64) -> Result<(String, Value)> {
    let (project_id, plan_json): (String, String) = conn
        .query_row("SELECT project_id, plan_json FROM task_plan WHERE id = ?1", [template_plan_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Il compito da ripetere non c'è più."))?;
    let mut p: Value = serde_json::from_str(&plan_json).map_err(|_| AppError::new(ErrorCode::Internal, "Il piano salvato non si legge più: preparane uno nuovo."))?;
    let lim = &mut p["limits"];
    let total = lim["max_budget_usd_total"].as_f64().unwrap_or(max_run).min(max_run);
    let step = lim["max_budget_usd_per_step"].as_f64().unwrap_or(max_run).min(total);
    lim["max_budget_usd_total"] = json!(total);
    lim["max_budget_usd_per_step"] = json!(step);
    // Le approvazioni del modello (consenso, spesa oltre il predefinito) sono già state date una volta.
    p["required_approvals"] = json!(["start"]);
    p["plan_hash"] = json!(hash_of(&p));
    Ok((project_id, p))
}

fn caps(a: &NewAutomation) -> Result<(f64, f64)> {
    let run = a.max_usd_per_run.ok_or_else(|| bad("Serve un tetto di spesa per esecuzione."))?;
    let month = a.max_usd_per_month.ok_or_else(|| bad("Serve un tetto di spesa al mese."))?;
    if !(run > 0.0 && run <= 5.0) || !(month > 0.0 && month <= 50.0) || run > month {
        return Err(bad("Tetti non validi: per esecuzione da 0 a 5 $, al mese da 0 a 50 $, e non meno di una esecuzione."));
    }
    Ok((run, month))
}

/// Crea un'automazione. Un compito ricorrente richiede sempre la conferma esplicita (qualunque profilo):
/// senza, restituisce l'anteprima con il piano che verrà ripetuto e i tetti.
pub fn create(store: &Store, a: &NewAutomation, confirmed: bool) -> Result<Value> {
    let conn = store.conn();
    if !KINDS.contains(&a.kind.as_str()) {
        return Err(bad("Tipo di automazione non previsto."));
    }
    if !(60..=43200).contains(&a.every_minutes) {
        return Err(bad("Ogni quanto: da un'ora a 30 giorni."));
    }
    let label = a.label.trim();
    if label.is_empty() || label.chars().count() > 120 {
        return Err(bad("Serve un nome breve (fino a 120 caratteri)."));
    }
    let now = now_utc(conn)?;
    let next = add_minutes(conn, &now, a.every_minutes as f64)?;
    let id = ulid_new();
    if a.kind != "recurring_task" {
        conn.execute(
            "INSERT INTO automation (id, kind, label, every_minutes, state, next_due_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?6, ?6)",
            params![id, a.kind, label, a.every_minutes, next, now],
        )?;
        audit(conn, store, Actor::User, "automation.created", &id, Outcome::Ok, json!({"kind": a.kind, "every_minutes": a.every_minutes}))?;
        return get(store, &id);
    }
    let (run_cap, month_cap) = caps(a)?;
    let template = a.template_run_id.as_deref().ok_or_else(|| bad("Scegli il compito da ripetere."))?;
    let (plan_id, state): (String, String) = conn
        .query_row("SELECT plan_id, state FROM task_run WHERE id = ?1", [template], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Il compito da ripetere non c'è più."))?;
    if state != "succeeded" {
        return Err(AppError::new(ErrorCode::DecisionBlocked, "Si ripete solo un compito che hai approvato e che è andato a buon fine."));
    }
    let (project_id, plan) = capped_plan(conn, &plan_id, run_cap)?;
    let preview = json!({"request": plan["request"], "steps": plan["steps"].as_array().map_or(0, Vec::len), "writes": plan["writes"],
                         "max_usd_per_run": run_cap, "max_usd_per_month": month_cap, "every_minutes": a.every_minutes, "plan_hash": plan["plan_hash"]});
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Un compito ricorrente parte da solo: controlla il piano, l'orario e la spesa massima, poi conferma.").with_details(json!({"preview": preview})));
    }
    let approval = ulid_new();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at) VALUES (?1, 'automation', ?2, ?3, 'approved', ?4, 'user', ?5)",
        params![approval, id, plan["plan_hash"].as_str(), json!({"max_usd_per_run": run_cap, "max_usd_per_month": month_cap, "every_minutes": a.every_minutes}).to_string(), now],
    )?;
    tx.execute(
        "INSERT INTO automation (id, kind, label, every_minutes, project_id, task_plan_id, plan_hash, max_usd_per_run, max_usd_per_month, approval_id, state, next_due_at, created_at, updated_at)
         VALUES (?1, 'recurring_task', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'active', ?10, ?11, ?11)",
        params![id, label, a.every_minutes, project_id, plan_id, plan["plan_hash"].as_str(), run_cap, month_cap, approval, next, now],
    )?;
    audit(&tx, store, Actor::User, "automation.created", &id, Outcome::Ok, json!({"kind": "recurring_task", "template_run_id": template, "plan_hash": plan["plan_hash"],
                                                                               "max_usd_per_run": run_cap, "max_usd_per_month": month_cap, "every_minutes": a.every_minutes}))?;
    tx.commit()?;
    get(store, &id)
}

/// Pausa, ripresa o cambio di orario e tetti. Per un compito ricorrente ogni cambiamento che non sia una
/// pausa chiede la conferma esplicita e registra una nuova approvazione.
pub fn update(store: &Store, id: &str, changes: &Value, confirmed: bool) -> Result<Value> {
    let conn = store.conn();
    let (kind, every, plan_id, run_cap, month_cap, state): (String, i64, Option<String>, Option<f64>, Option<f64>, String) = conn
        .query_row("SELECT kind, every_minutes, task_plan_id, max_usd_per_run, max_usd_per_month, state FROM automation WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Automazione non trovata."))?;
    let now = now_utc(conn)?;
    let new_every = changes.get("every_minutes").and_then(Value::as_i64).unwrap_or(every);
    if !(60..=43200).contains(&new_every) {
        return Err(bad("Ogni quanto: da un'ora a 30 giorni."));
    }
    let want = changes.get("state").and_then(Value::as_str).unwrap_or(if state == "paused" { "paused" } else { "active" });
    if !matches!(want, "active" | "paused") {
        return Err(bad("Stato non previsto."));
    }
    if want == "paused" && changes.as_object().is_some_and(|o| o.len() == 1) {
        conn.execute("UPDATE automation SET state = 'paused', updated_at = ?1 WHERE id = ?2", params![now, id])?;
        audit(conn, store, Actor::User, "automation.paused", id, Outcome::Ok, json!({}))?;
        return get(store, id);
    }
    let next = add_minutes(conn, &now, new_every as f64)?;
    if kind != "recurring_task" {
        conn.execute("UPDATE automation SET every_minutes = ?1, state = ?2, next_due_at = ?3, updated_at = ?4 WHERE id = ?5", params![new_every, want, next, now, id])?;
        audit(conn, store, Actor::User, "automation.updated", id, Outcome::Ok, json!({"every_minutes": new_every, "state": want}))?;
        return get(store, id);
    }
    let a = NewAutomation {
        every_minutes: new_every,
        max_usd_per_run: changes.get("max_usd_per_run").and_then(Value::as_f64).or(run_cap),
        max_usd_per_month: changes.get("max_usd_per_month").and_then(Value::as_f64).or(month_cap),
        ..Default::default()
    };
    let (run, month) = caps(&a)?;
    let (_, plan) = capped_plan(conn, plan_id.as_deref().unwrap_or_default(), run)?;
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Stai cambiando orario o spesa massima di un compito ricorrente, oppure lo stai riprendendo: serve la tua conferma.")
            .with_details(json!({"preview": {"every_minutes": new_every, "max_usd_per_run": run, "max_usd_per_month": month, "state": want, "plan_hash": plan["plan_hash"]}})));
    }
    let approval = ulid_new();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at) VALUES (?1, 'automation', ?2, ?3, 'approved', ?4, 'user', ?5)",
        params![approval, id, plan["plan_hash"].as_str(), json!({"max_usd_per_run": run, "max_usd_per_month": month, "every_minutes": new_every}).to_string(), now],
    )?;
    tx.execute(
        "UPDATE automation SET every_minutes = ?1, max_usd_per_run = ?2, max_usd_per_month = ?3, plan_hash = ?4, approval_id = ?5, state = ?6, next_due_at = ?7, updated_at = ?8 WHERE id = ?9",
        params![new_every, run, month, plan["plan_hash"].as_str(), approval, want, next, now, id],
    )?;
    audit(&tx, store, Actor::User, "automation.updated", id, Outcome::Ok, json!({"every_minutes": new_every, "max_usd_per_run": run, "max_usd_per_month": month, "state": want}))?;
    tx.commit()?;
    get(store, id)
}

fn month_spent(conn: &Connection, id: &str, now: &str) -> Result<f64> {
    Ok(conn.query_row(
        "SELECT COALESCE(sum(cost_usd), 0) FROM automation_run WHERE automation_id = ?1 AND substr(started_at, 1, 7) = substr(?2, 1, 7)",
        params![id, now],
        |r| r.get(0),
    )?)
}

/// Un'automazione con il suo stato, la spesa del mese e l'ultimo esito.
pub fn get(store: &Store, id: &str) -> Result<Value> {
    let conn = store.conn();
    let now = now_utc(conn)?;
    let mut v = conn
        .query_row(
            "SELECT a.id, a.kind, a.label, a.every_minutes, a.project_id, a.task_plan_id, a.plan_hash, a.max_usd_per_run, a.max_usd_per_month,
                    (SELECT decided_by FROM approval WHERE id = a.approval_id), a.state, a.next_due_at
             FROM automation a WHERE a.id = ?1",
            [id],
            |r| {
                Ok(json!({"schema_version": "0.1", "id": r.get::<_, String>(0)?, "kind": r.get::<_, String>(1)?, "label": r.get::<_, String>(2)?,
                          "every_minutes": r.get::<_, i64>(3)?, "project_id": r.get::<_, Option<String>>(4)?, "task_plan_id": r.get::<_, Option<String>>(5)?,
                          "plan_hash": r.get::<_, Option<String>>(6)?, "max_usd_per_run": r.get::<_, Option<f64>>(7)?, "max_usd_per_month": r.get::<_, Option<f64>>(8)?,
                          "approved_by": r.get::<_, Option<String>>(9)?, "state": r.get::<_, String>(10)?, "next_due_at": r.get::<_, String>(11)?}))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Automazione non trovata."))?;
    let last: Option<Value> = conn
        .query_row(
            "SELECT outcome, due_at, finished_at, cost_usd, task_run_id, summary_json FROM automation_run WHERE automation_id = ?1 AND outcome <> 'skipped_missed' ORDER BY started_at DESC, id DESC LIMIT 1",
            [id],
            |r| {
                Ok(json!({"outcome": r.get::<_, String>(0)?, "due_at": r.get::<_, String>(1)?, "finished_at": r.get::<_, Option<String>>(2)?, "cost_usd": r.get::<_, f64>(3)?,
                          "task_run_id": r.get::<_, Option<String>>(4)?, "summary": r.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str::<Value>(&s).ok())}))
            },
        )
        .optional()?;
    let missed: i64 = conn.query_row(
        "SELECT COALESCE(sum(COALESCE(json_extract(summary_json, '$.count'), 1)), 0) FROM automation_run WHERE automation_id = ?1 AND outcome = 'skipped_missed' AND started_at >= strftime('%Y-%m-%dT%H:%M:%fZ', ?2, '-30 days')",
        params![id, now],
        |r| r.get(0),
    )?;
    v["status"] = json!({"last": last, "missed_last_30_days": missed, "spent_this_month_usd": month_spent(conn, id, &now)?});
    Ok(v)
}

pub fn list(store: &Store) -> Result<Value> {
    let ids: Vec<String> = store.conn().prepare("SELECT id FROM automation ORDER BY created_at, id")?.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    let items = ids.iter().map(|i| get(store, i)).collect::<Result<Vec<_>>>()?;
    Ok(json!({"automations": items}))
}

/// Esecuzioni di un'automazione, le più recenti prima (comprese quelle saltate).
pub fn runs(store: &Store, id: &str, limit: i64) -> Result<Value> {
    let mut st = store.conn().prepare(
        "SELECT id, due_at, outcome, task_run_id, cost_usd, summary_json, started_at, finished_at FROM automation_run WHERE automation_id = ?1 ORDER BY due_at DESC, id DESC LIMIT ?2",
    )?;
    let rows = st
        .query_map(params![id, limit], |r| {
            Ok(json!({"run_id": r.get::<_, String>(0)?, "due_at": r.get::<_, String>(1)?, "outcome": r.get::<_, String>(2)?, "task_run_id": r.get::<_, Option<String>>(3)?,
                      "cost_usd": r.get::<_, f64>(4)?, "summary": r.get::<_, Option<String>>(5)?.and_then(|s| serde_json::from_str::<Value>(&s).ok()),
                      "started_at": r.get::<_, String>(6)?, "finished_at": r.get::<_, Option<String>>(7)?}))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(json!({"runs": rows}))
}

/// Un'esecuzione da fare adesso, restituita da [`tick`].
#[derive(Debug, Clone, PartialEq)]
pub struct Due {
    pub automation_run_id: String,
    pub automation_id: String,
    pub kind: String,
    pub due_at: String,
}

/// Chiamato dall'app aperta (circa ogni minuto). `now` è l'ora UTC (nelle prove, un orologio finto).
/// Per ogni automazione attiva scaduta: gli orari più vecchi del margine sono «saltati» (registrati, non
/// recuperati); l'ultimo orario, se è entro il margine, diventa un'esecuzione da fare. Un'automazione con
/// un'esecuzione ancora in corso non ne riceve un'altra.
pub fn tick(store: &Store, now: &str) -> Result<Vec<Due>> {
    let conn = store.conn();
    check_time(conn, now)?;
    let rows: Vec<(String, String, i64, String)> = conn
        .prepare("SELECT id, kind, every_minutes, next_due_at FROM automation WHERE state = 'active' AND julianday(next_due_at) <= julianday(?1) ORDER BY next_due_at, id")?
        .query_map([now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = vec![];
    for (id, kind, every, next) in rows {
        let busy: i64 = conn.query_row("SELECT count(*) FROM automation_run WHERE automation_id = ?1 AND outcome = 'running'", [&id], |r| r.get(0))?;
        // Orari scaduti: next, next+every, ... fino a now.
        let lag = minutes_between(conn, &next, now)?;
        let slots = (lag / every as f64).floor() as i64 + 1;
        let last_slot = add_minutes(conn, &next, ((slots - 1) * every) as f64)?;
        let last_lag = minutes_between(conn, &last_slot, now)?;
        let run_last = last_lag <= GRACE_MINUTES && busy == 0;
        let missed = if run_last { slots - 1 } else { slots };
        let tx = conn.unchecked_transaction()?;
        if missed > 0 {
            for k in 0..missed.min(MAX_MISSED_ROWS as i64) {
                let due = add_minutes(&tx, &next, (k * every) as f64)?;
                let count = if k == MAX_MISSED_ROWS as i64 - 1 { missed - k } else { 1 };
                let why = if busy > 0 && k == missed - 1 && last_lag <= GRACE_MINUTES { "in corso l'esecuzione precedente" } else { "Plutonio era chiuso" };
                tx.execute(
                    "INSERT INTO automation_run (id, automation_id, due_at, outcome, summary_json, started_at, finished_at) VALUES (?1, ?2, ?3, 'skipped_missed', ?4, ?5, ?5)",
                    params![ulid_new(), id, due, json!({"count": count, "reason": why}).to_string(), now],
                )?;
            }
            audit(&tx, store, Actor::Plutonio, "automation.missed", &id, Outcome::Ok, json!({"count": missed, "recovered": false}))?;
        }
        let new_next = add_minutes(&tx, &next, (slots * every) as f64)?;
        tx.execute("UPDATE automation SET next_due_at = ?1, updated_at = ?2 WHERE id = ?3", params![new_next, now, id])?;
        if run_last {
            let rid = ulid_new();
            tx.execute("INSERT INTO automation_run (id, automation_id, due_at, outcome, started_at) VALUES (?1, ?2, ?3, 'running', ?4)", params![rid, id, last_slot, now])?;
            out.push(Due { automation_run_id: rid, automation_id: id.clone(), kind: kind.clone(), due_at: last_slot });
        }
        tx.commit()?;
    }
    Ok(out)
}

fn close(conn: &Connection, run: &str, outcome: &str, task_run: Option<&str>, cost: f64, summary: &Value) -> Result<()> {
    conn.execute(
        "UPDATE automation_run SET outcome = ?1, task_run_id = COALESCE(?2, task_run_id), cost_usd = ?3, summary_json = ?4, finished_at = ?5 WHERE id = ?6 AND outcome = 'running'",
        params![outcome, task_run, cost, summary.to_string(), now_utc(conn)?, run],
    )?;
    Ok(())
}

/// Esito di un controllo (non cambia nulla): `ok` o `failed`, con un riassunto per l'avviso.
pub fn finish_check(store: &Store, automation_run_id: &str, ok: bool, summary: &Value) -> Result<()> {
    let conn = store.conn();
    close(conn, automation_run_id, if ok { "ok" } else { "failed" }, None, 0.0, summary)?;
    let aid: String = conn.query_row("SELECT automation_id FROM automation_run WHERE id = ?1", [automation_run_id], |r| r.get(0))?;
    audit(conn, store, Actor::Plutonio, "automation.run", &aid, if ok { Outcome::Ok } else { Outcome::Failed }, json!({"run": automation_run_id}))
}

/// Prima di un compito ricorrente: controlla tetto del mese, piano e consenso; se tutto torna crea il
/// compito (copia del piano approvato, approvazione derivata da quella dell'automazione) e ne restituisce
/// l'identificativo, da avviare come un compito normale. Altrimenti chiude l'esecuzione con il motivo e
/// mette l'automazione in attesa di Valerio quando serve.
pub fn prepare_task(store: &Store, automation_run_id: &str) -> Result<Option<String>> {
    let conn = store.conn();
    type Row = (String, String, String, String, f64, f64, Option<String>, String);
    let (aid, state, plan_id, approved_hash, run_cap, month_cap, approval, ticked_at): Row = conn
        .query_row(
            "SELECT a.id, a.state, a.task_plan_id, a.plan_hash, a.max_usd_per_run, a.max_usd_per_month, a.approval_id, r.started_at
             FROM automation_run r JOIN automation a ON a.id = r.automation_id WHERE r.id = ?1 AND r.outcome = 'running' AND a.kind = 'recurring_task'",
            [automation_run_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Non trovo questa esecuzione, oppure è già finita."))?;
    let now = now_utc(conn)?;
    let stop = |outcome: &str, reason: &str, needs_approval: bool| -> Result<Option<String>> {
        close(conn, automation_run_id, outcome, None, 0.0, &json!({"reason": reason}))?;
        if needs_approval {
            conn.execute("UPDATE automation SET state = 'needs_approval', updated_at = ?1 WHERE id = ?2", params![now, aid])?;
        }
        audit(conn, store, Actor::Plutonio, "automation.stopped", &aid, Outcome::Denied, json!({"run": automation_run_id, "outcome": outcome, "reason": reason}))?;
        Ok(None)
    };
    if state != "active" || approval.is_none() {
        return stop("stopped_plan_changed", "Il compito ricorrente non è approvato.", true);
    }
    // Tetto del mese (il mese dell'esecuzione): si parte solo se anche la spesa massima di questa ci sta.
    let spent = month_spent(conn, &aid, &ticked_at)?;
    if spent + run_cap > month_cap + 1e-9 {
        return stop("stopped_budget", &format!("Tetto del mese: spesi {spent:.2} $ su {month_cap:.2} $; un'altra esecuzione potrebbe superarlo."), false);
    }
    let (project_id, mut p) = capped_plan(conn, &plan_id, run_cap)?;
    if p["plan_hash"].as_str() != Some(approved_hash.as_str()) {
        return stop("stopped_plan_changed", "Il piano non è più quello che hai approvato.", true);
    }
    profile::refresh_all(conn)?;
    for s in p["steps"].as_array().into_iter().flatten() {
        for c in s["components"].as_array().into_iter().flatten() {
            let v = c["version_id"].as_str().unwrap_or_default();
            let ok_state: bool = conn
                .query_row("SELECT state IN ('approved','restricted') AND has_executable_surface = 0 FROM component_version WHERE id = ?1", [v], |r| r.get(0))
                .optional()?
                .unwrap_or(false);
            if !ok_state || profile::stored_profile(conn, v)?.is_none_or(|x| x["eligible"] != true) {
                return stop("stopped_plan_changed", "Un componente del piano non è più approvato o ammesso.", true);
            }
        }
    }
    if !consent_ok(conn, &project_id)? {
        return stop("stopped_plan_changed", "Il consenso a mandare i file del progetto a Claude è stato ritirato.", true);
    }
    // Copia del piano approvato: stesso contenuto e stessa impronta, nuovi identificativi.
    let expires = add_minutes(conn, &now, PLAN_TTL_MIN as f64)?;
    p["id"] = json!(ulid_new());
    p["created_at"] = json!(now);
    p["expires_at"] = json!(expires);
    debug_assert_eq!(p["plan_hash"].as_str(), Some(hash_of(&p).as_str()));
    let run_id = insert_plan(conn, store.masker(), &project_id, &p, false, "task.plan_recurring")?;
    let appr = ulid_new();
    conn.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at, expires_at) VALUES (?1, 'task_plan', ?2, ?3, 'approved', ?4, 'user', ?5, ?6)",
        params![appr, p["id"].as_str(), p["plan_hash"].as_str(), format!("automation:{aid}:{}", approval.unwrap_or_default()), now, expires],
    )?;
    conn.execute("UPDATE task_run SET approval_id = ?1 WHERE id = ?2", params![appr, run_id])?;
    conn.execute("UPDATE automation_run SET task_run_id = ?1 WHERE id = ?2", params![run_id, automation_run_id])?;
    audit(conn, store, Actor::Plutonio, "automation.task_prepared", &aid, Outcome::Ok, json!({"run": automation_run_id, "task_run_id": run_id, "plan_hash": p["plan_hash"]}))?;
    Ok(Some(run_id))
}

/// Dopo un compito ricorrente: registra esito e spesa. Le modifiche restano nella copia di lavoro: il
/// progetto vero cambia solo se Valerio preme «Applica», come per ogni compito.
pub fn finish_task(store: &Store, automation_run_id: &str) -> Result<Value> {
    let conn = store.conn();
    let (aid, task, run_cap): (String, Option<String>, Option<f64>) = conn.query_row(
        "SELECT r.automation_id, r.task_run_id, a.max_usd_per_run FROM automation_run r JOIN automation a ON a.id = r.automation_id WHERE r.id = ?1",
        [automation_run_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let task = task.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Questa esecuzione non è collegata a un compito."))?;
    let (state, cost, error, changes): (String, f64, Option<String>, String) = conn
        .query_row("SELECT state, cost_usd_total, error_json, changes_state FROM task_run WHERE id = ?1", [&task], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    let err = error.unwrap_or_default();
    let offline: i64 = conn.query_row("SELECT count(*) FROM task_step WHERE run_id = ?1 AND error = ?2", params![task, plutonio_model::OFFLINE_MESSAGE], |r| r.get(0))?;
    let over = run_cap.is_some_and(|c| cost > c + 1e-9);
    let outcome = match state.as_str() {
        // Riuscito ma oltre il tetto (il tetto di Claude Code si controlla tra un turno e l'altro): si segnala.
        "succeeded" if over => "stopped_budget",
        "succeeded" => "ok",
        _ if offline > 0 => "stopped_offline",
        _ if err.contains("\"limit_reached\"") => "stopped_budget",
        _ => "failed",
    };
    let summary = json!({"task_state": state, "changes_state": changes, "error": serde_json::from_str::<Value>(&err).unwrap_or(Value::Null)});
    close(conn, automation_run_id, outcome, Some(&task), cost, &summary)?;
    audit(conn, store, Actor::Plutonio, "automation.run", &aid, if outcome == "ok" { Outcome::Ok } else { Outcome::Failed }, json!({"run": automation_run_id, "task_run_id": task, "outcome": outcome, "cost_usd": cost}))?;
    Ok(json!({"outcome": outcome, "cost_usd": cost, "task_run_id": task, "changes_state": changes}))
}


/// Chiude le esecuzioni dei compiti ricorrenti il cui compito è finito (chiamato a ogni `tick`).
pub fn settle(store: &Store) -> Result<Vec<Value>> {
    let ids: Vec<String> = store
        .conn()
        .prepare(
            "SELECT r.id FROM automation_run r JOIN task_run t ON t.id = r.task_run_id
             WHERE r.outcome = 'running' AND t.state IN ('succeeded','failed','cancelled') ORDER BY r.started_at",
        )?
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    let mut out = vec![];
    for id in ids {
        let mut v = finish_task(store, &id)?;
        v["automation_run_id"] = json!(id);
        out.push(v);
    }
    Ok(out)
}

/// Esecuzione aperta che non può partire (per esempio un altro compito sta lavorando): si chiude come non
/// riuscita, e il compito preparato si annulla.
pub fn abandon(store: &Store, automation_run_id: &str, reason: &str) -> Result<()> {
    let conn = store.conn();
    let task: Option<String> = conn.query_row("SELECT task_run_id FROM automation_run WHERE id = ?1", [automation_run_id], |r| r.get(0)).optional()?.flatten();
    if let Some(t) = task {
        conn.execute("UPDATE task_run SET state = 'cancelled', finished_at = ?1 WHERE id = ?2 AND state IN ('planned','awaiting_approval','queued')", params![now_utc(conn)?, t])?;
    }
    finish_check(store, automation_run_id, false, &json!({"reason": reason}))
}
