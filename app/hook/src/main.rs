//! `plutonio-hook run <H1…H11> [--data <cartella>]`: legge l'evento da stdin, stampa la risposta, esce sempre con 0.
//! Lo avvia Claude Code (forma exec), mai Plutonio. Vedi `lib.rs` per le regole.

use std::io::Read;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--version") {
        println!("plutonio-hook {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let result = std::panic::catch_unwind(|| {
        if args.first().map(String::as_str) != Some("run") {
            return None;
        }
        let hook = args.get(1).cloned().unwrap_or_default();
        let data = args.iter().position(|a| a == "--data").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from).or_else(plutonio_hook::default_data_dir)?;
        let mut input = String::new();
        let _ = std::io::stdin().take(16 * 1024 * 1024).read_to_string(&mut input);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        plutonio_hook::run(&hook, &input, &data, now).stdout
    });
    if let Ok(Some(text)) = result {
        print!("{text}");
    }
    // Uscita 0 in ogni caso (anche dopo un panic): un errore non deve fermare Claude Code.
    std::process::exit(0);
}
