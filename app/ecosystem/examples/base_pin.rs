//! Tappa 1.2.3 (blueprint `specs/release-1.2-blueprint.md` §3 e §8): legge da GitHub, **in sola lettura**, il commit
//! e la licenza di ogni voce installabile della base; importa e verifica i plugin e le skill su un archivio di dati
//! **nuovo e separato** (mai i dati veri di Plutonio) e misura il peso (skill visibili, caratteri delle descrizioni)
//! e le parti eseguibili al commit letto. Scrive un rapporto JSON: niente cambia nella base, nei dati veri o in
//! Claude Code. Il rapporto lo legge Claude in cloud, che fissa i commit nella base e li riverifica (tappa 1.2.4).
//!
//! Uso: cargo run --release -p plutonio-ecosystem --example base_pin -- <base.json> <cartella-dati|--fake> <cartella-lavoro> <rapporto.json> [--only id,id]
//!
//! - `<cartella-dati>`: la cartella dei dati di Plutonio; se ne legge **solo** il token di sola lettura (D-41,
//!   protetto con DPAPI). Il database vero non si apre.
//! - `--fake`: collaudo in cloud con un GitHub finto (nessuna rete).
//! - `<cartella-lavoro>`: qui dentro nasce l'archivio di prova `copia-<ora>`.
//!
//! Voce installabile: `install_mode` diverso da `reference_only`, stato diverso da `escluso`/`solo_riferimento`,
//! fonte su GitHub. Connettori e programmi: solo commit e licenza (si installano da altri canali, D-36).
//! Commit: quello intero già nella base resta; abbreviato → si chiede a GitHub quello intero (stessa versione);
//! assente → ultimo commit del ramo indicato nell'indirizzo, altrimenti del ramo principale.
use plutonio_core::import::{RemoteSource, RepoInfo};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FAKE_SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// GitHub finto per il collaudo in cloud: ogni repository ha una skill; quelli con «hook» nel nome (ed ECC) anche un hook.
struct FakeGithub {
    requests: AtomicU64,
}

