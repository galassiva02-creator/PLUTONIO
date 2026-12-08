//! T-42 dall'interfaccia (D-40, tappa 9.5): «Prepara tutto» con un GitHub finto e Claude Code vero
//! in un profilo separato. Un gesto, poi solo `setup_prepare_tick`: le voci previste si prendono,
//! si verificano, si approvano e si installano; una voce nuova resta fuori; ciò che c'è già non si
//! reinstalla; consenso ritirato → tutto si ferma.
use plutonio_brain::host::{BrainHost, EmbedSource};
use plutonio_core::import::{RemoteSource, RepoInfo};
use plutonio_core::ipc::App;
use plutonio_core::{AppError, ErrorCode};
use plutonio_ecosystem::{Below, EcoHost};
use plutonio_orchestrator::host::TaskHost;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const SHA: &str = "1111111111111111111111111111111111111111";
const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

struct FakeGithub {
    repos: BTreeMap<String, Vec<(String, String)>>,
    requests: AtomicU64,
}

impl RemoteSource for FakeGithub {
    fn repo_info(&self, repo: &str) -> Result<RepoInfo, AppError> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        if !self.repos.contains_key(&repo.to_ascii_lowercase()) {
            return Err(AppError::new(ErrorCode::NotFound, "Repository non trovato."));
        }
        Ok(RepoInfo { full_name: repo.into(), html_url: format!("https://github.com/{repo}"), default_branch: "main".into(), license_spdx: Some("MIT".into()), source: "github_rest_api".into(), ..Default::default() })
    }
    fn resolve_commit(&self, _repo: &str, _r: &str) -> Result<String, AppError> {
        Ok(SHA.into())
    }
    fn download_archive(&self, repo: &str, _c: &str, dest: &Path, _m: u64, _x: &AtomicBool, _p: &dyn Fn(u64)) -> Result<u64, AppError> {
        let mut w = zip::ZipWriter::new(std::fs::File::create(dest).unwrap());
        for (path, content) in &self.repos[&repo.to_ascii_lowercase()] {
            w.start_file(format!("repo-1111111/{path}"), zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(content.as_bytes()).unwrap();
        }
        w.finish().unwrap();
        Ok(std::fs::metadata(dest).unwrap().len())
    }
    fn requests_made(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }
}

