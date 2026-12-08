//! Prove della tappa 4.4 (blueprint della Fase 4, §9): P4-12, P4-13, P4-14, P4-15, P4-16,
//! più esportazione e dati riservati (T-14) nel pacchetto.
//! Con `claude` nel PATH le prove P4-13 e P4-14 usano Claude Code vero, solo in un profilo separato:
//! i comandi `claude plugin` non chiamano il modello e non usano l'abbonamento.
use plutonio_builder::package::{self, rebuild_hash, save_to_catalog, Verifier};
use plutonio_builder::session::set_consent;
use plutonio_builder::{Builder, Limits, View};
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_model::{find_claude, ClaudeCodeProvider, PluginCli, ScriptedProvider};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MIT: &str = "MIT License\n\nCopyright (c) 2026 Autore di prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";
const ADAPTER_RESULT: &str = include_str!("../../../architecture/schemas/adapter-result.schema.json");

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, content) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
}

fn call(app: &mut App, command: &str, args: Value) -> Value {
    app.handle(&json!({ "command": command, "args": args })).unwrap_or_else(|e| panic!("{command}: {e} {}", e.details))
}

fn wait(app: &mut App, status_cmd: &str, key: &str, id: &str) {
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

fn import_dir(app: &mut App, path: &Path) {
    let p = call(app, "import_preview", json!({"source": {"kind": "local_dir", "path": path.to_string_lossy()}}));
    let job = p["job_id"].as_str().unwrap().to_string();
    call(app, "import_start", json!({"job_id": job}));
    wait(app, "import_status", "job_id", &job);
}

fn version(app: &mut App, name: &str) -> String {
    let r = call(app, "catalog_search", json!({"text": "", "limit": 500}));
    let item = r["items"].as_array().unwrap().iter().find(|i| i["name"] == name).unwrap_or_else(|| panic!("manca {name}: {r}")).clone();
    call(app, "component_get", json!({"id": item["id"]}))["version_id"].as_str().unwrap().to_string()
}

fn audit_all(app: &mut App) {
    let run = call(app, "audit_start", json!({"scope": {"kind": "all"}}));
    wait(app, "audit_status", "run_id", run["id"].as_str().unwrap());
}

fn approve(app: &mut App, v: &str) {
    let p = call(app, "component_decide_preview", json!({"version_id": v}));
    call(app, "component_decide", json!({"version_id": v, "plan_hash": p["plan_hash"], "decision": "approved"}));
}

struct Env {
    _dirs: Vec<tempfile::TempDir>,
    app: App,
    review_code: String,
}

/// Catalogo con una skill approvata sotto MIT, con il file di licenza nella radice del repository.
fn env() -> Env {
    let (data, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(repo.path(), &[
        ("LICENSE", MIT),
        ("skills/review-code/SKILL.md", "---\ndescription: Review code quality and list improvements by priority\n---\nRead the project files and list the improvements, most important first, each with a reason.\n"),
        ("skills/review-code/checklist.md", "# Checklist\n\n- naming\n- tests\n"),
    ]);
    let mut app = App::open(data.path()).unwrap();
    import_dir(&mut app, repo.path());
    audit_all(&mut app);
    let review_code = version(&mut app, "review-code");
    approve(&mut app, &review_code);
    set_consent(app.store().conn(), true).unwrap();
    Env { _dirs: vec![data, repo], app, review_code }
}

fn spec_reply() -> Value {
    json!({
        "title": "Revisione di progetto", "goal": "Controllare un progetto e dire che cosa migliorare, in ordine di importanza.",
        "behavior": ["Legge il progetto", "Elenca i miglioramenti"], "triggers": ["Quando la persona chiede una revisione"],
        "inputs": [], "outputs": ["Elenco di miglioramenti"], "must_not": ["Modificare i file"],
        "completion_criteria": ["Ogni voce ha un motivo"], "test_cases": [{"request": "Controlla il mio progetto", "expected": "Un elenco ordinato di miglioramenti, ciascuno con il motivo"}],
        "assumptions": [], "search_terms": ["review", "improvements"]
    })
}

fn ready() -> Value {
    json!({"kind":"ready","understanding":{"goal":"g","expected_result":"r"}})
}

fn plan_reply(review_code: &str) -> Value {
    json!({
        "mode": "hybrid", "rationale": "Riuso la revisione del codice; genero la parte che ordina i miglioramenti, un aiutante e un comando.",
        "reuse": [{"version_id": review_code, "role": "controlla il codice"}],
        "generate": [
            {"kind": "skill", "name": "project-review", "purpose": "unisce e ordina i miglioramenti"},
            {"kind": "agent", "name": "review-reader", "purpose": "legge i file del progetto"},
            {"kind": "command", "name": "review-now", "purpose": "avvia la revisione"}
        ],
        "limits": ["Non modifica i file"]
    })
}

fn file_set(body: &str) -> Value {
    json!({
        "components": [
            {"kind": "skill", "name": "project-review", "description": "Ordina i miglioramenti di un progetto per importanza.", "when_to_use": "Quando la persona chiede una revisione del progetto.", "body": body},
            {"kind": "agent", "name": "review-reader", "description": "Legge i file del progetto senza modificarli.", "body": "Leggi i file indicati e riassumi che cosa fanno.", "tools": ["Grep", "Read"]},
            {"kind": "command", "name": "review-now", "description": "Avvia la revisione del progetto.", "body": "Esegui una revisione di $ARGUMENTS usando la skill project-review."}
        ],
        "readme": {"summary": "Questo plugin controlla un progetto software e ti dice che cosa migliorare, dal punto più importante al meno importante. Non modifica nulla: legge i file e scrive un elenco con il motivo di ogni proposta.", "usage_examples": ["Controlla il mio progetto", "Che cosa posso migliorare qui?"], "limits": ["Le proposte vanno lette da una persona prima di applicarle."]}
    })
}

const GOOD_BODY: &str = "Leggi il progetto senza modificarlo.\n\n1. Raccogli i problemi.\n2. Ordinali per importanza.\n3. Per ognuno scrivi il motivo.\n";

/// Sessione fino al piano confermato.
fn planned(b: &Builder, review_code: &str) -> (String, String) {
    let View::SpecReady { session_id, .. } = b.start("controlla i miei progetti e dimmi cosa migliorare").unwrap() else { panic!() };
    let View::PlanReady { plan_id, plan, .. } = b.plan(&session_id).unwrap() else { panic!() };
    assert_eq!(plan["reuse"][0]["version_id"], review_code);
    b.confirm_plan(&session_id, &plan_id).unwrap();
    (session_id, plan_id)
}

fn claude() -> Option<ClaudeCodeProvider> {
    let exe = find_claude(std::env::var_os("PATH").as_deref())?;
    let work = std::env::temp_dir().join(format!("plutonio-p44-{}", std::process::id()));
    std::fs::create_dir_all(&work).ok()?;
    Some(ClaudeCodeProvider::new(exe, work))
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Impronta del profilo vero di Claude Code: impostazioni e registri dei plugin.
fn real_profile_fingerprint() -> String {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".claude");
    let mut parts = Vec::new();
    for f in ["settings.json", "plugins/installed_plugins.json", "plugins/known_marketplaces.json"] {
        parts.push(format!("{f}:{}", std::fs::read(home.join(f)).map(|b| sha(&b)).unwrap_or_else(|_| "assente".into())));
    }
    let mut cache: Vec<String> = std::fs::read_dir(home.join("plugins/cache")).map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    cache.sort();
    parts.push(format!("cache:{cache:?}"));
    parts.join("|")
}

/// P4-12 e P4-13 senza Claude Code: file ammessi, provenienza, regole della Fase 3, esito «non verificato».
#[test]
fn p4_12_p4_13_package_without_claude_code() {
    let e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(GOOD_BODY))]);
    let b = Builder::new(e.app.store().conn(), &p, Limits::default());
    let (sid, plan_id) = planned(&b, &e.review_code);
    let view = b.generate(&sid, &plan_id, &data_dir, &Verifier { cli: None, timeout: Duration::from_secs(60) }).unwrap();

    let paths: Vec<&str> = view.files.iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(paths, vec![
        ".claude-plugin/plugin.json", "README.md", "agents/review-reader.md", "commands/review-now.md", "licenses/review-code/LICENSE",
        "plutonio.json", "skills/project-review/SKILL.md", "skills/review-code/SKILL.md", "skills/review-code/checklist.md",
    ]);
    let prov = package::provenance_of(&view.files);
    assert_eq!(prov["skills/review-code/SKILL.md"], "original");
    assert_eq!(prov["licenses/review-code/LICENSE"], "original");
    assert_eq!(prov["skills/project-review/SKILL.md"], "generated");
    assert_eq!(view.plugin_name, "plutonio-revisione-di-progetto");

    let root = data_dir.join(package::staging_rel(&view.package_id, &view.plugin_name));
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
    // G-02: manifest con i campi chiesti e senza `engines`.
    let manifest: Value = serde_json::from_str(&read(".claude-plugin/plugin.json")).unwrap();
    assert_eq!(manifest, json!({"name": "plutonio-revisione-di-progetto", "version": "0.1.0", "description": "Controllare un progetto e dire che cosa migliorare, in ordine di importanza.", "author": {"name": "Generato con Plutonio"}}));
    // G-04, G-07: intestazioni ammesse; l'agent ha solo strumenti di lettura.
    assert!(read("skills/project-review/SKILL.md").starts_with("---\nname: \"project-review\"\ndescription: \"Ordina i miglioramenti di un progetto per importanza.\"\nwhen_to_use: \"Quando la persona chiede una revisione del progetto.\"\n---\n\n"));
    assert!(read("agents/review-reader.md").contains("\ntools: Read, Grep\n"));
    // Componente riusato copiato byte per byte, licenza inclusa.
    assert_eq!(read("skills/review-code/checklist.md"), "# Checklist\n\n- naming\n- tests\n");
    assert_eq!(read("licenses/review-code/LICENSE"), MIT);
    // G-11: provenienza di ogni altro file, con impronta.
    let pj: Value = serde_json::from_str(&read("plutonio.json")).unwrap();
    let listed = pj["files"].as_array().unwrap();
    assert_eq!(listed.len(), paths.len() - 1);
    for f in listed {
        assert_eq!(f["sha256"].as_str().unwrap(), sha(&std::fs::read(root.join(f["path"].as_str().unwrap())).unwrap()));
    }
    assert_eq!(listed.iter().find(|f| f["path"] == "skills/review-code/SKILL.md").unwrap()["source"]["license"], "MIT");
    let readme = read("README.md");
    assert!(readme.contains("Non sono prove eseguibili") && readme.contains("licenza MIT") && readme.split_whitespace().count() > 40, "{readme}");

    // P4-12: nessun file eseguibile né tipo non ammesso, nessun bit di esecuzione.
    for f in &paths {
        assert!(!f.ends_with(".sh") && !f.ends_with(".py") && !f.starts_with("hooks/") && *f != ".mcp.json");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(root.join(f)).unwrap().permissions().mode() & 0o111, 0, "{f}");
        }
    }
    // P4-13: regole della Fase 3 sul pacchetto; senza Claude Code l'esito è «non verificato».
    let audit = &view.verify["audit"]["components"];
    assert!(audit.as_array().unwrap().iter().all(|c| c["outcome"] != "blocked"), "{audit}");
    assert!(audit.as_array().unwrap().iter().any(|c| c["component_type"] == "plugin"));
    assert_eq!(view.verify["validate"]["status"], "not_verified");
    assert_eq!(view.verify["trial_install"]["status"], "not_verified");
    assert_eq!(view.verify_status, "ready_with_limits");
    for r in [&view.verify["validate"], &view.verify["trial_install"]] {
        plutonio_builder::schemas::check(ADAPTER_RESULT, r).unwrap();
    }
    assert_eq!(b.status(&sid).unwrap(), "done");
    // Il testo mandato al modello per la generazione è delimitato e contiene solo le parti del piano.
    let req = &p.requests()[3];
    assert_eq!(req.schema["properties"]["components"]["items"]["properties"]["name"]["enum"], json!(["project-review", "review-reader", "review-now"]));
    assert!(req.prompt.contains("<dati>"));

    // P4-15: il pacchetto si rigenera identico dai dati di Plutonio.
    assert_eq!(rebuild_hash(e.app.store().conn(), &data_dir, &view.package_id).unwrap(), view.content_hash);
}

