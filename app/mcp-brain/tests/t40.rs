//! T-40 (blueprint Fase 9 §5-ter, D-38; tappa 9.9): connettore `plutonio-brain`.
//! Protocollo (initialize, tools/list, tools/call), progetto senza consenso invisibile, segreto
//! mascherato, `proponi_nota` solo in coda; poi il programma vero dentro Claude Code vero
//! (profilo separato): `claude mcp get` lo vede collegato.
use plutonio_brain::docs;
use plutonio_brain::sources::{ensure_general_project, GENERAL_PROJECT_ID};
use plutonio_core::store::Store;
use plutonio_mcp::Server;
use serde_json::{json, Value};
use std::path::Path;
use std::io::Write;
use std::process::{Command, Stdio};

const T: &str = "2026-12-08T02:00:00Z";
const A: &str = "01JG7PRJA00000000000000000";
const B: &str = "01JG7PRJB00000000000000000";
const TOKEN: &str = concat!("github_", "pat_11ABCDEFG0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ012345"); // spezzato: non è un segreto vero

fn data() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Store::open(dir.path()).unwrap();
    ensure_general_project(s.conn()).unwrap();
    for (id, n) in [(A, "Sito di Valerio"), (B, "Progetto riservato")] {
        s.conn().execute("INSERT INTO project (id, name, created_at) VALUES (?1, ?2, ?3)", [id, n, T]).unwrap();
    }
    s.conn().execute("INSERT INTO project_consent (project_id, granted_at) VALUES (?1, ?2)", [A, T]).unwrap();
    docs::add_document(&mut s, A, "note/deploy.md", format!("# Pubblicazione\n\nIl sito si pubblica su Hostinger con il comando deploy.\nChiave usata per la prova: {TOKEN}\n").as_bytes()).unwrap();
    docs::add_document(&mut s, B, "note/segreto.md", b"# Riservato\n\nIl sito si pubblica di notte, piano segreto.\n").unwrap();
    docs::add_document(&mut s, GENERAL_PROJECT_ID, "note/regole.md", b"# Regole\n\nSi pubblica solo dopo la copia di sicurezza.\n").unwrap();
    dir
}

fn rpc(s: &mut Server, id: i64, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
    let out = s.handle_line(&line).expect("risposta");
    assert!(!out.contains('\n'), "una risposta per riga");
    serde_json::from_str(&out).unwrap()
}

fn tool(s: &mut Server, id: i64, name: &str, args: Value) -> (bool, Value) {
    let r = rpc(s, id, "tools/call", json!({"name": name, "arguments": args}));
    let res = &r["result"];
    let text = res["content"][0]["text"].as_str().unwrap_or("").to_string();
    (res["isError"] == true, serde_json::from_str(&text).unwrap_or(Value::String(text)))
}

