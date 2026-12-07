// Prova usa-e-getta (Fase 0): shell Tauri 2 con SQLite FTS5 e processi esterni ammessi da elenco.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rusqlite::{params, Connection};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};

/// Unici programmi che il frontend può far avviare (sempre e solo con `--version`).
const ALLOWED_PROGRAMS: &[&str] = &["git", "claude"];

/// Vocabolario identico a electron-app/main.js.
const WORDS: [&str; 64] = [
    "plugin", "skill", "agente", "memoria", "orchestratore", "sicurezza", "permesso", "catalogo",
    "versione", "manifest", "hook", "server", "strumento", "progetto", "analisi", "verifica",
    "conflitto", "duplicato", "compatibile", "installazione", "rimozione", "aggiornamento", "licenza", "fonte",
    "repository", "documento", "ricerca", "indice", "grafo", "nodo", "relazione", "evento",
    "workflow", "prompt", "contesto", "modello", "risposta", "domanda", "utente", "sessione",
    "profilo", "configurazione", "cartella", "file", "percorso", "comando", "processo", "risultato",
    "errore", "avviso", "registro", "audit", "policy", "rischio", "sandbox", "rete",
    "token", "costo", "tempo", "qualita", "test", "prova", "dati", "schema",
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchHit {
    id: i64,
    title: String,
    snippet: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchResult {
    hits: Vec<SearchHit>,
    total: i64,
    backend_ms: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ToolResult {
    program: String,
    ok: bool,
    exit_code: Option<i32>,
    stdout: String,
    stderr: String,
    backend_ms: f64,
}

struct AppState {
    db: Mutex<Connection>,
    bench_out: Option<PathBuf>,
    process_start_epoch_ms: f64,
    db_init_ms: f64,
    ready_epoch_ms: Mutex<Option<f64>>,
}

fn epoch_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs_f64() * 1000.0
}

fn build_db() -> rusqlite::Result<Connection> {
    let dir = std::env::var_os("PLUTONIO_DB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("shellcmp-tauri.db");
    for suffix in ["", "-wal", "-shm"] {
        let mut p = path.clone().into_os_string();
        p.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
    let mut conn = Connection::open(&path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; CREATE VIRTUAL TABLE docs USING fts5(title, body);")?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare("INSERT INTO docs(rowid, title, body) VALUES (?1, ?2, ?3)")?;
        let mut x: u32 = 2_463_534_242; // xorshift32, stesso seme di Electron
        for i in 1..=2000u32 {
            let mut body = String::with_capacity(300);
            for w in 0..30 {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                if w > 0 {
                    body.push(' ');
                }
                body.push_str(WORDS[(x % 64) as usize]);
            }
            stmt.execute(params![i, format!("Documento {i}"), body])?;
        }
    }
    tx.commit()?;
    Ok(conn)
}

/// Ogni parola diventa una stringa FTS5 tra virgolette: nessuna sintassi FTS dall'utente.
fn fts_query(q: &str) -> String {
    q.split_whitespace()
        .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ")
}

#[tauri::command]
fn search(state: State<'_, AppState>, query: String) -> Result<SearchResult, String> {
    let t = Instant::now();
    let m = fts_query(&query);
    if m.is_empty() {
        return Ok(SearchResult { hits: vec![], total: 0, backend_ms: 0.0 });
    }
    let db = state.db.lock().map_err(|e| e.to_string())?;
    let total: i64 = db
        .query_row("SELECT count(*) FROM docs WHERE docs MATCH ?1", [&m], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    let mut stmt = db
        .prepare_cached(
            "SELECT rowid, title, snippet(docs, 1, '[', ']', '…', 10) FROM docs \
             WHERE docs MATCH ?1 ORDER BY rank LIMIT 20",
        )
        .map_err(|e| e.to_string())?;
    let hits = stmt
        .query_map([&m], |r| Ok(SearchHit { id: r.get(0)?, title: r.get(1)?, snippet: r.get(2)? }))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(SearchResult { hits, total, backend_ms: t.elapsed().as_secs_f64() * 1000.0 })
}

#[tauri::command(async)]
fn run_tool(name: String) -> Result<ToolResult, String> {
    if !ALLOWED_PROGRAMS.contains(&name.as_str()) {
        return Err(format!("programma non ammesso: {name}"));
    }
    let t = Instant::now();
    let mut cmd = std::process::Command::new(&name);
    cmd.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let r = match cmd.output() {
        Ok(o) => ToolResult {
            program: name,
            ok: o.status.success(),
            exit_code: o.status.code(),
            stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
            backend_ms: 0.0,
        },
        Err(e) => ToolResult {
            program: name,
            ok: false,
            exit_code: None,
            stdout: String::new(),
            stderr: e.to_string(),
            backend_ms: 0.0,
        },
    };
    Ok(ToolResult { backend_ms: t.elapsed().as_secs_f64() * 1000.0, ..r })
}

#[tauri::command]
fn bench_mode(state: State<'_, AppState>) -> bool {
    state.bench_out.is_some()
}

#[tauri::command]
fn mark_ready(state: State<'_, AppState>) {
    *state.ready_epoch_ms.lock().unwrap() = Some(epoch_ms());
}

#[tauri::command]
fn bench_done(app: AppHandle, state: State<'_, AppState>, results: serde_json::Value) -> Result<(), String> {
    if let Some(p) = &state.bench_out {
        let v = serde_json::json!({
            "shell": "tauri",
            "processStartEpochMs": state.process_start_epoch_ms,
            "readyEpochMs": *state.ready_epoch_ms.lock().unwrap(),
            "dbInitMs": state.db_init_ms,
            "results": results,
        });
        std::fs::write(p, serde_json::to_vec_pretty(&v).unwrap()).map_err(|e| e.to_string())?;
    }
    app.exit(0);
    Ok(())
}

fn main() {
    let process_start_epoch_ms = epoch_ms();
    let args: Vec<String> = std::env::args().collect();
    let bench_out = args
        .iter()
        .position(|a| a == "--bench")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let t = Instant::now();
    let db = build_db().expect("creazione del database FTS5");
    let db_init_ms = t.elapsed().as_secs_f64() * 1000.0;

    tauri::Builder::default()
        .manage(AppState {
            db: Mutex::new(db),
            bench_out,
            process_start_epoch_ms,
            db_init_ms,
            ready_epoch_ms: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![search, run_tool, bench_mode, mark_ready, bench_done])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di Tauri");
}
