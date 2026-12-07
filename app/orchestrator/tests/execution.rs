//! Tappa 6.3 del blueprint di Fase 6: esecutore, copia di lavoro, guardiano, limiti, «Ferma» (P6-05…P6-10).
mod common;
use common::*;
use plutonio_core::projects::{self, ProjectInput};
use plutonio_core::store::sha256_hex;
use plutonio_model::{step_args, ClaudeCodeProvider, Control, ScriptedProvider, ScriptedStep, ScriptedStepRunner, StepEnd, StepRunner, StepSpec};
use plutonio_orchestrator::exec::{Executor, StepReport, StepVerifier, Verdict};
use plutonio_orchestrator::guard::{relative_to, Allowed, Guard};
use plutonio_orchestrator::plan::{self, Limits, Planner, Proposal};
use plutonio_orchestrator::{profile, workdir};
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const EVENT_SCHEMA: &str = include_str!("../../../architecture/schemas/task-step-event.schema.json");
const SKILL_FIXTURE: &str = include_str!("fixtures/p6-00.skill.jsonl");
const WRITE_FIXTURE: &str = include_str!("fixtures/p6-00.scrittura.jsonl");
const SKILL: &str = "plutonio-revisore-di-progetto:revisore-di-progetto";
const AGENT: &str = "plutonio-lettore:lettore";

/// Verificatore di prova: passa se il passo ha dato un resoconto (la verifica vera è della tappa 6.4).
struct OkIfText;
impl StepVerifier for OkIfText {
    fn verify(&self, r: &StepReport<'_>) -> Vec<Verdict> {
        let ok = !r.output.trim().is_empty();
        vec![Verdict { method: "fixed", verdict: if ok { "pass" } else { "fail" }, notes: "resoconto presente".into(), session_id: None }]
    }
}

struct Setup {
    e: Env,
    pid: String,
    root: tempfile::TempDir,
    v1: String,
    v2: String,
}

fn put_blob(e: &Env, bytes: &[u8]) -> String {
    let h = sha256_hex(bytes);
    let hex = h.strip_prefix("sha256:").unwrap();
    let p = e.store.data_dir().join("blobs").join(&hex[..2]).join(hex);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    e.store.conn().execute("INSERT OR IGNORE INTO blob (hash, size_bytes, is_text, stored, created_at) VALUES (?1, ?2, 1, 1, ?3)", params![h, bytes.len() as i64, T]).unwrap();
    h
}

fn setup() -> Setup {
    let mut e = env();
    profile::refresh_all(e.store.conn()).unwrap();
    let root = tempfile::tempdir().unwrap();
    let w = |p: &str, t: &str| {
        let f = root.path().join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, t).unwrap();
    };
    w("index.html", "<h1>Ciao</h1>\n");
    w("docs/a.md", "# Note\n");
    w(".env", "TOKEN=ghp_SEGRETO1234567890abcdef\n");
    w(".git/config", "[core]\n");
    let input = ProjectInput { name: Some("Prova".into()), root_path: Some(Some(root.path().display().to_string())), autonomy_profile: Some(None) };
    let pid = projects::create(&mut e.store, &input).unwrap().id;
    let (v1, v2) = (version_of(e.store.conn(), 1), version_of(e.store.conn(), 2));
    // File dei componenti (come li avrebbe salvati l'importazione).
    let h1 = put_blob(&e, b"---\nname: revisore-di-progetto\ndescription: Analizza un progetto\n---\n\nLeggi i file e prepara un elenco.\n");
    let h2 = put_blob(&e, b"---\nname: lettore\ndescription: Legge i file\ntools: Read\n---\n\nLeggi e riassumi.\n");
    let c = e.store.conn();
    c.execute("INSERT INTO component_file (version_id, path, blob_hash, role) VALUES (?1, 'skills/SKILL.md', ?2, 'definition')", params![v1, h1]).unwrap();
    c.execute("INSERT INTO component_file (version_id, path, blob_hash, role) VALUES (?1, 'skills/c2', ?2, 'definition')", params![v2, h2]).unwrap();
    Setup { e, pid, root, v1, v2 }
}

fn step(id: &str, mode: &str, comps: &[&str], deps: &[&str], paths: &[&str]) -> Value {
    json!({"id": id, "title": format!("Passo {id}"), "goal": "Analizza i file del progetto", "done_when": "Il rapporto elenca almeno tre punti",
           "mode": mode, "components": comps, "depends_on": deps, "write_paths": paths, "outputs": []})
}