impl RemoteSource for FakeGithub {
    fn repo_info(&self, repo: &str) -> Result<RepoInfo, AppError> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        if repo.contains("missing") {
            return Err(AppError::new(ErrorCode::SourceNotFound, "Repository non trovato su GitHub, oppure privato."));
        }
        Ok(RepoInfo { full_name: repo.into(), html_url: format!("https://github.com/{repo}"), default_branch: "main".into(), license_spdx: Some("MIT".into()), source: "fake".into(), ..Default::default() })
    }
    fn resolve_commit(&self, _repo: &str, r: &str) -> Result<String, AppError> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        Ok(if full_sha(r) { r.to_string() } else { FAKE_SHA.into() })
    }
    fn download_archive(&self, repo: &str, _c: &str, dest: &Path, _m: u64, _x: &AtomicBool, _p: &dyn Fn(u64)) -> Result<u64, AppError> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        let name = repo.rsplit('/').next().unwrap_or("x").to_ascii_lowercase();
        let mut files: Vec<(String, String)> = vec![
            ("LICENSE".into(), "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software.\n".into()),
            (format!("skills/{name}/SKILL.md"), format!("---\nname: {name}\ndescription: Prova di {name} per il collaudo di base_pin.\n---\n\nIstruzioni.\n")),
        ];
        if name.contains("hook") || name == "ecc" {
            files.push(("hooks/hooks.json".into(), r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"node start.js"}]}]}}"#.into()));
            files.push(("hooks/start.js".into(), "console.log('ciao')\n".into()));
        }
        let mut w = zip::ZipWriter::new(std::fs::File::create(dest).map_err(AppError::io)?);
        for (path, content) in files {
            w.start_file(format!("repo-0123456/{path}"), zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(content.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        Ok(std::fs::metadata(dest).map_err(AppError::io)?.len())
    }
    fn requests_made(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn call(app: &mut App, command: &str, args: Value) -> Result<Value, AppError> {
    app.handle(&json!({"command": command, "args": args}))
}

fn full_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn short_sha(s: &str) -> bool {
    (7..40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `owner/name`, ramo e sottocartella da un indirizzo GitHub (`…/tree/<ramo>/<cartella>`).
fn parse_url(url: &str) -> Option<(String, Option<String>, Option<String>)> {
    let repo = plutonio_core::consent::repo_key(url)?;
    let rest = url.trim_end_matches('/').splitn(6, '/').nth(5).unwrap_or("");
    // rest = "tree/<ramo>/<cartella>" oppure ""
    let mut parts = rest.splitn(3, '/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("tree"), Some(branch), sub) => Some((repo, Some(branch.to_string()), sub.map(str::to_string))),
        _ => Some((repo, None, None)),
    }
}

fn installable(e: &Value) -> bool {
    e["install_mode"] != "reference_only"
        && !matches!(e["readiness"].as_str(), Some("escluso") | Some("solo_riferimento"))
        && e["source"]["url"].as_str().is_some_and(|u| u.contains("github.com/"))
}

fn wait_import(app: &mut App, job: &str) -> Value {
    let start = Instant::now();
    loop {
        match call(app, "import_status", json!({"job_id": job})) {
            Ok(s) if s["status"] == "running" || s["status"] == "pending" || s["status"] == "queued" => {}
            Ok(s) => return s,
            Err(e) => return json!({"status": "failed", "error": {"message": e.message}}),
        }
        if start.elapsed() > Duration::from_secs(900) {
            return json!({"status": "failed", "error": {"message": "importazione oltre 15 minuti"}});
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Peso, esiti della verifica e parti eseguibili dei componenti di un repository (sotto la cartella, se indicata).
fn measure(app: &App, repo: &str, sub: Option<&str>) -> Value {
    let conn = app.store().conn();
    let mut q = conn
        .prepare(
            "SELECT c.component_type, c.name, COALESCE(c.path_in_source, ''), s.url, v.id, v.description, v.license_value,
                    COALESCE((SELECT outcome FROM audit_result a WHERE a.version_id = v.id ORDER BY a.created_at DESC, a.id DESC LIMIT 1), 'not_audited'),
                    c.parent_component_id IS NULL
             FROM component c JOIN source_repository s ON s.id = c.source_repository_id
             JOIN component_version v ON v.component_id = c.id
             WHERE s.kind = 'github' AND c.archived_at IS NULL
               AND v.created_at = (SELECT MAX(created_at) FROM component_version w WHERE w.component_id = c.id)
             ORDER BY c.path_in_source",
        )
        .unwrap();
    type Row = (String, String, String, String, String, String, String, String, bool);
    let rows: Vec<Row> = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))
        .unwrap()
        .filter_map(|r| r.ok())
        .collect();
    let prefix = sub.map(|s| format!("{}/", s.trim_matches('/')));
    let mut by_type: BTreeMap<String, i64> = BTreeMap::new();
    let mut outcomes: BTreeMap<String, i64> = BTreeMap::new();
    let (mut skills, mut chars) = (0i64, 0i64);
    let mut blocked = vec![];
    let mut licenses: BTreeSet<String> = BTreeSet::new();
    let mut parts: Vec<String> = vec![];
    let (mut hooks, mut mcp, mut programs) = (false, false, false);
    for (kind, name, path, url, vid, desc, lic, outcome, top) in rows {
        if plutonio_core::consent::repo_key(&url).as_deref() != Some(repo) {
            continue;
        }
        if let Some(p) = &prefix {
            if !(path.starts_with(p.as_str()) || format!("{path}/") == *p) {
                continue;
            }
        }
        *by_type.entry(kind.clone()).or_default() += 1;
        *outcomes.entry(outcome.clone()).or_default() += 1;
        if kind == "skill" {
            skills += 1;
            chars += desc.chars().count() as i64;
        }
        if outcome == "blocked" {
            blocked.push(name.clone());
        }
        licenses.insert(lic);
        match kind.as_str() {
            "hook" => hooks = true,
            "mcp_server" => mcp = true,
            "executable" | "cli_tool" => programs = true,
            _ => {}
        }
        if top {
            for p in plutonio_ecosystem::prepare::executable_parts(app.store(), &vid).unwrap_or_default() {
                let l = p.to_ascii_lowercase();
                hooks |= l.contains("hook");
                mcp |= l.contains("mcp");
                if !parts.contains(&p) && parts.len() < 30 {
                    parts.push(p);
                }
            }
        }
    }
    json!({
        "components": by_type.values().sum::<i64>(),
        "by_type": by_type,
        "outcomes": outcomes,
        "blocked": blocked,
        "licenses_found": licenses,
        "weight": {"skills_visible": skills, "description_chars": chars, "measured": true},
        "executes": {"hooks": hooks, "mcp": mcp, "programs": programs, "parts": parts},
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        eprintln!("uso: base_pin <base.json> <cartella-dati|--fake> <cartella-lavoro> <rapporto.json> [--only id,id]");
        std::process::exit(2);
    }
    let (base_path, data, work, report_path) = (PathBuf::from(&args[0]), &args[1], PathBuf::from(&args[2]), PathBuf::from(&args[3]));
    let only: Option<BTreeSet<String>> = args.iter().position(|a| a == "--only").and_then(|i| args.get(i + 1)).map(|s| s.split(',').map(str::to_string).collect());
    let fake = data == "--fake";
    let started = now();

    let base: Value = serde_json::from_str(&std::fs::read_to_string(&base_path).expect("base leggibile")).expect("base JSON valida");
    let entries: Vec<Value> = base["entries"].as_array().cloned().unwrap_or_default().into_iter().filter(installable).filter(|e| only.as_ref().is_none_or(|o| o.contains(e["id"].as_str().unwrap_or("")))).collect();

    let remote: Arc<dyn RemoteSource> = if fake {
        Arc::new(FakeGithub { requests: AtomicU64::new(0) })
    } else {
        let dir = PathBuf::from(data);
        if !dir.join("keys/github-read-token").is_file() {
            eprintln!("Manca il token di sola lettura (D-41) in {}: senza, GitHub concede 60 richieste l'ora.", dir.display());
        }
        Arc::new(plutonio_fetch::GithubFetcher::new().with_token(plutonio_ecosystem::github_read::source(&dir)))
    };

    let copy = work.join(format!("copia-{started}"));
    std::fs::create_dir_all(&copy).expect("cartella di lavoro");
    let mut app = App::open(&copy).expect("archivio di prova");
    app.set_remote(remote.clone());

    // 1. Repository: licenza, ramo, commit (una sola lettura per repository e riferimento).
    let mut info: BTreeMap<String, Result<RepoInfo, String>> = BTreeMap::new();
    let mut resolved: BTreeMap<(String, String), Result<String, String>> = BTreeMap::new();
    let mut rows: Vec<Map<String, Value>> = vec![];
    for e in &entries {
        let id = e["id"].as_str().unwrap_or("").to_string();
        let url = e["source"]["url"].as_str().unwrap_or("");
        let mut row = Map::new();
        row.insert("id".into(), json!(id));
        row.insert("install_mode".into(), e["install_mode"].clone());
        row.insert("commit_before".into(), e["source"]["commit"].clone());
        row.insert("license_before".into(), e["license"].clone());
        let Some((repo, branch, sub)) = parse_url(url) else {
            row.insert("error".into(), json!("indirizzo GitHub non riconosciuto"));
            rows.push(row);
            continue;
        };
        row.insert("repo".into(), json!(repo));
        if let Some(s) = &sub {
            row.insert("subpath".into(), json!(s));
        }
        let ri = info.entry(repo.clone()).or_insert_with(|| remote.repo_info(&repo).map_err(|e| e.message)).clone();
        match &ri {
            Ok(i) => {
                row.insert("license_api".into(), json!(i.license_spdx.clone().unwrap_or_else(|| "unknown".into())));
                row.insert("default_branch".into(), json!(i.default_branch));
                row.insert("archived".into(), json!(i.archived));
                row.insert("pushed_at".into(), json!(i.pushed_at));
            }
            Err(m) => {
                row.insert("error".into(), json!(format!("repository: {m}")));
                rows.push(row);
                continue;
            }
        }
        let before = e["source"]["commit"].as_str().unwrap_or("unknown").to_ascii_lowercase();
        let reference = if full_sha(&before) || short_sha(&before) { before.clone() } else { branch.clone().unwrap_or_else(|| ri.as_ref().map(|i| i.default_branch.clone()).unwrap_or_else(|_| "main".into())) };
        row.insert("commit_from".into(), json!(if full_sha(&before) { "base" } else if short_sha(&before) { "base_abbreviato" } else { "ramo" }));
        row.insert("reference".into(), json!(reference));
        let sha = resolved.entry((repo.clone(), reference.clone())).or_insert_with(|| remote.resolve_commit(&repo, &reference).map_err(|e| e.message)).clone();
        match sha {
            Ok(s) => {
                row.insert("commit".into(), json!(s));
            }
            Err(m) => {
                row.insert("error".into(), json!(format!("commit: {m}")));
            }
        }
        rows.push(row);
    }

    // 2. Importazione dei plugin e delle skill (una per repository e commit), poi una verifica di tutto.
    let mut imports: BTreeMap<(String, String), Value> = BTreeMap::new();
    for row in &rows {
        if !matches!(row["install_mode"].as_str(), Some("claude_plugin") | Some("skill_folder")) {
            continue;
        }
        let (Some(repo), Some(sha)) = (row.get("repo").and_then(Value::as_str), row.get("commit").and_then(Value::as_str)) else { continue };
        let key = (repo.to_string(), sha.to_string());
        if imports.contains_key(&key) {
            continue;
        }
        eprintln!("importo {repo} @ {}", &sha[..7]);
        let started = call(&mut app, "import_preview", json!({"source": {"kind": "github", "repo": repo, "ref": sha}})).and_then(|p| {
            let job = p["job_id"].as_str().unwrap_or_default().to_string();
            call(&mut app, "import_start", json!({"job_id": job})).map(|_| job)
        });
        let outcome = match started {
            Ok(job) => {
                let s = wait_import(&mut app, &job);
                json!({"status": s["status"], "error": s["error"]["message"]})
            }
            Err(e) => json!({"status": "failed", "error": e.message}),
        };
        imports.insert(key, outcome);
    }
    let mut audit = json!({"status": "skipped"});
    if !imports.is_empty() {
        audit = match call(&mut app, "audit_start", json!({"scope": {"kind": "all"}})) {
            Ok(r) => {
                let run = r["id"].as_str().unwrap_or_default().to_string();
                let t = Instant::now();
                loop {
                    let s = call(&mut app, "audit_status", json!({"run_id": run})).unwrap_or_else(|e| json!({"status": "failed", "error": {"message": e.message}}));
                    if s["status"] != "running" || t.elapsed() > Duration::from_secs(1800) {
                        break json!({"status": s["status"], "error": s["error"]["message"]});
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
            Err(e) => json!({"status": "failed", "error": e.message}),
        };
    }

    // 3. Misure per voce.
    let mut out = vec![];
    let mut summary: BTreeMap<String, i64> = BTreeMap::new();
    for mut row in rows {
        let (repo, sha) = (row.get("repo").and_then(Value::as_str).map(str::to_string), row.get("commit").and_then(Value::as_str).map(str::to_string));
        if let (Some(repo), Some(sha)) = (&repo, &sha) {
            if let Some(imp) = imports.get(&(repo.clone(), sha.clone())) {
                row.insert("import".into(), imp.clone());
                if imp["status"] == "completed" {
                    let m = measure(&app, repo, row.get("subpath").and_then(Value::as_str));
                    row.insert("audit".into(), m);
                }
            }
        }
        let state = if row.contains_key("error") {
            "errore"
        } else if row.get("import").is_some_and(|i| i["status"] != "completed") {
            "importazione_fallita"
        } else if row.get("audit").is_some_and(|a| a["components"] == 0) {
            "nessuna_parte_trovata"
        } else if row.get("audit").is_some_and(|a| a["blocked"].as_array().is_some_and(|b| !b.is_empty())) {
            "bloccato_dalla_verifica"
        } else if row.get("license_api").and_then(Value::as_str) == Some("unknown") && row.get("license_before").and_then(Value::as_str) == Some("unknown") {
            "licenza_sconosciuta"
        } else {
            "ok"
        };
        row.insert("state".into(), json!(state));
        *summary.entry(state.into()).or_default() += 1;
        out.push(Value::Object(row));
    }

    let report = json!({
        "kind": "r12-pin",
        "version": 1,
        "fake": fake,
        "started_unix": started,
        "finished_unix": now(),
        "base_entries": base["entries"].as_array().map(|a| a.len()),
        "checked": out.len(),
        "requests": remote.requests_made(),
        "copy_dir": copy.to_string_lossy(),
        "audit_run": audit,
        "summary": summary,
        "entries": out,
    });
    if let Some(p) = report_path.parent() {
        std::fs::create_dir_all(p).ok();
    }
    std::fs::write(&report_path, serde_json::to_string_pretty(&report).unwrap()).expect("rapporto scritto");
    println!("{}", json!({"checked": report["checked"], "summary": report["summary"], "requests": report["requests"], "report": report_path.to_string_lossy()}));
}
