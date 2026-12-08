//! Ponte di sviluppo: POST /ipc con una richiesta JSON, risposta `{ok, data}` oppure `{ok:false, error}`.
//! Ascolta solo su 127.0.0.1 e non viene mai incluso nell'app: serve alle prove dell'interfaccia in cloud.
//! Terzo argomento facoltativo: indirizzo di un «GitHub» finto su 127.0.0.1, per le prove senza internet.
//! `PLUTONIO_CLAUDE` indica un `claude` (anche finto) al posto di quello trovato nel PATH.
//! `PLUTONIO_INSTALL_PROFILE` indica un profilo di Claude Code di prova per l'installatore: senza,
//! il ponte rifiuta di partire, perché non deve mai toccare il profilo vero di chi sviluppa.
//! `PLUTONIO_SKILLS_HOME` indica la cartella utente di prova per Gemini CLI e Codex (Fase 8), con `bin/` come PATH.
//! Il Second Brain usa un modello finto per la ricerca per significato: nessuno scaricamento.
use plutonio_builder::host::{Engine, Host};
use plutonio_core::ipc::App;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

fn main() {
    let mut args = std::env::args().skip(1);
    let data_dir = args.next().expect("uso: plutonio-devbridge <cartella-dati> [porta]");
    let port: u16 = args.next().and_then(|p| p.parse().ok()).unwrap_or(4599);
    let fake_github = args.next();
    let mut app = App::open(std::path::Path::new(&data_dir)).expect("apertura dell'archivio");
    match fake_github {
        Some(base) => app.set_remote(std::sync::Arc::new(plutonio_fetch::GithubFetcher::for_local_tests(&base, &[]))),
        None => app.set_remote(std::sync::Arc::new(plutonio_fetch::GithubFetcher::new())),
    }
    let claude = std::env::var_os("PLUTONIO_CLAUDE").map(std::path::PathBuf::from).or_else(|| plutonio_model::find_claude(std::env::var_os("PATH").as_deref()));
    let engine = claude.clone().map(|exe| Engine::claude(exe, std::path::Path::new(&data_dir)));
    let tasks = claude.map(|exe| plutonio_orchestrator::host::TaskEngine::claude(exe, std::path::Path::new(&data_dir)));
    let mut app = plutonio_installer::host::InstallHost::new(Host::new(app, engine));
    app.profile_override = Some(std::path::PathBuf::from(std::env::var_os("PLUTONIO_INSTALL_PROFILE").expect("manca PLUTONIO_INSTALL_PROFILE (profilo di prova per l'installatore)")));
    let app = plutonio_orchestrator::host::TaskHost::new(app, tasks);
    // Second Brain: nelle prove il modello è finto (vettori dalle lettere) e lo scaricamento non c'è.
    let model = app.model();
    let app = plutonio_brain::host::BrainHost::new(app, model, None, plutonio_brain::host::EmbedSource::TestHashing);
    // Fase 8: le cartelle degli altri programmi stanno in una cartella di prova, mai in quella di chi sviluppa.
    let home = std::path::PathBuf::from(std::env::var_os("PLUTONIO_SKILLS_HOME").expect("manca PLUTONIO_SKILLS_HOME (cartella utente di prova per Gemini CLI e Codex)"));
    let env = plutonio_adapter_skills::runtime::Env { home: home.clone(), path_var: Some(home.join("bin").into_os_string()), codex_home: None };
    let mut app = plutonio_ecosystem::EcoHost::new(app, Some(env));
    // Stato reale dell'ecosistema (piano R.UI §4-bis): i fatti del PC vengono dal `claude` di prova, mai da quello vero.
    let work = std::path::Path::new(&data_dir).join("setup").join("work");
    let _ = std::fs::create_dir_all(&work);
    let claude_exe = std::env::var_os("PLUTONIO_CLAUDE").map(std::path::PathBuf::from);
    app.probe = Some(Box::new(plutonio_ecosystem::probe::SystemProbe { claude: claude_exe, data_dir: work, runtime_ok: true, webview2: None }));
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("porta occupata");
    println!("devbridge in ascolto su 127.0.0.1:{port}");
    for stream in listener.incoming().flatten() {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        if reader.read_line(&mut line).is_err() {
            continue;
        }
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                break;
            }
            if let Some(v) = header.to_ascii_lowercase().strip_prefix("content-length:") {
                length = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; length];
        let payload = if line.starts_with("POST /ipc") && reader.read_exact(&mut body).is_ok() {
            match serde_json::from_slice::<serde_json::Value>(&body) {
                Ok(request) => match app.handle(&request) {
                    Ok(data) => serde_json::json!({ "ok": true, "data": data }),
                    Err(error) => serde_json::json!({ "ok": false, "error": error }),
                },
                Err(_) => serde_json::json!({ "ok": false, "error": { "code": "validation_failed", "message": "JSON non valido", "details": {}, "retryable": false } }),
            }
        } else {
            serde_json::json!({ "ok": false, "error": { "code": "not_found", "message": "Solo POST /ipc", "details": {}, "retryable": false } })
        };
        let text = payload.to_string();
        let mut stream = reader.into_inner();
        let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", text.len(), text);
    }
}
