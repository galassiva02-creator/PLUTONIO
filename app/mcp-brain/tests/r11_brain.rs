//! T-54 e T-55 (blueprint 1.1.0 §6.4, FR-043): connettore `plutonio-brain` con dati a una versione diversa.
//! T-54: dati alla versione 8 → riga leggibile e diagnosi JSON su stderr, modo ridotto (initialize e
//! tools/list rispondono, gli strumenti danno l'errore chiaro), poi dati portati alla 9 → funziona senza
//! riavvio. T-55: un'altra connessione tiene una transazione di scrittura e porta i dati alla versione
//! giusta entro 10 secondi → il connettore si apre normalmente.
use plutonio_brain::sources::ensure_general_project;
use plutonio_core::store::Store;
use plutonio_mcp::{open_or_reduced, Server, STARTUP_WAIT};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Dati veri alla versione 9, poi «riportati» alla 8 togliendo la riga della migrazione 9.
/// Restituisce la riga tolta, per rimetterla.
fn data_at_8() -> (tempfile::TempDir, (i64, String, String, String)) {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path()).unwrap();
    ensure_general_project(s.conn()).unwrap();
    assert_eq!(plutonio_core::store::supported_version(), 9);
    let row = s
        .conn()
        .query_row("SELECT version, name, checksum, applied_at FROM schema_migrations WHERE version = 9", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap();
    s.conn().execute("DELETE FROM schema_migrations WHERE version = 9", []).unwrap();
    drop(s);
    (dir, row)
}

fn put_back(conn: &Connection, row: &(i64, String, String, String)) {
    conn.execute("INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (?1, ?2, ?3, ?4)", rusqlite::params![row.0, row.1, row.2, row.3]).unwrap();
}

fn rpc(s: &mut Server, id: i64, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
    serde_json::from_str(&s.handle_line(&line).expect("risposta")).unwrap()
}

fn call(s: &mut Server, id: i64) -> (bool, String) {
    let r = rpc(s, id, "tools/call", json!({"name": "progetti", "arguments": {}}));
    (r["result"]["isError"] == true, r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string())
}

#[test]
fn t54_reduced_mode_then_recovery_without_restart() {
    let (dir, row) = data_at_8();
    let db = dir.path().join("plutonio.db");

    // Il programma vero: niente uscita, stderr con la frase e la diagnosi, poi risponde nel modo ridotto.
    let mut child = Command::new(env!("CARGO_BIN_EXE_plutonio-mcp"))
        .arg("--data")
        .arg(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for (id, m, p) in [(1, "initialize", json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "prova", "version": "1"}})),
                           (2, "tools/list", json!({})),
                           (3, "tools/call", json!({"name": "progetti", "arguments": {}}))] {
            writeln!(stdin, "{}", json!({"jsonrpc": "2.0", "id": id, "method": m, "params": p})).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "il programma non deve fallire: {out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("versione trovata 8") && stderr.contains("attesa 9"), "{stderr}");
    assert!(stderr.contains(&db.display().to_string()) || stderr.contains("plutonio.db"), "percorso nel messaggio: {stderr}");
    let diag: Value = stderr.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["plutonio_mcp"] == "reduced_mode").expect("riga JSON della diagnosi");
    assert_eq!((diag["diagnosis"]["found"].as_u64(), diag["diagnosis"]["supported"].as_u64()), (Some(8), Some(9)), "{diag:#}");
    assert_eq!(diag["diagnosis"]["files"]["db"]["exists"], true, "{diag:#}");
    let replies: Vec<Value> = String::from_utf8_lossy(&out.stdout).lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 3);
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "plutonio-brain");
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), 6);
    assert_eq!(replies[2]["result"]["isError"], true);

    // `--diagnose`: sola lettura, stampa la diagnosi ed esce.
    let before = std::fs::read(&db).unwrap();
    let d = Command::new(env!("CARGO_BIN_EXE_plutonio-mcp")).arg("--diagnose").arg("--data").arg(dir.path()).output().unwrap();
    let d: Value = serde_json::from_slice(&d.stdout).unwrap();
    assert_eq!((d["found"].as_u64(), d["supported"].as_u64()), (Some(8), Some(9)), "{d:#}");
    assert_eq!(d["packaged"]["packaged"], false, "{d:#}");
    assert_eq!(std::fs::read(&db).unwrap(), before, "--diagnose non scrive");

    // Nello stesso processo: modo ridotto, poi i dati tornano alla 9 e la chiamata dopo funziona.
    let (mut s, why) = open_or_reduced(dir.path(), None, Duration::ZERO);
    assert!(why.is_some() && !s.is_ready());
    assert!(rpc(&mut s, 1, "initialize", json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "prova", "version": "1"}}))["result"].is_object());
    assert_eq!(rpc(&mut s, 2, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().len(), 6);
    let (err, text) = call(&mut s, 3);
    assert!(err && text.contains("Il Second Brain non è disponibile") && text.contains("versione trovata 8") && text.contains("Ripara"), "{text}");
    put_back(&Connection::open(&db).unwrap(), &row);
    s.retry_every = Duration::ZERO;
    let (err, text) = call(&mut s, 4);
    assert!(!err, "dopo l'aggiornamento dei dati funziona senza riavvio: {text}");
    assert!(s.is_ready());
}

#[test]
fn t55_transient_state_waits_and_opens() {
    let (dir, row) = data_at_8();
    let db = dir.path().join("plutonio.db");
    let (tx, rx) = std::sync::mpsc::channel();
    let db2 = db.clone();
    let writer = std::thread::spawn(move || {
        let mut c = Connection::open(&db2).unwrap();
        let t = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        tx.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        put_back(&t, &row);
        t.commit().unwrap();
    });
    rx.recv().unwrap();
    let start = std::time::Instant::now();
    let (mut s, why) = open_or_reduced(Path::new(dir.path()), None, STARTUP_WAIT);
    writer.join().unwrap();
    assert!(why.is_none(), "si apre normalmente: {why:?}");
    assert!(s.is_ready() && start.elapsed() < STARTUP_WAIT + Duration::from_secs(2));
    let (err, text) = call(&mut s, 1);
    assert!(!err, "{text}");
}