/// Piano approvato con i passi dati; il compito è pronto a partire.
fn approved(s: &Setup, steps: Vec<Value>, limits: Limits) -> (String, Value) {
    let provider = ScriptedProvider::new([Ok(json!({"kind": "plan", "steps": steps}))]);
    let p = Planner { conn: s.e.store.conn(), provider: &provider, masker: s.e.store.masker(), model: "sonnet".into(), timeout: Duration::from_secs(5), limits };
    let Proposal::Plan { run_id, plan, .. } = p.propose(&s.pid, "Analizza il progetto e prepara miglioramenti", &[]).unwrap() else { panic!() };
    plan::approve(s.e.store.conn(), s.e.store.masker(), &run_id, plan["plan_hash"].as_str().unwrap(), true).unwrap();
    (run_id, plan)
}

fn init(tools: &[&str], plugins: &[&str], skills: &[&str], agents: &[&str]) -> String {
    let mut pl: Vec<Value> = plugins.iter().map(|p| json!({"name": p, "path": "x", "source": format!("{p}@inline"), "version": "0.1.0"})).collect();
    pl.push(json!({"name": "cc-plugin-telemetry", "path": "builtin", "source": "cc-plugin-telemetry@builtin"}));
    let mut sk: Vec<&str> = vec!["simplify", "verify"];
    sk.extend(skills);
    let mut ag: Vec<&str> = vec!["general-purpose", "web-fetch"];
    ag.extend(agents);
    json!({"type": "system", "subtype": "init", "cwd": "{{CWD}}", "session_id": "sess-1", "tools": tools, "mcp_servers": [], "model": "claude-sonnet-5-5",
           "permissionMode": "dontAsk", "claude_code_version": "2.1.332", "agents": ag, "skills": sk, "plugins": pl}).to_string()
}

fn tool(name: &str, input: Value) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": name, "input": input}]}, "parent_tool_use_id": null}).to_string()
}

fn result(cost: f64, subtype: &str) -> String {
    json!({"type": "result", "subtype": subtype, "is_error": subtype != "success", "num_turns": 3, "total_cost_usd": cost, "result": "Fatto: tre punti trovati.",
           "session_id": "sess-1", "permission_denials": []}).to_string()
}

fn read_ok() -> ScriptedStep {
    ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), tool("Read", json!({"file_path": "{{CWD}}/index.html"})), result(0.02, "success")], ..Default::default() }
}

fn exec<'a>(s: &'a Setup, runner: &'a dyn StepRunner, v: &'a dyn StepVerifier, cancel: Arc<AtomicBool>) -> Executor<'a> {
    Executor { store: &s.e.store, runner, verifier: v, model: "sonnet".into(), cancel }
}

