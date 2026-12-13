//! T-46 (piano R.UI §4-bis, D-42, D-43): stato reale dell'ecosistema. Le risposte di Claude Code e
//! dell'installatore sono finte (scelte dalla prova), il database e il Second Brain sono veri.
//! Si controlla che i quattro stati escano giusti e che i file presenti da soli non bastino.
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_ecosystem::health::Check;
use plutonio_ecosystem::prepare::Ops;
use plutonio_multipc::setup::{BrainFacts, ClaudeFacts, ClaudeState, ComputerFacts, OrchestratorFacts, SetupProbe};
use serde_json::{json, Value};
use std::collections::HashMap;

struct Probe(ClaudeState);
impl SetupProbe for Probe {
    fn computer(&self) -> ComputerFacts {
        ComputerFacts::default()
    }
    fn claude(&self) -> ClaudeFacts {
        ClaudeFacts { state: self.0.clone(), version: Some("2.1.337".into()), detail: "prova".into(), winget_available: true }
    }
    fn brain(&self, _: &Store) -> BrainFacts {
        BrainFacts::default()
    }
    fn orchestrator(&self, _: &Store) -> OrchestratorFacts {
        OrchestratorFacts::default()
    }
    fn claude_plugins(&self) -> Option<Vec<String>> {
        None
    }
}

/// Comandi finti: per ogni comando una risposta fissa; `brain_search` e `brain_status` passano al vero Second Brain.
struct Fake {
    app: App,
    replies: HashMap<String, Value>,
    calls: Vec<String>,
}

impl Ops for Fake {
    fn call(&mut self, command: &str, args: Value) -> Result<Value, AppError> {
        self.calls.push(command.to_string());
        if command == "install_connector_check" {
            let name = args["name"].as_str().unwrap_or("");
            return self.replies.get(&format!("check:{name}")).cloned().ok_or_else(|| AppError::new(ErrorCode::NotFound, "nessuno"));
        }
        if command == "brain_search" {
            let pid = args["project_id"].as_str().unwrap();
            let hits = plutonio_brain::search::search_words(self.app.store().conn(), pid, args["query"].as_str().unwrap(), 10).unwrap();
            return Ok(json!({"hits": hits}));
        }
        if command == "project_create" {
            return self.app.handle(&json!({"command": command, "args": args}));
        }
        if command == "task_consent_set" {
            return Ok(json!({"granted": true}));
        }
        self.replies.get(command).cloned().ok_or_else(|| AppError::new(ErrorCode::NotFound, format!("{command} non previsto")))
    }
    fn store(&self) -> &Store {
        self.app.store()
    }
    fn store_mut(&mut self) -> &mut Store {
        self.app.store_mut()
    }
}

fn plugins_inventory(list: &[(&str, bool)]) -> Value {
    json!({"status": "ok", "data": {"plugins": list.iter().map(|(id, en)| json!({"id": format!("{id}@plutonio-local"), "enabled": en})).collect::<Vec<_>>()}})
}

fn run(fake: &mut Fake, probe: &dyn SetupProbe, full: bool) -> Value {
    let mut c = Check::new(full);
    for _ in 0..200 {
        let s = c.tick(fake, Some(probe)).unwrap();
        if s["running"] == false {
            return s["report"].clone();
        }
    }
    panic!("il controllo non finisce");
}

fn row<'a>(r: &'a Value, id: &str) -> &'a Value {
    r["areas"].as_array().unwrap().iter().find(|a| a["id"] == id).unwrap()
}

fn fake(dir: &std::path::Path) -> Fake {
    let app = App::open(dir).unwrap();
    let mut replies = HashMap::new();
    replies.insert("brain_status".into(), json!({"semantic_active": true, "model": {"state": "ready"}}));
    replies.insert("task_runtime".into(), json!({"available": true}));
    replies.insert("install_connector_list".into(), json!({"connectors": []}));
    replies.insert("install_list".into(), json!({"installed": [], "inventory": plugins_inventory(&[])}));
    Fake { app, replies, calls: vec![] }
}

