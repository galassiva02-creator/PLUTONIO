//! Comandi `builder_*` dell'interfaccia (tappa 4.5) con un `claude` finto che segue le stesse regole
//! del lanciatore: risposte in coda per il modello, `claude plugin` simulato. Nessun modello vero.
#![cfg(unix)]
use plutonio_builder::host::{Engine, Host};
use plutonio_core::ipc::App;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

pub const FAKE: &str = r#"#!/bin/sh
D="$(dirname "$0")"
case "$1" in
  -v) echo "2.1.337 (Claude Code)"; exit 0;;
  auth) echo '{"loggedIn":true,"authMethod":"claude.ai"}'; exit 0;;
  plugin)
    case "$2" in
      validate) echo "Validation passed"; exit 0;;
      marketplace) cp "$4/.claude-plugin/marketplace.json" "$D/market.json"; echo "Successfully added marketplace"; exit 0;;
      install) echo "Successfully installed plugin: $3"; exit 0;;
      list) N=$(grep -o '"name": "plutonio-[a-z0-9-]*"' "$D/market.json" | tail -1 | cut -d'"' -f4)
            printf '[{"id":"%s@plutonio-local","version":"0.1.0","scope":"user","enabled":true}]' "$N"; exit 0;;
    esac; exit 2;;
esac
cat > /dev/null
N=$(cat "$D/n" 2>/dev/null || echo 0); N=$((N+1)); echo $N > "$D/n"
if [ -f "$D/slow" ]; then sleep 20; fi
printf '{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":%s,"total_cost_usd":0.001}' "$(cat "$D/replies/$N.json")"
"#;

fn fake(dir: &Path, replies: &[Value]) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let exe = dir.join("claude");
    std::fs::write(&exe, FAKE).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::create_dir_all(dir.join("replies")).unwrap();
    for (i, r) in replies.iter().enumerate() {
        std::fs::write(dir.join(format!("replies/{}.json", i + 1)), r.to_string()).unwrap();
    }
    exe
}