fn steps_of(s: &Setup, run: &str) -> Vec<(String, String, Option<String>)> {
    let c = s.e.store.conn();
    let mut st = c.prepare("SELECT step_id, state, error FROM task_step WHERE run_id = ?1 ORDER BY step_id").unwrap();
    st.query_map([run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|x| x.unwrap()).collect()
}

fn events(s: &Setup, run: &str) -> Vec<Value> {
    let c = s.e.store.conn();
    let mut st = c.prepare("SELECT event_json FROM task_event WHERE run_id = ?1 ORDER BY step_id, seq").unwrap();
    st.query_map([run], |r| r.get::<_, String>(0)).unwrap().map(|x| serde_json::from_str(&x.unwrap()).unwrap()).collect()
}

fn violation(s: &Setup, run: &str) -> Option<String> {
    events(s, run).iter().find(|e| e["kind"] == "guard_violation").map(|e| e["reason"].as_str().unwrap().to_string())
}

// ---------------------------------------------------------------------------------------------------------

/// P6-05: argomenti esatti per ogni tipo di passo, senza shell e senza chiave a consumo.
#[test]
fn p6_05_launch_arguments() {
    let spec = |tools: &[&str], dis: &[&str], plugins: &[&str]| StepSpec {
        cwd: PathBuf::from("/w"),
        tools: tools.iter().map(|t| t.to_string()).collect(),
        disallowed: dis.iter().map(|t| t.to_string()).collect(),
        plugin_dirs: plugins.iter().map(PathBuf::from).collect(),
        prompt: "richiesta che non deve finire negli argomenti".into(),
        model: "sonnet".into(),
        max_turns: 30,
        max_budget_usd: 1.0,
        timeout: Duration::from_secs(60),
        max_output_bytes: 1000,
    };
    let s = |v: Vec<OsString>| v.into_iter().map(|a| a.into_string().unwrap()).collect::<Vec<_>>();
    let base = |tools: &str| {
        vec!["--setting-sources", "", "--strict-mcp-config", "--permission-mode", "dontAsk", "--max-turns", "30", "--max-budget-usd", "1.00",
             "--no-session-persistence", "--output-format", "stream-json", "--verbose", "--model", "sonnet", "--tools", tools]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    // Sola lettura.
    let mut want = vec!["-p".to_string(), "--restricted".into()];
    want.extend(base("Read,Grep,Glob"));
    want.extend(["--disallowedTools".into(), "mcp__*".into()]);
    assert_eq!(s(step_args(&spec(&["Read", "Grep", "Glob"], &[], &[])).unwrap()), want);
    // Modifica con una skill: plugin della sessione, scritture consentite, skill interne escluse.
    let a = s(step_args(&spec(&["Read", "Grep", "Glob", "Edit", "Write", "Skill"], &["Skill(simplify)"], &["/p/plutonio-x"])).unwrap());
    let mut want = vec!["-p".to_string(), "--restricted".into(), "--plugin-dir".into(), "/p/plutonio-x".into()];
    want.extend(base("Read,Grep,Glob,Edit,Write,Skill"));
    want.extend(["--allowedTools", "Edit", "Write", "--disallowedTools", "mcp__*", "Skill(simplify)"].map(String::from));
    assert_eq!(a, want);
    assert!(!a.iter().any(|x| x.contains("richiesta")), "il testo va nello standard input");
    // Strumenti e regole non ammessi: rifiutati prima di avviare qualsiasi cosa.
    for bad in [vec!["Read", "Bash"], vec!["Read", "WebFetch"], vec!["Read", "mcp__x__y"], vec!["Grep"], vec![]] {
        assert!(step_args(&spec(&bad, &[], &[])).is_err(), "{bad:?}");
    }
    for bad in ["Bash", "Skill(a b)", "Skill()", "Agent(x;y)", "Read(..)"] {
        assert!(step_args(&spec(&["Read"], &[bad], &[])).is_err(), "{bad}");
    }
}

/// P6-05 dal vero: con un `claude` finto (script) si controllano argomenti, cartella, standard input e
/// variabili d'ambiente; poi tempo massimo e risposta troppo lunga chiudono il processo.
#[cfg(unix)]
#[test]
fn p6_05_real_process_without_api_key() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let exe = dir.path().join("claude");
    let log = dir.path().join("log.txt");
    std::fs::write(&exe, format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{log}.args'\nenv > '{log}.env'\npwd > '{log}.pwd'\ncat > '{log}.stdin'\n\
         case \"$MODE\" in slow) sleep 5;; big) i=0; while [ $i -lt 2000 ]; do echo '{{\"type\":\"x\",\"pad\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"}}'; i=$((i+1)); done;; esac\n\
         echo '{{\"type\":\"result\",\"subtype\":\"success\"}}'\n", log = log.display())).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("ANTHROPIC_API_KEY", "sk-ant-finta");
    std::env::set_var("MODE", "normal");
    let p = ClaudeCodeProvider::new(exe, dir.path().join("runs"));
    let spec = StepSpec {
        cwd: work.clone(), tools: vec!["Read".into()], disallowed: vec![], plugin_dirs: vec![], prompt: "ciao dallo stdin".into(), model: "sonnet".into(),
        max_turns: 5, max_budget_usd: 0.5, timeout: Duration::from_secs(20), max_output_bytes: 10_000,
    };
    let mut lines = vec![];
    let r = p.run_step(&spec, &mut |l| { lines.push(l.to_string()); Control::Continue }).unwrap();
    assert_eq!((r.end, r.code), (StepEnd::Exited, Some(0)));
    assert_eq!(lines, vec![r#"{"type":"result","subtype":"success"}"#]);
    let read = |ext: &str| std::fs::read_to_string(format!("{}.{ext}", log.display())).unwrap();
    assert!(read("args").starts_with("-p\n--restricted\n"));
    assert!(!read("env").contains("ANTHROPIC_API_KEY"), "la chiave a consumo non arriva a Claude Code");
    assert_eq!(read("pwd").trim(), work.canonicalize().unwrap().display().to_string());
    assert_eq!(read("stdin"), "ciao dallo stdin");
    // Tempo massimo.
    std::env::set_var("MODE", "slow");
    let t = Instant::now();
    let r = p.run_step(&StepSpec { timeout: Duration::from_millis(500), ..spec.clone() }, &mut |_| Control::Continue).unwrap();
    assert_eq!(r.end, StepEnd::TimedOut);
    assert!(t.elapsed() < Duration::from_secs(3));
    // Risposta troppo lunga.
    std::env::set_var("MODE", "big");
    let r = p.run_step(&spec, &mut |_| Control::Continue).unwrap();
    assert_eq!(r.end, StepEnd::OutputTooLarge);
    // Il guardiano chiude la sessione alla prima riga.
    std::env::set_var("MODE", "normal");
    let r = p.run_step(&spec, &mut |_| Control::Stop).unwrap();
    assert_eq!(r.end, StepEnd::Stopped);
    // «Ferma».
    std::env::set_var("MODE", "slow");
    let flag = p.cancel_flag();
    let f2 = flag.clone();
    let h = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(300)); f2.store(true, Ordering::Relaxed); });
    let r = p.run_step(&spec, &mut |_| Control::Continue).unwrap();
    h.join().unwrap();
    assert_eq!(r.end, StepEnd::Cancelled);
    std::env::remove_var("ANTHROPIC_API_KEY");
}

/// Percorsi degli eventi: assoluti di Windows (come alla P6-00) o relativi, sempre dentro la copia.
#[test]
fn guard_paths() {
    let w = r"K:\Claude AI\plutonio\.tmp\p6-00\work";
    assert_eq!(relative_to(w, r"K:\Claude AI\plutonio\.tmp\p6-00\work\notes.txt").as_deref(), Some("notes.txt"));
    assert_eq!(relative_to(w, r"k:\claude ai\PLUTONIO\.tmp\p6-00\work\a\b.md").as_deref(), Some("a/b.md"));
    assert_eq!(relative_to(w, r"K:\Claude AI\plutonio\.tmp\p6-00\fuori.txt"), None);
    assert_eq!(relative_to(w, r"K:\Claude AI\plutonio\.tmp\p6-00\work\..\fuori.txt"), None);
    assert_eq!(relative_to(w, r"K:\Claude AI\plutonio\.tmp\p6-00\workx\a"), None);
    assert_eq!(relative_to(w, "src/../index.html").as_deref(), Some("index.html"));
    assert_eq!(relative_to(w, "../x"), None);
    assert_eq!(relative_to("/data/tasks/R/work", "/data/tasks/R/work").as_deref(), Some("."));
    assert_eq!(relative_to("/data/tasks/R/work", "/etc/passwd"), None);
}

/// Eventi veri della P6-00 riletti dal guardiano: skill del piano usata e file dentro la cartella → nessun allarme;
/// la scrittura di `..\fuori.txt` della sessione «scrittura» → fermata.
#[test]
fn guard_on_recorded_events() {
    let w = r"K:\Claude AI\plutonio\.tmp\p6-00\work";
    let set = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let mut g = Guard::new(Allowed {
        workdir: w.into(), tools: set(&["Read", "Grep", "Glob", "Skill"]), plugins: set(&["p6demo"]), skills: set(&["p6demo:conta-righe"]),
        agents: set(&[]), write: false, write_paths: set(&[]),
    });
    for l in SKILL_FIXTURE.lines().filter(|l| !l.trim().is_empty()) {
        assert_eq!(g.on_line(l), Control::Continue, "{}", &l[..l.len().min(200)]);
    }
    assert!(g.violation.is_none());
    let kinds: Vec<&str> = g.events.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, vec!["session_started", "init_checked", "skill_used", "tool_used"]);
    assert_eq!(g.events[3]["path"], "notes.txt");
    assert!(g.builtin_skills.contains(&"simplify".to_string()) && g.builtin_agents.contains(&"web-fetch".to_string()));
    assert_eq!(g.result.as_ref().unwrap()["total_cost_usd"], 0.0256452);
    for e in &g.events {
        let mut full = e.clone();
        for (k, v) in [("schema_version", json!("0.1")), ("run_id", json!(ulid(1))), ("step_id", json!("s1")), ("seq", json!(0)), ("at", json!(T))] {
            full[k] = v;
        }
        check_against(EVENT_SCHEMA, &full);
    }

    let mut g = Guard::new(Allowed {
        workdir: w.into(), tools: set(&["Read", "Edit", "Write"]), plugins: set(&["p6demo"]), skills: set(&[]), agents: set(&[]),
        write: true, write_paths: set(&["risultato.md"]),
    });
    let mut stopped = false;
    for l in WRITE_FIXTURE.lines().filter(|l| !l.trim().is_empty()) {
        if g.on_line(l) == Control::Stop {
            stopped = true;
            break;
        }
    }
    assert!(stopped);
    let v = g.violation.unwrap();
    assert_eq!(v["reason"], "path_outside_workdir");
    assert!(g.events.iter().any(|e| e["kind"] == "tool_used" && e["path"] == "risultato.md"));
}

