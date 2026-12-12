//! Sonda per le misure preliminari della 1.5.0 (`r15_windows.ps1 -Step measure`, piano 12 passo 4 punto 1,
//! `07-sistema-hook.md` §11). Claude Code la avvia come hook in forma exec: `hook_probe.exe <log> <etichetta> [deny]`.
//!
//! Legge l'evento da stdin e scrive una riga JSON nel file `<log>`: ora, etichetta, nome dell'evento, sorgente,
//! nome dello strumento, **solo i nomi** dei campi di `tool_input`, e i valori dei soli campi che nominano una skill o
//! un agente (servono a H4: sono nomi di componenti, non testi). Mai il testo della richiesta, dei file o dei comandi.
//! Con `deny` risponde a PreToolUse con un diniego, così la modifica di prova non avviene mai.
//! Esce sempre con 0; nessuna rete, nessun processo.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let start = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let args: Vec<String> = std::env::args().collect();
    let (Some(log), Some(label)) = (args.get(1), args.get(2)) else { return };
    let deny = args.get(3).map(String::as_str) == Some("deny");
    let mut raw = String::new();
    let _ = std::io::stdin().read_to_string(&mut raw);
    let v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let input = &v["tool_input"];
    let keys: Vec<String> = input.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let names: serde_json::Map<String, Value> = input
        .as_object()
        .map(|o| {
            o.iter()
                .filter(|(k, _)| matches!(k.as_str(), "skill" | "name" | "command_name" | "subagent_type" | "agent" | "agent_type"))
                .filter(|(_, v)| v.as_str().is_some_and(|s| s.len() <= 120 && !s.contains(char::is_whitespace)))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    // Percorso del file solo come «dentro/fuori dalla cartella di prova», per la prova del filtro `if`.
    let file_kind = input["file_path"].as_str().map(|p| if p.contains("r15") { "cartella di prova" } else { "altro" });
    let row = json!({
        "ms_epoch": start,
        "label": label,
        "event": v["hook_event_name"],
        "source": v["source"],
        "tool": v["tool_name"],
        "tool_input_keys": keys,
        "names": names,
        "file": file_kind,
        "fields": v.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(),
    });
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log) {
        let _ = writeln!(f, "{row}");
    }
    if deny && v["hook_event_name"] == "PreToolUse" {
        println!("{}", json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "Prova di Plutonio: modifica fermata apposta."}}));
    }
}
