//! Prove dell'adapter con un Claude Code finto: esiti, errori, profilo separato, elenco chiuso.
use plutonio_adapter_claude::{trial_install, utc_now, validate, MARKETPLACE};
use plutonio_model::{CliOutput, ModelError, Outcome, PluginCli, PluginCommand};
use serde_json::Value;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Duration;

const SCHEMA: &str = include_str!("../../../architecture/schemas/adapter-result.schema.json");

fn check(v: &Value) {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let validator = jsonschema::options().should_validate_formats(true).build(&schema).unwrap();
    let errors: Vec<String> = validator.iter_errors(v).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?} {v}");
}

/// Risponde a ogni sottocomando con il codice indicato e annota profilo e comandi.
struct FakeCli {
    validate_exit: i32,
    list: String,
    calls: RefCell<Vec<(PluginCommand, PathBuf)>>,
}

impl FakeCli {
    fn new(validate_exit: i32, list: &str) -> Self {
        FakeCli { validate_exit, list: list.into(), calls: RefCell::new(vec![]) }
    }
}

impl PluginCli for FakeCli {
    fn version(&self) -> Option<String> {
        Some("2.1.337".into())
    }
    fn plugin(&self, cmd: &PluginCommand, config_dir: &Path, _: Duration) -> Result<CliOutput, ModelError> {
        assert!(config_dir.is_dir(), "il profilo separato esiste durante il comando");
        if let PluginCommand::MarketplaceAdd(dir) = cmd {
            let m: Value = serde_json::from_slice(&std::fs::read(dir.join(".claude-plugin/marketplace.json")).unwrap()).unwrap();
            assert_eq!(m["name"], MARKETPLACE);
            assert!(dir.join("plugins/plutonio-prova/.claude-plugin/plugin.json").is_file(), "pacchetto copiato nel marketplace locale");
        }
        self.calls.borrow_mut().push((cmd.clone(), config_dir.to_path_buf()));
        let (code, stdout) = match cmd {
            PluginCommand::Validate(_) => (self.validate_exit, if self.validate_exit == 0 { "√ Validation passed" } else { "× Validation failed" }.to_string()),
            PluginCommand::List => (0, self.list.clone()),
            _ => (0, "√ ok".into()),
        };
        Ok(CliOutput { code: Some(code), stdout, stderr: String::new(), timed_out: false, duration_ms: 3 })
    }
}

fn package(root: &Path) -> PathBuf {
    let p = root.join("pkg");
    std::fs::create_dir_all(p.join(".claude-plugin")).unwrap();
    std::fs::write(p.join(".claude-plugin/plugin.json"), r#"{"name":"plutonio-prova","version":"0.1.0"}"#).unwrap();
    p
}

#[test]
fn validate_outcomes() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(d.path());
    let work = d.path().join("work");
    let ok = FakeCli::new(0, "[]");
    let r = validate(Some(&ok), &pkg, &work, Duration::from_secs(5));
    assert_eq!(r["status"], "ok");
    check(&r);
    let calls = ok.calls.borrow();
    assert_eq!(calls[0].0, PluginCommand::Validate(pkg.clone()));
    assert!(calls[0].1.starts_with(&work), "profilo dentro la cartella di Plutonio");
    assert!(!calls[0].1.exists(), "profilo cancellato alla fine");

    let bad = FakeCli::new(1, "[]");
    let r = validate(Some(&bad), &pkg, &work, Duration::from_secs(5));
    assert_eq!((r["status"].as_str(), r["errors"][0]["code"].as_str()), (Some("failed"), Some("VALIDATION_FAILED")));
    check(&r);

    let r = validate(None, &pkg, &work, Duration::from_secs(5));
    assert_eq!((r["status"].as_str(), r["errors"][0]["code"].as_str()), (Some("not_verified"), Some("RUNTIME_NOT_FOUND")));
    check(&r);
}

#[test]
fn trial_install_outcomes() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(d.path());
    let work = d.path().join("work");
    let listed = r#"[{"id":"plutonio-prova@plutonio-local","version":"0.1.0","scope":"user","enabled":true}]"#;
    let ok = FakeCli::new(0, listed);
    let r = trial_install(Some(&ok), &pkg, "plutonio-prova", "Prova", &work, Duration::from_secs(5));
    assert_eq!(r["status"], "ok", "{r}");
    assert_eq!((r["data"]["listed"].as_bool(), r["data"]["listed_version"].as_str()), (Some(true), Some("0.1.0")));
    check(&r);
    let calls = ok.calls.borrow();
    let kinds: Vec<&PluginCommand> = calls.iter().map(|c| &c.0).collect();
    assert!(matches!(kinds[0], PluginCommand::MarketplaceAdd(_)));
    assert_eq!(kinds[1], &PluginCommand::Install { plugin: "plutonio-prova".into(), marketplace: MARKETPLACE.into() });
    assert_eq!(kinds[2], &PluginCommand::List);
    assert!(calls.iter().all(|c| c.1 == calls[0].1), "sempre lo stesso profilo separato");
    assert!(!work.join("trial").exists(), "profilo e marketplace cancellati alla fine");

    let missing = FakeCli::new(0, "[]");
    let r = trial_install(Some(&missing), &pkg, "plutonio-prova", "Prova", &work, Duration::from_secs(5));
    assert_eq!((r["status"].as_str(), r["errors"][0]["code"].as_str()), (Some("failed"), Some("HEALTH_CHECK_FAILED")));
    check(&r);

    let r = trial_install(None, &pkg, "plutonio-prova", "Prova", &work, Duration::from_secs(5));
    assert_eq!(r["status"], "not_verified");
    check(&r);
}

/// Elenco chiuso: argomenti fissi, nomi solo in kebab-case, nessun altro sottocomando.
#[test]
fn closed_command_list() {
    let args = |c: PluginCommand| c.args().map(|a| a.into_iter().map(|s| s.into_string().unwrap()).collect::<Vec<_>>());
    assert_eq!(args(PluginCommand::Validate("/p".into())).unwrap(), ["plugin", "validate", "--strict", "/p"]);
    assert_eq!(args(PluginCommand::MarketplaceAdd("/m".into())).unwrap(), ["plugin", "marketplace", "add", "/m"]);
    assert_eq!(args(PluginCommand::Install { plugin: "plutonio-x".into(), marketplace: "plutonio-local".into() }).unwrap(), ["plugin", "install", "plutonio-x@plutonio-local", "--scope", "user"]);
    assert_eq!(args(PluginCommand::List).unwrap(), ["plugin", "list", "--json"]);
    for bad in ["x --scope project", "X", "a@b", "-x", ""] {
        let e = args(PluginCommand::Install { plugin: bad.into(), marketplace: "plutonio-local".into() }).unwrap_err();
        assert_eq!(e.outcome, Outcome::ProcessError, "{bad}");
    }
}

#[test]
fn utc_now_is_iso() {
    let t = utc_now();
    assert_eq!(t.len(), 24, "{t}");
    assert!(t.starts_with("20") && t.ends_with('Z') && &t[10..11] == "T", "{t}");
}
