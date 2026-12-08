//! Adapter Claude Code (blueprint della Fase 4, §6; contratto in `architecture/adapter-contract.md`).
//!
//! In questa fase fa due cose sui pacchetti generati, e solo in un profilo separato
//! (`CLAUDE_CONFIG_DIR` su una cartella di Plutonio), mai in quello vero dell'utente:
//! - [`validate`]: `claude plugin validate --strict` (regola G-13);
//! - [`trial_install`]: marketplace locale, installazione e `claude plugin list --json` (prova T-09).
//!
//! Ogni operazione restituisce un oggetto conforme a `adapter-result.schema.json`.
//! I processi li avvia solo `plutonio-model`, con l'elenco chiuso di [`PluginCommand`].
use plutonio_model::{CliOutput, ModelError, Outcome, PluginCli, PluginCommand};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const ADAPTER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Nome del marketplace locale usato solo nel profilo separato.
pub const MARKETPLACE: &str = "plutonio-local";
const MAX_OUTPUT: usize = 6000;

/// Ora UTC in formato ISO-8601, senza dipendenze (algoritmo dei giorni civili di H. Hinnant).
pub fn utc_now() -> String {
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs() as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z", rem / 3600, rem % 3600 / 60, rem % 60, d.subsec_millis())
}

fn clip(text: &str) -> String {
    let t = text.trim();
    if t.chars().count() <= MAX_OUTPUT {
        t.to_string()
    } else {
        t.chars().take(MAX_OUTPUT).collect::<String>() + "\n[…]"
    }
}

pub mod environment;
pub mod plan;

pub(crate) struct Op {
    operation: &'static str,
    runtime: String,
    started: String,
    pub(crate) evidence: Vec<Value>,
    errors: Vec<Value>,
    pub(crate) data: serde_json::Map<String, Value>,
}

impl Op {
    pub(crate) fn new(operation: &'static str, runtime: Option<String>) -> Op {
        Op { operation, runtime: runtime.unwrap_or_else(|| "unknown".into()), started: utc_now(), evidence: vec![], errors: vec![], data: Default::default() }
    }
    pub(crate) fn error(&mut self, code: &str, message: &str, recoverable: bool) {
        self.errors.push(json!({"code": code, "message": message, "recoverable": recoverable}));
    }
    pub(crate) fn output(&mut self, label: &str, cmd: &str, out: &CliOutput) {
        self.evidence.push(json!({"kind": "command_output", "ref": format!("{cmd}: exit {}", out.code.map(|c| c.to_string()).unwrap_or_else(|| "nessuno".into()))}));
        self.data.insert(label.into(), json!({"command": cmd, "exit_code": out.code, "timed_out": out.timed_out, "duration_ms": out.duration_ms, "output": clip(&format!("{}\n{}", out.stdout, out.stderr))}));
    }
    pub(crate) fn finish(self, status: &str) -> Value {
        json!({
            "operation": self.operation,
            "status": status,
            "adapter": {"host": "claude_code", "adapter_version": ADAPTER_VERSION, "runtime_version": self.runtime},
            "data": Value::Object(self.data),
            "evidence": self.evidence,
            "errors": self.errors,
            "started_at": self.started,
            "finished_at": utc_now(),
        })
    }
}

pub(crate) fn not_verified(mut op: Op, why: &str) -> Value {
    op.data.insert("reason".into(), json!(why));
    op.finish("not_verified")
}

fn run(cli: &dyn PluginCli, cmd: &PluginCommand, profile: &Path, timeout: Duration) -> Result<CliOutput, ModelError> {
    cli.plugin(cmd, profile, timeout)
}

/// G-13: `claude plugin validate --strict` sul pacchetto. Senza Claude Code l'esito è «non verificato».
pub fn validate(cli: Option<&dyn PluginCli>, package_dir: &Path, work: &Path, timeout: Duration) -> Value {
    validate_with(cli, package_dir, work, timeout, true)
}