/// 1.8.3: con tante voci quasi uguali (le decisioni «Approvato — update di plutonio») la prova di recupero non deve
/// dare «Recupero non riuscito» quando l'indice funziona (caso visto su NZXT il 2026-12-13: 17 voci alla pari).
#[test]
fn recupero_con_voci_quasi_uguali_1_8_3() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    let p = f.app.handle(&json!({"command": "project_create", "args": {"name": "Lavoro"}})).unwrap();
    let pid = p["id"].as_str().unwrap().to_string();
    for i in 0..20 {
        let text = format!("# Decisione: Approvato — update di plutonio\n\nDecisa da: Valerio\nData: 2026-12-13T19:{i:02}:53.840Z\nOggetto: install_plan 01M9RDHS569249K245JJZ6TH{i:02}\n");
        plutonio_brain::docs::add_document(f.app.store_mut(), &pid, &format!("decisione-{i}.md"), text.as_bytes()).unwrap();
    }
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let b = row(&r, "second_brain");
    assert_eq!(b["status"], "working", "{b}");
    assert_eq!(plutonio_ecosystem::health::probe_words("Oggetto: install_plan 01M9RDHS569249K245JJZ6THAR, decisione approvata"), ["01m9rdhs569249k245jjz6thar", "decisione", "approvata", "oggetto"]);
}