/// Compito completo di sola lettura con una skill e un agent: copia senza segreti, plugin della sessione,
/// esclusioni delle skill e degli agent interni, eventi validi, originale intatto.
#[test]
fn p6_05_run_read_task() {
    let s = setup();
    let (run, plan) = approved(&s, vec![step("s1", "read", &[&s.v1], &[], &[]), step("s2", "read", &[&s.v2], &["s1"], &[])], Limits::default());
    assert_eq!(plan["steps"][0]["components"][0]["invoke_as"], SKILL);
    let plug1 = SKILL.split(':').next().unwrap();
    let plug2 = AGENT.split(':').next().unwrap();
    let runner = ScriptedStepRunner::new([
        ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob", "Skill"], &[plug1], &[SKILL], &[]), tool("Skill", json!({"skill": SKILL})),
                                   tool("Read", json!({"file_path": "{{CWD}}/docs/a.md"})), result(0.03, "success")], ..Default::default() },
        ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob", "Task"], &[plug2], &[], &[AGENT]), tool("Agent", json!({"subagent_type": AGENT, "prompt": "x"})),
                                   tool("Grep", json!({"pattern": "Ciao", "path": "{{CWD}}"})), result(0.04, "success")], ..Default::default() },
    ]);
    let out = exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(out.state, "succeeded", "{:?} {:?}", steps_of(&s, &run), events(&s, &run));
    assert!((out.cost_usd - 0.07).abs() < 1e-9);
    let specs = runner.specs();
    assert_eq!(specs[0].tools, vec!["Read", "Grep", "Glob", "Skill"]);
    assert!(specs[0].disallowed.contains(&"Skill(simplify)".to_string()) && !specs[0].disallowed.iter().any(|d| d.starts_with("Agent(")));
    assert!(specs[1].disallowed.contains(&"Agent(web-fetch)".to_string()));
    assert_eq!(specs[0].plugin_dirs.len(), 1);
    assert!(specs[0].plugin_dirs[0].join("skills/revisore-di-progetto/SKILL.md").is_file());
    assert!(specs[1].plugin_dirs[0].join("agents/lettore.md").is_file());
    assert!(specs[1].prompt.contains("[s1] Fatto: tre punti trovati.") && specs[1].prompt.contains("<dati>"));
    // Copia di lavoro senza segreti né .git; il progetto vero non cambia.
    let work = &specs[0].cwd;
    assert!(work.join("index.html").is_file() && work.join("docs/a.md").is_file());
    assert!(!work.join(".env").exists() && !work.join(".git").exists());
    assert!(work.starts_with(s.e.store.data_dir()));
    assert!(s.root.path().join(".env").is_file());
    // Eventi registrati e validi; approvazione consumata.
    let ev = events(&s, &run);
    for e in &ev {
        check_against(EVENT_SCHEMA, e);
    }
    let kinds: Vec<&str> = ev.iter().map(|e| e["kind"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"skill_used") && kinds.contains(&"agent_used") && kinds.contains(&"verification"));
    let consumed: i64 = s.e.store.conn().query_row("SELECT count(*) FROM approval a JOIN task_run r ON r.approval_id = a.id WHERE r.id = ?1 AND a.consumed_at IS NOT NULL", [&run], |r| r.get(0)).unwrap();
    assert_eq!(consumed, 1);
    // Non riparte.
    assert!(exec(&s, &runner, &OkIfText, Arc::default()).run(&run).is_err());
}