/// Come [`validate`]; con `strict = false` gli avvisi non fanno fallire (plugin previsti copiati com'è, D-40).
pub fn validate_with(cli: Option<&dyn PluginCli>, package_dir: &Path, work: &Path, timeout: Duration, strict: bool) -> Value {
    let runtime = cli.and_then(|c| c.version());
    let mut op = Op::new("validate_component", runtime.clone());
    let Some(cli) = cli.filter(|_| runtime.is_some()) else {
        op.error("RUNTIME_NOT_FOUND", "Claude Code non è stato trovato: il pacchetto non è verificato con il controllo ufficiale.", true);
        return not_verified(op, "runtime_not_found");
    };
    let profile = work.join("profile-validate");
    if std::fs::create_dir_all(&profile).is_err() {
        op.error("VALIDATION_FAILED", "Plutonio non riesce a preparare il profilo separato.", true);
        return op.finish("failed");
    }
    let cmd = if strict { PluginCommand::Validate(package_dir.to_path_buf()) } else { PluginCommand::ValidateLenient(package_dir.to_path_buf()) };
    let result = run(cli, &cmd, &profile, timeout);
    let _ = std::fs::remove_dir_all(&profile);
    match result {
        Err(e) if e.outcome == Outcome::NotInstalled => {
            op.error("RUNTIME_NOT_FOUND", &e.message, true);
            not_verified(op, "runtime_not_found")
        }
        Err(e) => {
            op.error("VALIDATION_FAILED", &e.message, true);
            op.finish("failed")
        }
        Ok(out) => {
            op.output("validate", if strict { "claude plugin validate --strict" } else { "claude plugin validate" }, &out);
            if out.timed_out {
                op.error("VALIDATION_FAILED", "Il controllo ufficiale non ha risposto in tempo.", true);
                op.finish("failed")
            } else if out.code == Some(0) {
                op.finish("ok")
            } else {
                op.error("VALIDATION_FAILED", "Il controllo ufficiale di Claude Code ha trovato problemi nel pacchetto.", false);
                op.finish("failed")
            }
        }
    }
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
        // I collegamenti non si seguono: un pacchetto generato non ne contiene.
    }
    Ok(())
}

/// Prova T-09 nel profilo separato: marketplace locale, installazione, elenco.
/// Il profilo e il marketplace sono cartelle di Plutonio dentro `work`, cancellate alla fine.
pub fn trial_install(cli: Option<&dyn PluginCli>, package_dir: &Path, plugin_name: &str, description: &str, work: &Path, timeout: Duration) -> Value {
    let runtime = cli.and_then(|c| c.version());
    let mut op = Op::new("stage_install", runtime.clone());
    let Some(cli) = cli.filter(|_| runtime.is_some()) else {
        op.error("RUNTIME_NOT_FOUND", "Claude Code non è stato trovato: la prova d'installazione non è stata fatta.", true);
        return not_verified(op, "runtime_not_found");
    };
    let root = work.join("trial");
    let profile = root.join("profile");
    let market = root.join("market");
    let prepared = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(&profile)?;
        std::fs::create_dir_all(market.join(".claude-plugin"))?;
        let manifest = json!({
            "name": MARKETPLACE,
            "description": "Elenco di plugin temporaneo di Plutonio, usato solo per la prova d'installazione.",
            "owner": {"name": "Plutonio"},
            "plugins": [{"name": plugin_name, "source": format!("./plugins/{plugin_name}"), "description": description}],
        });
        std::fs::write(market.join(".claude-plugin/marketplace.json"), serde_json::to_vec_pretty(&manifest)?)?;
        copy_tree(package_dir, &market.join("plugins").join(plugin_name))
    })();
    let status = if prepared.is_err() {
        op.error("APPLY_FAILED", "Plutonio non riesce a preparare il profilo separato.", true);
        "failed"
    } else {
        let steps: [(&str, &str, PluginCommand); 3] = [
            ("marketplace_add", "claude plugin marketplace add", PluginCommand::MarketplaceAdd(market.clone())),
            ("install", "claude plugin install --scope user", PluginCommand::Install { plugin: plugin_name.into(), marketplace: MARKETPLACE.into() }),
            ("list", "claude plugin list --json", PluginCommand::List),
        ];
        let mut status = "ok";
        for (label, cmd, c) in steps {
            match run(cli, &c, &profile, timeout) {
                Ok(out) => {
                    op.output(label, cmd, &out);
                    if out.code != Some(0) || out.timed_out {
                        op.error("APPLY_FAILED", "L'installazione di prova nel profilo separato non è riuscita.", false);
                        status = "failed";
                        break;
                    }
                    if label == "list" {
                        let id = format!("{plugin_name}@{MARKETPLACE}");
                        let listed: Value = serde_json::from_str(out.stdout.trim()).unwrap_or(Value::Null);
                        let found = listed.as_array().into_iter().flatten().find(|p| p["id"] == id.as_str());
                        op.data.insert("listed".into(), json!(found.is_some()));
                        op.data.insert("enabled".into(), json!(found.map(|p| p["enabled"] == true).unwrap_or(false)));
                        op.data.insert("listed_version".into(), found.map(|p| p["version"].clone()).unwrap_or(Value::Null));
                        if !found.is_some_and(|p| p["enabled"] == true) {
                            op.error("HEALTH_CHECK_FAILED", "Dopo l'installazione di prova il plugin non risulta attivo.", false);
                            status = "failed";
                        }
                    }
                }
                Err(e) => {
                    op.error("APPLY_FAILED", &e.message, true);
                    status = "failed";
                    break;
                }
            }
        }
        status
    };
    let _ = std::fs::remove_dir_all(&root);
    op.finish(status)
}
