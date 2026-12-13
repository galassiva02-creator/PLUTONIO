//! Stato reale dell'ecosistema per la dashboard (piano R.UI §4-bis, D-42, D-43).
//!
//! Sei righe: pacchetto standard, Claude Code, orchestratore, Second Brain, connettori, skill e plugin.
//! Ognuna ha quattro gradini (installato, configurato, collegato, funzionante) e uno di quattro stati:
//! `working` (Funzionante), `warning` (Attenzione), `broken` (Non funzionante), `unchecked` (Non verificato).
//! «Funzionante» solo se passa il gradino più alto che si può provare: i file presenti da soli non bastano.
//!
//! Il controllo **non installa e non cambia nulla**: usa i comandi che esistono già (`claude -v`/`auth status`
//! dal `SetupProbe`, `claude plugin list --json`, `claude mcp get`, il controllo di salute dell'installatore,
//! la ricerca del Second Brain). Solo con `full` (il pulsante «Verifica completa», D-43) fa anche una prova
//! pratica dell'orchestratore: un compito di sola lettura su un progetto di prova di Plutonio, con Claude Code;
//! il risultato non si applica mai. Avanza a passi (`setup_health_tick`), come «Prepara tutto».
use crate::prepare::Ops;
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_multipc::setup::{ClaudeState, SetupProbe};
use serde_json::{json, Value};
use std::path::PathBuf;

type Result<T> = std::result::Result<T, AppError>;

/// Nome del progetto di prova per la prova pratica dell'orchestratore.
pub const SAMPLE_PROJECT: &str = "Prova dell'orchestratore (Plutonio)";
/// Richiesta della prova pratica: sola lettura, nessun file cambiato.
pub const SAMPLE_REQUEST: &str = "Leggi il file LEGGIMI.md e dimmi in una frase che cosa dice. Non modificare nessun file.";
/// Una prova pratica riuscita vale per 7 giorni nei controlli rapidi.
const PRACTICAL_VALID_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Claude,
    Package,
    Plugins,
    Connectors,
    Brain,
    Orchestrator,
    PracticalPlan,
    PracticalWaitPlan,
    PracticalWaitRun,
    Done,
}

#[derive(Default)]
pub struct Check {
    phase: Phase,
    pub full: bool,
    started_at: String,
    areas: Vec<Value>,
    /// Inventario di Claude Code letto una volta (plugin e attivi).
    inventory: Option<Value>,
    connectors: Vec<Value>,
    claude_ok: bool,
    practical: Option<Value>,
    run_id: Option<String>,
    report: Option<Value>,
}

fn area(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "status": "unchecked", "summary": "", "levels": {"installed": null, "configured": null, "connected": null, "working": null}, "problems": [], "facts": []})
}

/// Un problema: che cosa non va, perché, se Plutonio lo sistema da solo, che cosa serve da te, dove approfondire.
fn problem(what: impl Into<String>, why: impl Into<String>, auto_fix: bool, needs_you: Option<&str>, section: &str) -> Value {
    json!({"what": what.into(), "why": why.into(), "auto_fix": auto_fix, "needs_you": needs_you, "section": section})
}

fn set(a: &mut Value, status: &str, summary: impl Into<String>) {
    a["status"] = json!(status);
    a["summary"] = json!(summary.into());
}

fn levels(a: &mut Value, installed: Option<bool>, configured: Option<bool>, connected: Option<bool>, working: Option<bool>) {
    a["levels"] = json!({"installed": installed, "configured": configured, "connected": connected, "working": working});
}

fn push(a: &mut Value, key: &str, v: Value) {
    a[key].as_array_mut().expect("elenco").push(v);
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

fn health_dir(store: &Store) -> PathBuf {
    store.data_dir().join("health")
}

fn read_json(path: &std::path::Path) -> Option<Value> {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok())
}

fn write_json(path: &std::path::Path, v: &Value) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| AppError::new(ErrorCode::StorageError, format!("Plutonio non riesce a salvare il controllo: {e}")))?;
    }
    std::fs::write(path, serde_json::to_vec_pretty(v).unwrap_or_default()).map_err(|e| AppError::new(ErrorCode::StorageError, format!("Plutonio non riesce a salvare il controllo: {e}")))
}

/// L'ultimo controllo salvato, se c'è.
pub fn last(store: &Store) -> Option<Value> {
    read_json(&health_dir(store).join("last.json"))
}

/// Parole della prova di recupero (1.8.3): fino a quattro parole diverse di almeno 5 caratteri, le più lunghe
/// prima (a parità, nell'ordine del testo). Pubblica per le prove.
pub fn probe_words(text: &str) -> Vec<String> {
    let mut seen: Vec<String> = vec![];
    for w in text.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 5) {
        let w = w.to_lowercase();
        if !seen.contains(&w) {
            seen.push(w);
        }
    }
    seen.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    seen.truncate(4);
    seen
}

/// Giorni tra due istanti ISO (UTC, «2026-12-08T12:00:00Z»); `None` se non si leggono.
fn days_between(a: &str, b: &str, store: &Store) -> Option<i64> {
    store.conn().query_row("SELECT CAST(julianday(?2) - julianday(?1) AS INTEGER)", [a, b], |r| r.get::<_, Option<i64>>(0)).ok().flatten()
}

impl Check {
    pub fn new(full: bool) -> Self {
        Check { full, ..Default::default() }
    }

    /// Il controllo rapido in corso diventa completo, se non è già arrivato alla fine.
    pub fn upgrade_to_full(&mut self) {
        if !self.done() {
            self.full = true;
        }
    }

    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    fn total_steps(&self) -> usize {
        if self.full { 7 } else { 6 }
    }

    fn step_index(&self) -> usize {
        match self.phase {
            Phase::Claude => 0,
            Phase::Package => 1,
            Phase::Plugins => 2,
            Phase::Connectors => 3,
            Phase::Brain => 4,
            Phase::Orchestrator => 5,
            Phase::PracticalPlan | Phase::PracticalWaitPlan | Phase::PracticalWaitRun => 6,
            Phase::Done => self.total_steps(),
        }
    }

