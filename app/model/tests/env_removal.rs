//! P4-01 (parte) — La chiave a consumo non arriva a Claude Code. File separato: cambia l'ambiente del processo.
#![cfg(unix)]
mod common;
use common::Fake;
use plutonio_model::*;
use serde_json::json;
use std::time::Duration;

#[test]
fn p4_01_api_key_is_not_passed() {
    std::env::set_var("ANTHROPIC_API_KEY", "sk-ant-finta-0000");
    std::env::set_var("ANTHROPIC_AUTH_TOKEN", "finto-token-0000");
    let f = Fake::new("ok");
    let r = ModelRequest { step: Step::Plan, system: "s".into(), prompt: "p".into(), schema: json!({}), model: "sonnet".into(), timeout: Duration::from_secs(10) };
    ClaudeCodeProvider::new(f.exe(), f.work()).call(&r).unwrap();
    let env = f.get("env");
    assert!(!env.contains("sk-ant-finta"));
    assert!(!env.contains("ANTHROPIC_API_KEY="));
    assert!(!env.contains("ANTHROPIC_AUTH_TOKEN="));
}

/// Tappa 4.4 — I sottocomandi `claude plugin` partono con il profilo separato, senza chiave a consumo,
/// in una cartella vuota, e con gli argomenti dell'elenco chiuso.
#[test]
fn plugin_commands_use_the_separate_profile() {
    std::env::set_var("ANTHROPIC_API_KEY", "sk-ant-finta-0000");
    let f = Fake::new("ok");
    let profile = f.dir.path().join("profilo-separato");
    std::fs::create_dir(&profile).unwrap();
    let cli = ClaudeCodeProvider::new(f.exe(), f.work());
    assert_eq!(cli.version().as_deref(), Some("2.1.337"));
    let out = cli.plugin(&PluginCommand::List, &profile, Duration::from_secs(10)).unwrap();
    assert_eq!(out.code, Some(0));
    assert_eq!(f.get("argv"), "plugin\nlist\n--json\n");
    let env = f.get("env");
    assert!(env.contains(&format!("CLAUDE_CONFIG_DIR={}", profile.display())), "{env}");
    assert!(!env.contains("ANTHROPIC_API_KEY="));
    assert_eq!(f.get("cwd_list"), "", "cartella di lavoro vuota");
    assert!(common::is_empty(&f.work()), "cartella di lavoro cancellata");
    // Claude Code assente: errore chiaro, nessun processo.
    let none = ClaudeCodeProvider::new(f.dir.path().join("manca"), f.work());
    assert_eq!(none.plugin(&PluginCommand::List, &profile, Duration::from_secs(1)).unwrap_err().outcome, Outcome::NotInstalled);
    assert_eq!(none.version(), None);
}