#[test]
fn t46_four_states_and_presence_is_not_enough() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());

    // 1) Claude Code a posto, niente installato, Second Brain vuoto, orchestratore senza prova pratica.
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert_eq!(r["areas"].as_array().unwrap().len(), 6);
    let order: Vec<&str> = r["areas"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(order, ["standard_package", "claude_code", "orchestrator", "second_brain", "connectors", "skills_plugins"]);
    assert_eq!(row(&r, "claude_code")["status"], "working");
    assert_eq!(row(&r, "claude_code")["summary"], "Claude Code è collegato correttamente (versione 2.1.337, accesso con il tuo abbonamento).");
    assert_eq!(row(&r, "skills_plugins")["status"], "warning");
    assert_eq!(row(&r, "second_brain")["status"], "unchecked", "Second Brain vuoto: il recupero non si può provare");
    assert_eq!(row(&r, "connectors")["status"], "unchecked");
    assert_eq!(row(&r, "orchestrator")["status"], "warning", "plugin «plutonio» assente e nessuna prova pratica: non è «Funzionante»");
    // La base vera (52 voci) non è ancora installata: pacchetto non funzionante, con riparazione automatica.
    assert_eq!(row(&r, "standard_package")["status"], "broken");
    assert!(row(&r, "standard_package")["problems"].as_array().unwrap().iter().any(|p| p["auto_fix"] == true));
    assert_eq!(r["status"], "warning");
    assert!(r["summary"].as_str().unwrap().starts_with("PLUTONIO è parzialmente operativo. Sono necessari "), "{}", r["summary"]);
    assert!(f.calls.iter().all(|c| !c.starts_with("task_plan")), "senza «Verifica completa» niente prova pratica");
    assert!(dir.path().join("health/last.json").is_file());

    // 2) Plugin con i file a posto ma che Claude Code non vede: mai «Funzionante». Connettori: uno collegato, uno da accedere.
    f.replies.insert(
        "install_list".into(),
        json!({"installed": [{"installation_id": "i1", "plugin_name": "social-kit", "state": "installed"}, {"installation_id": "i2", "plugin_name": "plutonio", "state": "installed"}],
               "inventory": plugins_inventory(&[("plutonio", true)])}),
    );
    f.replies.insert("install_check".into(), json!({"installation": {"health": {"status": "ok"}}}));
    f.replies.insert("install_connector_list".into(), json!({"connectors": [{"name": "figma", "state": "added"}, {"name": "plutonio-brain", "state": "added"}]}));
    f.replies.insert("check:figma".into(), json!({"exists": true, "status": "needs_auth"}));
    f.replies.insert("check:plutonio-brain".into(), json!({"exists": true, "status": "connected"}));
    // Una voce nel Second Brain, per la prova di recupero.
    let p = f.app.handle(&json!({"command": "project_create", "args": {"name": "Lavoro"}})).unwrap();
    let pid = p["id"].as_str().unwrap().to_string();
    plutonio_brain::docs::add_document(f.app.store_mut(), &pid, "note.md", "Decisione importante: backup settimanale obbligatorio prima delle installazioni.".as_bytes()).unwrap();
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    assert_eq!(sp["status"], "broken", "{sp}");
    assert_eq!(sp["levels"]["configured"], true);
    assert_eq!(sp["levels"]["connected"], false);
    assert_eq!(sp["levels"]["working"], false);
    assert!(sp["problems"][0]["what"].as_str().unwrap().contains("Claude Code non vede social-kit"));
    // 1.1.1: «Ripara» non reinstalla plugin (D-55), quindi non si conta tra le cose che sistema da solo.
    assert_eq!(sp["problems"][0]["auto_fix"], false, "{sp}");
    let c = row(&r, "connectors");
    assert_eq!(c["status"], "warning");
    assert_eq!(c["summary"], "1 connettore richiede una configurazione.");
    assert_eq!(c["problems"][0]["needs_you"], "In Claude Code scrivi /mcp, scegli il connettore e accedi.");
    assert_eq!(c["problems"][0]["auto_fix"], false);
    let b = row(&r, "second_brain");
    assert_eq!(b["status"], "working", "{b}");
    assert_eq!(b["summary"], "Il Second Brain è operativo e riesce a recuperare le informazioni.");
    assert_eq!(b["levels"]["connected"], true);

    // 3) Tutto visto da Claude Code: plugin «Funzionante»; file cambiati: «Attenzione» o peggio.
    f.replies.insert("install_list".into(), json!({"installed": [{"installation_id": "i1", "plugin_name": "social-kit", "state": "installed"}], "inventory": plugins_inventory(&[("social-kit", true), ("plutonio", true)])}));
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert_eq!(row(&r, "skills_plugins")["status"], "working");
    f.replies.insert("install_check".into(), json!({"installation": {"health": {"status": "failed"}}}));
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert_ne!(row(&r, "skills_plugins")["status"], "working");

    // 3-bis) Esiti in un solo giro (`install_list` con `check`): una voce tolta mentre il controllo girava
    // (errore «conflict») non si conta e non diventa «file cambiati»; niente `install_check` uno per uno.
    f.replies.insert(
        "install_list".into(),
        json!({"installed": [
            {"installation_id": "i1", "plugin_name": "social-kit", "state": "installed", "check": {"status": "ok"}},
            {"installation_id": "i3", "plugin_name": "frontend-design", "state": "installed", "check": {"status": "error", "code": "conflict", "message": "C'è un'operazione più recente"}}],
               "inventory": plugins_inventory(&[("social-kit", true), ("plutonio", true)])}),
    );
    f.calls.clear();
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    assert_eq!(sp["status"], "working", "{sp}");
    assert_eq!(sp["facts"][0], "1 plugin installati da Plutonio", "{sp}");
    assert!(!f.calls.iter().any(|c| c == "install_check"), "{:?}", f.calls);

    // 4) Claude Code senza accesso: «Attenzione» con intervento tuo; assente: «Non funzionante» e riepilogo «non è operativo».
    let r = run(&mut f, &Probe(ClaudeState::NotLoggedIn), false);
    assert_eq!(row(&r, "claude_code")["status"], "warning");
    assert_eq!(row(&r, "claude_code")["problems"][0]["needs_you"], "Apri Claude Code e accedi con il tuo account Claude.");
    let r = run(&mut f, &Probe(ClaudeState::Missing), false);
    assert_eq!(row(&r, "claude_code")["status"], "broken");
    assert_eq!(r["status"], "broken");
    assert_eq!(r["summary"].as_str().unwrap().split('.').next().unwrap(), "PLUTONIO non è operativo: Claude Code non funziona");
}

