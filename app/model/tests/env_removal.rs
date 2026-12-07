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