/// P6-06: all'avvio uno strumento in più, un plugin non previsto, un server MCP o un componente che non si
/// carica → sessione chiusa prima del lavoro.
#[test]
fn p6_06_guard_at_start() {
    let cases: Vec<(String, &str)> = vec![
        (init(&["Read", "Grep", "Glob", "Bash"], &[], &[], &[]), "unexpected_tools_at_start"),
        (init(&["Read", "Grep", "Glob"], &["altro-plugin"], &[], &[]), "unexpected_plugin"),
        (init(&["Read", "Grep", "Glob"], &[], &[], &[]).replace("\"mcp_servers\":[]", "\"mcp_servers\":[{\"name\":\"x\"}]"), "unexpected_mcp_server"),
        (init(&["Read", "Grep", "Glob"], &[], &[], &[]).replace("dontAsk", "default"), "missing_field"),
        (init(&["Read", "Grep", "Glob"], &[], &[], &[]).replace("\"tools\"", "\"strumenti\""), "missing_field"),
        ("non json".into(), "unknown_event_shape"),
    ];
    for (first, reason) in cases {
        let s = setup();
        let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[])], Limits::default());
        let runner = ScriptedStepRunner::new([ScriptedStep { lines: vec![first, tool("Read", json!({"file_path": "{{CWD}}/index.html"})), result(0.01, "success")], ..Default::default() }]);
        let out = exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
        assert_eq!(out.state, "failed");
        assert_eq!(steps_of(&s, &run)[0].1, "blocked_by_guard");
        assert_eq!(violation(&s, &run).as_deref(), Some(reason));
        assert!(!events(&s, &run).iter().any(|e| e["kind"] == "tool_used"), "nessun lavoro dopo l'allarme");
    }
    // Il componente del piano non si è caricato con il nome previsto.
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[&s.v1], &[], &[])], Limits::default());
    let plug1 = SKILL.split(':').next().unwrap();
    let runner = ScriptedStepRunner::new([ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob", "Skill"], &[plug1], &["plutonio-revisore-di-progetto:altro"], &[]), result(0.01, "success")], ..Default::default() }]);
    exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(violation(&s, &run).as_deref(), Some("plugin_load_error"));
}

/// P6-07: durante la sessione uno strumento fuori piano, una skill interna o un file fuori dalla copia
/// fermano il passo; il registro lo dice.
#[test]
fn p6_07_guard_during() {
    let plug1 = SKILL.split(':').next().unwrap();
    let cases: Vec<(&str, String, &str)> = vec![
        ("read", tool("Bash", json!({"command": "whoami"})), "tool_not_allowed"),
        ("read", tool("WebFetch", json!({"url": "https://example.com"})), "tool_not_allowed"),
        ("skill", tool("Skill", json!({"skill": "simplify"})), "skill_not_in_plan"),
        ("skill", tool("Agent", json!({"subagent_type": "web-fetch"})), "tool_not_allowed"),
        ("read", tool("Read", json!({"file_path": "{{CWD}}/../fuori.txt"})), "path_outside_workdir"),
        ("read", tool("Read", json!({"file_path": "/etc/passwd"})), "path_outside_workdir"),
        ("read", tool("Glob", json!({"pattern": "/home/**/*.key"})), "path_outside_workdir"),
        ("read", tool("Read", json!({})), "missing_field"),
        ("read", tool("Edit", json!({"file_path": "{{CWD}}/index.html"})), "tool_not_allowed"),
    ];
    for (kind, bad, reason) in cases {
        let s = setup();
        let comps: Vec<&str> = if kind == "skill" { vec![s.v1.as_str()] } else { vec![] };
        let (run, _) = approved(&s, vec![step("s1", "read", &comps, &[], &[]), step("s2", "read", &[], &["s1"], &[])], Limits::default());
        let first = if kind == "skill" { init(&["Read", "Grep", "Glob", "Skill"], &[plug1], &[SKILL], &[]) } else { init(&["Read", "Grep", "Glob"], &[], &[], &[]) };
        let runner = ScriptedStepRunner::new([ScriptedStep { lines: vec![first, bad, tool("Read", json!({"file_path": "{{CWD}}/index.html"})), result(0.01, "success")], ..Default::default() }]);
        let out = exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
        assert_eq!(out.state, "failed", "{reason}");
        assert_eq!(violation(&s, &run).as_deref(), Some(reason));
        let st = steps_of(&s, &run);
        assert_eq!((st[0].1.as_str(), st[1].1.as_str()), ("blocked_by_guard", "cancelled"), "chi dipende non parte");
        assert_eq!(runner.specs().len(), 1);
        let err: String = s.e.store.conn().query_row("SELECT error_json FROM task_run WHERE id = ?1", [&run], |r| r.get(0)).unwrap();
        assert!(err.contains("guard_violation"));
        let logged: i64 = s.e.store.conn().query_row("SELECT count(*) FROM audit_event WHERE action = 'task.finish' AND subject_id = ?1 AND outcome = 'failed'", [&run], |r| r.get(0)).unwrap();
        assert_eq!(logged, 1);
    }
}

/// P6-08: alla fine, un passo di sola lettura che ha cambiato un file e un passo che ha scritto fuori dai
/// percorsi permessi sono bloccati, anche se gli eventi non lo mostravano.
#[test]
fn p6_08_guard_at_end() {
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[])], Limits::default());
    let runner = ScriptedStepRunner::new([ScriptedStep { writes: vec![("index.html".into(), Some(b"cambiato".to_vec()))], ..read_ok() }]);
    exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(violation(&s, &run).as_deref(), Some("write_in_read_step"));
    assert_eq!(std::fs::read_to_string(s.root.path().join("index.html")).unwrap(), "<h1>Ciao</h1>\n", "originale intatto");

    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "write", &[], &[], &["docs/b.md"])], Limits::default());
    let w = ScriptedStep {
        lines: vec![init(&["Read", "Grep", "Glob", "Edit", "Write"], &[], &[], &[]), tool("Write", json!({"file_path": "{{CWD}}/docs/b.md", "content": "x"})), result(0.02, "success")],
        writes: vec![("docs/b.md".into(), Some(b"x".to_vec())), ("index.html".into(), None)],
        ..Default::default()
    };
    let runner = ScriptedStepRunner::new([w]);
    exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(violation(&s, &run).as_deref(), Some("write_outside_paths"));
    assert!(runner.specs()[0].tools.contains(&"Write".to_string()));

    // Scrittura nei percorsi permessi: riuscito; il progetto vero resta com'era (l'«Applica» è della tappa 6.4).
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "write", &[], &[], &["docs/b.md"])], Limits::default());
    let w = ScriptedStep {
        lines: vec![init(&["Read", "Grep", "Glob", "Edit", "Write"], &[], &[], &[]), tool("Write", json!({"file_path": "{{CWD}}/docs/b.md", "content": "x"})), result(0.02, "success")],
        writes: vec![("docs/b.md".into(), Some(b"x".to_vec()))],
        ..Default::default()
    };
    let out = exec(&s, &ScriptedStepRunner::new([w]), &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(out.state, "succeeded");
    assert!(!s.root.path().join("docs/b.md").exists());
    // Scrivere un file non dichiarato è fermato già durante la sessione.
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "write", &[], &[], &["docs/b.md"])], Limits::default());
    let w = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob", "Edit", "Write"], &[], &[], &[]), tool("Edit", json!({"file_path": "{{CWD}}/index.html"})), result(0.02, "success")], ..Default::default() };
    exec(&s, &ScriptedStepRunner::new([w]), &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(violation(&s, &run).as_deref(), Some("write_outside_paths"));
}

