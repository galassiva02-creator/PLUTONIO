//! Primo avvio guidato, ripetibile (blueprint §4). Sette passi (0-6), tre esiti: «ok» (a posto),
//! «todo» (da fare, con le azioni proposte), «impossible» (non possibile, con il motivo).
//! Il motore **non fa nulla da solo**: legge i fatti dal `SetupProbe` e dal database, scrive il
//! rapporto e propone azioni; le azioni della configurazione standard partono in automatico dopo «Prepara tutto» (D-40); accedere agli account resta alla persona.
use crate::{align, ecosystem};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, Result};
use plutonio_core::store::Store;
use rusqlite::params;
use serde_json::{json, Value};

/// Fatti sul computer (solo letture). `None` = non verificato.
#[derive(Debug, Clone, Default)]
pub struct ComputerFacts {
    pub windows_supported: Option<bool>,
    pub x64: Option<bool>,
    pub free_gb: Option<f64>,
    pub webview2: Option<String>,
    pub git: Option<String>,
    pub online: Option<bool>,
}

/// Stato di Claude Code (da `claude -v`, `claude auth status`, `claude doctor`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeState {
    Ok,
    Missing,
    TooOld,
    NotLoggedIn,
    OtherAuth,
    DoctorFailed,
    Error,
}

#[derive(Debug, Clone)]
pub struct ClaudeFacts {
    pub state: ClaudeState,
    pub version: Option<String>,
    pub detail: String,
    pub winget_available: bool,
}

#[derive(Debug, Clone, Default)]
pub struct BrainFacts {
    pub database_ok: bool,
    pub model_ready: bool,
    pub runtime_ok: bool,
}

#[derive(Debug, Clone, Default)]
pub struct OrchestratorFacts {
    pub profile_set: bool,
    pub short_test_ok: Option<bool>,
}

pub trait SetupProbe {
    fn computer(&self) -> ComputerFacts;
    fn claude(&self) -> ClaudeFacts;
    fn brain(&self, store: &Store) -> BrainFacts;
    fn orchestrator(&self, store: &Store) -> OrchestratorFacts;
    /// Plugin che Claude Code dice di avere (`claude plugin list --json`), `None` se non letto.
    fn claude_plugins(&self) -> Option<Vec<String>>;
    /// Avvia un'azione del passo «Claude Code» in una finestra che la persona vede: `claude_login`
    /// (`claude auth login --claudeai`: l'accesso lo fa la persona nel browser) o `install_claude_winget`
    /// (`winget install --exact --id Anthropic.ClaudeCode`). Non aspetta la fine: dopo si ricontrolla.
    /// Restituisce che cosa dire alla persona, o perché non si può.
    fn start_action(&self, action: &str) -> std::result::Result<String, String> {
        let _ = action;
        Err("Questa azione non è disponibile in questa versione.".into())
    }
}

fn step(name: &str, outcome: &str, reason: impl Into<String>, actions: Value) -> Value {
    json!({"step": name, "outcome": outcome, "reason": reason.into(), "actions": actions})
}

fn ecosystem_step(store: &Store) -> Result<Value> {
    let Some(dev) = ecosystem::device(store)? else {
        return Ok(step("ecosystem", "todo", "Questo computer è nuovo per Plutonio: dagli un nome e crea la sua identità.", json!([{"action": "create_device", "needs_yes": false, "by_user": "name"}])));
    };
    let Some(eco) = ecosystem::current(store)? else {
        return Ok(step(
            "ecosystem",
            "todo",
            format!("«{}» non fa ancora parte di un ecosistema. Crea un ecosistema nuovo o collegati a quello degli altri tuoi computer.", dev["name"].as_str().unwrap_or("")),
            json!([{"action": "create_ecosystem", "needs_yes": false, "by_user": "choice"}, {"action": "join_ecosystem", "needs_yes": false, "by_user": "choice"}]),
        ));
    };
    if eco["transport"] == "github" && eco["has_token"] != true {
        return Ok(step("ecosystem", "todo", "Manca il token del repository dell'ecosistema su questo computer: incollalo.", json!([{"action": "set_token", "needs_yes": false, "by_user": "token"}])));
    }
    let pending: Vec<Value> = ecosystem::members(store)?.into_iter().filter(|m| m["state"] == "pending").collect();
    if !pending.is_empty() {
        return Ok(step("ecosystem", "todo", format!("{} computer nuovo/i aspettano che tu li accetti.", pending.len()), json!(pending.iter().map(|m| json!({"action": "accept_member", "fingerprint": m["fingerprint"], "device_name": m["device_name"], "needs_yes": true})).collect::<Vec<_>>())));
    }
    let outbox = ecosystem::outbox_count(store)?;
    let reason = if outbox > 0 { format!("Ecosistema «{}»: {outbox} cambio/i da inviare al ritorno della rete.", eco["name"].as_str().unwrap_or("")) } else { format!("Ecosistema «{}», computer «{}».", eco["name"].as_str().unwrap_or(""), dev["name"].as_str().unwrap_or("")) };
    Ok(step("ecosystem", "ok", reason, json!([])))
}

