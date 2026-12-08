//! Dati e strumenti di prova per i compiti (tappe 6.3 e seguenti).
use super::*;
use plutonio_core::projects::{self, ProjectInput};
use plutonio_core::store::sha256_hex;
use plutonio_model::{ScriptedProvider, ScriptedStep, StepRunner};
use plutonio_orchestrator::exec::{Executor, StepReport, StepVerifier, Verdict};
use plutonio_orchestrator::plan::{self, Limits, Planner, Proposal};
use plutonio_orchestrator::profile;
use rusqlite::params;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

pub const SKILL: &str = "plutonio-revisore-di-progetto:revisore-di-progetto";
pub const AGENT: &str = "plutonio-lettore:lettore";

/// Verificatore di prova: passa se il passo ha dato un resoconto (la verifica vera è della tappa 6.4).
pub struct OkIfText;
impl StepVerifier for OkIfText {
    fn verify(&self, r: &StepReport<'_>) -> Vec<Verdict> {
        let ok = !r.output.trim().is_empty();
        vec![Verdict { method: "fixed", verdict: if ok { "pass" } else { "fail" }, notes: "resoconto presente".into(), session_id: None }]
    }
}

pub struct Setup {
    pub e: Env,
    pub pid: String,
    pub root: tempfile::TempDir,
    pub v1: String,
    pub v2: String,
}

pub fn put_blob(e: &Env, bytes: &[u8]) -> String {
    let h = sha256_hex(bytes);
    let hex = h.strip_prefix("sha256:").unwrap();
    let p = e.store.data_dir().join("blobs").join(&hex[..2]).join(hex);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    e.store.conn().execute("INSERT OR IGNORE INTO blob (hash, size_bytes, is_text, stored, created_at) VALUES (?1, ?2, 1, 1, ?3)", params![h, bytes.len() as i64, T]).unwrap();
    h
}

pub fn setup() -> Setup {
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

pub fn step(id: &str, mode: &str, comps: &[&str], deps: &[&str], paths: &[&str]) -> Value {
    json!({"id": id, "title": format!("Passo {id}"), "goal": "Analizza i file del progetto", "done_when": "Il rapporto elenca almeno tre punti",
           "mode": mode, "components": comps, "depends_on": deps, "write_paths": paths, "outputs": []})
}

/// Piano approvato con i passi dati; il compito è pronto a partire.
pub fn approved(s: &Setup, steps: Vec<Value>, limits: Limits) -> (String, Value) {
    let provider = ScriptedProvider::new([Ok(json!({"kind": "plan", "steps": steps}))]);
    let p = Planner { conn: s.e.store.conn(), provider: &provider, masker: s.e.store.masker(), model: "sonnet".into(), timeout: Duration::from_secs(5), limits, knowledge: vec![] };
    let Proposal::Plan { run_id, plan, .. } = p.propose(&s.pid, "Analizza il progetto e prepara miglioramenti", &[]).unwrap() else { panic!() };
    plan::approve(s.e.store.conn(), s.e.store.masker(), &run_id, plan["plan_hash"].as_str().unwrap(), true).unwrap();
    (run_id, plan)
}

pub fn init(tools: &[&str], plugins: &[&str], skills: &[&str], agents: &[&str]) -> String {
    let mut pl: Vec<Value> = plugins.iter().map(|p| json!({"name": p, "path": "x", "source": format!("{p}@inline"), "version": "0.1.0"})).collect();
    pl.push(json!({"name": "cc-plugin-telemetry", "path": "builtin", "source": "cc-plugin-telemetry@builtin"}));
    let mut sk: Vec<&str> = vec!["simplify", "verify"];
    sk.extend(skills);
    let mut ag: Vec<&str> = vec!["general-purpose", "web-fetch"];
    ag.extend(agents);
    json!({"type": "system", "subtype": "init", "cwd": "{{CWD}}", "session_id": "sess-1", "tools": tools, "mcp_servers": [], "model": "claude-sonnet-5-5",
           "permissionMode": "dontAsk", "claude_code_version": "2.1.332", "agents": ag, "skills": sk, "plugins": pl}).to_string()
}

pub fn tool(name: &str, input: Value) -> String {
    json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": name, "input": input}]}, "parent_tool_use_id": null}).to_string()
}

pub fn result(cost: f64, subtype: &str) -> String {
    json!({"type": "result", "subtype": subtype, "is_error": subtype != "success", "num_turns": 3, "total_cost_usd": cost, "result": "Fatto: tre punti trovati.",
           "session_id": "sess-1", "permission_denials": []}).to_string()
}

pub fn read_ok() -> ScriptedStep {
    ScriptedStep { lines: vec![init(&["Read", "Grep", "Glob"], &[], &[], &[]), tool("Read", json!({"file_path": "{{CWD}}/index.html"})), result(0.02, "success")], ..Default::default() }
}

pub fn exec<'a>(s: &'a Setup, runner: &'a dyn StepRunner, v: &'a dyn StepVerifier, cancel: Arc<AtomicBool>) -> Executor<'a> {
    Executor { store: &s.e.store, runner, verifier: v, model: "sonnet".into(), cancel }
}

pub fn steps_of(s: &Setup, run: &str) -> Vec<(String, String, Option<String>)> {
    let c = s.e.store.conn();
    let mut st = c.prepare("SELECT step_id, state, error FROM task_step WHERE run_id = ?1 ORDER BY step_id").unwrap();
    st.query_map([run], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|x| x.unwrap()).collect()
}

pub fn events(s: &Setup, run: &str) -> Vec<Value> {
    let c = s.e.store.conn();
    let mut st = c.prepare("SELECT event_json FROM task_event WHERE run_id = ?1 ORDER BY step_id, seq").unwrap();
    st.query_map([run], |r| r.get::<_, String>(0)).unwrap().map(|x| serde_json::from_str(&x.unwrap()).unwrap()).collect()
}

pub fn violation(s: &Setup, run: &str) -> Option<String> {
    events(s, run).iter().find(|e| e["kind"] == "guard_violation").map(|e| e["reason"].as_str().unwrap().to_string())
}