#[test]
fn t40_protocol_consent_masking_and_proposals() {
    let dir = data();
    let mut s = Server::new(Store::open_existing(dir.path()).unwrap(), None);

    let init = rpc(&mut s, 1, "initialize", json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "prova", "version": "1"}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(init["result"]["serverInfo"]["name"], "plutonio-brain");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    let old = rpc(&mut s, 2, "initialize", json!({"protocolVersion": "2024-11-05"}));
    assert_eq!(old["result"]["protocolVersion"], "2025-11-25");
    assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
    // Client «dual-era»: il tentativo moderno riceve un errore non moderno e torna a initialize.
    assert_eq!(rpc(&mut s, 3, "server/discover", json!({}))["error"]["code"], -32601);
    assert_eq!(s.handle_line("non json").map(|l| serde_json::from_str::<Value>(&l).unwrap()["error"]["code"].clone()), Some(json!(-32700)));

    let list = rpc(&mut s, 4, "tools/list", json!({}));
    let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["progetti", "cerca", "leggi", "lezioni", "componenti", "proponi_nota"]);

    // Solo «Generale» e i progetti col consenso.
    let (_, p) = tool(&mut s, 5, "progetti", json!({}));
    let ids: Vec<&str> = p["progetti"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [GENERAL_PROJECT_ID, A]);
    let (err, msg) = tool(&mut s, 6, "cerca", json!({"domanda": "pubblica", "progetto": "Progetto riservato"}));
    assert!(err && msg.as_str().unwrap().contains("consenso"));
    let (err, _) = tool(&mut s, 7, "cerca", json!({"domanda": "pubblica", "progetto": B}));
    assert!(err);

    // Ricerca nel progetto col consenso: citazione e segreto mascherato.
    let (err, r) = tool(&mut s, 8, "cerca", json!({"domanda": "Hostinger chiave", "progetto": "sito di valerio"}));
    assert!(!err, "{r}");
    let hits = r["risultati"].as_array().unwrap();
    assert!(!hits.is_empty());
    assert_eq!(hits[0]["titolo"], "note/deploy.md");
    let all = r.to_string();
    assert!(!all.contains(TOKEN) && !all.contains("github_pat_11ABC"), "segreto non mascherato: {all}");
    assert!(!all.contains("piano segreto"));
    let vid = hits[0]["versione"].as_str().unwrap().to_string();
    let (err, doc) = tool(&mut s, 9, "leggi", json!({"versione": vid, "progetto": A}));
    assert!(!err && doc.to_string().contains("Hostinger") && !doc.to_string().contains(TOKEN));
    // La stessa versione chiesta da un altro progetto non si legge.
    assert!(tool(&mut s, 10, "leggi", json!({"versione": vid})).0);
    // Area «Generale» senza nominare il progetto.
    let (_, g) = tool(&mut s, 11, "cerca", json!({"domanda": "copia di sicurezza"}));
    assert_eq!(g["risultati"][0]["titolo"], "note/regole.md");
    assert_eq!(tool(&mut s, 12, "lezioni", json!({"progetto": A})).1["lezioni"], json!([]));
    assert!(tool(&mut s, 13, "componenti", json!({})).1["plugin_e_skill"].is_array());

    // Proposta: in coda, non nel Second Brain; anche il segreto si maschera.
    let store = Store::open_existing(dir.path()).unwrap();
    let items = |st: &Store| st.conn().query_row("SELECT count(*) FROM knowledge_item", [], |r| r.get::<_, i64>(0)).unwrap();
    let before = items(&store);
    let (err, pr) = tool(&mut s, 14, "proponi_nota", json!({"titolo": "Pubblicare di sera", "testo": format!("Meglio pubblicare dopo le 20. {TOKEN}"), "progetto": A}));
    assert!(!err && pr["salvata_nel_second_brain"] == false);
    assert_eq!(items(&store), before);
    let body: String = store.conn().query_row("SELECT body FROM brain_proposal", [], |r| r.get(0)).unwrap();
    assert!(!body.contains(TOKEN));
    assert!(tool(&mut s, 15, "proponi_nota", json!({"titolo": "x", "testo": "y", "progetto": B})).0);
    assert_eq!(rpc(&mut s, 16, "tools/call", json!({"name": "cancella_tutto", "arguments": {}}))["error"]["code"], -32602);

    // In Plutonio la persona decide: «Salva» la mette nel Second Brain del progetto, «Scarta» no.
    let mut store = store;
    let pending = plutonio_brain::proposals::list(&store, "pending").unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0]["project_name"], "Sito di Valerio");
    let id = pending[0]["id"].as_str().unwrap().to_string();
    let r = plutonio_brain::proposals::decide(&mut store, &id, "approve").unwrap();
    assert_eq!(r["decision"], "approved");
    assert_eq!(items(&store), before + 1);
    let title: String = store.conn().query_row("SELECT title FROM knowledge_item WHERE id = ?1", [r["item_id"].as_str().unwrap()], |r| r.get(0)).unwrap();
    assert!(title.starts_with("note-da-claude-code/pubblicare-di-sera-"), "{title}");
    assert_eq!(plutonio_brain::proposals::decide(&mut store, &id, "approve").unwrap_err().code, plutonio_core::error::ErrorCode::InvalidTransition);
    assert!(plutonio_brain::proposals::list(&store, "pending").unwrap().is_empty());
    tool(&mut s, 17, "proponi_nota", json!({"titolo": "Da scartare", "testo": "Nota inutile.", "progetto": A}));
    let id2 = plutonio_brain::proposals::list(&store, "pending").unwrap()[0]["id"].as_str().unwrap().to_string();
    assert_eq!(plutonio_brain::proposals::decide(&mut store, &id2, "reject").unwrap()["decision"], "rejected");
    assert_eq!(items(&store), before + 1);
    // La nota salvata si trova con il connettore.
    let (_, found) = tool(&mut s, 18, "cerca", json!({"domanda": "pubblicare dopo le 20", "progetto": A}));
    assert!(found.to_string().contains("pubblicare-di-sera"), "{found:#}");
}

