//! Prove della tappa 4.1 (blueprint della Fase 4, §9): P4-01, P4-02, P4-03.
#![cfg(unix)]
mod common;
use common::{is_empty, Fake};
use plutonio_model::*;
use serde_json::json;
use std::time::{Duration, Instant};

fn req(prompt: &str, timeout: Duration) -> ModelRequest {
    ModelRequest {
        step: Step::Ask,
        system: "Sei il motore del Builder.".into(),
        prompt: prompt.into(),
        schema: json!({"$schema":"https://json-schema.org/draft/2020-12/schema","$id":"https://plutonio.local/x","type":"object","properties":{"kind":{"type":"string"}}}),
        model: "sonnet".into(),
        timeout,
    }
}

/// P4-01 — Solo `claude`, argomenti fissi di ADR-011, richiesta dallo standard input in UTF-8,
/// cartella vuota creata e poi cancellata.
#[test]
fn p4_01_launch_uses_fixed_arguments_and_empty_folder() {
    let f = Fake::new("ok");
    let p = ClaudeCodeProvider::new(f.exe(), f.work());
    let prompt = "<dati>controlla il progetto; perché·città «virgolette» \"doppie\" $HOME `ls`</dati>";
    let reply = p.call(&req(prompt, Duration::from_secs(10))).unwrap();
    assert_eq!(reply.structured, json!({"kind":"ready"}));
    assert_eq!(reply.cost_usd_estimate, Some(0.0123));

    let argv: Vec<String> = f.get("argv").lines().map(String::from).collect();
    let sys_path = argv.last().unwrap().clone();
    let expected: Vec<String> = ClaudeCodeProvider::call_args(
        r#"{"properties":{"kind":{"type":"string"}},"type":"object"}"#,
        std::path::Path::new(&sys_path),
        "sonnet",
    )
    .into_iter()
    .map(|s| s.into_string().unwrap())
    .collect();
    assert_eq!(argv, expected);
    for must in ["-p", "--tools", "--disallowedTools", "mcp__*", "dontAsk", "--strict-mcp-config", "--disable-slash-commands", "--setting-sources", "--no-session-persistence"] {
        assert!(argv.iter().any(|a| a == must), "manca {must}");
    }
    // Il testo dell'utente non è sulla riga di comando: arriva intero dallo standard input.
    assert!(!argv.iter().any(|a| a.contains("controlla")));
    assert_eq!(f.get("stdin"), prompt);
    // Cartella di lavoro vuota al momento della chiamata, dentro la cartella di Plutonio, poi cancellata.
    assert_eq!(f.get("cwd_list"), "");
    assert!(f.get("cwd").trim().starts_with(f.work().to_str().unwrap()));
    assert!(is_empty(&f.work()), "la cartella della chiamata è stata cancellata");
}