fn computer_step(f: &ComputerFacts) -> Value {
    let mut missing = vec![];
    if f.windows_supported == Some(false) {
        return step("computer", "impossible", "Serve Windows 10 (1809 o successivo) o Windows 11.", json!([]));
    }
    if f.x64 == Some(false) {
        return step("computer", "impossible", "Serve un computer a 64 bit (x64).", json!([]));
    }
    if let Some(gb) = f.free_gb {
        if gb < 5.0 {
            missing.push(format!("spazio libero basso ({gb:.1} GB; ne servono almeno 5)"));
        }
    }
    if f.webview2.is_none() {
        missing.push("WebView2 non trovato".to_string());
    }
    if f.online == Some(false) {
        missing.push("rete assente: si lavora con l'ultima copia".to_string());
    }
    let unknown = [f.windows_supported.is_none(), f.x64.is_none(), f.free_gb.is_none(), f.online.is_none()].iter().filter(|b| **b).count();
    if missing.is_empty() {
        let git = if f.git.is_some() { "" } else { " Git for Windows non c'è: facoltativo, Claude Code lo consiglia." };
        let unk = if unknown > 0 { format!(" {unknown} controllo/i non verificati.") } else { String::new() };
        step("computer", "ok", format!("Computer adatto.{git}{unk}"), json!([]))
    } else {
        step("computer", "todo", format!("Da sistemare: {}.", missing.join("; ")), json!([]))
    }
}

fn claude_step(f: &ClaudeFacts) -> Value {
    let v = f.version.clone().unwrap_or_else(|| "?".into());
    match f.state {
        ClaudeState::Ok => step("claude_code", "ok", format!("Claude Code {v} installato, accesso con l'abbonamento fatto, controllo ufficiale superato."), json!([])),
        ClaudeState::Missing if f.winget_available => step(
            "claude_code",
            "todo",
            "Claude Code non è installato. Premi «Installa Claude Code»: si apre l'installatore ufficiale (WinGet; Windows potrebbe chiederti un permesso). Poi chiudi e riapri Plutonio.",
            json!([{"action": "install_claude_winget", "command": "winget install Anthropic.ClaudeCode", "needs_yes": false, "auto": true}]),
        ),
        ClaudeState::Missing => step(
            "claude_code",
            "todo",
            "Claude Code non è installato e WinGet non c'è: installalo dal sito ufficiale, poi Plutonio ricontrolla da solo.",
            json!([{"action": "show_install_page", "url": "https://code.claude.com/docs/en/setup"}]),
        ),
        ClaudeState::TooOld => step("claude_code", "todo", format!("Claude Code {v} è troppo vecchio: aggiornalo, poi ricontrolla."), json!([{"action": "recheck"}])),
        ClaudeState::NotLoggedIn => step(
            "claude_code",
            "todo",
            "Claude Code non ha un accesso attivo su questo computer. Premi «Accedi a Claude»: si apre la pagina d'accesso e entri tu nel browser con il tuo account Claude, anche diverso da quello di un altro computer (Plutonio non vede la password).",
            json!([{"action": "claude_login", "command": "claude auth login", "needs_yes": false, "by_user": "login"}]),
        ),
        ClaudeState::OtherAuth => step("claude_code", "todo", "Claude Code usa un accesso diverso dall'abbonamento (per esempio una chiave a consumo): Plutonio lo usa solo con l'abbonamento.", json!([{"action": "claude_login", "command": "claude auth login", "needs_yes": false, "by_user": "login"}])),
        ClaudeState::DoctorFailed => step("claude_code", "todo", format!("Il controllo ufficiale di Claude Code ha trovato problemi: {}", f.detail.chars().take(200).collect::<String>()), json!([{"action": "recheck"}])),
        ClaudeState::Error => step("claude_code", "impossible", format!("Plutonio non riesce a interrogare Claude Code: {}", f.detail.chars().take(200).collect::<String>()), json!([{"action": "recheck"}])),
    }
}