fn call(h: &mut Host, command: &str, args: Value) -> Value {
    h.handle(&json!({"command": command, "args": args})).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn wait(h: &mut Host) -> Value {
    let start = Instant::now();
    loop {
        let j = call(h, "builder_job", json!({}));
        if j["running"] == false {
            return j;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "lavoro bloccato");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn question() -> Value {
    json!({"kind":"question","understanding":{"goal":"Riassumere riunioni","expected_result":"Un riassunto"},
           "question":{"text":"Per chi sono i riassunti?","topic":"audience","why":"Cambia il tono","options":[{"label":"Per me","meaning":"Appunti personali"},{"label":"Per il gruppo","meaning":"Da condividere"}],"default_if_unsure":"Per me"}})
}

fn replies() -> Vec<Value> {
    vec![
        question(),
        json!({"kind":"ready","understanding":{"goal":"Riassumere riunioni","expected_result":"Un riassunto"}}),
        json!({"title": "Riassunto delle riunioni", "goal": "Riassumere gli appunti di una riunione in punti chiari.",
               "behavior": ["Legge gli appunti", "Scrive il riassunto"], "triggers": ["Quando la persona chiede un riassunto"], "inputs": [],
               "outputs": ["Riassunto in punti"], "must_not": ["Inventare decisioni"], "completion_criteria": ["Ogni decisione è riportata"],
               "test_cases": [{"request": "Riassumi questi appunti", "expected": "Un elenco di punti con le decisioni"}], "assumptions": [], "search_terms": ["meeting", "summary"]}),
        json!({"mode": "generate", "rationale": "Nel catalogo non c'è nulla di adatto.", "reuse": [],
               "generate": [{"kind": "skill", "name": "meeting-summary", "purpose": "riassume gli appunti"}], "limits": []}),
        json!({"components": [{"kind": "skill", "name": "meeting-summary", "description": "Riassume gli appunti di una riunione.", "body": "Leggi gli appunti e scrivi un elenco di punti, con le decisioni prese."}],
               "readme": {"summary": "Questo plugin riassume gli appunti delle tue riunioni in pochi punti chiari, con le decisioni prese e le cose da fare. Non inventa nulla: usa solo quello che c'è negli appunti che gli dai.", "usage_examples": ["Riassumi questi appunti"], "limits": []}}),
    ]
}

/// Sessione completa con i soli comandi dell'interfaccia, come farà la schermata del Builder.
#[test]
fn full_session_through_ipc() {
    let (data, bin, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let exe = fake(bin.path(), &replies());
    let app = App::open(data.path()).unwrap();
    let engine = Engine::claude(exe, data.path());
    let mut h = Host::new(app, Some(engine));

    let rt = call(&mut h, "builder_runtime", json!({}));
    assert_eq!((rt["ready"].as_bool(), rt["version"].as_str(), rt["auth_method"].as_str()), (Some(true), Some("2.1.337"), Some("claude.ai")), "{rt}");
    // Senza consenso non parte nulla verso Claude.
    call(&mut h, "builder_start", json!({"request": "voglio riassumere le riunioni"}));
    let j = wait(&mut h);
    assert_eq!(j["error"]["code"], "approval_required", "{j}");
    assert!(!bin.path().join("n").exists(), "nessuna chiamata al modello senza consenso");

    assert_eq!(call(&mut h, "builder_settings_set", json!({"consent": true, "model": "haiku"})), json!({"consent": true, "model": "haiku"}));
    call(&mut h, "builder_start", json!({"request": "voglio riassumere le riunioni"}));
    let j = wait(&mut h);
    assert_eq!(j["result"]["kind"], "question", "{j}");
    let sid = j["result"]["session_id"].as_str().unwrap().to_string();
    // Un lavoro alla volta.
    std::fs::write(bin.path().join("slow"), "").unwrap();
    call(&mut h, "builder_answer", json!({"session_id": sid, "choose_for_me": true}));
    assert_eq!(h.handle(&json!({"command": "builder_plan", "args": {"session_id": sid}})).unwrap_err().code, plutonio_core::ErrorCode::Conflict);
    std::fs::remove_file(bin.path().join("slow")).unwrap();
    let j = wait(&mut h);
    // Il primo tentativo era lento: lo si lascia finire (non fermato).
    assert_eq!(j["result"]["kind"], "spec_ready", "{j}");

    call(&mut h, "builder_plan", json!({"session_id": sid}));
    let j = wait(&mut h);
    assert_eq!(j["result"]["kind"], "plan_ready", "{j}");
    let plan_id = j["result"]["plan_id"].as_str().unwrap().to_string();
    // «Costruisci» prima della conferma non va.
    call(&mut h, "builder_generate", json!({"session_id": sid, "plan_id": plan_id}));
    assert_eq!(wait(&mut h)["error"]["code"], "approval_required");
    call(&mut h, "builder_confirm", json!({"session_id": sid, "plan_id": plan_id}));
    call(&mut h, "builder_generate", json!({"session_id": sid, "plan_id": plan_id}));
    let j = wait(&mut h);
    assert_eq!(j["result"]["verify_status"], "ready", "{j}");
    let pkg = j["result"]["package_id"].as_str().unwrap().to_string();

    let s = call(&mut h, "builder_session_get", json!({"session_id": sid}));
    assert_eq!(s["session"]["status"], "done");
    assert_eq!(s["session"]["model"], "haiku");
    assert_eq!(s["turns"][0]["answered_by"], "user_said_choose");
    assert_eq!(s["package"]["plugin_name"], "plutonio-riassunto-delle-riunioni");
    assert_eq!(s["model_calls"], 5);
    let list = call(&mut h, "builder_session_list", json!({}));
    assert_eq!(list["items"].as_array().unwrap().len(), 1, "senza consenso non nasce nessuna sessione");

    let f = call(&mut h, "builder_package_file", json!({"package_id": pkg, "path": "skills/meeting-summary/SKILL.md"}));
    assert!(f["text"].as_str().unwrap().contains("name: \"meeting-summary\""));
    // Solo i file del pacchetto, nessun percorso fuori.
    assert!(h.handle(&json!({"command": "builder_package_file", "args": {"package_id": pkg, "path": "../../plutonio.db"}})).is_err());
    assert!(h.handle(&json!({"command": "builder_package_file", "args": {"package_id": pkg, "path": "plutonio.db"}})).is_err());

    let saved = call(&mut h, "builder_package_save", json!({"package_id": pkg}));
    assert!(saved["plugin_version_id"].is_string());
    let exported = call(&mut h, "builder_package_export", json!({"package_id": pkg, "parent_dir": out.path().to_string_lossy()}));
    assert!(out.path().join("plutonio-riassunto-delle-riunioni/README.md").is_file(), "{exported}");
    // Una seconda esportazione nella stessa cartella non sovrascrive.
    assert!(h.handle(&json!({"command": "builder_package_export", "args": {"package_id": pkg, "parent_dir": out.path().to_string_lossy()}})).is_err());
    // Il catalogo vede il plugin generato, non approvato; gli altri comandi passano al core.
    let r = call(&mut h, "catalog_search", json!({"text": "riassunto", "limit": 50}));
    assert!(r["items"].as_array().unwrap().iter().any(|i| i["name"] == "plutonio-riassunto-delle-riunioni"), "{r}");
    // Comandi non previsti o argomenti fuori schema: rifiutati prima di arrivare al codice.
    assert_eq!(h.handle(&json!({"command": "builder_shell", "args": {}})).unwrap_err().code, plutonio_core::ErrorCode::ValidationFailed);
    assert_eq!(h.handle(&json!({"command": "builder_settings_set", "args": {"model": "gpt-5"}})).unwrap_err().code, plutonio_core::ErrorCode::ValidationFailed);
}

/// «Ferma»: il processo di Claude Code viene chiuso e la conversazione resta salvata come fermata.
#[test]
fn cancel_stops_the_running_call() {
    let (data, bin) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let exe = fake(bin.path(), &replies());
    std::fs::write(bin.path().join("slow"), "").unwrap();
    let mut h = Host::new(App::open(data.path()).unwrap(), Some(Engine::claude(exe, data.path())));
    call(&mut h, "builder_settings_set", json!({"consent": true}));
    call(&mut h, "builder_start", json!({"request": "voglio riassumere le riunioni"}));
    std::thread::sleep(Duration::from_millis(300));
    let started = Instant::now();
    assert_eq!(call(&mut h, "builder_cancel", json!({})), json!({"cancelling": true}));
    let j = wait(&mut h);
    assert!(started.elapsed() < Duration::from_secs(5), "fermato subito, non dopo 20 s");
    assert_eq!(j["error"]["code"], "cancelled", "{j}");
    let status: String = h.app().store().conn().query_row("SELECT status FROM builder_session", [], |r| r.get(0)).unwrap();
    assert_eq!(status, "cancelled");
    assert!(std::fs::read_dir(data.path().join("builder/work")).unwrap().next().is_none(), "cartelle di lavoro cancellate");
    // Dopo «Ferma» il controllo di Claude Code e un lavoro nuovo ripartono normalmente.
    assert_eq!(call(&mut h, "builder_runtime", json!({}))["ready"], true);
    std::fs::remove_file(bin.path().join("slow")).unwrap();
    std::fs::write(bin.path().join("n"), "0").unwrap();
    call(&mut h, "builder_start", json!({"request": "voglio riassumere le riunioni"}));
    assert_eq!(wait(&mut h)["result"]["kind"], "question");
}

/// Senza Claude Code il Builder lo dice e non finge di funzionare (T-18).
#[test]
fn without_claude_code() {
    let data = tempfile::tempdir().unwrap();
    let mut h = Host::new(App::open(data.path()).unwrap(), None);
    let rt = call(&mut h, "builder_runtime", json!({}));
    assert_eq!((rt["found"].as_bool(), rt["ready"].as_bool()), (Some(false), Some(false)));
    call(&mut h, "builder_settings_set", json!({"consent": true}));
    assert_eq!(h.handle(&json!({"command": "builder_start", "args": {"request": "x"}})).unwrap_err().code, plutonio_core::ErrorCode::ModelUnavailable);
}