/// P4-13 e P4-14 con Claude Code vero: `claude plugin validate --strict`, installazione e elenco
/// nel profilo separato; il profilo vero resta identico.
#[test]
fn p4_13_p4_14_with_real_claude_code() {
    let Some(cli) = claude() else {
        eprintln!("SALTATA: `claude` non è nel PATH (P4-13/P4-14 si dichiarano non eseguite qui)");
        return;
    };
    let before = real_profile_fingerprint();
    let e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(GOOD_BODY))]);
    let b = Builder::new(e.app.store().conn(), &p, Limits::default());
    let (sid, plan_id) = planned(&b, &e.review_code);
    let view = b.generate(&sid, &plan_id, &data_dir, &Verifier { cli: Some(&cli as &dyn PluginCli), timeout: Duration::from_secs(120) }).unwrap();
    let v = &view.verify;
    assert_eq!(v["validate"]["status"], "ok", "{}", v["validate"]);
    assert_eq!(v["trial_install"]["status"], "ok", "{}", v["trial_install"]);
    assert_eq!(v["trial_install"]["data"]["listed"], true);
    assert_eq!(v["trial_install"]["data"]["enabled"], true);
    assert_eq!(v["trial_install"]["data"]["listed_version"], "0.1.0");
    for r in [&v["validate"], &v["trial_install"]] {
        plutonio_builder::schemas::check(ADAPTER_RESULT, r).unwrap();
    }
    eprintln!("validate:\n{}", v["validate"]["data"]["validate"]["output"].as_str().unwrap_or(""));
    // Nessuna cartella di lavoro resta indietro.
    assert!(!data_dir.join("builder/work").join(&view.package_id).exists());
    assert_eq!(real_profile_fingerprint(), before, "il profilo vero di Claude Code è cambiato");
    eprintln!("esito: {} (Claude Code {})", view.verify_status, v["validate"]["adapter"]["runtime_version"]);
}

