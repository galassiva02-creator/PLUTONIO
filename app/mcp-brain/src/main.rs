//! `plutonio-mcp`: connettore `plutonio-brain` per Claude Code (stdio). Uso:
//! `plutonio-mcp --data <cartella dei dati di Plutonio> [--runtime <onnxruntime.dll>]`.
//! Lo aggiunge Plutonio con `claude mcp add --scope user plutonio-brain -- <percorso> --data <cartella>`.
//!
//! Dalla 1.1.0 (blueprint §6.4): se i dati non si aprono il programma **non** esce più: scrive su stderr una
//! riga leggibile e una riga JSON con la diagnosi, poi parte nel modo ridotto. `--diagnose` stampa la
//! diagnosi (sola lettura) ed esce.
use plutonio_mcp::{open_or_reduced, unavailable_text, STARTUP_WAIT};
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn main() {
    let mut data: Option<PathBuf> = None;
    let mut runtime: Option<PathBuf> = None;
    let mut diagnose = false;
    let mut it = std::env::args_os().skip(1);
    while let Some(a) = it.next() {
        match a.to_str() {
            Some("--data") => data = it.next().map(PathBuf::from),
            Some("--runtime") => runtime = it.next().map(PathBuf::from),
            Some("--diagnose") => diagnose = true,
            _ => {}
        }
    }
    let Some(data) = data else {
        eprintln!("plutonio-mcp: manca --data");
        std::process::exit(2);
    };
    if diagnose {
        let mut d = plutonio_core::store::diagnose(&data);
        d["program_version"] = serde_json::json!(env!("CARGO_PKG_VERSION"));
        d["data_arg"] = serde_json::json!(data.display().to_string());
        println!("{}", serde_json::to_string_pretty(&d).unwrap_or_default());
        return;
    }
    let (mut server, why) = open_or_reduced(&data, runtime.filter(|p| p.is_file()), STARTUP_WAIT);
    if let Some(d) = why {
        eprintln!("plutonio-mcp: {}", unavailable_text(&d));
        eprintln!("{}", serde_json::json!({"plutonio_mcp": "reduced_mode", "diagnosis": d}));
    }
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