#[test]
fn t46_full_check_runs_the_practical_test_and_never_applies() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    // Il plugin `plutonio` 1.4 generato e installato (blueprint 1.4.0 §5: controllo «in Claude Code»).
    let g = plutonio_ecosystem::bridge::generate(f.store(), &Default::default(), None).unwrap();
    let inventory = |v: &str| json!({"status": "ok", "data": {"plugins": [{"id": "plutonio@plutonio-local", "enabled": true, "version": v}]}});
    f.replies.insert("install_list".into(), json!({"installed": [], "inventory": inventory("1.0.9")}));
    f.replies.insert("task_plan".into(), json!({"started": true}));
    f.replies.insert("task_job".into(), json!({"running": false, "action": "plan", "result": {"kind": "plan", "run_id": "r1", "plan": {"plan_hash": "h"}}}));
    f.replies.insert("task_approve".into(), json!({"approval_id": "a"}));
    f.replies.insert("task_start".into(), json!({"started": true}));
    f.replies.insert("task_get".into(), json!({"state": "succeeded", "changes_state": "pending"}));
    f.replies.insert("task_discard".into(), json!({"discarded": true}));
    // In Claude Code c'è ancora il plugin vecchio (1.0.9): «Ripara» lo aggiorna.
    let r = run(&mut f, &Probe(ClaudeState::Ok), true);
    let o = row(&r, "orchestrator");
    assert_eq!(o["status"], "warning", "{o}");
    assert!(o["problems"].as_array().unwrap().iter().any(|p| p["what"] == "Orchestratore in Claude Code da aggiornare" && p["auto_fix"] == true), "{o}");
    f.replies.insert("install_list".into(), json!({"installed": [], "inventory": inventory(&g.version)}));
    // 1.8.6: plugin generato da un Plutonio precedente (stato senza «app»): dopo l'aggiornamento «Ripara» riscrive le regole.
    let state_file = dir.path().join("bridge").join("state.json");
    let fresh = std::fs::read_to_string(&state_file).unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&fresh).unwrap();
    old["app"] = json!("1.8.4");
    std::fs::write(&state_file, old.to_string()).unwrap();
    let r = run(&mut f, &Probe(ClaudeState::Ok), true);
    let o = row(&r, "orchestrator");
    assert!(o["problems"].as_array().unwrap().iter().any(|p| p["what"] == "Orchestratore in Claude Code da aggiornare" && p["auto_fix"] == true && p["why"].as_str().unwrap_or("").contains("aggiornato")), "{o}");
    let again = plutonio_ecosystem::bridge::generate(f.store(), &Default::default(), None).unwrap();
    assert_eq!(again.version, g.version, "stesso contenuto: niente reinstallazione");
    assert!(!again.changed);
    let r = run(&mut f, &Probe(ClaudeState::Ok), true);
    let o = row(&r, "orchestrator");
    assert_eq!(o["status"], "working", "{o}");
    assert_eq!(o["summary"], "L'orchestratore funziona correttamente: la prova nell'app e il controllo in Claude Code sono riusciti.");
    assert!(o["facts"].as_array().unwrap().iter().any(|x| x.as_str().unwrap_or("").starts_with(&format!("Controllo in Claude Code: plugin «plutonio» {} con orchestratore", g.version))), "{o}");
    assert!(f.calls.contains(&"task_discard".to_string()), "le modifiche della prova si scartano");
    assert!(!f.calls.iter().any(|c| c == "task_apply"), "la prova pratica non applica mai");
    assert!(dir.path().join("health/orchestrator-sample/LEGGIMI.md").is_file());
    // La prova riuscita vale per i controlli rapidi dei giorni seguenti.
    f.calls.clear();
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert_eq!(row(&r, "orchestrator")["status"], "working");
    assert!(!f.calls.iter().any(|c| c == "task_plan"));
    // Prova non riuscita: «Non funzionante».
    f.replies.insert("task_get".into(), json!({"state": "failed", "changes_state": "none", "error": {"message": "Claude Code si è fermato."}}));
    let r = run(&mut f, &Probe(ClaudeState::Ok), true);
    assert_eq!(row(&r, "orchestrator")["status"], "broken");
    assert!(row(&r, "orchestrator")["problems"].as_array().unwrap().iter().any(|p| p["what"] == "Prova pratica non riuscita" && p["why"] == "Claude Code si è fermato."), "{}", row(&r, "orchestrator"));

    // «Verifica completa» premuta mentre gira il controllo rapido: lo stesso giro fa anche la prova pratica.
    f.calls.clear();
    let mut c = Check::new(false);
    let first = c.tick(&mut f, Some(&Probe(ClaudeState::Ok))).unwrap();
    assert_eq!(first["full"], false);
    c.upgrade_to_full();
    let mut last = Value::Null;
    for _ in 0..200 {
        last = c.tick(&mut f, Some(&Probe(ClaudeState::Ok))).unwrap();
        if last["running"] == false {
            break;
        }
    }
    assert_eq!(last["report"]["full"], true, "{last}");
    assert!(f.calls.iter().any(|c| c == "task_plan"), "la prova pratica parte anche dopo il passaggio a completa");

    // D-51: senza la regola «Lavorare con Plutonio» l'orchestratore non è «Funzionante». Dalla 1.4.0 (D-60)
    // «Ripara» la scrive di nuovo: il problema è fra quelli che sistema da sola.
    f.replies.insert("task_get".into(), json!({"state": "succeeded", "changes_state": "pending"}));
    let cfg = tempfile::tempdir().unwrap();
    f.replies.insert("install_environment".into(), json!({"status": "ok", "config_dir": cfg.path().to_string_lossy()}));
    let r = run(&mut f, &Probe(ClaudeState::Ok), true);
    let o = row(&r, "orchestrator");
    assert_eq!(o["status"], "warning", "{o}");
    assert!(o["problems"].as_array().unwrap().iter().any(|p| p["what"] == "Claude Code non usa Plutonio da solo" && p["auto_fix"] == true), "{o}");
    plutonio_ecosystem::bridge::write_rule(cfg.path(), false).unwrap();
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert_eq!(row(&r, "orchestrator")["status"], "working", "{}", row(&r, "orchestrator"));
}

