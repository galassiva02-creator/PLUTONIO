//! P7-18 (T-25) — Second Brain senza rete sul PC (Fase 7, tappa 7.7). Riusa la cartella della P7-17 (copia dei dati
//! con il modello già scaricato). Con la rete staccata: ricerca per parole e per significato funzionano; la domanda
//! a Claude non parte e l'app dice perché.
//! Uso: cargo run --offline --release -p plutonio-orchestrator --example p7_18 -- <claude.exe> <cartella P7-17> <rapporto.json> <onnxruntime.dll>
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_builder::host::Host;
use plutonio_core::ipc::App;
use plutonio_installer::host::InstallHost;
use plutonio_model::ClaudeCodeProvider;
use plutonio_orchestrator::host::{TaskEngine, TaskHost};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 4 {
        eprintln!("uso: p7_18 <claude.exe> <cartella P7-17> <rapporto.json> <onnxruntime.dll>");
        std::process::exit(2);
    }
    let base = PathBuf::from(&a[1]);
    let data = base.join("data");
    let mut checks: Vec<Value> = vec![];
    let mut failed = 0;
    let mut add = |name: &str, ok: bool, detail: String| {
        println!("{}  {name}  {detail}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            failed += 1;
        }
        checks.push(json!({"name": name, "ok": ok, "detail": detail}));
    };
    let app = App::open(&data).expect("apertura della copia dei dati della P7-17");
    let claude = Arc::new(ClaudeCodeProvider::new(PathBuf::from(&a[0]), data.join("tasks").join("calls")));
    let engine = TaskEngine { cancel: claude.cancel_flag(), model: claude.clone(), runner: claude.clone() };
    let mut install = InstallHost::new(Host::new(app, None));
    install.profile_override = Some(base.join("profilo"));
    let tasks = TaskHost::new(install, Some(engine));
    let model = tasks.model();
    // Nessuno scaricamento possibile: getter assente.
    let mut h = BrainHost::new(tasks, model, None, EmbedSource::Onnx { runtime: Some(PathBuf::from(&a[3])) });
    let mut call = |c: &str, args: Value| h.handle(&json!({"command": c, "args": args}));

    let projects = call("project_list", json!({})).unwrap_or_default();
    let pid = projects.as_array().into_iter().flatten().find(|p| p["name"] == "Prova P7-17 (Forno Rossi)").and_then(|p| p["id"].as_str()).map(String::from);
    add("progetto della P7-17 trovato", pid.is_some(), String::new());
    let Some(pid) = pid else { std::process::exit(1) };
    let st = call("brain_status", json!({"project_id": pid})).unwrap_or_default();
    add("ricerca per significato attiva senza rete", st["semantic_active"] == true, format!("{}", st["semantic_problem"]));
    let mut searches = vec![];
    for (q, expected, by) in [("fornitori farina", "fornitori.md", "words"), ("come si torna indietro se un'installazione va male", "backup.md", "meaning"), ("a che ora apre la panetteria", "orari.md", "meaning")] {
        let t = Instant::now();
        let r = call("brain_search", json!({"project_id": pid, "query": q, "limit": 5})).unwrap_or_default();
        let ms = t.elapsed().as_millis();
        let ok = r["results"].as_array().into_iter().flatten().take(3).any(|x| x["title"] == expected && x["matched_by"].as_array().is_some_and(|m| m.iter().any(|v| v == by)));
        add(&format!("senza rete, «{q}» trova {expected} ({by})"), ok, format!("{ms} ms"));
        searches.push(json!({"query": q, "ms": ms, "top": r["results"].as_array().map(|x| x.iter().take(3).map(|y| y["title"].clone()).collect::<Vec<_>>())}));
    }
    let t = Instant::now();
    let asked = call("brain_ask", json!({"project_id": pid, "question": "Che cosa devo fare prima di installare un plugin?"}));
    let outcome = match asked {
        Err(e) => json!({"error": e.message}),
        Ok(_) => {
            h.wait(Duration::from_secs(300));
            h.handle(&json!({"command": "brain_job", "args": {}})).unwrap_or_default()
        }
    };
    let msg = outcome["error"]["message"].as_str().or(outcome["error"].as_str()).unwrap_or("").to_string();
    add("la domanda non riesce e l'app dice perché", !msg.is_empty() && outcome["result"].is_null(), format!("{} s: {msg}", t.elapsed().as_secs()));
    let state: String = h.inner().inner().inner().app().store().conn()
        .query_row("SELECT state FROM brain_question ORDER BY created_at DESC LIMIT 1", [], |r| r.get(0)).unwrap_or_default();
    add("domanda registrata come non riuscita", state == "failed", state);
    let report = json!({"ok": failed == 0, "searches": searches, "question": outcome, "checks": checks});
    std::fs::write(&a[2], serde_json::to_string_pretty(&report).unwrap()).unwrap();
    std::process::exit(if failed == 0 { 0 } else { 1 });
}
