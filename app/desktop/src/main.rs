//! Plutonio — finestra desktop. Strato sottile: un solo comando, `ipc`, che passa la richiesta al core.
//! Qui non c'è logica di dominio e nessun accesso alla rete. L'unico processo esterno è `claude`,
//! avviato solo da `plutonio-model`, per il Builder (ADR-011), per l'installatore (Fase 5, comandi `claude plugin`)
//! e per i compiti dell'orchestratore (Fase 6, sessioni `claude -p --restricted`).
//! Fase 7: Second Brain. Rete in più solo verso Hugging Face, per scaricare una volta il modello locale, con la
//! conferma di Valerio e le impronte fissate (`plutonio-fetch`); la libreria ONNX Runtime viaggia con l'app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use plutonio_builder::host::{Engine, Host};
use plutonio_core::ipc::App;
use plutonio_installer::host::InstallHost;
use plutonio_brain::host::{BrainHost, EmbedSource, Getter};
use plutonio_ecosystem::EcoHost;
use plutonio_orchestrator::host::{TaskEngine, TaskHost};
use plutonio_core::{AppError, ErrorCode};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use parking_lot::FairMutex;
use std::sync::Arc;
use tauri::path::BaseDirectory;
use tauri::{Manager, State};

type Eco = Result<EcoHost<BrainHost<TaskHost>>, AppError>;

/// Due istanze del core sugli stessi dati (SQLite in WAL): `ui` per le schermate, `work` per «Ripara» /
/// «Prepara tutto» e per le verifiche della panoramica, i cui passi durano anche decine di secondi
/// (prendere da GitHub, installare in Claude Code, provare i connettori). Così le schermate non aspettano:
/// sul PC di Valerio, 2026-12-08, l'app restava ferma cambiando sezione durante «Ripara».
/// `FairMutex`: le richieste sulla stessa istanza aspettano in fila.
/// 1.8.4: `quick` per le letture brevi (`plutonio_ecosystem::QUICK_COMMANDS`), che così non aspettano in fila
/// dietro le richieste di `ui` che chiamano Claude Code.
struct Core {
    ui: FairMutex<Eco>,
    work: FairMutex<Eco>,
    quick: FairMutex<Eco>,
}

// I comandi lunghi che girano sull'istanza `work` (lo stato del lavoro in corso vive lì): l'elenco sta nel
// core, con la sua prova (`plutonio_ecosystem::WORKER_COMMANDS`).
use plutonio_ecosystem::on_worker;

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
    let command = request["command"].as_str().unwrap_or("").to_string();
    if command == "setup_health_last" {
        // Se il controllo sta lavorando, la panoramica legge l'ultimo esito salvato senza aspettarlo.
        if let Some(mut w) = state.work.try_lock() {
            return handle(&mut w, &request);
        }
        let mut v = handle(&mut state.ui.lock(), &request)?;
        v["running"] = serde_json::json!(true);
        return Ok(v);
    }
    let lock = if on_worker(&command) {
        &state.work
    } else if plutonio_ecosystem::on_quick(&command) {
        &state.quick
    } else {
        &state.ui
    };
    let mut guard = lock.lock();
    handle(&mut guard, &request)
}

fn handle(core: &mut Eco, request: &Value) -> Result<Value, AppError> {
    match core.as_mut() {
        Ok(app) => app.handle(request),
        // Se l'archivio non si è aperto, ogni richiesta restituisce il motivo.
        Err(e) => Err(e.clone()),
    }
}

/// Scaricamento del modello: solo Hugging Face, alla revisione e con le impronte fissate in `plutonio-embed`.
fn model_getter() -> Getter {
    let fetcher = Arc::new(plutonio_fetch::model::ModelFetcher::new());
    Arc::new(move |path, sha, max, dest, cancel, progress| {
        let base = progress.load(Ordering::SeqCst);
        let d = fetcher.download_file(plutonio_embed::E5_SMALL.repo, plutonio_embed::E5_SMALL.revision, path, sha, max, dest, cancel, &|n| progress.store(base + n, Ordering::SeqCst))?;
        Ok(plutonio_brain::semantic::FileGot { bytes: d.bytes, final_host: d.final_host })
    })
}

