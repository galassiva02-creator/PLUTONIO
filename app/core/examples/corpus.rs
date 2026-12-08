//! P2-14 e P2-15 — Importa il corpus della Fase 0 (cartelle già scaricate ai commit fissati)
//! attraverso l'app vera e misura i tempi. Non usa la rete.
//! Uso: cargo run --release -p plutonio-core --example corpus -- <corpus> <report.json>
use plutonio_core::ipc::App;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

const CORPUS: &[(&str, &str, &str)] = &[
    ("anthropics/claude-plugins-official", "669039194fe272fe458c3c112cb6441b6dcc25a2", "plugins/plugin-dev"),
    ("cloudflare/security-audit-skill", "c1c8a8c1471069fb0e188eeaff69b8e8db6564a8", ""),
    ("obra/superpowers", "22f0b463e7a5e579904dd6211a520321035526f7", ""),
    ("nextlevelbuilder/ui-ux-pro-max-skill", "10228aa6ab781b803a3f3fe9e47c19344376d728", ""),
    ("anthropics/skills", "c82f95bc9d46711013adb11f692bcd915f559ce0", ""),
    ("mattpocock/skills", "3744ea927a04433bce380acf70dcb4e7aa18c217", ""),
    ("addyosmani/agent-skills", "57d90c8b288b6d87787e6451f24af6e095ef4488", ""),
    ("DietrichGebert/ponytail", "ebd8654c2c627f721eb8f9c0d1bd4090a29f9e10", ""),
    ("pbakaus/impeccable", "d94baf8aebc4a470f0e81cddcb0795d7bf4b76a8", ""),
    ("garrytan/gstack", "6c9ffa552768cf8963dda3253400e7a617bd1455", ""),
    ("affaan-m/ECC", "4adeee6732a12d1540f49a4d50a38ce8c97f9a53", ""),
    ("anthropics/claude-plugins-official", "669039194fe272fe458c3c112cb6441b6dcc25a2", ""),
];

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({"command": command, "args": args})).unwrap_or_else(|e| panic!("{command}: {e:?}"))
}

fn import(app: &mut App, path: &Path, url: &str) -> (Value, f64) {
    let started = Instant::now();
    let source = json!({"kind": "local_dir", "path": path.to_string_lossy(), "declared_url": url});
    let preview = call(app, "import_preview", json!({"source": source}));
    let job = preview["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    loop {
        let s = call(app, "import_status", json!({"job_id": job}));
        if s["status"] != "running" {
            assert_eq!(s["status"], "completed", "{s}");
            return (json!({"preview": preview, "result": s["result"]}), started.elapsed().as_secs_f64());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn median_ms(app: &mut App, args: Value) -> (f64, u64) {
    let mut times = Vec::new();
    let mut total = 0;
    for _ in 0..21 {
        let t = Instant::now();
        let r = call(app, "catalog_search", args.clone());
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        total = r["total"].as_u64().unwrap_or(0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (times[times.len() / 2], total)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let corpus = std::path::PathBuf::from(args.next().expect("cartella del corpus"));
    let out = args.next().expect("file del rapporto");
    let data = std::env::temp_dir().join(format!("plutonio-corpus-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let mut app = App::open(&data).unwrap();
    let mut rows = Vec::new();
    for (repo, sha, sub) in CORPUS {
        let mut dir = corpus.join(repo.replace('/', "_"));
        if !sub.is_empty() {
            dir = dir.join(sub);
        }
        let (r, secs) = import(&mut app, &dir, &format!("https://github.com/{repo}"));
        let res = &r["result"];
        println!("{repo}{}: {} file, {:?} in {secs:.2} s", if sub.is_empty() { String::new() } else { format!(" ({sub})") }, res["file_count"], res["components"]);
        rows.push(json!({
            "repository": repo, "commit": sha, "subpath": sub, "seconds": (secs * 100.0).round() / 100.0,
            "commit_read_from_git": r["preview"]["commit_sha"], "file_count": res["file_count"], "total_bytes": res["total_bytes"],
            "skipped": res["skipped"].as_array().map(|a| a.len()), "components": res["components"], "findings": res["findings"],
            "executable_surfaces": res["executable_surfaces"], "scripts_executed": res["scripts_executed"],
            "declared_license": r["preview"]["declared_license"]["value"],
        }));
    }
    // Reimportazione del repository più grande: nessuna versione nuova attesa.
    let (again, secs) = import(&mut app, &corpus.join("garrytan_gstack"), "https://github.com/garrytan/gstack");
    let status = call(&mut app, "app_status", json!({}));
    let mut searches = Vec::new();
    for (name, a) in [
        ("testo «review»", json!({"text": "review", "limit": 25})),
        ("tipo skill", json!({"filters": {"component_type": ["skill"]}, "limit": 25})),
        ("testo e filtri combinati", json!({"text": "security", "filters": {"component_type": ["skill"], "has_executable_surface": false}, "limit": 25})),
        ("elenco completo, prima pagina", json!({"limit": 25})),
    ] {
        let (ms, total) = median_ms(&mut app, a);
        searches.push(json!({"query": name, "median_ms": (ms * 100.0).round() / 100.0, "results": total}));
    }
    let mut samples = serde_json::Map::new();
    for rule in ["plaintext_credential", "prompt_injection", "data_exfiltration"] {
        let page = call(&mut app, "finding_list", json!({"rule": [rule], "limit": 8}));
        let items: Vec<Value> = page["items"].as_array().unwrap().iter().map(|f| json!({"path": f["path"], "excerpt": f["excerpt"]})).collect();
        samples.insert(rule.into(), json!(items));
    }
    let report = json!({
        "finding_samples": samples,
        "measured_at": "2026-12-07", "environment": "cloud Linux, build release",
        "imports": rows,
        "reimport_gstack": {"seconds": (secs * 100.0).round() / 100.0, "versions_created": again["result"]["versions_created"], "versions_unchanged": again["result"]["versions_unchanged"]},
        "components_total": status["components"], "searches": searches,
    });
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&json!({"reimport": report["reimport_gstack"], "components": report["components_total"], "searches": report["searches"]})).unwrap());
    let _ = std::fs::remove_dir_all(&data);
}