    fn phase_text(&self) -> &'static str {
        match self.phase {
            Phase::Claude => "Controllo Claude Code…",
            Phase::Package => "Controllo il pacchetto standard…",
            Phase::Plugins => "Chiedo a Claude Code quali skill e plugin vede…",
            Phase::Connectors => "Provo a collegarmi ai connettori…",
            Phase::Brain => "Provo a recuperare una informazione dal Second Brain…",
            Phase::Orchestrator => "Controllo l'orchestratore…",
            Phase::PracticalPlan | Phase::PracticalWaitPlan | Phase::PracticalWaitRun => "Prova pratica: l'orchestratore fa svolgere un piccolo compito a Claude Code…",
            Phase::Done => "Controllo finito.",
        }
    }

    pub fn status(&self) -> Value {
        json!({"running": !self.done(), "full": self.full, "phase": self.phase_text(), "step": self.step_index(), "steps": self.total_steps(), "report": self.report})
    }

    /// Un passo del controllo. Ogni passo è breve, tranne la prova pratica, che aspetta il lavoro in sottofondo.
    pub fn tick(&mut self, ops: &mut dyn Ops, probe: Option<&dyn SetupProbe>) -> Result<Value> {
        if self.started_at.is_empty() {
            self.started_at = now_utc(ops.store().conn())?;
        }
        match self.phase {
            Phase::Claude => {
                let a = self.claude(probe);
                self.areas.push(a);
                self.phase = Phase::Package;
            }
            Phase::Package => {
                let a = self.package(ops);
                self.areas.push(a);
                self.phase = Phase::Plugins;
            }
            Phase::Plugins => {
                let a = self.plugins(ops);
                self.areas.push(a);
                self.phase = Phase::Connectors;
            }
            Phase::Connectors => {
                let a = self.connectors(ops);
                self.areas.push(a);
                self.phase = Phase::Brain;
            }
            Phase::Brain => {
                let a = self.brain(ops);
                self.areas.push(a);
                self.phase = Phase::Orchestrator;
            }
            Phase::Orchestrator => {
                if self.full && self.claude_ok {
                    self.phase = Phase::PracticalPlan;
                } else {
                    self.finish(ops)?;
                }
            }
            Phase::PracticalPlan => match self.practical_start(ops) {
                Ok(()) => self.phase = Phase::PracticalWaitPlan,
                Err(e) => {
                    self.practical = Some(json!({"ok": false, "at": now_utc(ops.store().conn())?, "why": e.message}));
                    self.finish(ops)?;
                }
            },
            Phase::PracticalWaitPlan | Phase::PracticalWaitRun => {
                if let Err(e) = self.practical_wait(ops) {
                    self.practical = Some(json!({"ok": false, "at": now_utc(ops.store().conn())?, "why": e.message}));
                }
                if self.practical.is_some() {
                    self.finish(ops)?;
                }
            }
            Phase::Done => {}
        }
        Ok(self.status())
    }

    // ------------------------------------------------------------------ Claude Code
    fn claude(&mut self, probe: Option<&dyn SetupProbe>) -> Value {
        let mut a = area("claude_code", "Claude Code");
        let Some(p) = probe else {
            set(&mut a, "unchecked", "Questa versione di Plutonio non può controllare Claude Code.");
            return a;
        };
        let f = p.claude();
        let v = f.version.clone().unwrap_or_else(|| "versione non nota".into());
        match f.state {
            ClaudeState::Ok => {
                self.claude_ok = true;
                levels(&mut a, Some(true), Some(true), Some(true), Some(true));
                set(&mut a, "working", format!("Claude Code è collegato correttamente (versione {v}, accesso con il tuo abbonamento)."));
            }
            ClaudeState::Missing => {
                levels(&mut a, Some(false), None, None, Some(false));
                set(&mut a, "broken", "Claude Code non è installato su questo computer.");
                push(&mut a, "problems", problem("Claude Code manca", "Plutonio non trova Claude Code su questo computer.", f.winget_available, if f.winget_available { None } else { Some("Installa Claude Code dal sito ufficiale; poi Plutonio ricontrolla da solo.") }, "setup"));
            }
            ClaudeState::NotLoggedIn => {
                levels(&mut a, Some(true), Some(false), Some(false), Some(false));
                set(&mut a, "warning", "Claude Code è installato, ma non hai fatto l'accesso.");
                push(&mut a, "problems", problem("Accesso a Claude Code non fatto", "Senza accesso Claude Code non può lavorare.", false, Some("Apri Claude Code e accedi con il tuo account Claude."), "setup"));
            }
            ClaudeState::OtherAuth => {
                levels(&mut a, Some(true), Some(false), Some(true), Some(false));
                set(&mut a, "warning", "Claude Code usa un accesso diverso dal tuo abbonamento.");
                push(&mut a, "problems", problem("Accesso di tipo diverso", "Plutonio usa Claude Code solo con l'abbonamento Claude, non con chiavi a consumo.", false, Some("In Claude Code esci e accedi di nuovo con il tuo account Claude."), "setup"));
            }
            ClaudeState::TooOld => {
                levels(&mut a, Some(true), Some(true), None, Some(false));
                set(&mut a, "warning", format!("Claude Code {v} è troppo vecchio."));
                push(&mut a, "problems", problem("Claude Code da aggiornare", "Questa versione è più vecchia di quella che Plutonio sa usare.", false, Some("Aggiorna Claude Code (per esempio con «claude update»)."), "setup"));
            }
            ClaudeState::DoctorFailed | ClaudeState::Error => {
                levels(&mut a, Some(true), None, Some(false), Some(false));
                set(&mut a, "broken", "Claude Code non risponde come dovrebbe.");
                push(&mut a, "problems", problem("Claude Code non risponde", f.detail.chars().take(200).collect::<String>(), false, Some("Chiudi e riapri Claude Code, poi avvia di nuovo la verifica."), "checks"));
            }
        }
        a
    }

    // ------------------------------------------------------------------ Pacchetto standard
    fn package(&mut self, ops: &mut dyn Ops) -> Value {
        let mut a = area("standard_package", "Pacchetto standard");
        let plan = match plutonio_multipc::align::seed_base(ops.store()).and_then(|_| plutonio_multipc::align::plan(ops.store())) {
            Ok(p) => p,
            Err(e) => {
                set(&mut a, "unchecked", format!("Plutonio non riesce a leggere l'elenco dei componenti standard: {}", e.message));
                return a;
            }
        };
        let items = plan["items"].as_array().cloned().unwrap_or_default();
        // Le voci dei moduli (1.6.1, D-63) non sono dello Standard: si accendono dalla scheda Moduli, non contano qui.
        // Anche quando sono già installate (spente per tutti e accese in un progetto, 1.6.3): il blocco `module`
        // nel piano non c'è per le voci installate, ma restano voci dei moduli.
        // 1.7.1: anche le voci Avanzate che nella base hanno già il loro modulo (per esempio Superpowers, modulo Sviluppo,
        // spento per scelta nella 1.5.0) non sono dello Standard.
        let module_entry = |i: &Value| i["level"] == "AVANZATO" && (i["rollout"].as_str().is_some_and(|r| !plutonio_core::consent::version_lt(r, "1.6.0")) || i["module"].as_str().is_some_and(|m| !m.is_empty()));
        let counted: Vec<&Value> = items.iter().filter(|i| !matches!(i["readiness"].as_str(), Some("escluso") | Some("solo_riferimento")) && i["gate"] != "module" && !module_entry(i)).collect();
        if counted.is_empty() {
            set(&mut a, "unchecked", "Non ci sono componenti standard previsti.");
            return a;
        }
        let ready = counted.iter().filter(|i| i["readiness"] == "pronto").count();
        let open: Vec<&&Value> = counted.iter().filter(|i| i["action"] != "none" && i["readiness"] != "pronto").collect();
        let stuck: Vec<&&Value> = counted.iter().filter(|i| i["action"] == "none" && i["readiness"] != "pronto").collect();
        // Un connettore aggiunto che aspetta l'accesso non si ripara da solo: l'accesso lo fai tu in Claude
        // (lo dice già l'area «Connettori», quindi qui non si ripete).
        let auto: Vec<&&&Value> = open.iter().filter(|i| !matches!(i["action"].as_str(), Some("connector_url") | Some("manual") | Some("configure_connector"))).collect();
        let yours: Vec<&&&Value> = open.iter().filter(|i| matches!(i["action"].as_str(), Some("connector_url") | Some("manual"))).collect();
        levels(&mut a, Some(ready > 0), Some(open.is_empty() && stuck.is_empty()), None, Some(ready == counted.len()));
        if ready == counted.len() {
            set(&mut a, "working", format!("Tutti i {} componenti standard sono installati, verificati e funzionanti.", counted.len()));
            return a;
        }
        let missing = counted.len() - ready;
        set(&mut a, if ready == 0 { "broken" } else { "warning" }, format!("{} su {} {} a posto; {} da completare.", ready, counted.len(), if ready == 1 { "è" } else { "sono" }, plural(missing, "componente", "componenti")));
        if !auto.is_empty() {
            let names: Vec<&str> = auto.iter().take(4).filter_map(|i| i["name"].as_str()).collect();
            push(&mut a, "problems", problem(
                format!("{} della configurazione standard da completare", plural(auto.len(), "componente", "componenti")),
                format!("Da prendere, verificare o installare: {}{}.", names.join(", "), if auto.len() > 4 { " e altri" } else { "" }),
                true, None, "setup",
            ));
        }
        for i in yours {
            push(&mut a, "problems", problem(format!("«{}» ha bisogno di te", i["name"].as_str().unwrap_or("?")), i["reason"].as_str().unwrap_or(""), false, Some(if i["action"] == "connector_url" { "Scrivi l'indirizzo del tuo servizio in Quick Setup, sezione Connettori." } else { "Controlla questa voce in Quick Setup." }), "setup"));
        }
        if !stuck.is_empty() {
            let names: Vec<&str> = stuck.iter().take(4).filter_map(|i| i["name"].as_str()).collect();
            push(&mut a, "problems", problem(
                format!("{} non si possono installare in automatico", plural(stuck.len(), "componente", "componenti")),
                format!("{}: bloccati dai controlli di sicurezza o senza un canale ufficiale. Puoi lasciarli fuori dalla configurazione standard.", names.join(", ")),
                false, Some("Guarda il motivo in Quick Setup e, se vuoi, scegli «Non installarlo»."), "setup",
            ));
        }
        a
    }

    // ------------------------------------------------------------------ Skill e plugin
    fn plugins(&mut self, ops: &mut dyn Ops) -> Value {
        let mut a = area("skills_plugins", "Skill e plugin");
        // Un solo giro: Claude Code letto una volta per tutte le voci (prima 11 secondi a voce su Windows).
        let list = match ops.call("install_list", json!({"check": true})) {
            Ok(l) => l,
            Err(e) => {
                set(&mut a, "unchecked", format!("Plutonio non riesce a leggere che cosa è installato: {}", e.message));
                return a;
            }
        };
        self.inventory = Some(list["inventory"].clone());
        let mut installed = list["installed"].as_array().cloned().unwrap_or_default();
        let inv_ok = list["inventory"]["status"] == "ok";
        let seen: Vec<(String, bool)> = list["inventory"]["data"]["plugins"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| (p["id"].as_str().unwrap_or("").split('@').next().unwrap_or("").to_string(), p["enabled"].as_bool().unwrap_or(false)))
            .collect();
        if installed.is_empty() {
            levels(&mut a, Some(false), None, None, None);
            set(&mut a, "warning", "Nessuna skill o plugin installato da Plutonio in Claude Code.");
            push(&mut a, "problems", problem("Niente di installato", "La configurazione standard non è ancora stata fatta.", true, None, "setup"));
            return a;
        }
        // 1.7.1: i plugin dei moduli accesi solo nei progetti (HyperFrames, FFmpeg Skill, security-guidance…) sono spenti
        // per tutti apposta: né «spenti» né «file cambiati» sono problemi per loro.
        let per_project = crate::bulk::module_plugins();
        let mut files_bad = vec![];
        let mut not_seen = vec![];
        let mut disabled = vec![];
        let mut gone = vec![];
        for it in &installed {
            let name = it["plugin_name"].as_str().unwrap_or("?").to_string();
            let health = if it["check"].is_object() {
                if it["check"]["status"] == "error" { Err(it["check"]["code"].clone()) } else { Ok(it["check"].clone()) }
            } else {
                ops.call("install_check", json!({"installation_id": it["installation_id"]})).map_err(|e| json!(e.code))
            };
            // Tolta (o cambiata) mentre il controllo era in corso: non è più una voce attiva, non si conta.
            if let Err(code) = &health {
                if code == "conflict" || code == "not_found" {
                    gone.push(it["installation_id"].clone());
                    continue;
                }
            }
            if per_project.contains(&name) {
                if inv_ok && !seen.iter().any(|(n, _)| *n == name) {
                    not_seen.push(name.clone());
                }
                continue;
            }
            let ok = health.as_ref().map(|h| h["installation"]["health"]["status"] == "ok" || h["health"]["status"] == "ok" || h["status"] == "ok").unwrap_or(false);
            if !ok {
                files_bad.push(name.clone());
            }
            if inv_ok {
                match seen.iter().find(|(n, _)| *n == name) {
                    None => not_seen.push(name.clone()),
                    Some((_, false)) if it["state"] == "installed" => disabled.push(name.clone()),
                    _ => {}
                }
            }
        }
        installed.retain(|it| !gone.contains(&it["installation_id"]));
        let n = installed.len();
        // 1.7.4: plugin che Plutonio genera da sé (hook, moduli; il ponte lo controlla l'orchestratore), installati in Claude Code ma senza la loro
        // cartella nell'elenco «plutonio-local»: Claude Code dà «failed to load» (Pulizia del 13 dicembre).
        let mk = plutonio_installer::marketplace_dir(ops.store()).join("plugins");
        let mut own_missing: Vec<String> = seen.iter().map(|(n, _)| n.clone()).filter(|n| crate::cleanup::generated_by_plutonio(n) && n != crate::bridge::PLUGIN).filter(|n| !mk.join(n).join(".claude-plugin/plugin.json").is_file()).collect();
        own_missing.sort();
        own_missing.dedup();
        if !own_missing.is_empty() {
            push(&mut a, "problems", problem(
                format!("Non si caricano in Claude Code: {}", own_missing.join(", ")),
                "Sono plugin di Plutonio installati in Claude Code, ma la loro cartella manca dall'elenco di Plutonio: Claude Code dà «failed to load». «Ripara» li rimette.",
                true, None, "setup",
            ));
        }
        // 1.8.2: copie dei moduli installate in un progetto rimaste a una versione vecchia (Claude Code aggiorna solo
        // quella per tutti). «Ripara» le porta alla versione dell'elenco di Plutonio.
        let mut stale_local: Vec<String> = vec![];
        if inv_ok {
            for p in list["inventory"]["data"]["plugins"].as_array().into_iter().flatten() {
                let Some((name, mkt)) = p["id"].as_str().and_then(|i| i.split_once('@')) else { continue };
                if mkt != "plutonio-local" || !name.starts_with("plutonio-mod-") || p["scope"] != "local" {
                    continue;
                }
                let want = std::fs::read_to_string(mk.join(name).join(".claude-plugin/plugin.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|m| m["version"].as_str().map(str::to_string));
                if want.is_some_and(|w| p["version"].as_str() != Some(w.as_str())) {
                    stale_local.push(name.trim_start_matches("plutonio-mod-").to_string());
                }
            }
        }
        stale_local.sort();
        stale_local.dedup();
        if !stale_local.is_empty() {
            push(&mut a, "problems", problem(
                format!("Moduli vecchi nei progetti: {}", stale_local.join(", ")),
                "Nei progetti dove li hai accesi è rimasta la versione di prima: Claude Code aggiorna solo quella per tutti. «Ripara» le aggiorna e le lascia accese dove lo erano.",
                true, None, "modules",
            ));
        }
        let connected = if inv_ok { Some(not_seen.is_empty() && disabled.is_empty() && own_missing.is_empty()) } else { None };
        levels(&mut a, Some(true), Some(files_bad.is_empty()), connected, Some(files_bad.is_empty() && connected == Some(true)));
        push(&mut a, "facts", json!(format!("{} installati da Plutonio", plural(n, "plugin", "plugin"))));
        if !files_bad.is_empty() {
            push(&mut a, "problems", problem(format!("File cambiati in {}", files_bad.join(", ")), "I file installati non sono più quelli controllati da Plutonio.", false, Some("Apri «Installati» e reinstalla la voce, oppure riportala alla versione precedente."), "installed"));
        }
        if !not_seen.is_empty() {
            push(&mut a, "problems", problem(format!("Claude Code non vede {}", not_seen.join(", ")), "Plutonio li ha installati, ma Claude Code non li elenca: non sono utilizzabili.", false, Some("Se li hai tolti tu, apri la Pulizia: Plutonio li segna come tolti. «Ripara» non reinstalla plugin (D-55)."), "installed"));
        }
        if !disabled.is_empty() {
            push(&mut a, "problems", problem(format!("Disattivati in Claude Code: {}", disabled.join(", ")), "Sono installati ma spenti, quindi Claude Code non li usa.", false, Some("Riattivali in «Installati» se ti servono."), "installed"));
        }
        if !inv_ok {
            set(&mut a, "unchecked", format!("{} installati; non è stato possibile chiedere a Claude Code se li vede.", plural(n, "plugin", "plugin")));
        } else if !own_missing.is_empty() {
            set(&mut a, "broken", format!("{} di Plutonio non si {} in Claude Code.", plural(own_missing.len(), "plugin", "plugin"), if own_missing.len() == 1 { "carica" } else { "caricano" }));
        } else if files_bad.is_empty() && not_seen.is_empty() && disabled.is_empty() {
            set(&mut a, "working", format!("Tutte le skill e i plugin installati ({n}) sono intatti e Claude Code li vede attivi."));
        } else if !not_seen.is_empty() || files_bad.len() == n {
            set(&mut a, "broken", format!("{} con problemi su {n}.", plural(files_bad.len() + not_seen.len() + disabled.len(), "voce", "voci")));
        } else {
            set(&mut a, "warning", format!("{} con problemi su {n}.", plural(files_bad.len() + not_seen.len() + disabled.len(), "voce", "voci")));
        }
        a
    }

    // ------------------------------------------------------------------ Connettori
    fn connectors(&mut self, ops: &mut dyn Ops) -> Value {
        let mut a = area("connectors", "Connettori");
        let list = ops.call("install_connector_list", json!({})).ok();
        let items: Vec<Value> = list.as_ref().and_then(|l| l["connectors"].as_array().cloned()).unwrap_or_default().into_iter().filter(|c| c["state"] != "removed").collect();
        if items.is_empty() {
            levels(&mut a, Some(false), None, None, None);
            set(&mut a, "unchecked", "Nessun connettore aggiunto da Plutonio a Claude Code.");
            return a;
        }
        let (mut ok, mut auth, mut failed, mut missing, mut unknown) = (vec![], vec![], vec![], vec![], vec![]);
        let mut explained: Vec<String> = vec![];
        for c in &items {
            let name = c["name"].as_str().unwrap_or("?").to_string();
            let mut why: Option<(String, bool)> = None;
            let status = match ops.call("install_connector_check", json!({"name": name})) {
                Ok(r) if r["exists"] == false => "missing".to_string(),
                Ok(r) => {
                    if let Some(reason) = r["reason"].as_str() {
                        why = Some((reason.to_string(), r["stale"] == true));
                    }
                    r["status"].as_str().unwrap_or("unknown").to_string()
                }
                Err(_) => "unknown".to_string(),
            };
            self.connectors.push(json!({"name": name, "status": status, "reason": why.as_ref().map(|w| w.0.clone())}));
            if let Some((reason, stale)) = why.filter(|_| status == "failed") {
                // Il motivo vero, non «collegato» (blueprint 1.1.0 §6.4 punto 5, ER-04).
                push(&mut a, "problems", problem(format!("«{name}» da riparare"), reason, stale, if stale { None } else { Some("Apri Plutonio, poi premi «Ripara»; se resta, guarda il Registro attività.") }, "installed"));
                explained.push(name.clone());
                failed.push(name);
                continue;
            }
            match status.as_str() {
                "connected" => ok.push(name),
                "needs_auth" => auth.push(name),
                "missing" => missing.push(name),
                "failed" => failed.push(name),
                _ => unknown.push(name),
            }
        }
        let n = items.len();
        levels(&mut a, Some(failed.len() + missing.len() < n), Some(auth.is_empty()), Some(failed.is_empty() && missing.is_empty() && unknown.is_empty()), Some(ok.len() == n));
        for name in &auth {
            push(&mut a, "problems", problem(format!("«{name}» aspetta il tuo accesso"), "Il connettore è aggiunto, ma serve l'accesso al tuo account del servizio.", false, Some("In Claude Code scrivi /mcp, scegli il connettore e accedi."), "installed"));
        }
        for name in &missing {
            push(&mut a, "problems", problem(format!("«{name}» non c'è più in Claude Code"), "Il connettore previsto è stato tolto: «Ripara» lo aggiunge di nuovo.", true, None, "installed"));
        }
        for name in failed.iter().filter(|n| !explained.contains(n)) {
            push(&mut a, "problems", problem(format!("«{name}» non si collega"), "Claude Code non riesce a raggiungere il servizio.", false, Some("In Claude Code scrivi /mcp, scegli il connettore e guarda l'errore; spesso basta rifare l'accesso."), "installed"));
        }
        for name in &unknown {
            push(&mut a, "problems", problem(format!("«{name}» non è verificabile"), "Claude Code non dice se il collegamento funziona (per esempio fuori da una cartella fidata).", false, Some("In Claude Code scrivi /mcp per vedere lo stato."), "installed"));
        }
        if ok.len() == n {
            set(&mut a, "working", format!("Tutti i connettori ({n}) sono collegati e rispondono."));
        } else if !failed.is_empty() || !missing.is_empty() {
            set(&mut a, "broken", format!("{} non funziona su {n}.", plural(failed.len() + missing.len(), "connettore", "connettori")));
        } else if !auth.is_empty() {
            set(&mut a, "warning", format!("{} {} una configurazione.", plural(auth.len(), "connettore", "connettori"), if auth.len() == 1 { "richiede" } else { "richiedono" }));
        } else {
            set(&mut a, "unchecked", format!("{} su {n} da controllare in Claude Code.", plural(unknown.len(), "connettore", "connettori")));
        }
        a
    }

    // ------------------------------------------------------------------ Second Brain
    fn brain(&mut self, ops: &mut dyn Ops) -> Value {
        let mut a = area("second_brain", "Second Brain");
        let st = match ops.call("brain_status", json!({})) {
            Ok(s) => s,
            Err(e) => {
                levels(&mut a, Some(true), None, None, Some(false));
                set(&mut a, "broken", "Il Second Brain non risponde.");
                push(&mut a, "problems", problem("Database del Second Brain non leggibile", e.message, false, Some("Ripristina una copia di sicurezza da «Impostazioni e dati»."), "settings"));
                return a;
            }
        };
        let semantic = st["semantic_active"] == true;
        let brain_conn = self.connectors.iter().find(|c| c["name"] == "plutonio-brain").map(|c| c["status"] == "connected");
        // Prova di recupero: l'ultimo pezzo salvato deve tornare cercando alcune sue parole.
        // 1.8.3: solo pezzi che la ricerca può davvero restituire (ultima versione, voce non archiviata), e le parole
        // più distintive (le più lunghe) invece delle prime quattro: con tante voci quasi uguali («Approvato — update
        // di plutonio») le prime parole davano decine di risultati alla pari e la voce cercata usciva dai primi 10.
        let sample: Option<(String, String, String, String)> = ops
            .store()
            .conn()
            .query_row(
                "SELECT c.project_id, v.item_id, c.text, c.id FROM chunk c JOIN knowledge_version v ON v.id = c.version_id
                 JOIN knowledge_item ki ON ki.id = v.item_id JOIN project p ON p.id = c.project_id
                 WHERE p.archived_at IS NULL AND ki.state <> 'archived' AND ki.project_id = c.project_id
                   AND v.version = (SELECT max(v2.version) FROM knowledge_version v2 WHERE v2.item_id = ki.id)
                 ORDER BY c.rowid DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .ok();
        let retrieval = sample.map(|(pid, item, text, chunk)| {
            let words = probe_words(&text);
            if words.is_empty() {
                return None;
            }
            let r = ops.call("brain_search", json!({"project_id": pid, "query": words.join(" "), "limit": 10})).ok()?;
            let hits = r["hits"].as_array().or_else(|| r["results"].as_array()).cloned().unwrap_or_default();
            // Vale anche un doppione esatto: un'altra voce con lo stesso testo prova che l'indice risponde.
            let head: String = text.chars().take(300).collect();
            Some(hits.iter().any(|h| h["item_id"] == item.as_str() || h["chunk_id"] == chunk.as_str() || h["snippet"].as_str().is_some_and(|s| s.trim_end_matches('…') == head)))
        });
        let model_ok = semantic || st["model"]["state"] == "ready";
        levels(&mut a, Some(true), Some(model_ok), brain_conn, retrieval.flatten());
        if !model_ok {
            let can = st["can_download"] == true;
            let mut p = problem(
                "Ricerca per significato spenta",
                format!("{}{}", st["semantic_problem"].as_str().unwrap_or("Il modello locale non è ancora pronto."), if can { " «Ripara» scarica il modello locale (circa 490 MB, una volta sola)." } else { "" }),
                can,
                if can { None } else { Some("Apri «Second Brain» e guarda che cosa manca per la ricerca per significato.") },
                "brain",
            );
            if can {
                p["fix"] = json!("brain_model");
            }
            push(&mut a, "problems", p);
        }
        if brain_conn == Some(false) {
            push(&mut a, "problems", problem("Claude Code non raggiunge il Second Brain", "Il connettore «plutonio-brain» non risulta collegato.", false, Some("In Claude Code scrivi /mcp e controlla «plutonio-brain»."), "installed"));
        }
        match retrieval {
            Some(Some(true)) if model_ok => set(&mut a, "working", "Il Second Brain è operativo e riesce a recuperare le informazioni."),
            Some(Some(true)) => set(&mut a, "warning", "Il Second Brain recupera le informazioni, ma solo cercando le parole esatte."),
            Some(Some(false)) => {
                set(&mut a, "broken", "Il Second Brain non ritrova un'informazione che contiene.");
                push(&mut a, "problems", problem("Recupero non riuscito", "Una voce salvata non torna nella ricerca: l'indice potrebbe essere da ricostruire.", true, None, "brain"));
            }
            _ => set(&mut a, if model_ok { "unchecked" } else { "warning" }, "Il Second Brain è pronto, ma è ancora vuoto: la prova di recupero si farà quando conterrà qualcosa."),
        }
        a
    }

    // ------------------------------------------------------------------ Orchestratore
    fn orchestrator_area(&self, ops: &mut dyn Ops) -> Value {
        let mut a = area("orchestrator", "Orchestratore");
        let available = ops.call("task_runtime", json!({})).map(|r| r["available"] == true).unwrap_or(false);
        let plugin = self.inventory.as_ref().filter(|i| i["status"] == "ok").map(|i| {
            i["data"]["plugins"].as_array().into_iter().flatten().any(|p| p["id"].as_str().unwrap_or("").split('@').next() == Some(crate::bridge::PLUGIN) && p["enabled"] == true)
        });
        let last_ok: Option<String> = ops.store().conn().query_row("SELECT max(finished_at) FROM task_run WHERE state = 'succeeded'", [], |r| r.get(0)).ok().flatten();
        let now = now_utc(ops.store().conn()).unwrap_or_default();
        // La prova pratica di oggi, o l'ultima salvata se è recente.
        let practical = self.practical.clone().or_else(|| {
            let p = read_json(&health_dir(ops.store()).join("practical.json"))?;
            let at = p["at"].as_str()?.to_string();
            (days_between(&at, &now, ops.store())? < PRACTICAL_VALID_DAYS).then_some(p)
        });
        let practical_ok = practical.as_ref().map(|p| p["ok"] == true);
        levels(&mut a, Some(available), plugin, plugin, practical_ok);
        if let Some(p) = &practical {
            push(&mut a, "facts", json!(format!("Prova nell'app del {}: {}", p["at"].as_str().unwrap_or("?"), if p["ok"] == true { "riuscita" } else { "non riuscita" })));
        }
        if let Some(t) = &last_ok {
            push(&mut a, "facts", json!(format!("Ultimo compito riuscito: {t}")));
        }
        if !available {
            set(&mut a, "broken", "L'orchestratore non può lavorare: manca Claude Code.");
            push(&mut a, "problems", problem("Orchestratore fermo", "L'orchestratore fa svolgere i compiti a Claude Code, che ora non è disponibile.", false, Some("Sistema prima Claude Code."), "checks"));
            return a;
        }
        // Regola sempre attiva (D-51): senza, Claude Code apre l'orchestratore solo se la richiesta lo richiama.
        let rule = crate::bridge::claude_config_dir(ops).map(|d| crate::bridge::rule_state(&d, crate::bridge::brain_connected(ops.store())));
        match rule {
            Some("ok") => push(&mut a, "facts", json!("Regola «Lavorare con Plutonio» attiva in Claude Code")),
            Some("foreign") => push(&mut a, "problems", problem(
                "Regola di Plutonio non scritta",
                format!("In Claude Code c'è già un file {} che non è di Plutonio, quindi Plutonio non lo tocca.", crate::bridge::RULE_FILE),
                false, Some("Rinomina quel file, poi premi «Ripara»."), "setup",
            )),
            Some(_) => push(&mut a, "problems", problem(
                "Claude Code non usa Plutonio da solo",
                "Manca (o è vecchia) la regola che fa aprire a Claude Code l'orchestratore in ogni sessione: «Ripara» la scrive.",
                true, None, "setup",
            )),
            None => {}
        }
        let rule_ok = rule.is_none_or(|r| r == "ok");
        if plugin == Some(false) {
            push(&mut a, "problems", problem("Plugin «plutonio» non attivo in Claude Code", "Senza questo plugin, in Claude Code l'orchestratore non è disponibile: «Ripara» lo prepara e lo installa.", true, None, "setup"));
        }
        // Prova «in Claude Code» (blueprint 1.4.0 §5): senza avviare Claude, si guarda che il plugin installato sia
        // quello nuovo (1.4.N) e completo. La prova «nell'app» è la prova pratica qui sopra.
        let installed_version = self.inventory.as_ref().filter(|i| i["status"] == "ok").and_then(|i| {
            i["data"]["plugins"].as_array().into_iter().flatten().find(|p| p["id"].as_str().unwrap_or("").split('@').next() == Some(crate::bridge::PLUGIN)).and_then(|p| p["version"].as_str().map(str::to_string))
        });
        let cc = crate::bridge::claude_code_check(ops.store(), installed_version.as_deref());
        match &cc {
            Ok(fact) => push(&mut a, "facts", json!(fact)),
            Err(why) if plugin == Some(true) => push(&mut a, "problems", problem("Orchestratore in Claude Code da aggiornare", why.clone(), true, None, "setup")),
            Err(_) => {}
        }
        let missing = crate::bridge::missing_skills(ops.store());
        if !missing.is_empty() {
            push(&mut a, "problems", problem(
                "Ad alcuni agenti manca una skill",
                format!("Su questo computer mancano: {}. Gli agenti lavorano lo stesso, ma senza quel testo.", missing.join(", ")),
                false, Some("Se la skill arriva da claude.ai e l'hai spenta, riaccendila; se è della base, «Ripara» la installa quando è pronta."), "setup",
            ));
        }
        match practical_ok {
            Some(true) if plugin != Some(false) && rule_ok && cc.is_ok() => set(&mut a, "working", "L'orchestratore funziona correttamente: la prova nell'app e il controllo in Claude Code sono riusciti."),
            Some(true) if plugin != Some(false) && rule_ok => set(&mut a, "warning", "L'orchestratore funziona nell'app, ma in Claude Code c'è ancora quello vecchio: «Ripara» lo aggiorna."),
            Some(true) if plugin != Some(false) => set(&mut a, "warning", "L'orchestratore funziona, ma Claude Code non lo usa da solo: manca la regola «Lavorare con Plutonio»."),
            Some(true) => set(&mut a, "warning", "L'orchestratore funziona in Plutonio, ma in Claude Code manca il suo plugin."),
            Some(false) => {
                set(&mut a, "broken", "L'orchestratore non è riuscito a svolgere il compito di prova.");
                let why = practical.as_ref().and_then(|p| p["why"].as_str()).unwrap_or("").to_string();
                push(&mut a, "problems", problem("Prova pratica non riuscita", why, false, Some("Riprova con «Verifica completa»; se si ripete, guarda il Registro attività."), "settings"));
            }
            None if plugin == Some(false) => set(&mut a, "warning", "L'orchestratore è pronto in Plutonio, ma in Claude Code manca il suo plugin."),
            None => set(&mut a, "unchecked", "L'orchestratore è pronto; la prova pratica si fa con «Verifica completa»."),
        }
        // `routing.json` (blueprint 1.2.0 §5): dopo un aggiornamento di Plutonio la tabella va rifatta con la base
        // nuova. Lo fa «Ripara», nei soli dati di Plutonio.
        match crate::routing::state(ops.store()) {
            "ok" => push(&mut a, "facts", json!("Tabella «quando usare cosa» (routing.json) aggiornata")),
            st => push(&mut a, "problems", problem(
                "Tabella «quando usare cosa» da aggiornare",
                if st == "missing" { "Manca la tabella che dice quale skill usare in ogni situazione: «Ripara» la crea nei dati di Plutonio. Claude Code non cambia." }
                else { "La tabella che dice quale skill usare in ogni situazione viene da una versione precedente di Plutonio: «Ripara» la rifà nei dati di Plutonio. Claude Code non cambia." },
                true, None, "setup",
            )),
        }
        a
    }

    // ------------------------------------------------------------------ Prova pratica (D-43)
    fn sample_project(ops: &mut dyn Ops) -> Result<String> {
        let dir = health_dir(ops.store()).join("orchestrator-sample");
        std::fs::create_dir_all(&dir).map_err(|e| AppError::new(ErrorCode::StorageError, e.to_string()))?;
        let readme = dir.join("LEGGIMI.md");
        if !readme.is_file() {
            std::fs::write(&readme, "# Prova di Plutonio\n\nQuesta cartella serve solo a provare che l'orchestratore funziona.\n").map_err(|e| AppError::new(ErrorCode::StorageError, e.to_string()))?;
        }
        let existing: Option<String> = ops.store().conn().query_row("SELECT id FROM project WHERE name = ?1 AND archived_at IS NULL", [SAMPLE_PROJECT], |r| r.get(0)).ok();
        let id = match existing {
            Some(id) => id,
            None => {
                let p = ops.call("project_create", json!({"name": SAMPLE_PROJECT, "root_path": dir.display().to_string()}))?;
                p["id"].as_str().unwrap_or_default().to_string()
            }
        };
        ops.call("task_consent_set", json!({"project_id": id, "granted": true, "excluded": []}))?;
        Ok(id)
    }

    fn practical_start(&mut self, ops: &mut dyn Ops) -> Result<()> {
        let pid = Self::sample_project(ops)?;
        ops.call("task_plan", json!({"project_id": pid, "request": SAMPLE_REQUEST, "answers": []}))?;
        Ok(())
    }

    fn practical_wait(&mut self, ops: &mut dyn Ops) -> Result<()> {
        let j = ops.call("task_job", json!({}))?;
        if j["running"] == true {
            return Ok(());
        }
        let now = now_utc(ops.store().conn())?;
        if let Some(e) = j["error"].as_object() {
            self.practical = Some(json!({"ok": false, "at": now, "why": e.get("message").cloned().unwrap_or_default()}));
            return Ok(());
        }
        match self.phase {
            Phase::PracticalWaitPlan => {
                let p = &j["result"];
                if p["kind"] != "plan" {
                    self.practical = Some(json!({"ok": false, "at": now, "why": "L'orchestratore ha fatto una domanda invece di preparare il piano del compito di prova."}));
                    return Ok(());
                }
                let run = p["run_id"].as_str().unwrap_or_default().to_string();
                ops.call("task_approve", json!({"run_id": run, "plan_hash": p["plan"]["plan_hash"], "explicit": true}))?;
                ops.call("task_start", json!({"run_id": run}))?;
                self.run_id = Some(run);
                self.phase = Phase::PracticalWaitRun;
            }
            _ => {
                let run = self.run_id.clone().unwrap_or_default();
                let r = ops.call("task_get", json!({"run_id": run}))?;
                let ok = r["state"] == "succeeded";
                // Il compito è di sola lettura: se avesse cambiato qualcosa nella copia, lo si scarta, mai «Applica».
                if r["changes_state"] != "none" {
                    let _ = ops.call("task_discard", json!({"run_id": run}));
                }
                self.practical = Some(json!({"ok": ok, "at": now, "run_id": run, "why": if ok { Value::Null } else { r["error"]["message"].clone() }}));
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------ Riepilogo
    fn finish(&mut self, ops: &mut dyn Ops) -> Result<()> {
        let o = self.orchestrator_area(ops);
        self.areas.push(o);
        if let Some(p) = &self.practical {
            write_json(&health_dir(ops.store()).join("practical.json"), p)?;
        }
        // Ordine della dashboard: pacchetto, Claude Code, orchestratore, Second Brain, connettori, skill e plugin.
        let order = ["standard_package", "claude_code", "orchestrator", "second_brain", "connectors", "skills_plugins"];
        let mut areas = std::mem::take(&mut self.areas);
        areas.sort_by_key(|a| order.iter().position(|o| a["id"] == *o).unwrap_or(99));
        let problems: usize = areas.iter().map(|a| a["problems"].as_array().map_or(0, Vec::len)).sum();
        let yours: usize = areas.iter().flat_map(|a| a["problems"].as_array().cloned().unwrap_or_default()).filter(|p| p["auto_fix"] != true).count();
        let fixable = problems - yours;
        let count = |s: &str| areas.iter().filter(|a| a["status"] == s).count();
        let (status, mut summary) = if count("working") == areas.len() {
            ("working", "PLUTONIO è operativo. Tutti i componenti standard sono installati e funzionano correttamente.".to_string())
        } else if areas.iter().any(|a| a["id"] == "claude_code" && a["status"] == "broken") {
            ("broken", "PLUTONIO non è operativo: Claude Code non funziona.".to_string())
        } else if problems > 0 {
            ("warning", format!("PLUTONIO è parzialmente operativo. {} per completare la configurazione.", if problems == 1 { "È necessario 1 intervento".to_string() } else { format!("Sono necessari {problems} interventi") }))
        } else {
            ("unchecked", "PLUTONIO funziona per quanto si è potuto controllare.".to_string())
        };
        if count("unchecked") > 0 && status != "working" {
            summary.push_str(&format!(" {} ancora da verificare.", plural(count("unchecked"), "parte è", "parti sono")));
        }
        let checked_at = now_utc(ops.store().conn())?;
        // Contatore dello spazio (blueprint 1.3.0 §3): sola lettura, a parte dalle aree, così non cambia il riepilogo.
        let plugins: Vec<Value> = self.inventory.as_ref().filter(|i| i["status"] == "ok").and_then(|i| i["data"]["plugins"].as_array().cloned()).unwrap_or_default();
        let config = crate::bridge::claude_config_dir(ops);
        let space = if plugins.is_empty() && config.is_none() {
            Value::Null
        } else {
            let src = crate::space::sources(&plugins, config.as_deref());
            let mut s = crate::space::count(&src, crate::space::always_loaded(config.as_deref()), plutonio_core::settings::space_reference(ops.store().conn()));
            s["modules"] = crate::space::modules();
            s["proposals"] = crate::space::proposals(&s, &crate::space::base_levels(), crate::space::usage(config.as_deref(), 30).as_ref());
            s
        };
        // Scheda «Hook» (blueprint 1.5.0 §5): sola lettura, a parte dalle aree.
        let hooks = crate::hooks::panel(&plugins, config.as_deref(), ops.store().data_dir());
        let report = json!({
            "space": space, "hooks": hooks, "version": env!("CARGO_PKG_VERSION"),
            "status": status, "summary": summary, "checked_at": checked_at, "started_at": self.started_at, "full": self.full,
            "problems": problems, "auto_fixable": fixable, "needs_you": yours, "areas": areas,
        });
        write_json(&health_dir(ops.store()).join("last.json"), &report)?;
        let masker = ops.store().masker().clone();
        audit_log::append(
            ops.store().conn(),
            &masker,
            NewEvent {
                actor: Actor::User,
                action: "health.check",
                subject_type: Some("ecosystem"),
                subject_id: Some("health"),
                outcome: if status == "working" { Outcome::Ok } else { Outcome::Failed },
                details: json!({"full": self.full, "status": status, "problems": problems, "areas": report["areas"].as_array().unwrap().iter().map(|a| json!({"id": a["id"], "status": a["status"]})).collect::<Vec<_>>()}),
            },
        )?;
        self.report = Some(report);
        self.phase = Phase::Done;
        Ok(())
    }
}
