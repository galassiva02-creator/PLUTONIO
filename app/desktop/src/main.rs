//! Plutonio — finestra desktop. Strato sottile: un solo comando, `ipc`, che passa la richiesta al core.
//! Qui non c'è logica di dominio, nessun accesso alla rete e nessun avvio di processi.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

struct Core(Mutex<Result<App, AppError>>);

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

#[tauri::command]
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
    let core = data_dir().and_then(|dir| App::open(&dir)).map(|mut app| {
        // L'unico accesso alla rete: GitHub, in sola lettura, senza credenziali.
        app.set_remote(std::sync::Arc::new(plutonio_fetch::GithubFetcher::new()));
        app
    });
    tauri::Builder::default()
        // Solo la finestra «Apri» del sistema, per scegliere cartella o .zip (permesso dialog:allow-open).
        .plugin(tauri_plugin_dialog::init())
        .manage(Core(Mutex::new(core)))
        .invoke_handler(tauri::generate_handler![ipc])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di Plutonio");
}