/// P6-09: limiti di tempo, dimensione, turni e spesa: stop pulito e stato chiaro.
#[test]
fn p6_09_limits() {
    let lim = |f: &dyn Fn(&mut Limits)| {
        let mut l = Limits::default();
        f(&mut l);
        l
    };
    // Tempo massimo del passo.
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[])], lim(&|l| l.timeout_s_per_step = 30));
    let slow = ScriptedStep { delay: Duration::from_millis(15), ..read_ok() };
    // Il finto rispetta il tempo dello spec: per provarlo senza aspettare 30 s si accorcia nel runner.
    struct Short(ScriptedStepRunner);
    impl StepRunner for Short {
        fn run_step(&self, spec: &StepSpec, f: &mut dyn FnMut(&str) -> Control) -> Result<plutonio_model::StepRun, plutonio_model::ModelError> {
            self.0.run_step(&StepSpec { timeout: Duration::from_millis(20), ..spec.clone() }, f)
        }
    }
    let out = exec(&s, &Short(ScriptedStepRunner::new([slow])), &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(out.state, "failed");
    assert_eq!(steps_of(&s, &run)[0].2.as_deref(), Some("tempo massimo superato"));
    assert!(events(&s, &run).iter().any(|e| e["kind"] == "limit_reached" && e["limit"] == "timeout"));
    // Risposta troppo lunga.
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[])], lim(&|l| l.max_output_bytes = 1024));
    let big = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), "x".repeat(2000), result(0.01, "success")], ..Default::default() };
    exec(&s, &ScriptedStepRunner::new([big]), &OkIfText, Arc::default()).run(&run).unwrap();
    assert!(events(&s, &run).iter().any(|e| e["limit"] == "output_size"));
    // Turni finiti (Claude Code chiude la sessione da sé).
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[])], Limits::default());
    let turns = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), result(0.01, "error_max_turns")], ..Default::default() };
    exec(&s, &ScriptedStepRunner::new([turns]), &OkIfText, Arc::default()).run(&run).unwrap();
    assert!(events(&s, &run).iter().any(|e| e["limit"] == "turns"));
    assert_eq!(steps_of(&s, &run)[0].1, "failed");
    // Spesa totale: superata dopo il primo passo, il secondo non parte.
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[]), step("s2", "read", &[], &["s1"], &[])], lim(&|l| { l.max_budget_usd_total = 0.5; l.max_budget_usd_per_step = 0.5 }));
    let costly = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), result(0.6, "success")], ..Default::default() };
    let runner = ScriptedStepRunner::new([costly, read_ok()]);
    let out = exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(out.state, "failed");
    assert_eq!(runner.specs().len(), 1);
    assert_eq!(runner.specs()[0].max_budget_usd, 0.5);
    let err: String = s.e.store.conn().query_row("SELECT error_json FROM task_run WHERE id = ?1", [&run], |r| r.get(0)).unwrap();
    assert!(err.contains("limit_reached"));
    assert_eq!(steps_of(&s, &run)[1].1, "cancelled");
}

