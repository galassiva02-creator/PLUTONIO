//! Prove degli hook avanzati H6–H11 (blueprint 1.6.0 §5, caso T-93): spenti di serie, risposte giuste quando
//! accesi, tetti, silenzio; mai `allow`; nessun testo libero nel registro.

use plutonio_hook::{missing_program, run, DEFAULT_OFF, H6_MAX, H7_MAX, H8_MAX, H11_MAX};
use serde_json::{json, Value};
use std::path::Path;

const NOW: u64 = 1_797_100_000_000;

fn ctx() -> Value {
    json!({
        "start": {"lines": ["Plutonio è pronto."]},
        "agents": {
            "start": ["Stato reale da Plutonio: moduli accesi design-web.", "Chiudi con la riga «Usati»."],
            "reviewer_markers": ["Esito:", "Problemi:"]
        },
        "quality": [{"root": "/tmp/progetto-a", "command": "npm run lint"}],
        "programs": ["ffmpeg", "uv", "node"]
    })
}

fn setup(all_on: bool) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("hooks-context.json"), ctx().to_string()).unwrap();
    if all_on {
        let st: serde_json::Map<String, Value> = DEFAULT_OFF.iter().map(|h| (h.to_string(), json!(true))).collect();
        std::fs::write(d.path().join("hooks-state.json"), Value::Object(st).to_string()).unwrap();
    }
    d
}

fn text(out: &Option<String>) -> String {
    let v: Value = serde_json::from_str(out.as_ref().expect("risposta")).unwrap();
    v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
}

fn plan(dir: &Path, sid: &str, checks: &[&str]) {
    std::fs::create_dir_all(dir.join("hooks-sessions")).unwrap();
    std::fs::write(dir.join("hooks-sessions").join(format!("{sid}-plan.json")), json!({"open_checks": checks}).to_string()).unwrap();
}

#[test]
fn t93_spenti_di_serie() {
    let d = setup(false);
    plan(d.path(), "s", &["prove"]);
    let inputs = [
        ("H6", json!({"hook_event_name": "Stop", "session_id": "s"})),
        ("H7", json!({"hook_event_name": "SubagentStart", "session_id": "s", "agent_type": "plutonio:designer"})),
        ("H8", json!({"hook_event_name": "PostToolUse", "session_id": "s", "cwd": "/tmp/progetto-a", "tool_name": "Edit"})),
        ("H9", json!({"hook_event_name": "Notification", "session_id": "s", "notification_type": "idle_prompt"})),
        ("H10", json!({"hook_event_name": "ConfigChange", "session_id": "s", "source": "user_settings"})),
        ("H11", json!({"hook_event_name": "PostToolUseFailure", "session_id": "s", "tool_name": "Bash", "error": "ffmpeg: command not found"})),
    ];
    for (h, i) in &inputs {
        let out = run(h, &i.to_string(), d.path(), NOW);
        assert_eq!((out.stdout, out.outcome), (None, "spento"), "{h} deve essere spento di serie");
    }
    // Gli hook dello Standard restano accesi di serie.
    assert!(run("H1", &json!({"hook_event_name": "SessionStart", "session_id": "s", "source": "startup"}).to_string(), d.path(), NOW).stdout.is_some());
}

#[test]
fn t93_h6_verifica_fine() {
    let d = setup(true);
    // Senza piano: silenzio.
    assert_eq!(run("H6", &json!({"hook_event_name": "Stop", "session_id": "s"}).to_string(), d.path(), NOW).stdout, None);
    plan(d.path(), "s", &["prove end-to-end", "controllo dei testi"]);
    // Mai un ciclo.
    assert_eq!(run("H6", &json!({"hook_event_name": "Stop", "session_id": "s", "stop_hook_active": true}).to_string(), d.path(), NOW).stdout, None);
    let out = run("H6", &json!({"hook_event_name": "Stop", "session_id": "s"}).to_string(), d.path(), NOW);
    let t = text(&out.stdout);
    assert!(t.contains("prove end-to-end") && t.chars().count() <= H6_MAX);
    // Una volta sola per sessione.
    assert_eq!(run("H6", &json!({"hook_event_name": "Stop", "session_id": "s"}).to_string(), d.path(), NOW).stdout, None);
}