/// P4-12 — Le istruzioni che eseguono comandi al caricamento fermano la costruzione (G-05).
#[test]
fn p4_12_exec_syntax_stops_the_build() {
    let e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    for bad in ["Prima guarda lo stato: !`git status`", "Ecco:\n```!\nls -la\n```\n"] {
        let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(bad))]);
        let b = Builder::new(e.app.store().conn(), &p, Limits::default());
        let (sid, plan_id) = planned(&b, &e.review_code);
        let err = b.generate(&sid, &plan_id, &data_dir, &Verifier { cli: None, timeout: Duration::from_secs(5) }).unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationFailed);
        assert_eq!(err.details["rule"], "G-05");
        assert_eq!(b.status(&sid).unwrap(), "failed");
    }
    let n: i64 = e.app.store().conn().query_row("SELECT count(*) FROM generated_package", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

/// Senza «Costruisci» non si genera nulla; le parti devono essere quelle del piano.
#[test]
fn generate_needs_confirmation_and_matching_parts() {
    let e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code))]);
    let b = Builder::new(e.app.store().conn(), &p, Limits::default());
    let View::SpecReady { session_id, .. } = b.start("controlla").unwrap() else { panic!() };
    let View::PlanReady { plan_id, .. } = b.plan(&session_id).unwrap() else { panic!() };
    let v = Verifier { cli: None, timeout: Duration::from_secs(5) };
    assert_eq!(b.generate(&session_id, &plan_id, &data_dir, &v).unwrap_err().code, ErrorCode::ApprovalRequired);
    assert_eq!(p.requests().len(), 3, "nessuna chiamata al modello prima della conferma");

    // Il modello restituisce una parte in meno: lo schema lo impedisce, e anche il controllo di Plutonio.
    let mut short = file_set(GOOD_BODY);
    short["components"].as_array_mut().unwrap().pop();
    let p2 = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(short.clone()), Ok(short)]);
    let b2 = Builder::new(e.app.store().conn(), &p2, Limits::default());
    let (sid, plan_id) = planned(&b2, &e.review_code);
    let err = b2.generate(&sid, &plan_id, &data_dir, &v).unwrap_err();
    assert_eq!(err.details["rule"], "G-08", "{err} {}", err.details);
}