fn open_core(runtime: Option<PathBuf>, mcp_exe: Option<PathBuf>, hook_exe: Option<PathBuf>) -> Result<EcoHost<BrainHost<TaskHost>>, AppError> {
    let dir = data_dir()?;
    let mut app = App::open(&dir)?;
    // Operazioni su Claude Code rimaste a metà dall'ultima volta: si chiudono come non riuscite.
    let _ = plutonio_installer::recover_interrupted(app.store());
    // Rete verso GitHub: in sola lettura; con il token di sola lettura della persona se l'ha dato (D-41).
    app.set_remote(std::sync::Arc::new(plutonio_fetch::GithubFetcher::new().with_token(plutonio_ecosystem::github_read::source(&dir))));
    let exe = claude_exe();
    let engine = exe.clone().map(|exe| Engine::claude(exe, &dir));
    // Compiti (Fase 6): un'istanza a parte, con il proprio «Ferma».
    let tasks = exe.map(|exe| TaskEngine::claude(exe, &dir));
    let mut install = InstallHost::new(Host::new(app, engine));
    // Fase 9 (tappa 9.7, D-40): programmi della base solo con WinGet, npm e uv, versione fissata.
    install.programs = Some(Arc::new(plutonio_model::programs::SystemPrograms {
        path: std::env::var_os("PATH"),
        extra_dirs: plutonio_model::programs::SystemPrograms::default_extra_dirs(),
        work_dir: dir.join("programs").join("work"),
    }));
    // Fase 9 (tappa 9.9, D-38): connettore locale `plutonio-brain`, registrato in Claude Code da «Prepara tutto».
    install.brain_server = mcp_exe.map(|exe| (exe, runtime.clone()));
    // 1.5.0 (D-61): programma degli hook, avviato da Claude Code (mai da Plutonio) per il plugin `plutonio-hooks`.
    install.hook_exe = hook_exe;
    let tasks = TaskHost::new(install, tasks);
    let model = tasks.model();
    let runtime_ok = runtime.is_some();
    let brain = BrainHost::new(tasks, model, Some(model_getter()), EmbedSource::Onnx { runtime });
    // Fase 8: cartelle delle skill di Gemini CLI e Codex nella cartella dell'utente (nessun programma avviato).
    let mut eco = EcoHost::new(brain, plutonio_adapter_skills::runtime::Env::from_system());
    // Fase 9: fatti veri del PC per il primo avvio (solo letture; avvia soltanto `claude`).
    let work = dir.join("setup").join("work");
    let _ = std::fs::create_dir_all(&work);
    eco.probe = Some(Box::new(plutonio_ecosystem::probe::SystemProbe { claude: claude_exe(), data_dir: work, runtime_ok, webview2: Some("presente".into()) }));
    Ok(eco)
}

fn main() {
    tauri::Builder::default()
        // Solo la finestra «Apri» del sistema, per scegliere cartella o .zip (permesso dialog:allow-open).
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // onnxruntime.dll 1.31.1 ufficiale, copiata nell'installatore da build_windows.ps1 (impronta controllata).
            let runtime = std::env::var_os("PLUTONIO_ORT_LIB")
                .map(PathBuf::from)
                .or_else(|| app.path().resolve(plutonio_embed::runtime_library_name(), BaseDirectory::Resource).ok())
                .filter(|p| p.is_file());
            let mcp_exe = app.path().resolve("plutonio-mcp.exe", BaseDirectory::Resource).ok().filter(|p| p.is_file());
            let hook_exe = app.path().resolve("plutonio-hook.exe", BaseDirectory::Resource).ok().filter(|p| p.is_file());
            app.manage(Core {
                ui: FairMutex::new(open_core(runtime.clone(), mcp_exe.clone(), hook_exe.clone())),
                work: FairMutex::new(open_core(runtime.clone(), mcp_exe.clone(), hook_exe.clone())),
                quick: FairMutex::new(open_core(runtime, mcp_exe, hook_exe)),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![ipc])
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio di Plutonio");
}