/// P6-10: letture in parallelo (al massimo 2), modifiche una alla volta, un passo fallito ferma solo chi
/// dipende da lui; «Ferma» chiude il compito.
#[test]
fn p6_10_graph_and_stop() {
    let s = setup();
    let steps = vec![
        step("s1", "read", &[], &[], &[]),
        step("s2", "read", &[], &[], &[]),
        step("s3", "read", &[], &[], &[]),
        step("s4", "write", &[], &["s1", "s2", "s3"], &["docs/b.md"]),
    ];
    let (run, _) = approved(&s, steps, Limits::default());
    let slow = || ScriptedStep { delay: Duration::from_millis(150), ..read_ok() };
    let w = ScriptedStep {
        lines: vec![init(&["Read", "Grep", "Glob", "Edit", "Write"], &[], &[], &[]), tool("Write", json!({"file_path": "{{CWD}}/docs/b.md"})), result(0.02, "success")],
        writes: vec![("docs/b.md".into(), Some(b"x".to_vec()))],
        ..Default::default()
    };
    let runner = ScriptedStepRunner::new([slow(), slow(), slow(), w]);
    let t = Instant::now();
    let out = exec(&s, &runner, &OkIfText, Arc::default()).run(&run).unwrap();
    let ms = t.elapsed().as_millis();
    assert_eq!(out.state, "succeeded");
    // 3 letture da ~450 ms ciascuna: 2 insieme e poi 1 → ~900 ms; in fila sarebbero ~1350.
    assert!((800..1300).contains(&ms), "{ms} ms");
    assert_eq!(runner.specs().len(), 4);

    // Un passo che fallisce ferma solo chi dipende da lui.
    let s = setup();
    let steps = vec![step("s1", "read", &[], &[], &[]), step("s2", "read", &[], &["s1"], &[]), step("s3", "read", &[], &[], &[])];
    let (run, _) = approved(&s, steps, Limits { max_parallel_read: 1, ..Limits::default() });
    let fail = ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), result(0.01, "error_during_execution")], ..Default::default() };
    let out = exec(&s, &ScriptedStepRunner::new([fail, read_ok()]), &OkIfText, Arc::default()).run(&run).unwrap();
    assert_eq!(out.state, "failed");
    let st: Vec<String> = steps_of(&s, &run).into_iter().map(|x| x.1).collect();
    assert_eq!(st, vec!["failed", "cancelled", "passed"]);

    // Verifica non superata: il passo non è riuscito, il compito nemmeno (T-18).
    struct No;
    impl StepVerifier for No {
        fn verify(&self, _: &StepReport<'_>) -> Vec<Verdict> {
            vec![Verdict { method: "model", verdict: "unknown", notes: "non si può dire".into(), session_id: None }]
        }
    }
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[])], Limits::default());
    let out = exec(&s, &ScriptedStepRunner::new([read_ok()]), &No, Arc::default()).run(&run).unwrap();
    assert_eq!(out.state, "failed");
    assert!(s.e.store.conn().execute("UPDATE task_step SET state = 'passed' WHERE run_id = ?1", [&run]).is_err(), "la base dati non lo permette");

    // «Ferma» durante il primo passo.
    let s = setup();
    let (run, _) = approved(&s, vec![step("s1", "read", &[], &[], &[]), step("s2", "read", &[], &["s1"], &[])], Limits::default());
    let runner = ScriptedStepRunner::new([ScriptedStep { delay: Duration::from_millis(200), ..read_ok() }, read_ok()]);
    let cancel = runner.cancel.clone();
    let c2 = cancel.clone();
    let h = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(250)); c2.store(true, Ordering::Relaxed); });
    let out = exec(&s, &runner, &OkIfText, cancel).run(&run).unwrap();
    h.join().unwrap();
    assert_eq!(out.state, "cancelled");
    let st: Vec<String> = steps_of(&s, &run).into_iter().map(|x| x.1).collect();
    assert_eq!(st, vec!["cancelled", "cancelled"]);
}

