//! Contatore dello spazio sul PC, in sola lettura (blueprint 1.3.0 §8, `r13_windows.ps1 -Step count|after`, T-75).
//!
//! `space_count <plugin-list.json> <cartella di Claude Code> <rapporto.json>`: legge l'elenco già scritto da
//! `claude plugin list --json` e le cartelle dei plugin, conta e propone. Non avvia Claude, non cambia nulla.
//! Stampa un riassunto in una riga JSON e scrive il rapporto completo.
use plutonio_ecosystem::space::{always_loaded, base_levels, count, modules, proposals, sources, usage};
use serde_json::{json, Value};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 4 {
        eprintln!("uso: space_count <plugin-list.json> <cartella di Claude Code> <rapporto.json>");
        std::process::exit(2);
    }
    let text = std::fs::read_to_string(&a[1]).unwrap_or_default();
    let text = text.trim_start_matches('\u{feff}');
    let plugins: Vec<Value> = serde_json::from_str::<Value>(text).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let cfg = Path::new(&a[2]);
    let src = sources(&plugins, Some(cfg));
    let mut s = count(&src, always_loaded(Some(cfg)), 200_000);
    let used = usage(Some(cfg), 30);
    s["modules"] = modules();
    s["proposals"] = proposals(&s, &base_levels(), used.as_ref());
    s["usage_30d"] = json!(used);
    std::fs::write(&a[3], serde_json::to_string_pretty(&s).unwrap()).expect("rapporto scritto");
    let r = &s["rows"];
    println!(
        "{}",
        json!({
            "plugins": plugins.len(), "status": s["status"], "descriptions": r["descriptions"]["value"], "raw": r["descriptions"]["raw"],
            "skills": r["skills"]["value"], "agents": r["agents"]["value"], "session_start": r["session_start"]["value"],
            "user_prompt": r["user_prompt"]["value"], "always_loaded": r["always_loaded"]["value"],
            "proposals": s["proposals"].as_array().map_or(0, Vec::len), "duplicates": s["duplicates"].as_array().map_or(0, Vec::len),
            "usage_measured": used.is_some(),
        })
    );
}
