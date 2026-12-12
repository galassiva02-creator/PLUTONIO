//! Controllo in sola lettura di `routing.json` (blueprint 1.2.0 §8, `r12_windows.ps1 -Step after`): forma (RT-01) e
//! impronta della base con cui è stato generato, confrontata con la base di questa versione.
//! Uso: cargo run --release -p plutonio-ecosystem --example routing_check -- <routing.json>
use serde_json::{json, Value};

fn main() {
    let path = std::env::args().nth(1).expect("percorso di routing.json");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let doc: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let errors = if doc.is_null() { vec!["file assente o non leggibile".to_string()] } else { plutonio_ecosystem::routing::validate(&doc) };
    let base = include_str!("../../core/seed/ecosystem-base.json");
    let sha = plutonio_core::store::sha256_hex(base.as_bytes()).trim_start_matches("sha256:").to_string();
    let rows: usize = doc["sectors"].as_array().into_iter().flatten().map(|s| s["skills"].as_array().map_or(0, |a| a.len())).sum();
    println!("{}", json!({
        "valid": errors.is_empty(), "errors": errors,
        "sectors": doc["sectors"].as_array().map_or(0, |a| a.len()), "rows": rows,
        "always": doc["always"].as_array().map_or(0, |a| a.len()),
        "base_matches": doc["generated_from"]["base_sha256"] == sha.as_str(),
        "generated_at": doc["generated_at"],
    }));
}
