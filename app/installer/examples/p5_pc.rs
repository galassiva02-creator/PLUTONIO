//! Prove della tappa 5.6 sul PC (blueprint della Fase 5, P5-15 e P5-16), con il Claude Code del PC.
//! Solo comandi `claude plugin`: non chiamano il modello e non usano l'abbonamento.
//!
//! Uso: cargo run --release -p plutonio-installer --example p5_pc -- <modo> <claude> <cartella di lavoro> <rapporto.json>
//!   separate      P5-15: tutto il ciclo in un profilo separato (`<lavoro>/profilo separato`); il profilo vero non è toccato.
//!   real-install  P5-16, prima parte: installa un plugin di prova minuscolo nel Claude Code vero, con copia di sicurezza.
//!   real-remove   P5-16, seconda parte: lo rimuove e controlla che le impostazioni siano tornate equivalenti a prima.
//! I dati di Plutonio usati sono sempre di prova (`<lavoro>/dati plutonio`), mai quelli veri.
//! Nel rapporto non finisce il contenuto delle impostazioni: solo impronte ed esiti.
use plutonio_adapter_claude::environment::{self, sha256_hex, ConfigDir, Managed};
use plutonio_builder::host::{Engine, Host};
use plutonio_core::ipc::App;
use plutonio_installer::host::InstallHost;
use plutonio_installer::{approve, execute, get, prepare, wrap_component, Env, Request};
use plutonio_model::{ClaudeCodeProvider, CliTarget, Scope};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

const PLUGIN: &str = "note-di-prova";
const SKILL_PLUGIN: &str = "plutonio-saluto-di-prova";
const MIT: &str = "MIT License\n\nCopyright (c) 2026 Plutonio, prova\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\n";

struct Run {
    checks: Vec<Value>,
    failed: usize,
}

impl Run {
    fn check(&mut self, name: &str, ok: bool, detail: impl Into<String>) -> bool {
        let detail = detail.into();
        println!("{}  {name}  {detail}", if ok { "PASS" } else { "FAIL" });
        self.checks.push(json!({"name": name, "ok": ok, "detail": detail}));
        if !ok {
            self.failed += 1;
        }
        ok
    }
}

fn write(root: &Path, files: &[(&str, String)]) {
    for (path, content) in files {
        let full = root.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
    }
}

fn plugin_source(dir: &Path, version: &str, body: &str) {
    write(dir, &[
        ("LICENSE", MIT.into()),
        (".claude-plugin/plugin.json", format!("{{\n  \"name\": \"{PLUGIN}\",\n  \"version\": \"{version}\",\n  \"description\": \"Plugin di prova di Plutonio: tiene in ordine le note\",\n  \"author\": {{ \"name\": \"Plutonio, prova\" }}\n}}\n")),
        ("README.md", "# Note di prova\n\nPlugin di prova di Plutonio. Si può togliere senza conseguenze.\n".into()),
        ("skills/riordina-note/SKILL.md", format!("---\nname: riordina-note\ndescription: Riordina le note del progetto per argomento\n---\n{body}\n")),
    ]);
}

fn skill_source(dir: &Path) {
    write(dir, &[
        ("LICENSE", MIT.into()),
        ("skills/saluto-di-prova/SKILL.md", "---\nname: saluto-di-prova\ndescription: Plugin di prova di Plutonio. Saluta e dice che l'installazione di prova ha funzionato\n---\nQuando ti viene chiesto il saluto di prova, rispondi: «Ciao da Plutonio: l'installazione di prova funziona.»\n".into()),
    ]);
}

fn call(h: &mut InstallHost, command: &str, args: Value) -> Result<Value, String> {
    h.handle(&json!({"command": command, "args": args})).map_err(|e| format!("{command}: {} ({:?}) {}", e.message, e.code, e.details))
}