/// T-14 — Un token scritto dal modello nel pacchetto: la verifica fallisce e il pacchetto non si salva.
#[test]
fn secret_in_generated_text_fails_verification() {
    let mut e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let body = "Usa questa chiave per accedere: ghp_ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(body))]);
    let package_id = {
        let b = Builder::new(e.app.store().conn(), &p, Limits::default());
        let (sid, plan_id) = planned(&b, &e.review_code);
        let view = b.generate(&sid, &plan_id, &data_dir, &Verifier { cli: None, timeout: Duration::from_secs(5) }).unwrap();
        assert_eq!(view.verify_status, "failed");
        assert_eq!(view.verify["sensitive_data_in"], json!(["skills/project-review/SKILL.md"]));
        view.package_id
    };
    assert_eq!(save_to_catalog(e.app.store_mut(), &package_id).unwrap_err().code, ErrorCode::DecisionBlocked);
    let dest = tempfile::tempdir().unwrap();
    assert_eq!(package::export(e.app.store(), &package_id, &dest.path().join("out")).unwrap_err().code, ErrorCode::DecisionBlocked);
}

/// P4-16 — Salvataggio nel catalogo con provenienza «generato», non approvato; poi esportazione.
#[test]
fn p4_16_save_to_catalog_and_export() {
    let mut e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(GOOD_BODY))]);
    let view = {
        let b = Builder::new(e.app.store().conn(), &p, Limits::default());
        let (sid, plan_id) = planned(&b, &e.review_code);
        b.generate(&sid, &plan_id, &data_dir, &Verifier { cli: None, timeout: Duration::from_secs(5) }).unwrap()
    };
    let saved = save_to_catalog(e.app.store_mut(), &view.package_id).unwrap();
    let plugin_version = saved["plugin_version_id"].as_str().unwrap().to_string();
    assert_eq!(save_to_catalog(e.app.store_mut(), &view.package_id).unwrap_err().code, ErrorCode::Conflict);
    {
        let conn = e.app.store().conn();
        let rows: Vec<(String, String, String, String)> = conn
            .prepare(
                "SELECT c.component_type, c.origin_kind, v.state, v.trust_level FROM component_version v JOIN component c ON c.id = v.component_id
                 WHERE v.import_id = ?1 ORDER BY c.component_type, c.name",
            )
            .unwrap()
            .query_map([saved["import_id"].as_str().unwrap()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        let types: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        assert!(types.contains(&"plugin") && types.contains(&"skill") && types.contains(&"agent") && types.contains(&"command"), "{rows:?}");
        for (_, origin, state, trust) in &rows {
            assert_eq!((origin.as_str(), trust.as_str()), ("generated", "generated_by_plutonio"));
            assert!(!matches!(state.as_str(), "approved" | "restricted"), "{state}");
        }
        let kind: String = conn.query_row("SELECT kind FROM source_repository WHERE id = (SELECT repository_id FROM import WHERE id = ?1)", [saved["import_id"].as_str().unwrap()], |r| r.get(0)).unwrap();
        assert_eq!(kind, "generated");
        let linked: String = conn.query_row("SELECT version_id FROM generated_package WHERE id = ?1", [&view.package_id], |r| r.get(0)).unwrap();
        assert_eq!(linked, plugin_version);
    }
    // La verifica della Fase 3 nel catalogo funziona anche sui generati, e la decisione resta a Valerio.
    audit_all(&mut e.app);
    let state: String = e.app.store().conn().query_row("SELECT state FROM component_version WHERE id = ?1", [&plugin_version], |r| r.get(0)).unwrap();
    assert_eq!(state, "reviewed");

    // Esportazione: cartella nuova va bene; una cartella non vuota non si tocca.
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("plutonio-revisione-di-progetto");
    let r = package::export(e.app.store(), &view.package_id, &dest).unwrap();
    assert_eq!(r["files"].as_array().unwrap().len(), view.files.len());
    assert_eq!(std::fs::read_to_string(dest.join("licenses/review-code/LICENSE")).unwrap(), MIT);
    let busy = out.path().join("busy");
    write(&busy, &[("nota.txt", "mia")]);
    assert_eq!(package::export(e.app.store(), &view.package_id, &busy).unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(std::fs::read_to_string(busy.join("nota.txt")).unwrap(), "mia");
    // Un file cambiato dopo la verifica blocca l'esportazione.
    let staged = data_dir.join(package::staging_rel(&view.package_id, &view.plugin_name)).join("README.md");
    std::fs::write(&staged, "modificato").unwrap();
    assert_eq!(package::export(e.app.store(), &view.package_id, &out.path().join("altra")).unwrap_err().code, ErrorCode::Conflict);
    let events: i64 = e.app.store().conn().query_row("SELECT count(*) FROM audit_event WHERE action IN ('builder.package_saved','builder.package_exported')", [], |r| r.get(0)).unwrap();
    assert_eq!(events, 2);
}

/// G-01: nome del plugin con prefisso stabile, in kebab-case, senza parole riservate.
#[test]
fn g01_plugin_names() {
    assert_eq!(package::plugin_name("Revisione di Progetto!"), "plutonio-revisione-di-progetto");
    assert_eq!(package::plugin_name("Aiuto per Claude e Anthropic"), "plutonio-aiuto-per-e");
    assert_eq!(package::plugin_name("???"), "plutonio-pacchetto");
    assert_eq!(package::plugin_name("Città più belle"), "plutonio-citta-piu-belle");
    assert!(package::plugin_name(&"parola ".repeat(40)).len() <= 64);
    // P4-18: il titolo vero era troppo lungo e il nome finiva con «-ma».
    assert_eq!(
        package::plugin_name("Assistente per email ai clienti: professionali ma cordiali"),
        "plutonio-assistente-per-email-ai-clienti-professionali"
    );
}

/// P4-18: la prosa sui segreti non è un segreto, e il README non ripete i limiti del piano.
#[test]
fn p4_18_prose_about_secrets_is_not_a_leak() {
    let mut e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let body = "Non mostrare mai il contenuto di password, chiavi o token: indica solo dove sono.\nUsa segnaposto come `<VALORE_SEGRETO>`.\n";
    let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(body))]);
    let b = Builder::new(e.app.store().conn(), &p, Limits::default());
    let (sid, plan_id) = planned(&b, &e.review_code);
    let view = b.generate(&sid, &plan_id, &data_dir, &Verifier { cli: None, timeout: Duration::from_secs(5) }).unwrap();
    assert_eq!(view.verify["sensitive_data_in"], json!([]), "{}", view.verify);
    assert_ne!(view.verify_status, "failed");
    let readme = std::fs::read_to_string(data_dir.join(package::staging_rel(&view.package_id, &view.plugin_name)).join("README.md")).unwrap();
    assert!(readme.contains("- Non modifica i file"), "limite del piano");
    assert!(!readme.contains("Le proposte vanno lette"), "i limiti del README del modello non si aggiungono a quelli del piano");
    let _ = &mut e;
}

