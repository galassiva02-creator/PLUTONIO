//! Prova della tappa 9.4 (blueprint della Fase 9, §4): T-28, T-32, T-33 con un computer finto.
use plutonio_core::Store;
use plutonio_multipc::setup::*;
use plutonio_multipc::*;
use std::cell::RefCell;

struct Fake {
    claude: RefCell<ClaudeFacts>,
    brain: BrainFacts,
    orch: OrchestratorFacts,
    plugins: Option<Vec<String>>,
}

impl Fake {
    fn good() -> Self {
        Fake {
            claude: RefCell::new(ClaudeFacts { state: ClaudeState::Ok, version: Some("2.1.332".into()), detail: String::new(), winget_available: true }),
            brain: BrainFacts { database_ok: true, model_ready: true, runtime_ok: true },
            orch: OrchestratorFacts { profile_set: true, short_test_ok: Some(true) },
            plugins: Some(vec![]),
        }
    }
}

impl SetupProbe for Fake {
    fn computer(&self) -> ComputerFacts {
        ComputerFacts { windows_supported: Some(true), x64: Some(true), free_gb: Some(294.9), webview2: Some("158".into()), git: Some("2.56.1".into()), online: Some(true) }
    }
    fn claude(&self) -> ClaudeFacts {
        self.claude.borrow().clone()
    }
    fn brain(&self, _: &Store) -> BrainFacts {
        self.brain.clone()
    }
    fn orchestrator(&self, _: &Store) -> OrchestratorFacts {
        self.orch.clone()
    }
    fn claude_plugins(&self) -> Option<Vec<String>> {
        self.plugins.clone()
    }
}

fn outcome<'a>(r: &'a serde_json::Value, s: &str) -> &'a serde_json::Value {
    r["steps"].as_array().unwrap().iter().find(|x| x["step"] == s).unwrap()
}

fn count(store: &Store, table: &str) -> i64 {
    store.conn().query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
}

#[test]
fn t28_new_pc_is_recognised_and_offered_the_two_choices() {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path()).unwrap();
    assert!(setup::is_new_pc(&s).unwrap());
    let r = setup::run(&s, &Fake::good()).unwrap();
    assert_eq!(r["steps"].as_array().unwrap().len(), 7);
    let e = outcome(&r, "ecosystem");
    assert_eq!(e["outcome"], "todo");
    assert_eq!(e["actions"][0]["action"], "create_device");
    assert_eq!(r["all_ok"], false);

    ensure_device(&s, "PC fisso", true).unwrap();
    assert!(!setup::is_new_pc(&s).unwrap());
    let r = setup::run(&s, &Fake::good()).unwrap();
    let acts: Vec<&str> = outcome(&r, "ecosystem")["actions"].as_array().unwrap().iter().map(|a| a["action"].as_str().unwrap()).collect();
    assert_eq!(acts, ["create_ecosystem", "join_ecosystem"]);
    assert!(setup::last_report(&s).unwrap().unwrap()["run_id"] == r["run_id"]);
    // Nessuna scheda è «pronta» su un PC nuovo (T-35 dentro il primo avvio).
    assert!(r["alignment_summary"].get("pronto").is_none());
}

#[test]
fn t32_repeating_setup_on_a_configured_pc_changes_nothing() {
    let shared = tempfile::tempdir().unwrap();
    let remote = FolderRemote::new(shared.path());
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path()).unwrap();
    ensure_device(&s, "PC fisso", true).unwrap();
    create(&s, &remote, "folder", &shared.path().to_string_lossy(), "Casa").unwrap();
    plutonio_multipc::align::seed_base(&s).unwrap();
    // Valerio ha tolto tutte le voci che non vuole su questo PC: nulla resta da fare.
    let ids: Vec<String> = align::plan(&s).unwrap()["items"].as_array().unwrap().iter().filter(|i| i["action"] != "none").map(|i| i["id"].as_str().unwrap().to_string()).collect();
    for id in &ids {
        align::set_excluded(&s, id, true).unwrap();
    }
    sync(&s, &remote).unwrap();

    let before = (count(&s, "installation"), count(&s, "component"), count(&s, "ecosystem_change"));
    let fake = Fake::good();
    let r1 = setup::run(&s, &fake).unwrap();
    for st in r1["steps"].as_array().unwrap() {
        assert_eq!(st["outcome"], "ok", "{st}");
        assert!(st["actions"].as_array().unwrap().is_empty());
    }
    assert_eq!(r1["all_ok"], true);
    let r2 = setup::run(&s, &fake).unwrap();
    assert_eq!(r2["all_ok"], true);
    assert_eq!((count(&s, "installation"), count(&s, "component"), count(&s, "ecosystem_change")), before, "ripetere non installa, non importa, non cambia l'ecosistema");
    assert_eq!(count(&s, "setup_run"), 2);
    assert_eq!(count(&s, "setup_step"), 14);
}

#[test]
fn t33_claude_missing_or_not_logged_in() {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path()).unwrap();
    ensure_device(&s, "PC nuovo", true).unwrap();
    let fake = Fake::good();

    *fake.claude.borrow_mut() = ClaudeFacts { state: ClaudeState::Missing, version: None, detail: String::new(), winget_available: true };
    let r = setup::run(&s, &fake).unwrap();
    let c = outcome(&r, "claude_code");
    assert_eq!(c["outcome"], "todo");
    assert_eq!(c["actions"][0]["action"], "install_claude_winget");
    assert_eq!(c["actions"][0]["needs_yes"], false, "D-40: fa parte della configurazione standard");
    assert_eq!(c["actions"][0]["auto"], true);
    assert_eq!(c["actions"][0]["command"], "winget install Anthropic.ClaudeCode");
    assert_eq!(outcome(&r, "orchestrator")["outcome"], "todo", "senza Claude Code l'orchestratore aspetta");
    assert!(outcome(&r, "final_check")["not_proven"].as_array().unwrap().iter().any(|x| x == "plugin visti da Claude Code"));

    fake.claude.borrow_mut().winget_available = false;
    assert_eq!(outcome(&setup::run(&s, &fake).unwrap(), "claude_code")["actions"][0]["action"], "show_install_page");

    *fake.claude.borrow_mut() = ClaudeFacts { state: ClaudeState::NotLoggedIn, version: Some("2.1.334".into()), detail: String::new(), winget_available: true };
    let r = setup::run(&s, &fake).unwrap();
    let c = outcome(&r, "claude_code");
    assert_eq!(c["outcome"], "todo");
    assert_eq!(c["actions"][0]["action"], "claude_login");
    assert!(c["reason"].as_str().unwrap().contains("non vede la password"));

    *fake.claude.borrow_mut() = ClaudeFacts { state: ClaudeState::Ok, version: Some("2.1.334".into()), detail: String::new(), winget_available: true };
    let r = setup::run(&s, &fake).unwrap();
    assert_eq!(outcome(&r, "claude_code")["outcome"], "ok", "dopo l'accesso il rilancio è a posto");
    assert_eq!(outcome(&r, "orchestrator")["outcome"], "ok");
}
