//! `plutonio-mcp`: connettore `plutonio-brain` per Claude Code (stdio). Uso:
//! `plutonio-mcp --data <cartella dei dati di Plutonio> [--runtime <onnxruntime.dll>]`.
//! Lo aggiunge Plutonio con `claude mcp add --scope user plutonio-brain -- <percorso> --data <cartella>`.
use plutonio_core::store::Store;
use plutonio_mcp::Server;
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn main() {
    let mut data: Option<PathBuf> = None;
    let mut runtime: Option<PathBuf> = None;
    let mut it = std::env::args_os().skip(1);
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--data") => data = it.next().map(PathBuf::from),
            Some("--runtime") => runtime = it.next().map(PathBuf::from),
            _ => {}
        }
    }
    let Some(data) = data else {
        eprintln!("plutonio-mcp: manca --data");
        std::process::exit(2);
    };
    let store = match Store::open_existing(&data) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("plutonio-mcp: {}", e.message);
            std::process::exit(3);
        }
    };
    let mut server = Server::new(store, runtime.filter(|p| p.is_file()));
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if let Some(reply) = server.handle_line(&line) {
            // Una risposta per riga, senza a capo dentro (serde_json non ne mette in forma compatta).
            if writeln!(out, "{reply}").and_then(|_| out.flush()).is_err() {
                break;
            }
        }
    }
}