/// Tappa 6.0 (proposta rimasta dalla Fase 5): un plugin ricostruito con lo stesso nome ha una versione più alta,
/// scritta nel manifest, nella provenienza e nel catalogo; la ricostruzione dai dati resta identica (P4-15).
#[test]
fn p6_00_rebuilt_plugin_gets_next_version() {
    let e = env();
    let data_dir = e.app.store().data_dir().to_path_buf();
    let conn = e.app.store().conn();
    assert_eq!(package::next_version(conn, "plutonio-revisione-di-progetto").unwrap(), "0.1.0");
    let v = Verifier { cli: None, timeout: Duration::from_secs(60) };
    let mut views = Vec::new();
    for _ in 0..2 {
        let p = ScriptedProvider::new([Ok(ready()), Ok(spec_reply()), Ok(plan_reply(&e.review_code)), Ok(file_set(GOOD_BODY))]);
        let b = Builder::new(conn, &p, Limits::default());
        let (sid, plan_id) = planned(&b, &e.review_code);
        views.push(b.generate(&sid, &plan_id, &data_dir, &v).unwrap());
    }
    for (view, want) in views.iter().zip(["0.1.0", "0.2.0"]) {
        let root = data_dir.join(package::staging_rel(&view.package_id, &view.plugin_name));
        let manifest: Value = serde_json::from_str(&std::fs::read_to_string(root.join(".claude-plugin/plugin.json")).unwrap()).unwrap();
        assert_eq!(manifest["version"], want);
        let prov: Value = serde_json::from_str(&std::fs::read_to_string(root.join("plutonio.json")).unwrap()).unwrap();
        assert_eq!(prov["plugin"]["version"], want);
        let stored: String = conn.query_row("SELECT plugin_version FROM generated_package WHERE id = ?1", [&view.package_id], |r| r.get(0)).unwrap();
        assert_eq!(stored, want);
        assert_eq!(rebuild_hash(conn, &data_dir, &view.package_id).unwrap(), view.content_hash);
    }
    assert_ne!(views[0].content_hash, views[1].content_hash);
    assert_eq!(package::next_version(conn, "plutonio-revisione-di-progetto").unwrap(), "0.3.0");
    // Un altro nome riparte da 0.1.0.
    assert_eq!(package::next_version(conn, "plutonio-altro").unwrap(), "0.1.0");
}