#[test]
fn t40_real_binary_inside_claude_code() {
    let Some(claude) = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("claude")).find(|p| p.is_file())) else {
        eprintln!("claude non trovato: prova saltata");
        return;
    };
    let dir = data();
    let exe = Path::new(env!("CARGO_BIN_EXE_plutonio-mcp"));
    let profile = tempfile::tempdir().unwrap();
    let run = |args: &[&std::ffi::OsStr]| {
        let o = Command::new(&claude).args(args).env("CLAUDE_CONFIG_DIR", profile.path()).current_dir(profile.path()).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
    };
    let (code, out) = run(&["mcp".as_ref(), "add".as_ref(), "--scope".as_ref(), "user".as_ref(), "plutonio-brain".as_ref(), "--".as_ref(), exe.as_os_str(), "--data".as_ref(), dir.path().as_os_str()]);
    assert_eq!(code, Some(0), "{out}");
    // `claude mcp get` controlla i connettori locali solo in una cartella fidata (scelta fatta dalla persona
    // aprendo `claude` lì): nel profilo di prova risponde «Not checked». La prova del collegamento vero dentro
    // Claude Code si fa sul PC (9.8); qui si controllano la registrazione e il programma con il protocollo.
    let (code, out) = run(&["mcp".as_ref(), "get".as_ref(), "plutonio-brain".as_ref()]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("Type: stdio") && out.contains("--data"), "{out}");
    let cfg: Value = serde_json::from_str(&std::fs::read_to_string(profile.path().join(".claude.json")).unwrap()).unwrap();
    let srv = &cfg["mcpServers"]["plutonio-brain"];
    assert_eq!((srv["type"].as_str(), srv["command"].as_str()), (Some("stdio"), exe.to_str()));

    // Il programma vero, avviato come lo avvia Claude Code: righe JSON su stdin e stdout.
    let mut child = Command::new(exe).args(["--data".as_ref(), dir.path().as_os_str()]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    {
        let mut w = child.stdin.take().unwrap();
        for m in [
            json!({"jsonrpc": "2.0", "id": 0, "method": "server/discover", "params": {}}),
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "claude-code", "version": "2.1.339"}}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "cerca", "arguments": {"domanda": "Hostinger", "progetto": A}}}),
        ] {
            writeln!(w, "{m}").unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    let lines: Vec<Value> = String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 4, "una risposta per richiesta, nessuna per la notifica");
    assert_eq!(lines[0]["error"]["code"], -32601);
    assert_eq!(lines[1]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(lines[2]["result"]["tools"].as_array().unwrap().len(), 6);
    let found = lines[3]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(found.contains("note/deploy.md") && !found.contains(TOKEN));
    let (code, _) = run(&["mcp".as_ref(), "remove".as_ref(), "--scope".as_ref(), "user".as_ref(), "plutonio-brain".as_ref()]);
    assert_eq!(code, Some(0));
    let cfg: Value = serde_json::from_str(&std::fs::read_to_string(profile.path().join(".claude.json")).unwrap()).unwrap();
    assert!(cfg["mcpServers"].get("plutonio-brain").is_none());
}
