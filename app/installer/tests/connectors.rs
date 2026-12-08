//! T-37 (blueprint della Fase 9 §5-bis, D-36, D-37, D-40; tappa 9.6): connettori remoti in Claude Code.
//! Con Claude Code vero in un profilo separato: aggiunta automatica dei connettori previsti in ambito user,
//! niente doppioni, nessuna sovrascrittura di un connettore che c'era già, indirizzo chiesto alla persona
//! quando serve, rimozione solo con la conferma.
mod common;

use common::*;
use plutonio_core::consent;
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_installer::connector::{self, parse_get};
use plutonio_model::{CliOutput, CliTarget, PluginCli, PluginCommand};
use serde_json::Value;
use std::time::Duration;

const BASE: &str = include_str!("../../core/seed/ecosystem-base.json");

fn seed(app: &App, ids: &[&str]) {
    let base: Value = serde_json::from_str(BASE).unwrap();
    for e in base["entries"].as_array().unwrap().iter().filter(|e| ids.contains(&e["id"].as_str().unwrap())) {
        app.store()
            .conn()
            .execute(
                "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, '2026-12-08T00:00:00Z')",
                rusqlite::params![e["id"].as_str().unwrap(), e.to_string()],
            )
            .unwrap();
    }
}

fn user_servers(profile: &std::path::Path) -> Value {
    let v: Value = std::fs::read_to_string(profile.join(".claude.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    v["mcpServers"].clone()
}

fn out(code: i32, stdout: &str) -> CliOutput {
    CliOutput { code: Some(code), stdout: stdout.into(), stderr: String::new(), timed_out: false, duration_ms: 1 }
}

#[test]
fn parse_get_reads_status_url_and_scope() {
    let ok = parse_get(&out(0, "figma:\n  Scope: User config (available in all your projects)\n  Status: ✓ Connected\n  Type: http\n  URL: https://mcp.figma.com/mcp\n"));
    assert_eq!((ok.exists, ok.status, ok.url.as_deref()), (true, "connected", Some("https://mcp.figma.com/mcp")));
    assert!(ok.scope.unwrap().starts_with("User config"));
    assert_eq!(parse_get(&out(0, "x:\n  Status: ! Needs authentication\n")).status, "needs_auth");
    assert_eq!(parse_get(&out(0, "x:\n  Status: × Failed to connect\n")).status, "failed");
    assert!(!parse_get(&out(1, "No MCP server named \"x\".")).exists);
}

#[test]
fn mcp_commands_refuse_unsafe_names_and_urls() {
    for (name, url) in [("Figma", "https://a.b"), ("figma", "http://a.b"), ("figma", "https://u:p@a.b"), ("figma", "https://a.b/ x"), ("--scope", "https://a.b")] {
        assert!(PluginCommand::McpAddHttp { name: name.into(), url: url.into() }.args().is_err(), "{name} {url}");
    }
    let a: Vec<String> = PluginCommand::McpAddHttp { name: "figma".into(), url: "https://mcp.figma.com/mcp".into() }
        .args().unwrap().iter().map(|s| s.to_string_lossy().into_owned()).collect();
    assert_eq!(a, ["mcp", "add", "--transport", "http", "--scope", "user", "figma", "https://mcp.figma.com/mcp"]);
    // Connettore locale (tappa 9.9): percorso assoluto, argomenti senza caratteri di controllo.
    let stdio = |cmd: &std::path::Path, args: &[&str]| PluginCommand::McpAddStdio { name: "plutonio-brain".into(), command: cmd.into(), args: args.iter().map(Into::into).collect() }.args();
    // Percorso assoluto sia su Linux sia su Windows.
    let exe = std::env::temp_dir().join("p q").join("plutonio-mcp");
    assert!(stdio(std::path::Path::new("plutonio-mcp"), &["--data", "/d"]).is_err());
    assert!(stdio(&exe, &["--data", "/d\n--x"]).is_err());
    assert!(stdio(&exe, &["--data", ""]).is_err());
    let a: Vec<String> = stdio(&exe, &["--data", "/d d"]).unwrap().iter().map(|s| s.to_string_lossy().into_owned()).collect();
    let shown = exe.to_string_lossy().into_owned();
    assert_eq!(a, ["mcp", "add", "--scope", "user", "plutonio-brain", "--", shown.as_str(), "--data", "/d d"]);
}

#[test]
fn t37_connectors_are_added_automatically_and_never_overwritten() {
    let Some(cli) = claude() else {
        eprintln!("Claude Code non trovato: prova saltata");
        return;
    };
    let (data, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let target = CliTarget { config_dir: Some(profile.path().to_path_buf()), cwd: None };
    let mut app = App::open(data.path()).unwrap();
    seed(&app, &["figma-mcp", "hostinger", "n8n", "elevenlabs"]);

    // Senza «Prepara tutto» nessun connettore si aggiunge da solo.
    let e = connector::add(app.store(), &cli, &target, "figma-mcp").unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    assert!(user_servers(profile.path()).is_null());

    consent::grant(app.store_mut()).unwrap();

    // Un connettore di Valerio con lo stesso nome ma un altro indirizzo c'era già: non si tocca.
    let pre = cli.plugin_at(&PluginCommand::McpAddHttp { name: "hostinger".into(), url: "https://example.org/mio-mcp".into() }, &target, Duration::from_secs(60)).unwrap();
    assert_eq!(pre.code, Some(0), "{pre:?}");

    // Figma: aggiunto in ambito user con il comando ufficiale.
    let r = connector::add(app.store(), &cli, &target, "figma-mcp").unwrap();
    assert_eq!(r["state"], "added", "{r}");
    assert_eq!(user_servers(profile.path())["figma"]["url"], "https://mcp.figma.com/mcp");
    assert_eq!(user_servers(profile.path())["figma"]["type"], "http");
    // In cloud la rete verso Figma è chiusa: lo stato è «failed» o «needs_auth», mai «connected» inventato.
    assert!(matches!(r["status"].as_str(), Some("failed" | "needs_auth" | "connected" | "unknown")));

    // Seconda volta: niente doppione.
    let again = connector::add(app.store(), &cli, &target, "figma-mcp").unwrap();
    assert_eq!((again["state"].as_str(), again["already"].as_bool()), (Some("added"), Some(true)));

    // Hostinger: conflitto registrato, indirizzo di Valerio intatto.
    let h = connector::add(app.store(), &cli, &target, "hostinger").unwrap();
    assert_eq!(h["state"], "conflict");
    assert_eq!(user_servers(profile.path())["hostinger"]["url"], "https://example.org/mio-mcp");

    // n8n: serve l'indirizzo della persona; uno non sicuro si rifiuta.
    assert_eq!(connector::add(app.store(), &cli, &target, "n8n").unwrap()["state"], "needs_url");
    assert!(connector::set_url(app.store(), "n8n", "http://n8n.example.org/mcp-server/http").is_err());
    assert!(connector::set_url(app.store(), "n8n", "https://utente:segreto@n8n.example.org/x").is_err());
    connector::set_url(app.store(), "n8n", "https://n8n.example.org/mcp-server/http").unwrap();
    assert_eq!(connector::add(app.store(), &cli, &target, "n8n").unwrap()["state"], "added");
    assert_eq!(user_servers(profile.path())["n8n"]["url"], "https://n8n.example.org/mcp-server/http");

    // Escluso da Valerio: non si aggiunge.
    app.store().conn().execute("UPDATE expected_component SET excluded = 1 WHERE id = 'elevenlabs'", []).unwrap();
    assert_eq!(connector::add(app.store(), &cli, &target, "elevenlabs").unwrap()["state"], "skipped");
    assert!(user_servers(profile.path()).get("elevenlabs").is_none());

    // Togliere chiede sempre la conferma (D-40 caso B).
    assert_eq!(connector::remove(app.store(), &cli, &target, "figma", false).unwrap_err().code, ErrorCode::ApprovalRequired);
    assert!(user_servers(profile.path()).get("figma").is_some());
    assert_eq!(connector::remove(app.store(), &cli, &target, "figma", true).unwrap()["removed"], true);
    assert!(user_servers(profile.path()).get("figma").is_none());

    // Tolto a mano fuori da Plutonio: il controllo se ne accorge.
    let gone = cli.plugin_at(&PluginCommand::McpRemove { name: "n8n".into() }, &target, Duration::from_secs(60)).unwrap();
    assert_eq!(gone.code, Some(0));
    assert_eq!(connector::check(app.store(), &cli, &target, "n8n").unwrap()["exists"], false);

    let list = connector::list(app.store()).unwrap();
    let state = |n: &str| list.iter().find(|c| c["name"] == n).map(|c| c["state"].as_str().unwrap().to_string());
    assert_eq!((state("figma"), state("hostinger"), state("n8n")), (Some("removed".into()), Some("conflict".into()), Some("removed".into())));
    assert_eq!(list.iter().find(|c| c["name"] == "hostinger").unwrap()["owned"], false);

    // Registro: ogni aggiunta, presenza e rimozione è annotata.
    let n = |a: &str| count(&app, &format!("SELECT count(*) FROM audit_event WHERE action = '{a}'"));
    assert_eq!((n("connector.added"), n("connector.already_present"), n("connector.removed"), n("connector.url_set")), (2, 2, 1, 1));
}

#[test]
fn mcp_list_lines_are_read_without_the_type_marker() {
    let out = "Checking MCP server health…\n\nfigma: https://mcp.figma.com/mcp (HTTP) - × Failed to connect — ERR\nloc: C:\\Program Files\\x.exe --data C:\\d d - - Not checked (folder not trusted; run `claude` here)\nauth: https://a.b/sse (SSE) - ! Needs authentication\n";
    let r = plutonio_installer::existing::parse_mcp_list(out);
    assert_eq!(r.len(), 3, "{r:?}");
    assert_eq!(r[0], ("figma".into(), "https://mcp.figma.com/mcp".into(), "failed".into()));
    assert_eq!(r[1].1, "C:\\Program Files\\x.exe --data C:\\d d");
    assert_eq!(r[2], ("auth".into(), "https://a.b/sse".into(), "needs_auth".into()));
}