fn brain_step(f: &BrainFacts) -> Value {
    if !f.database_ok {
        return step("second_brain", "impossible", "Il database del Second Brain non è pronto.", json!([]));
    }
    if !f.runtime_ok {
        return step("second_brain", "todo", "Manca il motore locale per la ricerca per significato (onnxruntime.dll): reinstalla Plutonio.", json!([]));
    }
    if !f.model_ready {
        return step("second_brain", "todo", "Il modello locale per la ricerca per significato non c'è: si scarica una volta, circa 510 MB, in automatico con la configurazione standard.", json!([{"action": "download_model", "needs_yes": false, "auto": true}]));
    }
    step("second_brain", "ok", "Second Brain pronto: database e modello locale presenti con le impronte giuste.", json!([]))
}

fn orchestrator_step(f: &OrchestratorFacts, claude_ok: bool) -> Value {
    if !claude_ok {
        return step("orchestrator", "todo", "L'orchestratore usa Claude Code: sistema prima il passo 2.", json!([]));
    }
    if !f.profile_set {
        return step("orchestrator", "todo", "Scegli il profilo di autonomia (consigliato «Autonomo controllato»).", json!([{"action": "set_profile", "suggested": "controlled_autonomous", "needs_yes": false, "auto": true}]));
    }
    match f.short_test_ok {
        Some(true) => step("orchestrator", "ok", "Orchestratore pronto: profilo impostato, prova breve superata.", json!([])),
        Some(false) => step("orchestrator", "todo", "La prova breve dell'orchestratore non è riuscita: riprova.", json!([{"action": "orchestrator_short_test", "needs_yes": false, "auto": true, "cost": "pochi centesimi sull'abbonamento"}])),
        None => step("orchestrator", "todo", "Profilo impostato. Manca la prova breve con Claude Code (pochi centesimi sull'abbonamento).", json!([{"action": "orchestrator_short_test", "needs_yes": false, "auto": true}])),
    }
}

fn components_step(store: &Store) -> Result<(Value, Value)> {
    align::seed_base(store)?;
    let plan = align::plan(store)?;
    let open: Vec<&Value> = plan["items"].as_array().unwrap().iter().filter(|i| i["action"] != "none").collect();
    let s = if open.is_empty() {
        step("components", "ok", "Tutti i componenti previsti sono a posto, esclusi o solo di riferimento.", json!([]))
    } else {
        step("components", "todo", align::summary_text(&plan), json!([{"action": "prepare_all", "open_items": open.len(), "needs_yes": false, "auto": true}]))
    };
    Ok((s, plan))
}