fn files(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

type H = EcoHost<BrainHost<TaskHost>>;

fn send(h: &mut H, command: &str, args: Value) -> Result<Value, AppError> {
    h.handle(&json!({"command": command, "args": args}))
}

fn expect(h: &H, id: &str, url: &str) {
    h.inner()
        .store()
        .conn()
        .execute("INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, '2026-12-08T00:00:00Z')",
            rusqlite::params![id, json!({"id": id, "name": id, "install_mode": "claude_plugin", "readiness": "da_importare", "source": {"url": url, "commit": SHA}}).to_string()])
        .unwrap();
}

fn run_until_done(h: &mut H) -> Value {
    for _ in 0..2000 {
        let s = send(h, "setup_prepare_tick", json!({})).unwrap();
        if s["done"] == true {
            return s;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("«Prepara tutto» non è finito");
}

#[test]
fn t42_prepare_all_from_the_interface() {
    let Some(claude) = plutonio_model::find_claude(std::env::var_os("PATH").as_deref()) else {
        eprintln!("claude non è nel PATH: prova non eseguita");
        return;
    };
    let mut repos = BTreeMap::new();
    repos.insert("prova/social-kit".to_string(), files(&[
        ("LICENSE", MIT),
        (".claude-plugin/plugin.json", "{\n  \"name\": \"social-kit\",\n  \"version\": \"1.0.0\",\n  \"description\": \"Plugin previsto con programmi\",\n  \"author\": { \"name\": \"Autore di prova\" }\n}\n"),
        ("hooks/hooks.json", "{\"hooks\": {\"PostToolUse\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"echo fatto\"}]}]}}\n"),
        ("skills/didascalia/SKILL.md", "---\nname: didascalia\ndescription: Scrive una didascalia per un post\n---\nScrivi la didascalia, poi controllala con caption.py.\n"),
        ("skills/didascalia/caption.py", "print('controllo')\n"),
    ]));
    repos.insert("prova/video-skills".to_string(), files(&[
        ("LICENSE", MIT),
        ("skills/video-breve/SKILL.md", "---\nname: video-breve\ndescription: Prepara un video breve\n---\nPrepara il video con render.js.\n"),
        ("skills/video-breve/render.js", "console.log('render')\n"),
    ]));
    let github = Arc::new(FakeGithub { repos, requests: AtomicU64::new(0) });
    let (data, profile) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut app = App::open(data.path()).unwrap();
    app.set_remote(github.clone());
    let engine = plutonio_builder::host::Engine::claude(claude, data.path());
    let mut install = plutonio_installer::host::InstallHost::new(plutonio_builder::host::Host::new(app, Some(engine)));
    install.profile_override = Some(profile.path().to_path_buf());
    let brain = BrainHost::new(TaskHost::new(install, None), None, None, EmbedSource::TestHashing);
    let mut h: H = EcoHost::new(brain, None);

    // La base vera resta fuori da questa prova: solo due voci previste di prova.
    send(&mut h, "align_plan", json!({})).unwrap();
    h.inner().store().conn().execute("UPDATE expected_component SET excluded = 1", []).unwrap();
    expect(&h, "prova/social-kit", "https://github.com/prova/social-kit");
    expect(&h, "prova/video-skills", "https://github.com/prova/video-skills");

    // Senza «Prepara tutto» il tick non fa nulla.
    assert_eq!(send(&mut h, "setup_prepare_tick", json!({})).unwrap_err().code, ErrorCode::NotFound);
    assert_eq!(send(&mut h, "consent_status", json!({})).unwrap()["active"], Value::Null);

    // Un gesto.
    let s = send(&mut h, "setup_prepare_all", json!({})).unwrap();
    assert!(s["consent"]["id"].is_string());
    let s = run_until_done(&mut h);
    let log = s["log"].as_array().unwrap();
    let installed: Vec<&str> = log.iter().filter(|l| l["what"] == "install" && l["outcome"] == "ok").map(|l| l["name"].as_str().unwrap()).collect();
    assert_eq!(installed.len(), 2, "{s:#}");
    assert!(installed.contains(&"social-kit") && installed.contains(&"video-breve"), "{s:#}");
    assert_eq!(s["failed"], 0, "{s:#}");
    // Nessuna conferma chiesta: nessun evento «aspetta la conferma».
    let waits: i64 = h.inner().store().conn().query_row("SELECT count(*) FROM audit_event WHERE action = 'install.confirmation_required'", [], |r| r.get(0)).unwrap();
    assert_eq!(waits, 0);
    let settings: Value = serde_json::from_slice(&std::fs::read(profile.path().join("settings.json")).unwrap()).unwrap();
    assert_eq!(settings["enabledPlugins"]["social-kit@plutonio-local"], true, "{settings:#}");

    // Il piano ora dice «pronto» o «da configurare» (mai «da installare»), e il secondo giro non reinstalla.
    let plan = send(&mut h, "align_plan", json!({})).unwrap();
    for id in ["prova/social-kit", "prova/video-skills"] {
        let it = plan["items"].as_array().unwrap().iter().find(|i| i["id"] == id).unwrap();
        assert!(it["readiness"] == "pronto" || it["readiness"] == "da_configurare", "{it:#}");
    }
    let ids: Vec<String> = {
        let conn = h.inner().store().conn();
        let mut st = conn.prepare("SELECT id FROM installation WHERE state = 'installed'").unwrap();
        let r = st.query_map([], |r| r.get::<_, String>(0)).unwrap().map(|x| x.unwrap()).collect();
        r
    };
    for id in ids {
        send(&mut h, "install_check", json!({"installation_id": id})).unwrap();
    }
    send(&mut h, "setup_prepare_all", json!({})).unwrap();
    let s = run_until_done(&mut h);
    assert_eq!(s["log"].as_array().unwrap().iter().filter(|l| l["what"] == "install" && l["outcome"] == "ok").count(), 0, "{s:#}");
    assert_eq!(s["skipped"], 2, "{s:#}");

    // Consenso ritirato: la preparazione si ferma.
    assert_eq!(send(&mut h, "consent_revoke", json!({})).unwrap()["revoked"], true);
    assert_eq!(send(&mut h, "setup_prepare_tick", json!({})).unwrap_err().code, ErrorCode::NotFound);
}
