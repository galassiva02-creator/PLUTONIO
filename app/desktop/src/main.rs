//! Plutonio — finestra desktop. Strato sottile: un solo comando, `ipc`, che passa la richiesta al core.
//! Qui non c'è logica di dominio e nessun accesso alla rete. L'unico processo esterno è `claude`,
//! avviato solo da `plutonio-model`, per il Builder (ADR-011), per l'installatore (Fase 5, comandi `claude plugin`)
//! e per i compiti dell'orchestratore (Fase 6, sessioni `claude -p --restricted`).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use plutonio_builder::host::{Engine, Host};
use plutonio_core::ipc::App;
use plutonio_installer::host::InstallHost;
use plutonio_orchestrator::host::{TaskEngine, TaskHost};
use plutonio_core::{AppError, ErrorCode};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

struct Core(Mutex<Result<TaskHost, AppError>>);

/// Cartella dei dati: `%LOCALAPPDATA%\dev.plutonio.app\data`, separata dalla cartella in cui Windows
/// installa il programma. `PLUTONIO_DATA_DIR` la sostituisce (serve alle prove).
fn data_dir() -> Result<PathBuf, AppError> {
    if let Some(dir) = std::env::var_os("PLUTONIO_DATA_DIR") {
        return Ok(PathBuf::from(dir));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("dev.plutonio.app").join("data"))
        .ok_or_else(|| AppError::new(ErrorCode::IoDenied, "Non trovo la cartella dei dati dell'utente."))
}

/// Claude Code: prima nel PATH, poi nella cartella dove lo mette il suo installatore
/// (`%USERPROFILE%\\.local\\bin`, vista sul PC di Valerio il 7 dicembre 2026).
fn claude_exe() -> Option<PathBuf> {
    plutonio_model::find_claude(std::env::var_os("PATH").as_deref()).or_else(|| {
        let p = PathBuf::from(std::env::var_os("USERPROFILE")?).join(".local").join("bin").join("claude.exe");
        p.is_file().then_some(p)
    })
}

/// `async`: Tauri la esegue fuori dal thread della finestra, così l'interfaccia non si blocca
/// mentre il core lavora (le azioni lunghe del Builder sono comunque in sottofondo).
#[tauri::command(async)]
fn ipc(state: State<'_, Core>, request: Value) -> Result<Value, AppError> {
    let mut guard = state
        .0
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal, "Errore interno: riavvia Plutonio."))?;
    match guard.as_mut() {
        Ok(app) => app.handle(&request),
        // Se l'archivio non si è aperto, ogni richiesta restituisce il motivo.
        Err(e) => Err(e.clone()),
    }
}

fn main() {
    let core = data_dir().and_then(|dir| {
        let mut app = App::open(&dir)?;
        // L'unico accesso alla rete: GitHub, in sola lettura, senza credenziali.
        app.set_remote(std::sync::Arc::new(plutonio_fetch::GithubFetcher::new()));
        let exe = claude_exe();
        let engine = exe.clone().map(|exe| Engine::claude(exe, &dir));
        // Compiti (Fase 6): un'istanza a parte, con il proprio «Ferma».
        let tasks = exe.map(|exe| TaskEngine::claude(exe, &dir));
        Ok(TaskHost::new(InstallHost::new(Host::new(app, engine)), tasks))
    });
    tauri::Builder::default()
        // Solo la finestra «Apri» del sistema, per scegliere cartella o .zip (permesso dialog:allow-open).
        .plugin(tauri_plugin_dialog::init())
        .manage(Core(Mutex::new(core)))
        .invoke_handler(tauri::generate_handler![ipc])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di Plutonio");
}