fn wait(h: &mut InstallHost, status_cmd: &str, key: &str, id: &str) -> Result<(), String> {
    for _ in 0..6000 {
        let s = call(h, status_cmd, json!({ key: id }))?;
        if s["status"] != "running" {
            return if s["status"] == "completed" { Ok(()) } else { Err(format!("{status_cmd}: {s}")) };
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(format!("{status_cmd}: tempo scaduto"))
}

/// Importa una cartella, verifica tutto e approva il componente indicato. Restituisce la sua versione.
fn import_and_approve(h: &mut InstallHost, dir: &Path, name: &str, kind: &str, version: Option<&str>) -> Result<String, String> {
    let p = call(h, "import_preview", json!({"source": {"kind": "local_dir", "path": dir.to_string_lossy()}}))?;
    let job = p["job_id"].as_str().unwrap_or_default().to_string();
    call(h, "import_start", json!({"job_id": job}))?;
    wait(h, "import_status", "job_id", &job)?;
    let run = call(h, "audit_start", json!({"scope": {"kind": "all"}}))?;
    wait(h, "audit_status", "run_id", run["id"].as_str().unwrap_or_default())?;
    let r = call(h, "catalog_search", json!({"text": "", "limit": 500}))?;
    for item in r["items"].as_array().cloned().unwrap_or_default() {
        if item["name"] != name || item["component_type"] != kind {
            continue;
        }
        let c = call(h, "component_get", json!({"id": item["id"]}))?;
        if version.is_some_and(|v| c["version"] != v && c["declared_version"] != v && !c.to_string().contains(&format!("\"{v}\""))) {
            continue;
        }
        let v = c["version_id"].as_str().unwrap_or_default().to_string();
        let state: String = h.inner().app().store().conn().query_row("SELECT state FROM component_version WHERE id = ?1", [&v], |r| r.get(0)).map_err(|e| e.to_string())?;
        if state == "approved" && version.is_some() {
            continue; // la versione già approvata è quella precedente
        }
        let p = call(h, "component_decide_preview", json!({"version_id": v}))?;
        call(h, "component_decide", json!({"version_id": v, "plan_hash": p["plan_hash"], "decision": "approved"}))?;
        return Ok(v);
    }
    Err(format!("{kind} {name} non trovato nel catalogo dopo l'importazione"))
}

/// Anteprima e poi esecuzione con la conferma legata all'impronta (come «Confermo» nell'interfaccia).
fn run_confirmed(h: &mut InstallHost, args: Value) -> Result<Value, String> {
    let p = call(h, "install_prepare", args)?;
    call(h, "install_run", json!({"installation_id": p["installation_id"], "confirmed_plan_hash": p["plan_hash"]}))
}

fn read_settings(path: &Path) -> Option<Value> {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Impronta delle impostazioni senza il loro contenuto: le chiavi che Claude Code lascia vuote
/// dopo una rimozione (`enabledPlugins: {}`, `extraKnownMarketplaces: {}`) non contano.
fn fingerprint(path: &Path) -> String {
    let mut v = read_settings(path).unwrap_or_else(|| json!({}));
    if let Some(map) = v.as_object_mut() {
        for k in ["enabledPlugins", "extraKnownMarketplaces"] {
            if map.get(k).is_some_and(|x| x.as_object().is_some_and(|o| o.is_empty())) {
                map.remove(k);
            }
        }
    }
    sha256_hex(v.to_string().as_bytes())
}

fn enabled(settings: &Path, plugin: &str) -> Option<bool> {
    read_settings(settings)?["enabledPlugins"][format!("{plugin}@plutonio-local")].as_bool()
}

fn host(claude: &Path, data: &Path, profile: Option<&Path>) -> Result<InstallHost, String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let app = App::open(data).map_err(|e| e.to_string())?;
    let mut h = InstallHost::new(Host::new(app, Some(Engine::claude(claude.to_path_buf(), data))));
    h.profile_override = profile.map(Path::to_path_buf);
    Ok(h)
}

fn state_of(r: &Value) -> String {
    r["installation"]["state"].as_str().unwrap_or("?").to_string()
}

// ------------------------------------------------------------------ P5-15: profilo separato

fn separate(run: &mut Run, claude: &Path, work: &Path) -> Result<(), String> {
    let (data, profile, project, src) = (work.join("dati plutonio"), work.join("profilo separato"), work.join("progetto di prova"), work.join("sorgenti"));
    for d in [&profile, &project] {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let user_settings = profile.join("settings.json");
    std::fs::write(&user_settings, "{\n  \"model\": \"opus\",\n  \"permissions\": { \"allow\": [\"Read\"] }\n}\n").map_err(|e| e.to_string())?;
    let seed = fingerprint(&user_settings);
    plugin_source(&src.join("plugin 1.0.0"), "1.0.0", "Leggi le note e proponi un ordine per argomento.");
    plugin_source(&src.join("plugin 1.1.0"), "1.1.0", "Leggi le note, proponi un ordine per argomento e segnala i doppioni.");
    skill_source(&src.join("skill"));
    let mut h = host(claude, &data, Some(&profile))?;
    let market = data.join("claude-marketplace");

    let env = call(&mut h, "install_environment", json!({}))?;
    run.check("ambiente: Claude Code trovato e profilo separato in uso", env["status"] == "ok" && env["config_dir"].as_str() == profile.to_str(), format!("{} {}", env["status"], env["data"]["version"]));
    if env["status"] != "ok" {
        return Err(format!("ambiente non pronto: {}", env["errors"]));
    }

    // Prima installazione, in tutto il profilo (percorsi con spazi).
    let v1 = import_and_approve(&mut h, &src.join("plugin 1.0.0"), PLUGIN, "plugin", None)?;
    let p = call(&mut h, "install_prepare", json!({"action": "install", "version_id": v1, "scope": "user"}))?;
    let id1 = p["installation_id"].as_str().unwrap_or_default().to_string();
    let before = std::fs::read(&user_settings).ok();
    let refused = call(&mut h, "install_run", json!({"installation_id": id1})).is_err();
    run.check("prima installazione: senza conferma non parte e nulla cambia", refused && std::fs::read(&user_settings).ok() == before && p["preview"]["confirmation"]["needed"] == true, "");
    let r = call(&mut h, "install_run", json!({"installation_id": id1, "confirmed_plan_hash": p["plan_hash"]}))?;
    run.check("installazione nel profilo separato", state_of(&r) == "installed" && enabled(&user_settings, PLUGIN) == Some(true), state_of(&r));
    let s = read_settings(&user_settings).unwrap_or_default();
    run.check("le altre impostazioni del profilo restano", s["model"] == "opus" && s["permissions"]["allow"][0] == "Read", "");
    run.check("file nel marketplace di Plutonio (percorso con spazi)", market.join("plugins").join(PLUGIN).join("skills/riordina-note/SKILL.md").is_file(), market.display().to_string());
    let c = call(&mut h, "install_check", json!({"installation_id": id1}))?;
    run.check("controllo di salute", c["status"] == "ok", c["checks"].to_string());
    let list = call(&mut h, "install_list", json!({}))?;
    run.check("elenco: Plutonio e Claude Code d'accordo", list["installed"][0]["plugin_name"] == PLUGIN && list["inventory"]["data"]["plugins"].as_array().is_some_and(|a| a.iter().any(|p| p["managed_by_plutonio"] == true)), "");

    // Disattiva e riattiva: nessuna conferma in più con il profilo predefinito.
    let d = call(&mut h, "install_prepare", json!({"action": "disable", "installation_id": id1}))?;
    let d = call(&mut h, "install_run", json!({"installation_id": d["installation_id"]}))?;
    run.check("disattiva", state_of(&d) == "disabled" && enabled(&user_settings, PLUGIN) == Some(false), state_of(&d));
    let cur = d["installation"]["id"].as_str().unwrap_or_default().to_string();
    let e = call(&mut h, "install_prepare", json!({"action": "enable", "installation_id": cur}))?;
    let e = call(&mut h, "install_run", json!({"installation_id": e["installation_id"]}))?;
    run.check("riattiva", state_of(&e) == "installed" && enabled(&user_settings, PLUGIN) == Some(true), state_of(&e));
    let mut cur = e["installation"]["id"].as_str().unwrap_or_default().to_string();

    // Aggiornamento alla 1.1.0 e ritorno alla 1.0.0 (dal motore: nell'interfaccia l'aggiornamento vale per i pacchetti del Builder).
    let v2 = import_and_approve(&mut h, &src.join("plugin 1.1.0"), PLUGIN, "plugin", Some("1.1.0"))?;
    let provider = ClaudeCodeProvider::new(claude.to_path_buf(), data.join("builder").join("work"));
    let envx = Env { cli: Some(&provider), target: CliTarget { config_dir: Some(profile.clone()), cwd: None }, config: Some(ConfigDir { path: profile.clone(), source: "env" }), managed: Managed::default(), timeout: Duration::from_secs(120), fail_at: None };
    {
        let store = h.inner_mut().app_mut().store_mut();
        let w2 = wrap_component(store, &v2).map_err(|e| e.to_string())?;
        let pkg = format!("w:{w2}");
        let up = prepare(store, &envx, Request::Update { current: &cur, package_id: &pkg }).map_err(|e| format!("{e} {}", e.details))?;
        approve(store, &up.installation_id, up.plan["plan_hash"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        execute(store, &envx, &up.installation_id).map_err(|e| format!("{e} {}", e.details))?;
        let g = get(store, &up.installation_id).map_err(|e| e.to_string())?;
        let body = std::fs::read_to_string(market.join("plugins").join(PLUGIN).join("skills/riordina-note/SKILL.md")).unwrap_or_default();
        run.check("aggiornamento alla 1.1.0", g["state"] == "installed" && up.plan["plugin"]["version"] == "1.1.0" && body.contains("doppioni"), g["state"].to_string());
        cur = up.installation_id.clone();
    }
    let c = call(&mut h, "install_check", json!({"installation_id": cur}))?;
    run.check("controllo di salute dopo l'aggiornamento", c["status"] == "ok", c["checks"].to_string());
    let rb = run_confirmed(&mut h, json!({"action": "rollback_version", "installation_id": cur}))?;
    let body = std::fs::read_to_string(market.join("plugins").join(PLUGIN).join("skills/riordina-note/SKILL.md")).unwrap_or_default();
    run.check("ritorno alla versione precedente (1.0.0)", state_of(&rb) == "installed" && !body.contains("doppioni"), state_of(&rb));
    cur = rb["installation"]["id"].as_str().unwrap_or_default().to_string();

    // File modificato a mano: il controllo lo vede; rimesso com'era, torna a posto.
    let skill_file = market.join("plugins").join(PLUGIN).join("skills/riordina-note/SKILL.md");
    let original = std::fs::read(&skill_file).map_err(|e| e.to_string())?;
    std::fs::write(&skill_file, "cambiato a mano").map_err(|e| e.to_string())?;
    let c = call(&mut h, "install_check", json!({"installation_id": cur}))?;
    let rm = call(&mut h, "install_prepare", json!({"action": "remove", "installation_id": cur}))?;
    run.check("file modificato a mano: visto dal controllo e segnalato prima di rimuovere", c["status"] == "failed" && rm["preview"]["confirmation"]["reasons"].to_string().contains("manual_change"), c["status"].to_string());
    std::fs::write(&skill_file, &original).map_err(|e| e.to_string())?;

    // Errore durante un'installazione in un solo progetto: tutto torna come prima.
    let project_id = call(&mut h, "project_create", json!({"name": "Progetto di prova", "root_path": project.to_string_lossy()}))?["id"].as_str().unwrap_or_default().to_string();
    let sk = import_and_approve(&mut h, &src.join("skill"), "saluto-di-prova", "skill", None)?;
    let local_settings = project.join(".claude").join("settings.local.json");
    let user_before = fingerprint(&user_settings);
    {
        let store = h.inner_mut().app_mut().store_mut();
        let mut failing = Env { cli: Some(&provider), target: envx.target.clone(), config: envx.config.clone(), managed: Managed::default(), timeout: envx.timeout, fail_at: None };
        failing.fail_at = Some("health_check");
        let p = prepare(store, &failing, Request::InstallComponent { version_id: &sk, scope: Scope::Local, project_id: Some(&project_id) }).map_err(|e| format!("{e} {}", e.details))?;
        approve(store, &p.installation_id, p.plan["plan_hash"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        let _ = execute(store, &failing, &p.installation_id);
        let g = get(store, &p.installation_id).map_err(|e| e.to_string())?;
        let clean = enabled(&local_settings, SKILL_PLUGIN).is_none() && fingerprint(&user_settings) == user_before && !market.join("plugins").join(SKILL_PLUGIN).exists();
        run.check("errore simulato: ritorno indietro, impostazioni e file come prima", g["state"] == "rolled_back" && clean, g["state"].to_string());
    }

    // Installazione in un solo progetto, solo per l'utente.
    // L'elenco di Plutonio è già noto a Claude Code e il profilo è «Autonomo controllato»: parte dopo il gesto, senza conferma in più.
    let lp = call(&mut h, "install_prepare", json!({"action": "install", "version_id": sk, "scope": "local", "project_id": project_id}))?;
    let l = call(&mut h, "install_run", json!({"installation_id": lp["installation_id"]}))?;
    let only_local = enabled(&local_settings, SKILL_PLUGIN) == Some(true) && !project.join(".claude").join("settings.json").exists() && enabled(&user_settings, SKILL_PLUGIN).is_none();
    run.check("installazione in un solo progetto: scritta solo nel file personale del progetto", state_of(&l) == "installed" && only_local, state_of(&l));
    let local_id = l["installation"]["id"].as_str().unwrap_or_default().to_string();
    let c = call(&mut h, "install_check", json!({"installation_id": local_id}))?;
    run.check("controllo di salute nel progetto", c["status"] == "ok", c["checks"].to_string());

    // Rimozione di tutto: il profilo torna equivalente a com'era all'inizio.
    let r1 = run_confirmed(&mut h, json!({"action": "remove", "installation_id": local_id}))?;
    let r2 = run_confirmed(&mut h, json!({"action": "remove", "installation_id": cur}))?;
    run.check("rimozione di entrambi", state_of(&r1) == "removed" && state_of(&r2) == "removed", format!("{} {}", state_of(&r1), state_of(&r2)));
    let left: Vec<String> = std::fs::read_dir(market.join("plugins")).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    run.check("nel marketplace di Plutonio non resta nulla", left.is_empty(), left.join(", "));
    run.check("impostazioni del profilo equivalenti a quelle iniziali", fingerprint(&user_settings) == seed, "");
    let known = read_settings(&user_settings).is_some_and(|s| s["extraKnownMarketplaces"].get("plutonio-local").is_some());
    run.check("tolto l'ultimo plugin, l'elenco di Plutonio non è più nelle impostazioni", !known, "");
    run.check("file personale del progetto senza il plugin", enabled(&local_settings, SKILL_PLUGIN).is_none(), "");
    let list = call(&mut h, "install_list", json!({}))?;
    run.check("«Installati» vuoto", list["installed"].as_array().is_some_and(Vec::is_empty), "");
    let a = call(&mut h, "audit_verify", json!({}))?;
    run.check("registro attività integro", a["intact"] == true, a.to_string());
    Ok(())
}

// ------------------------------------------------------------------ P5-16: Claude Code vero

fn real_settings() -> Result<PathBuf, String> {
    environment::config_dir_from_env().map(|c| c.path.join("settings.json")).ok_or_else(|| "cartella di Claude Code non trovata".to_string())
}

fn real_install(run: &mut Run, claude: &Path, work: &Path) -> Result<(), String> {
    let data = work.join("dati plutonio");
    let settings = real_settings()?;
    let mut h = host(claude, &data, None)?;
    let env = call(&mut h, "install_environment", json!({}))?;
    run.check("ambiente: Claude Code vero pronto", env["status"] == "ok", format!("{} {} {}", env["status"], env["data"]["version"], env["config_dir"]));
    if env["status"] != "ok" {
        return Err(format!("ambiente non pronto: {}", env["errors"]));
    }
    let list = call(&mut h, "install_list", json!({}))?;
    if !list["installed"].as_array().is_some_and(Vec::is_empty) {
        return Err("c'è già un'installazione di prova: lancia prima la rimozione".into());
    }
    let before = fingerprint(&settings);
    std::fs::write(work.join("before.json"), json!({"settings_fingerprint": before, "settings_existed": settings.exists()}).to_string()).map_err(|e| e.to_string())?;
    skill_source(&work.join("sorgenti").join("skill"));
    let sk = import_and_approve(&mut h, &work.join("sorgenti").join("skill"), "saluto-di-prova", "skill", None)?;
    let p = call(&mut h, "install_prepare", json!({"action": "install", "version_id": sk, "scope": "user"}))?;
    println!("\nAnteprima: {}", p["preview"]["settings_changes"]);
    let r = call(&mut h, "install_run", json!({"installation_id": p["installation_id"], "confirmed_plan_hash": p["plan_hash"]}))?;
    run.check("plugin di prova installato nel Claude Code vero", state_of(&r) == "installed" && enabled(&settings, SKILL_PLUGIN) == Some(true), format!("{} {}", state_of(&r), r["installation"]["error"]));
    let id = r["installation"]["id"].as_str().unwrap_or_default().to_string();
    let c = call(&mut h, "install_check", json!({"installation_id": id}))?;
    run.check("controllo di salute", c["status"] == "ok", c["checks"].to_string());
    let b = call(&mut h, "install_backups", json!({}))?;
    run.check("copia di sicurezza delle impostazioni fatta e verificata", b["backups"].as_array().is_some_and(|a| !a.is_empty()), "");
    Ok(())
}

fn real_remove(run: &mut Run, claude: &Path, work: &Path) -> Result<(), String> {
    let data = work.join("dati plutonio");
    let settings = real_settings()?;
    let before: Value = std::fs::read(work.join("before.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or("manca l'impronta iniziale: la prima parte non è stata fatta")?;
    let mut h = host(claude, &data, None)?;
    let list = call(&mut h, "install_list", json!({}))?;
    let Some(item) = list["installed"].as_array().and_then(|a| a.first()).cloned() else {
        return Err("non c'è nessuna installazione di prova da rimuovere".into());
    };
    let c = call(&mut h, "install_check", json!({"installation_id": item["installation_id"]}))?;
    run.check("prima di rimuovere: il plugin è ancora a posto", c["status"] == "ok", c["checks"].to_string());
    let r = run_confirmed(&mut h, json!({"action": "remove", "installation_id": item["installation_id"]}))?;
    run.check("plugin di prova rimosso", state_of(&r) == "removed" && enabled(&settings, SKILL_PLUGIN).is_none(), state_of(&r));
    run.check("impostazioni di Claude Code equivalenti a prima", before["settings_fingerprint"].as_str() == Some(fingerprint(&settings).as_str()), "");
    let known = read_settings(&settings).is_some_and(|s| s["extraKnownMarketplaces"].get("plutonio-local").is_some());
    run.check("l'elenco di Plutonio non è più nelle impostazioni", !known, "");
    let list = call(&mut h, "install_list", json!({}))?;
    let ours = list["inventory"]["data"]["plugins"].as_array().is_some_and(|a| a.iter().any(|p| p["managed_by_plutonio"] == true));
    run.check("Claude Code non elenca più plugin di Plutonio", list["installed"].as_array().is_some_and(Vec::is_empty) && !ours, "");
    let a = call(&mut h, "audit_verify", json!({}))?;
    run.check("registro attività integro", a["intact"] == true, a.to_string());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!("uso: p5_pc <separate|real-install|real-remove> <claude> <cartella di lavoro> <rapporto.json>");
        std::process::exit(2);
    }
    let (mode, claude, work, report) = (args[1].as_str(), PathBuf::from(&args[2]), PathBuf::from(&args[3]), PathBuf::from(&args[4]));
    std::fs::create_dir_all(&work).expect("cartella di lavoro");
    let mut run = Run { checks: vec![], failed: 0 };
    let outcome = match mode {
        "separate" => separate(&mut run, &claude, &work),
        "real-install" => real_install(&mut run, &claude, &work),
        "real-remove" => real_remove(&mut run, &claude, &work),
        _ => Err("modo non previsto".into()),
    };
    if let Err(e) = &outcome {
        run.check("prova arrivata in fondo", false, e.clone());
    }
    let out = json!({"mode": mode, "ok": run.failed == 0, "passed": run.checks.len() - run.failed, "total": run.checks.len(), "checks": run.checks});
    std::fs::write(&report, serde_json::to_string_pretty(&out).unwrap()).expect("rapporto");
    println!("\n{}/{} controlli superati", run.checks.len() - run.failed, run.checks.len());
    std::process::exit(if run.failed == 0 { 0 } else { 1 });
}