/// 1.2.1 (blueprint 1.2.0 §5, T-68): dopo l'aggiornamento `routing.json` manca o viene dalla base vecchia.
/// La Panoramica lo dice e lo conta tra le cose che «Ripara» sistema da sola; rifatto, il problema sparisce.
#[test]
fn t68_routing_missing_or_stale_is_fixed_by_repair() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    let routing = |r: &Value| -> Option<Value> {
        row(r, "orchestrator")["problems"].as_array().unwrap().iter().find(|p| p["what"] == "Tabella «quando usare cosa» da aggiornare").cloned()
    };

    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let p = routing(&r).expect("routing.json mancante: deve comparire tra i problemi");
    assert_eq!(p["auto_fix"], true, "{p}");
    assert!(p["why"].as_str().unwrap().starts_with("Manca"), "{p}");
    assert_eq!(plutonio_ecosystem::routing::state(f.store()), "missing");

    plutonio_ecosystem::routing::write(f.store()).unwrap();
    assert_eq!(plutonio_ecosystem::routing::state(f.store()), "ok");
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert!(routing(&r).is_none(), "{}", row(&r, "orchestrator"));
    assert!(row(&r, "orchestrator")["facts"].as_array().unwrap().iter().any(|x| x == "Tabella «quando usare cosa» (routing.json) aggiornata"));

    // Tabella fatta da un'altra base (come dopo un aggiornamento di Plutonio): da rifare.
    let path = dir.path().join("routing.json");
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    doc["generated_from"]["base_sha256"] = json!("0".repeat(64));
    std::fs::write(&path, serde_json::to_string(&doc).unwrap()).unwrap();
    assert_eq!(plutonio_ecosystem::routing::state(f.store()), "stale");
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let p = routing(&r).expect("tabella vecchia: da rifare");
    assert!(p["why"].as_str().unwrap().contains("versione precedente"), "{p}");
    assert!(r["auto_fixable"].as_u64().unwrap() >= 1);
}

