//! Catalogo di prova per l'adapter «cartella di skill»: skill importate da una cartella, verificate e approvate.
#![allow(dead_code)]
use plutonio_core::ipc::App;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

pub const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

pub fn check(schema: &str, v: &Value) {
    let s: Value = serde_json::from_str(schema).unwrap();
    let val = jsonschema::draft202012::new(&s).unwrap();
    let errs: Vec<String> = val.iter_errors(v).map(|e| format!("{e} @ {}", e.instance_path())).collect();
    assert!(errs.is_empty(), "{errs:?}\n{v:#}");
}

pub fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
}

pub fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args })).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

pub fn wait(app: &mut App, status_cmd: &str, key: &str, id: &str) {
    let start = Instant::now();
    loop {
        let s = call(app, status_cmd, json!({ key: id }));
        if s["status"] != "running" {
            assert_eq!(s["status"], "completed", "{s}");
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn import(app: &mut App, dir: &Path) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": dir.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
}

pub fn version_of(app: &mut App, name: &str, kind: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name && i["component_type"] == kind).unwrap_or_else(|| panic!("manca {kind} {name}: {r:#}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

pub fn approve(app: &mut App, v: &str) {
    let p = call(app, "component_decide_preview", json!({"version_id": v}));
    call(app, "component_decide", json!({"version_id": v, "plan_hash": p["plan_hash"], "decision": "approved"}));
}

pub struct Cat {
    pub dirs: Vec<tempfile::TempDir>,
    pub app: App,
}

impl Cat {
    pub fn data(&self) -> &Path {
        self.dirs[0].path()
    }
}

/// Catalogo con: `conta-parole` (portabile), `usa-claude` (con parti solo di Claude Code), `Nome-Sbagliato`
/// (nome non valido nel formato aperto), `senza-licenza` (licenza ignota), `con-script` (con uno script).
pub fn catalog() -> (Cat, Vec<(String, String)>) {
    let (data, repo, nolic) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(repo.path(), &[
        ("LICENSE", MIT),
        ("skills/conta-parole/SKILL.md", "---\nname: conta-parole\ndescription: Conta le parole di un testo e dice le più frequenti. Usala quando chiedono statistiche su un testo.\n---\nLeggi il testo, conta le parole e riporta le dieci più frequenti.\n"),
        ("skills/conta-parole/esempi.md", "# Esempi\n\nTesto breve → 3 parole.\n"),
        ("skills/usa-claude/SKILL.md", "---\nname: usa-claude\ndescription: Riassume il progetto usando gli argomenti passati.\nargument-hint: \"[cartella]\"\nmodel: sonnet\n---\nRiassumi la cartella $ARGUMENTS e leggi anche ${CLAUDE_SKILL_DIR}/note.md.\n"),
        ("skills/Nome-Sbagliato/SKILL.md", "---\nname: Nome-Sbagliato\ndescription: Una skill con un nome che il formato aperto non accetta.\n---\nFai qualcosa.\n"),
        ("skills/senza-nome/SKILL.md", "---\ndescription: Una skill senza il campo name, come accetta Claude Code.\n---\nFai qualcosa di utile.\n"),
        ("skills/con-script/SKILL.md", "---\nname: con-script\ndescription: Esegue uno script.\n---\nEsegui scripts/run.sh.\n"),
        ("skills/con-script/scripts/run.sh", "#!/bin/sh\necho ciao\n"),
    ]);
    write(nolic.path(), &[
        ("skills/senza-licenza/SKILL.md", "---\nname: senza-licenza\ndescription: Una skill senza licenza dichiarata.\n---\nFai qualcosa.\n"),
    ]);
    let mut app = plutonio_core::ipc::App::open(data.path()).unwrap();
    import(&mut app, repo.path());
    import(&mut app, nolic.path());
    let mut out = vec![];
    for n in ["conta-parole", "usa-claude", "Nome-Sbagliato", "senza-nome", "senza-licenza", "con-script"] {
        let v = version_of(&mut app, n, "skill");
        if n != "con-script" {
            approve(&mut app, &v);
        }
        out.push((n.to_string(), v));
    }
    (Cat { dirs: vec![data, repo, nolic], app }, out)
}

pub fn v<'a>(list: &'a [(String, String)], name: &str) -> &'a str {
    &list.iter().find(|(n, _)| n == name).unwrap().1
}
