//! T-89 (S-06): inventario degli hook di terzi, impronta, accettazione per plugin.
//! T-90: regole di permesso scritte con copia, solo quelle approvate, ripristino identico.

use plutonio_ecosystem::{hooks, permissions};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn plugin(root: &Path, name: &str, hooks_json: Option<Value>) -> Value {
    let dir = root.join(name);
    fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
    fs::write(dir.join(".claude-plugin/plugin.json"), json!({"name": name}).to_string()).unwrap();
    if let Some(h) = hooks_json {
        fs::create_dir_all(dir.join("hooks")).unwrap();
        fs::write(dir.join("hooks/hooks.json"), h.to_string()).unwrap();
    }
    json!({"id": format!("{name}@altro"), "scope": "user", "enabled": true, "install_path": dir})
}

fn session_start(cmd: &str) -> Value {
    json!({"hooks": {"SessionStart": [{"matcher": "startup", "hooks": [{"type": "command", "command": cmd}]}]}})
}

#[test]
fn t89_inventario_e_accettazione() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let cfg = t.path().join("claude");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&cfg).unwrap();
    fs::write(cfg.join("settings.json"), json!({"hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "rtk hook claude"}]}]}}).to_string()).unwrap();
    let a = plugin(t.path(), "uno", Some(session_start("node ${CLAUDE_PLUGIN_ROOT}/start.js")));
    let b = plugin(t.path(), "due", None);
    let mut off = plugin(t.path(), "tre", Some(session_start("bash x.sh")));
    off["enabled"] = json!(false);
    let inv = hooks::inventory(&[a.clone(), b, off], Some(&cfg), &data);
    let rows = inv["plugins"].as_array().unwrap();
    assert_eq!(rows.len(), 3, "{inv}");
    let uno = rows.iter().find(|r| r["id"] == "uno@altro").unwrap();
    assert_eq!(uno["status"], "da_decidere");
    // Variabili non espanse: si vede il testo scritto, non il valore.
    assert_eq!(uno["hooks"][0]["run"], "node ${CLAUDE_PLUGIN_ROOT}/start.js");
    assert_eq!(rows.iter().find(|r| r["id"] == "tre@altro").unwrap()["status"], "spento");
    assert_eq!(inv["at_start"], 2);
    assert_eq!(inv["to_decide"], 2);
    // Accettazione con l'impronta vista.
    hooks::accept(&data, "uno@altro", uno["fingerprint"].as_str().unwrap(), "2026-12-12T00:00:00Z").unwrap();
    let inv = hooks::inventory(std::slice::from_ref(&a), None, &data);
    assert_eq!(inv["plugins"][0]["status"], "accettato");
    // Hook cambiato: torna da decidere come «cambiato».
    fs::write(Path::new(a["install_path"].as_str().unwrap()).join("hooks/hooks.json"), session_start("node altro.js").to_string()).unwrap();
    let inv = hooks::inventory(std::slice::from_ref(&a), None, &data);
    assert_eq!(inv["plugins"][0]["status"], "cambiato");
    assert_eq!(inv["to_decide"], 1);
    assert!(hooks::accept(&data, "uno@altro", "corta", "x").is_err());
}

#[test]
fn t89_scheda_hook() {
    let t = tempfile::tempdir().unwrap();
    hooks::set_enabled(t.path(), "H5", false).unwrap();
    fs::create_dir_all(t.path().join("hooks-log")).unwrap();
    fs::write(t.path().join("hooks-log/2026-12-12.jsonl"), "{\"hook_id\":\"H1\",\"outcome\":\"ok\",\"ms\":3,\"ts\":\"2026-12-12T10:00:00Z\"}\n").unwrap();
    let p = hooks::panel(&[], None, t.path());
    let own = p["own"].as_array().unwrap();
    // 1.6.0: undici hook, H6–H11 del pacchetto Avanzato spenti di serie.
    assert_eq!(own.len(), 11);
    assert_eq!(own[4]["enabled"], false);
    assert!(own[5..].iter().all(|h| h["enabled"] == false && h["package"] == "avanzato"));
    assert_eq!(own[0]["last"]["outcome"], "ok");
    assert_eq!(p["inventory"]["at_start"], 0);
}

fn rules_in(v: &Value, kind: &str) -> Vec<String> {
    v["permissions"][kind].as_array().cloned().unwrap_or_default().iter().filter_map(|x| x.as_str().map(String::from)).collect()
}

#[test]
fn t90_regole_di_permesso() {
    let t = tempfile::tempdir().unwrap();
    let (cfg, data) = (t.path().join("claude"), t.path().join("data"));
    fs::create_dir_all(&cfg).unwrap();
    fs::create_dir_all(&data).unwrap();
    let original = "{\n  \"model\": \"x\",\n  \"permissions\": {\"deny\": [\"Read(./.env)\"], \"ask\": [\"Bash(git push *)\"]}\n}\n";
    fs::write(cfg.join("settings.json"), original).unwrap();
    let r = permissions::apply(&cfg, &data, 1).unwrap();
    assert_eq!(r["changed"], true);
    assert_eq!(r["added"].as_array().unwrap().len(), 5, "una era già presente");
    let v: Value = serde_json::from_str(&fs::read_to_string(cfg.join("settings.json")).unwrap()).unwrap();
    assert_eq!(v["model"], "x");
    let mut deny = rules_in(&v, "deny");
    deny.sort();
    assert_eq!(deny, vec!["Edit(~/.aws/**)", "Edit(~/.ssh/**)", "Read(./.env)", "Read(~/.aws/**)", "Read(~/.ssh/**)"]);
    assert_eq!(rules_in(&v, "ask"), vec!["Bash(git push *)", "PowerShell(git push *)"]);
    assert!(rules_in(&v, "allow").is_empty(), "mai regole allow");
    assert!(!fs::read(cfg.join("settings.json")).unwrap().starts_with(&[0xEF, 0xBB, 0xBF]), "senza BOM");
    // Seconda volta: niente da fare.
    assert_eq!(permissions::apply(&cfg, &data, 2).unwrap()["changed"], false);
    assert_eq!(permissions::status(Some(&cfg), &data)["ok"], true);
    // Ripristino identico.
    assert!(permissions::restore(&cfg, &data, false).is_err());
    assert_eq!(permissions::restore(&cfg, &data, true).unwrap()["how"], "copia");
    assert_eq!(fs::read_to_string(cfg.join("settings.json")).unwrap(), original);
    // File cambiato dopo Plutonio: si tolgono solo le regole aggiunte.
    permissions::apply(&cfg, &data, 3).unwrap();
    let mut v: Value = serde_json::from_str(&fs::read_to_string(cfg.join("settings.json")).unwrap()).unwrap();
    v["theme"] = json!("dark");
    fs::write(cfg.join("settings.json"), v.to_string()).unwrap();
    assert_eq!(permissions::restore(&cfg, &data, true).unwrap()["how"], "solo_regole");
    let v: Value = serde_json::from_str(&fs::read_to_string(cfg.join("settings.json")).unwrap()).unwrap();
    assert_eq!(v["theme"], "dark");
    assert_eq!(rules_in(&v, "deny"), vec!["Read(./.env)"]);
    assert_eq!(rules_in(&v, "ask"), vec!["Bash(git push *)"]);
    // File illeggibile: non si tocca.
    fs::write(cfg.join("settings.json"), "{ rotto").unwrap();
    assert!(permissions::apply(&cfg, &data, 4).is_err());
    assert_eq!(fs::read_to_string(cfg.join("settings.json")).unwrap(), "{ rotto");
}