/// T-105 (1.6.1, D-63): le voci che si accendono solo dai Moduli non contano nel pacchetto standard né in «Ripara»;
/// i loro testi si prendono nel catalogo (azione `import`), ma non si installano.
#[test]
fn t105_voci_dei_moduli_fuori_dal_conto() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    plutonio_multipc::align::seed_base(f.app.store()).unwrap();
    let plan = plutonio_multipc::align::plan(f.app.store()).unwrap();
    let items = plan["items"].as_array().unwrap();
    let module: Vec<&Value> = items.iter().filter(|i| i["gate"] == "module").collect();
    assert!(module.len() >= 3, "voci dei moduli nella base: {}", module.len());
    for id in ["trailofbits/skills", "getsentry/skills", "supabase/agent-skills"] {
        let i = items.iter().find(|i| i["id"] == id).unwrap_or_else(|| panic!("{id} nel piano"));
        assert_eq!(i["gate"], "module", "{id}");
        assert_eq!(i["action"], "import", "{id}: il testo si prende nel catalogo per il kit");
    }
    let mcp = items.iter().find(|i| i["id"] == "microsoft/playwright-mcp").unwrap();
    assert_eq!(mcp["action"], "none", "il connettore non si aggiunge per tutto Claude Code");
    let module_entry = |i: &Value| i["level"] == "AVANZATO" && (i["rollout"].as_str().is_some_and(|r| !plutonio_core::consent::version_lt(r, "1.6.0")) || i["module"].as_str().is_some_and(|m| !m.is_empty()));
    let counted = items.iter().filter(|i| !matches!(i["readiness"].as_str(), Some("escluso") | Some("solo_riferimento")) && i["gate"] != "module" && !module_entry(i)).count();
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let pkg = row(&r, "standard_package");
    assert!(pkg["summary"].as_str().unwrap().contains(&format!("su {counted} ")), "{} (attesi {counted})", pkg["summary"]);
    let text = pkg["problems"].to_string();
    for i in &module {
        let name = i["name"].as_str().unwrap();
        assert!(!text.contains(name), "«{name}» non è un intervento: {text}");
    }
}

/// 1.7.1: le voci spente apposta non sono problemi. Superpowers (Avanzato, modulo Sviluppo) non conta nel pacchetto
/// standard; i plugin dei moduli accesi solo nei progetti (spenti per tutti, file cambiati dalla copia per progetto)
/// non sono né «spenti» né «file cambiati». Un plugin qualsiasi spento resta un problema.
#[test]
fn t131_spenti_apposta_non_sono_problemi() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    plutonio_multipc::align::seed_base(f.app.store()).unwrap();
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let text = row(&r, "standard_package")["problems"].to_string();
    assert!(!text.contains("Superpowers"), "{text}");

    f.replies.insert(
        "install_list".into(),
        json!({"installed": [
            {"installation_id": "i1", "plugin_name": "hyperframes", "state": "installed", "check": {"installation": {"health": {"status": "failed"}}}},
            {"installation_id": "i2", "plugin_name": "security-guidance", "state": "installed", "check": {"installation": {"health": {"status": "failed"}}}},
            {"installation_id": "i3", "plugin_name": "social-kit", "state": "installed", "check": {"installation": {"health": {"status": "ok"}}}}],
               "inventory": plugins_inventory(&[("hyperframes", false), ("security-guidance", false), ("social-kit", true)])}),
    );
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    assert_eq!(sp["status"], "working", "{sp}");

    // Un plugin che non è dei moduli, spento: resta segnalato.
    f.replies.insert(
        "install_list".into(),
        json!({"installed": [{"installation_id": "i3", "plugin_name": "social-kit", "state": "installed", "check": {"installation": {"health": {"status": "ok"}}}}],
               "inventory": plugins_inventory(&[("social-kit", false)])}),
    );
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    assert!(sp["problems"].to_string().contains("Disattivati in Claude Code: social-kit"), "{sp}");
}