fn final_step(store: &Store, probe: &dyn SetupProbe, steps: &[Value], brain: &BrainFacts) -> Result<Value> {
    let claude_ok = steps.iter().any(|s| s["step"] == "claude_code" && s["outcome"] == "ok");
    let mut works = vec![];
    let mut broken = vec![];
    let mut not_proven = vec![];
    // Plugin installati da Plutonio (Fase 5) e visti da Claude Code.
    let ours: Vec<String> = {
        let mut stmt = store
            .conn()
            .prepare(
                "SELECT DISTINCT p.plugin_name FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.state = 'installed'
                 AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))",
            )
            .map_err(AppError::storage)?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(AppError::storage)?.collect::<std::result::Result<Vec<_>, _>>().map_err(AppError::storage)?;
        rows
    };
    match (claude_ok, probe.claude_plugins()) {
        (true, Some(seen)) => {
            let missing: Vec<&String> = ours.iter().filter(|p| !seen.contains(p)).collect();
            if missing.is_empty() {
                works.push(format!("Claude Code vede i {} plugin installati da Plutonio", ours.len()));
            } else {
                broken.push(format!("Claude Code non vede: {}", missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
            }
        }
        _ => not_proven.push("plugin visti da Claude Code".to_string()),
    }
    if brain.database_ok && brain.model_ready && brain.runtime_ok {
        works.push("Second Brain".to_string());
    } else {
        not_proven.push("Second Brain".to_string());
    }
    for s in steps {
        if s["outcome"] == "impossible" {
            broken.push(format!("passo {}", s["step"].as_str().unwrap_or("")));
        }
    }
    let outcome = if broken.is_empty() && not_proven.is_empty() && steps.iter().all(|s| s["outcome"] == "ok") { "ok" } else if broken.is_empty() { "todo" } else { "impossible" };
    let reason = format!(
        "Funziona: {}. Non funziona: {}. Non provato: {}.",
        if works.is_empty() { "—".into() } else { works.join(", ") },
        if broken.is_empty() { "—".into() } else { broken.join(", ") },
        if not_proven.is_empty() { "—".into() } else { not_proven.join(", ") }
    );
    Ok(json!({"step": "final_check", "outcome": outcome, "reason": reason, "actions": [], "works": works, "broken": broken, "not_proven": not_proven}))
}

/// Un giro completo del primo avvio. Si può ripetere quando si vuole: non installa, non scarica,
/// non cambia Claude Code; aggiunge solo le schede della base ai componenti previsti e scrive il rapporto.
pub fn run(store: &Store, probe: &dyn SetupProbe) -> Result<Value> {
    let id = ulid::Ulid::generate().to_string();
    let started = now_utc(store.conn())?;
    store.conn().execute("INSERT INTO setup_run (id, started_at) VALUES (?1, ?2)", params![id, started]).map_err(AppError::storage)?;

    let mut steps = vec![ecosystem_step(store)?];
    steps.push(computer_step(&probe.computer()));
    let c = probe.claude();
    let claude_ok = c.state == ClaudeState::Ok;
    steps.push(claude_step(&c));
    let b = probe.brain(store);
    steps.push(brain_step(&b));
    steps.push(orchestrator_step(&probe.orchestrator(store), claude_ok));
    let (comp, plan) = components_step(store)?;
    steps.push(comp);
    let fin = final_step(store, probe, &steps, &b)?;
    steps.push(fin);

    for s in &steps {
        store
            .conn()
            .execute(
                "INSERT INTO setup_step (run_id, step, outcome, reason, actions_json) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, s["step"].as_str().unwrap(), s["outcome"].as_str().unwrap(), s["reason"].as_str().unwrap(), s["actions"].to_string()],
            )
            .map_err(AppError::storage)?;
    }
    let finished = now_utc(store.conn())?;
    let todo = steps.iter().filter(|s| s["outcome"] != "ok").count();
    let report = json!({"schema_version": "0.1", "run_id": id, "started_at": started, "finished_at": finished, "steps": steps, "all_ok": todo == 0, "alignment_summary": plan["summary"]});
    store.conn().execute("UPDATE setup_run SET finished_at = ?1, report_json = ?2 WHERE id = ?3", params![finished, report.to_string(), id]).map_err(AppError::storage)?;
    let masker = store.masker().clone();
    audit_log::append(
        store.conn(),
        &masker,
        NewEvent { actor: Actor::User, action: "setup.run", subject_type: Some("setup_run"), subject_id: Some(&id), outcome: Outcome::Ok, details: json!({"todo": todo, "steps": steps.iter().map(|s| json!({"step": s["step"], "outcome": s["outcome"]})).collect::<Vec<_>>()}) },
    )?;
    Ok(report)
}

/// Questo PC ha già fatto il primo avvio? (ha un'identità). Se no, l'app apre il percorso guidato.
pub fn is_new_pc(store: &Store) -> Result<bool> {
    Ok(ecosystem::device(store)?.is_none())
}

/// L'ultimo rapporto, se c'è.
pub fn last_report(store: &Store) -> Result<Option<Value>> {
    let r: Option<String> = store.conn().query_row("SELECT report_json FROM setup_run WHERE report_json IS NOT NULL ORDER BY started_at DESC, rowid DESC LIMIT 1", [], |r| r.get(0)).ok();
    Ok(r.and_then(|s| serde_json::from_str(&s).ok()))
}