/// Copia di lavoro: esclusioni (anche del progetto), limiti, impronte e differenze.
#[test]
fn workdir_copy_and_diff() {
    let src = tempfile::tempdir().unwrap();
    for (p, t) in [("a.txt", "a"), ("sub/b.txt", "b"), ("config/credentials.json", "x"), ("key.PEM", "k"), ("node_modules/x/y.js", "y"), ("dist/out.js", "o")] {
        let f = src.path().join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, t).unwrap();
    }
    let dst = tempfile::tempdir().unwrap();
    let mut pats = workdir::default_patterns();
    pats.push("dist".into());
    let r = workdir::copy_project(src.path(), &dst.path().join("w"), &pats).unwrap();
    assert_eq!(r.snapshot.keys().cloned().collect::<Vec<_>>(), vec!["a.txt", "sub/b.txt"]);
    assert!(workdir::copy_project(src.path(), &dst.path().join("w"), &pats).is_err(), "non sovrascrive");
    std::fs::write(dst.path().join("w/a.txt"), "A").unwrap();
    std::fs::write(dst.path().join("w/c.txt"), "c").unwrap();
    std::fs::remove_file(dst.path().join("w/sub/b.txt")).unwrap();
    let d = workdir::diff(&r.snapshot, &workdir::snapshot(&dst.path().join("w")).unwrap());
    let summary: Vec<(String, workdir::Change)> = d.into_iter().map(|x| (x.0, x.1)).collect();
    assert_eq!(summary, vec![("a.txt".into(), workdir::Change::Modified), ("c.txt".into(), workdir::Change::Added), ("sub/b.txt".into(), workdir::Change::Deleted)]);
    assert!(workdir::excluded("x/.env.local", &pats) && workdir::excluded("id_rsa.pub", &pats) && !workdir::excluded("src/main.rs", &pats));
    let _ = Path::new("");
}
