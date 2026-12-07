//! P2-17 — Prova dal vero su Windows: importazione da GitHub (rete vera, sola lettura, senza account),
//! da cartella e da .zip, attraverso l'app, su una cartella dati temporanea.
//! Uso: cargo run --release -p plutonio-fetch --example p2_17 -- <rapporto.json>
use plutonio_core::import::RemoteSource;
use plutonio_core::ipc::App;
use plutonio_fetch::GithubFetcher;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Repository pubblico piccolo, licenza MIT, già nel corpus della Fase 0.
const REPO: &str = "cloudflare/security-audit-skill";
const PINNED: &str = "c1c8a8c1471069fb0e188eeaff69b8e8db6564a8";
const SKILL: &str = "---\nname: review\ndescription: Reviews a pull request\n---\nReview the changed files.\n";

struct Report {
    checks: Vec<Value>,
    failed: usize,
}
impl Report {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) {
        let detail = detail.into();
        println!("{}  {name}  {detail}", if ok { "PASS" } else { "FAIL" });
        if !ok {
            self.failed += 1;
        }
        self.checks.push(json!({"name": name, "ok": ok, "detail": detail}));
    }
}

fn run(app: &mut App, source: Value) -> Result<(Value, Value, f64), Value> {
    let t = Instant::now();
    let preview = app.handle(&json!({"command": "import_preview", "args": {"source": source}})).map_err(|e| json!(e))?;
    let job = preview["job_id"].as_str().unwrap().to_string();
    app.handle(&json!({"command": "import_start", "args": {"job_id": job}})).map_err(|e| json!(e))?;
    loop {
        let s = app.handle(&json!({"command": "import_status", "args": {"job_id": job}})).map_err(|e| json!(e))?;
        if s["status"] != "running" {
            if s["status"] == "completed" {
                return Ok((preview, s["result"].clone(), t.elapsed().as_secs_f64()));
            }
            return Err(s["error"].clone());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn main() {
    let out = std::env::args().nth(1).expect("uso: p2_17 <rapporto.json>");
    let base = std::env::temp_dir().join(format!("plutonio-p2-17-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()));
    let data = base.join("data");
    let mut app = App::open(&data).unwrap();
    let fetcher = Arc::new(GithubFetcher::new());
    app.set_remote(fetcher.clone());
    let mut r = Report { checks: Vec::new(), failed: 0 };

    // 1. GitHub vero, ramo predefinito.
    match run(&mut app, json!({"kind": "github", "repo": REPO})) {
        Ok((preview, result, secs)) => {
            let sha = preview["commit_sha"].as_str().unwrap_or("");
            r.check("GitHub: anteprima con commit esatto di 40 caratteri", sha.len() == 40, sha);
            r.check("GitHub: licenza dichiarata letta", preview["declared_license"]["value"] == "MIT", preview["declared_license"]["value"].to_string());
            r.check("GitHub: metriche con data e fonte", preview["metrics"]["observed_at"].is_string() && preview["metrics"]["source"].is_string(), preview["metrics"].to_string());
            let skills = result["components"]["skill"].as_u64().unwrap_or(0);
            r.check("GitHub: importazione conclusa, almeno una skill, nessuno script eseguito", skills >= 1 && result["scripts_executed"] == 0, format!("{} in {secs:.1} s", result["components"]));
            if sha == PINNED {
                r.check("GitHub: stesso commit del corpus della Fase 0", true, "il repository non è cambiato");
            } else {
                r.check("GitHub: commit diverso da quello del corpus (il repository è stato aggiornato)", true, sha);
            }
        }
        Err(e) => r.check("GitHub: importazione dal vero", false, e.to_string()),
    }
    let hosts = fetcher.hosts_contacted();
    r.check(
        "Rete: contattati solo host di GitHub consentiti",
        !hosts.is_empty() && hosts.iter().all(|h| h == "api.github.com" || h == "codeload.github.com"),
        hosts.join(", "),
    );
    r.check("Rete: host dell'archivio è codeload.github.com (ipotesi del blueprint)", hosts.iter().any(|h| h == "codeload.github.com"), hosts.join(", "));

    // 2. Controllo aggiornamenti e repository inesistente.
    let list = app.handle(&json!({"command": "source_list", "args": {}})).unwrap();
    if let Some(id) = list["items"].as_array().and_then(|a| a.first()).and_then(|s| s["id"].as_str()) {
        match app.handle(&json!({"command": "source_check_update", "args": {"id": id}})) {
            Ok(c) => r.check("GitHub: controllo aggiornamenti", c["update_available"] == false, c.to_string()),
            Err(e) => r.check("GitHub: controllo aggiornamenti", false, e.message),
        }
    }
    match app.handle(&json!({"command": "import_preview", "args": {"source": {"kind": "github", "repo": "plutonio-test-owner-0000/does-not-exist-0000"}}})) {
        Err(e) => r.check("GitHub: repository inesistente, errore chiaro", format!("{:?}", e.code).contains("SourceNotFound"), e.message),
        Ok(v) => r.check("GitHub: repository inesistente, errore chiaro", false, v.to_string()),
    }

    // 3. Cartella locale con uno script trappola.
    let folder = base.join("cartella prova");
    let sentinel = base.join("SENTINELLA");
    std::fs::create_dir_all(folder.join("skills").join("review")).unwrap();
    std::fs::write(folder.join("skills").join("review").join("SKILL.md"), SKILL).unwrap();
    std::fs::write(folder.join("install.cmd"), format!("echo x > \"{}\"\r\n", sentinel.display())).unwrap();
    std::fs::write(folder.join("package.json"), format!("{{\"name\":\"t\",\"scripts\":{{\"postinstall\":\"echo x > {}\"}}}}", sentinel.display().to_string().replace('\\', "\\\\"))).unwrap();
    match run(&mut app, json!({"kind": "local_dir", "path": folder.to_string_lossy()})) {
        Ok((_, result, secs)) => r.check("Cartella: importazione conclusa", result["components"]["skill"] == 1, format!("{} in {secs:.2} s", result["components"])),
        Err(e) => r.check("Cartella: importazione conclusa", false, e.to_string()),
    }
    r.check("Cartella: nessun file sentinella creato", !sentinel.exists(), "");

    // 4. File .zip.
    let zip_path = base.join("prova.zip");
    {
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        w.start_file("pacchetto/skills/notes/SKILL.md", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(SKILL.replace("review", "notes").as_bytes()).unwrap();
        w.finish().unwrap();
    }
    match run(&mut app, json!({"kind": "archive", "path": zip_path.to_string_lossy()})) {
        Ok((_, result, secs)) => r.check("Zip: importazione conclusa", result["components"]["skill"] == 1, format!("{} in {secs:.2} s", result["components"])),
        Err(e) => r.check("Zip: importazione conclusa", false, e.to_string()),
    }

    let report = json!({"test": "P2-17", "requests_to_github": fetcher.requests_made(), "hosts": hosts, "ok": r.failed == 0, "checks": r.checks});
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
    println!("\n{} controlli, {} falliti", report["checks"].as_array().unwrap().len(), r.failed);
    std::process::exit(if r.failed == 0 { 0 } else { 1 });
}