#[test]
fn t93_h7_controllo_agenti() {
    let d = setup(true);
    let start = run("H7", &json!({"hook_event_name": "SubagentStart", "session_id": "s", "agent_type": "plutonio:designer"}).to_string(), d.path(), NOW);
    assert!(text(&start.stdout).contains("Stato reale") && text(&start.stdout).chars().count() <= H7_MAX);
    assert!(run("H7", &json!({"hook_event_name": "SubagentStart", "session_id": "s", "agent_type": "plutonio-mod-design-web:designer"}).to_string(), d.path(), NOW).stdout.is_some(), "specialisti dei moduli");
    // Agenti di altri: silenzio.
    assert_eq!(run("H7", &json!({"hook_event_name": "SubagentStart", "session_id": "s", "agent_type": "Explore"}).to_string(), d.path(), NOW).stdout, None);
    let good = run("H7", &json!({"hook_event_name": "SubagentStop", "session_id": "s", "agent_type": "plutonio:revisore", "last_assistant_message": "Esito: ok\nProblemi: nessuno"}).to_string(), d.path(), NOW);
    assert_eq!(good.stdout, None);
    let bad = run("H7", &json!({"hook_event_name": "SubagentStop", "session_id": "s", "agent_type": "plutonio:revisore", "last_assistant_message": "Tutto bene"}).to_string(), d.path(), NOW);
    assert!(text(&bad.stdout).contains("Esito:"));
    // Il fermarsi di altri specialisti non si controlla.
    assert_eq!(run("H7", &json!({"hook_event_name": "SubagentStop", "session_id": "s", "agent_type": "plutonio:designer", "last_assistant_message": "x"}).to_string(), d.path(), NOW).stdout, None);
}

#[test]
fn t93_h8_qualita_solo_testo() {
    let d = setup(true);
    let i = json!({"hook_event_name": "PostToolUse", "session_id": "s", "cwd": "/tmp/progetto-a/src", "tool_name": "Edit"});
    let t = text(&run("H8", &i.to_string(), d.path(), NOW).stdout);
    assert!(t.contains("npm run lint") && t.chars().count() <= H8_MAX);
    assert_eq!(run("H8", &i.to_string(), d.path(), NOW).stdout, None, "una volta per sessione");
    let other = json!({"hook_event_name": "PostToolUse", "session_id": "t", "cwd": "/tmp/altro", "tool_name": "Edit"});
    assert_eq!(run("H8", &other.to_string(), d.path(), NOW).stdout, None);
}

#[test]
fn t93_h9_h10_solo_registro() {
    let d = setup(true);
    let n = run("H9", &json!({"hook_event_name": "Notification", "session_id": "s", "notification_type": "idle_prompt", "message": "testo privato"}).to_string(), d.path(), NOW);
    assert_eq!((n.stdout.clone(), n.outcome), (None, "uso"));
    let c = run("H10", &json!({"hook_event_name": "ConfigChange", "session_id": "s", "source": "user_settings", "file_path": "C:/Users/x/.claude/settings.json"}).to_string(), d.path(), NOW);
    assert_eq!((c.stdout, c.outcome), (None, "uso"));
    let log: String = std::fs::read_dir(d.path().join("hooks-log")).unwrap().flatten().map(|e| std::fs::read_to_string(e.path()).unwrap()).collect();
    assert!(log.contains("idle_prompt") && log.contains("user_settings"));
    assert!(!log.contains("testo privato") && !log.contains("settings.json"));
}

#[test]
fn t93_h11_programma_mancante() {
    let progs = ["ffmpeg", "uv"];
    assert_eq!(missing_program("ffmpeg : The term 'ffmpeg' is not recognized as the name of a cmdlet", &progs).as_deref(), Some("ffmpeg"));
    assert_eq!(missing_program("bash: uv: command not found", &progs).as_deref(), Some("uv"));
    assert_eq!(missing_program("npm ERR! missing script", &progs), None);
    assert_eq!(missing_program("git: command not found", &progs), None, "solo programmi della base");
    let d = setup(true);
    let out = run("H11", &json!({"hook_event_name": "PostToolUseFailure", "session_id": "s", "tool_name": "PowerShell", "error": "ffmpeg.exe is not recognized as an internal or external command"}).to_string(), d.path(), NOW);
    let t = text(&out.stdout);
    assert!(t.contains("`ffmpeg`") && t.chars().count() <= H11_MAX);
    assert_eq!(run("H11", &json!({"hook_event_name": "PostToolUseFailure", "session_id": "s", "tool_name": "Edit", "error": "ffmpeg: command not found"}).to_string(), d.path(), NOW).stdout, None);
}

#[test]
fn t93_mai_allow() {
    let d = setup(true);
    plan(d.path(), "p", &["x"]);
    let events = ["Stop", "SubagentStart", "SubagentStop", "PostToolUse", "Notification", "ConfigChange", "InstructionsLoaded", "PostToolUseFailure"];
    for (k, e) in events.iter().enumerate() {
        for h in DEFAULT_OFF {
            let i = json!({"hook_event_name": e, "session_id": format!("p{k}"), "agent_type": "plutonio:revisore", "tool_name": "Bash", "error": "allow uv: command not found", "cwd": "/tmp/progetto-a", "last_assistant_message": "allow"});
            if let Some(o) = run(h, &i.to_string(), d.path(), NOW).stdout {
                let v: Value = serde_json::from_str(&o).unwrap();
                assert!(v["hookSpecificOutput"]["permissionDecision"].is_null(), "{h} non deve decidere permessi: {o}");
                assert!(v.get("decision").is_none(), "{h} non deve bloccare: {o}");
            }
        }
    }
}