/// P4-02 — Claude Code assente, troppo vecchio, senza accesso o con chiave a consumo: messaggio onesto.
#[test]
fn p4_02_preflight_is_honest() {
    let f = Fake::new("ok");
    let ok = ClaudeCodeProvider::new(f.exe(), f.work()).preflight().unwrap();
    assert_eq!((ok.version.as_deref(), ok.auth_method.as_deref()), (Some("2.1.337"), Some("claude.ai")));
    assert!(!format!("{ok:?}").contains("example.com"), "l'indirizzo email non viene letto");

    let missing = ClaudeCodeProvider::new(f.dir.path().join("non-esiste"), f.work()).preflight().unwrap_err();
    assert_eq!(missing.outcome, Outcome::NotInstalled);

    f.set("version", "2.1.100 (Claude Code)\n");
    assert_eq!(ClaudeCodeProvider::new(f.exe(), f.work()).preflight().unwrap_err().outcome, Outcome::TooOld);
    f.set("version", "2.1.337 (Claude Code)\n");

    f.set("auth", r#"{"loggedIn":true,"authMethod":"api_key"}"#);
    let e = ClaudeCodeProvider::new(f.exe(), f.work()).preflight().unwrap_err();
    assert_eq!(e.outcome, Outcome::ApiKeyAuth);
    assert!(e.message.contains("abbonamento"));

    f.set("auth", r#"{"loggedIn":false,"authMethod":"none"}"#);
    f.set("auth_exit", "1");
    assert_eq!(ClaudeCodeProvider::new(f.exe(), f.work()).preflight().unwrap_err().outcome, Outcome::NotLoggedIn);

    f.set("auth", r#"{"loggedIn":true,"authMethod":"third_party"}"#);
    f.set("auth_exit", "0");
    assert_eq!(ClaudeCodeProvider::new(f.exe(), f.work()).preflight().unwrap_err().outcome, Outcome::ApiKeyAuth);
    assert!(is_empty(&f.work()));
}

/// P4-03 — Risposta senza formato, uscita illeggibile, accesso scaduto, tempo scaduto.
#[test]
fn p4_03_bad_replies_become_readable_errors() {
    for (mode, outcome) in [("noschema", Outcome::Refused), ("garbage", Outcome::ProcessError), ("notlogged", Outcome::NotLoggedIn)] {
        let f = Fake::new(mode);
        let e = ClaudeCodeProvider::new(f.exe(), f.work()).call(&req("x", Duration::from_secs(10))).unwrap_err();
        assert_eq!(e.outcome, outcome, "{mode}");
        assert!(!e.message.is_empty());
        assert!(is_empty(&f.work()));
    }
    let f = Fake::new("sleep");
    let t = Instant::now();
    let e = ClaudeCodeProvider::new(f.exe(), f.work()).call(&req("x", Duration::from_millis(800))).unwrap_err();
    assert_eq!(e.outcome, Outcome::Timeout);
    assert!(t.elapsed() < Duration::from_secs(10), "il processo viene fermato allo scadere");
    assert!(is_empty(&f.work()));
}

#[test]
fn model_schema_drops_what_the_api_refuses() {
    let full: serde_json::Value = serde_json::from_str(include_str!("../../../architecture/schemas/builder-question.schema.json")).unwrap();
    assert!(full.get("allOf").is_some());
    let m = model_schema(&full);
    for k in ["$schema", "$id", "allOf", "anyOf", "oneOf", "if", "then", "else"] {
        assert!(m.get(k).is_none(), "{k}");
    }
    assert_eq!(m["properties"], full["properties"]);
    assert_eq!(m["required"], full["required"]);
}

#[test]
fn version_and_path_lookup() {
    assert_eq!(Version::parse("2.1.337 (Claude Code)"), Some(Version(2, 1, 337)));
    assert_eq!(Version::parse("abc"), None);
    assert!(Version(2, 1, 337) > MIN_VERSION);
    let f = Fake::new("ok");
    let path = std::env::join_paths([f.dir.path().join("vuota"), f.dir.path().to_path_buf()]).unwrap();
    assert_eq!(find_claude(Some(&path)), Some(f.exe()));
    assert_eq!(find_claude(None), None);
}

/// Fase 8, tappa 8.0 — senza rete: due tentativi senza risposta HTTP chiudono subito la chiamata
/// con «manca la connessione», invece di aspettare il tempo massimo (limite visto alla P7-18).
#[test]
fn p8_12_offline_is_reported_at_once() {
    let f = Fake::new("offline");
    let p = ClaudeCodeProvider::new(f.exe(), f.work());
    let t = Instant::now();
    let e = p.call(&req("domanda", Duration::from_secs(15))).unwrap_err();
    assert_eq!(e.outcome, Outcome::Offline);
    assert_eq!(e.message, OFFLINE_MESSAGE);
    assert!(t.elapsed() < Duration::from_secs(8), "chiusa subito, non al tempo massimo: {:?}", t.elapsed());
    assert!(is_empty(&f.work()), "la cartella della chiamata è stata cancellata");
}

/// Un tentativo con risposta HTTP (sovraccarico) non è assenza di rete; l'uscita a righe viene letta.
#[test]
fn p8_12_stream_with_http_retry_still_answers() {
    let f = Fake::new("stream");
    let r = ClaudeCodeProvider::new(f.exe(), f.work()).call(&req("domanda", Duration::from_secs(10))).unwrap();
    assert_eq!(r.structured, json!({"kind":"ready"}));
    assert_eq!(r.cost_usd_estimate, Some(0.0123));
}

/// Intestazioni lente (`no_response`) vuol dire rete presente ma lenta: si aspetta la risposta.
#[test]
fn p8_12_slow_headers_are_not_offline() {
    let f = Fake::new("slowheaders");
    let r = ClaudeCodeProvider::new(f.exe(), f.work()).call(&req("domanda", Duration::from_secs(10))).unwrap();
    assert_eq!(r.structured, json!({"kind":"ready"}));
}

#[test]
fn p8_12_offline_retry_recognition() {
    assert!(is_offline_retry(r#"{"type":"system","subtype":"api_retry","attempt":1,"error_status":null,"error":"unknown"}"#));
    assert!(!is_offline_retry(r#"{"type":"system","subtype":"api_retry","attempt":1,"error_status":529,"error":"overloaded"}"#));
    assert!(!is_offline_retry(r#"{"type":"system","subtype":"api_retry","attempt":1,"error_status":null,"no_response":{"waited_ms":1},"error":"unknown"}"#));
    assert!(!is_offline_retry(r#"{"type":"system","subtype":"api_retry","attempt":1,"error":"unknown"}"#));
    assert!(!is_offline_retry("non json"));
}

/// Stessa cosa per la sessione di un passo dei compiti: chiusa subito con fine «offline».
#[test]
fn p8_12_offline_step_ends_at_once() {
    let f = Fake::new("offline");
    let p = ClaudeCodeProvider::new(f.exe(), f.work());
    let spec = StepSpec {
        cwd: f.work(), tools: vec!["Read".into()], disallowed: vec![], plugin_dirs: vec![], prompt: "passo".into(), model: "sonnet".into(),
        max_turns: 5, max_budget_usd: 0.5, timeout: Duration::from_secs(15), max_output_bytes: 10_000,
    };
    let t = Instant::now();
    let run = p.run_step(&spec, &mut |_| Control::Continue).unwrap();
    assert_eq!(run.end, StepEnd::Offline);
    assert!(t.elapsed() < Duration::from_secs(8));
}