/// 1.7.4 (T-145): un plugin generato da Plutonio (hook, moduli) che Claude Code elenca ma la cui cartella manca
/// dall'elenco «plutonio-local» è un problema che «Ripara» sistema, così il pulsante compare.
#[test]
fn t145_plugin_di_plutonio_che_non_si_caricano() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    f.replies.insert(
        "install_list".into(),
        json!({"installed": [{"installation_id": "i3", "plugin_name": "social-kit", "state": "installed", "check": {"installation": {"health": {"status": "ok"}}}}],
               "inventory": plugins_inventory(&[("social-kit", true), ("plutonio-hooks", true), ("plutonio-mod-sviluppo", false)])}),
    );
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    assert_eq!(sp["status"], "broken", "{sp}");
    let p = sp["problems"].as_array().unwrap().iter().find(|p| p["what"].as_str().unwrap().contains("Non si caricano")).unwrap_or_else(|| panic!("{sp}"));
    assert!(p["what"].as_str().unwrap().contains("plutonio-hooks") && p["what"].as_str().unwrap().contains("plutonio-mod-sviluppo"), "{p}");
    assert_eq!(p["auto_fix"], true);
    assert!(r["auto_fixable"].as_u64().unwrap() >= 1, "«Ripara» deve comparire: {r}");

    // Con le cartelle nell'elenco non c'è più nulla da segnalare.
    let mk = plutonio_installer::marketplace_dir(f.app.store()).join("plugins");
    for n in ["plutonio-hooks", "plutonio-mod-sviluppo"] {
        std::fs::create_dir_all(mk.join(n).join(".claude-plugin")).unwrap();
        std::fs::write(mk.join(n).join(".claude-plugin/plugin.json"), format!("{{\"name\":\"{n}\"}}")).unwrap();
    }
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    assert_eq!(sp["status"], "working", "{sp}");
}

/// 1.8.2 (T-141): copie dei moduli installate in un progetto rimaste alla versione di prima sono un problema che
/// «Ripara» sistema, così il pulsante compare; alla versione giusta non c'è niente da segnalare.
#[test]
fn t141_moduli_vecchi_nei_progetti() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fake(dir.path());
    let mk = plutonio_installer::marketplace_dir(f.app.store()).join("plugins");
    std::fs::create_dir_all(mk.join("plutonio-mod-sviluppo/.claude-plugin")).unwrap();
    std::fs::write(mk.join("plutonio-mod-sviluppo/.claude-plugin/plugin.json"), "{\"name\":\"plutonio-mod-sviluppo\",\"version\":\"1.6.2\"}").unwrap();
    let inv = |local: &str| {
        json!({"status": "ok", "data": {"plugins": [
            {"id": "social-kit@plutonio-local", "version": "1.0.0", "scope": "user", "enabled": true},
            {"id": "plutonio-mod-sviluppo@plutonio-local", "version": "1.6.2", "scope": "user", "enabled": true},
            {"id": "plutonio-mod-sviluppo@plutonio-local", "version": local, "scope": "local", "enabled": true, "project_path": "K:\\progetto"}]}})
    };
    let installed = json!([{"installation_id": "i3", "plugin_name": "social-kit", "state": "installed", "check": {"installation": {"health": {"status": "ok"}}}}]);
    f.replies.insert("install_list".into(), json!({"installed": installed, "inventory": inv("1.6.1")}));
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    let sp = row(&r, "skills_plugins");
    let p = sp["problems"].as_array().unwrap().iter().find(|p| p["what"].as_str().unwrap().contains("Moduli vecchi nei progetti")).unwrap_or_else(|| panic!("{sp}"));
    assert!(p["what"].as_str().unwrap().contains("sviluppo"), "{p}");
    assert_eq!(p["auto_fix"], true);
    assert!(r["auto_fixable"].as_u64().unwrap() >= 1, "«Ripara» deve comparire: {r}");

    f.replies.insert("install_list".into(), json!({"installed": installed, "inventory": inv("1.6.2")}));
    let r = run(&mut f, &Probe(ClaudeState::Ok), false);
    assert!(!row(&r, "skills_plugins")["problems"].to_string().contains("Moduli vecchi"), "{r}");
}
