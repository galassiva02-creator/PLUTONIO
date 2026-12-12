//! Fase 5, tappa 5.1 (blueprint §3, §4, §7): rilevamento, ispezione delle impostazioni,
//! inventario e controllo di salute sul profilo **vero** di Claude Code.
//!
//! Tutto ciò che sta qui **legge soltanto**: i file di Claude Code si leggono per l'anteprima,
//! la copia di sicurezza e i controlli; non si scrivono mai (ADR-005). I comandi passano da
//! `plutonio-model` con l'elenco chiuso di [`PluginCommand`].
use crate::{not_verified, Op, MARKETPLACE};
use plutonio_model::{CliTarget, Outcome, PluginCli, PluginCommand, Scope};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    let hex: String = d.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

/// Cartella di configurazione di Claude Code in uso e da dove viene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDir {
    pub path: PathBuf,
    /// `"env"` se indicata da `CLAUDE_CONFIG_DIR`, altrimenti `"default"` (`~/.claude`).
    pub source: &'static str,
}

/// Regola di Claude Code: `CLAUDE_CONFIG_DIR` se impostata e non vuota, altrimenti `<home>/.claude`.
/// `home` è `USERPROFILE` su Windows e `HOME` altrove (li passa chi chiama).
pub fn config_dir(env_value: Option<&std::ffi::OsStr>, home: Option<&Path>) -> Option<ConfigDir> {
    match env_value.filter(|v| !v.is_empty()) {
        Some(v) => Some(ConfigDir { path: PathBuf::from(v), source: "env" }),
        None => home.map(|h| ConfigDir { path: h.join(".claude"), source: "default" }),
    }
}

/// Come [`config_dir`], dall'ambiente del processo.
pub fn config_dir_from_env() -> Option<ConfigDir> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    config_dir(std::env::var_os("CLAUDE_CONFIG_DIR").as_deref(), home.as_deref())
}

/// Stato di un file JSON di Claude Code letto da Plutonio.
#[derive(Debug, Clone, PartialEq)]
pub enum FileState {
    Absent,
    Json { value: Value, sha256: String, bytes: Vec<u8> },
    Unreadable { reason: String },
}

impl FileState {
    pub fn value(&self) -> Option<&Value> {
        match self {
            FileState::Json { value, .. } => Some(value),
            _ => None,
        }
    }
    pub fn sha256(&self) -> Option<&str> {
        match self {
            FileState::Json { sha256, .. } => Some(sha256),
            _ => None,
        }
    }
}

/// Legge un file JSON senza mai modificarlo. Un file vuoto vale come oggetto vuoto.
pub fn read_json(path: &Path) -> FileState {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => FileState::Absent,
        Err(e) => FileState::Unreadable { reason: e.to_string() },
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let text = text.trim_start_matches('\u{feff}');
            let parsed = if text.trim().is_empty() { Ok(json!({})) } else { serde_json::from_str::<Value>(text) };
            match parsed {
                Ok(value) if value.is_object() => FileState::Json { sha256: sha256_hex(&bytes), value, bytes },
                Ok(_) => FileState::Unreadable { reason: "non è un oggetto JSON".into() },
                Err(e) => FileState::Unreadable { reason: format!("JSON non valido: {e}") },
            }
        }
    }
}

/// Le sole chiavi delle impostazioni che Plutonio fa cambiare a Claude Code (blueprint §8).
pub const MANAGED_KEYS: [&str; 2] = ["enabledPlugins", "extraKnownMarketplaces"];

/// Valore di `<chiave>.<voce>` nelle impostazioni (es. `enabledPlugins` / `plutonio-x@plutonio-local`).
pub fn setting_entry<'a>(settings: Option<&'a Value>, key: &str, entry: &str) -> Option<&'a Value> {
    settings?.get(key)?.get(entry)
}

/// Equivalenza sul contenuto (blueprint §4): uguali a meno della formattazione, dell'ordine delle
/// chiavi e degli oggetti `enabledPlugins` / `extraKnownMarketplaces` rimasti vuoti, che Claude
/// Code lascia dopo una rimozione (prova del blueprint §13). Un file assente equivale a `{}`.
pub fn settings_equivalent(a: Option<&Value>, b: Option<&Value>) -> bool {
    fn norm(v: Option<&Value>) -> Value {
        let mut v = v.cloned().unwrap_or_else(|| json!({}));
        if let Some(map) = v.as_object_mut() {
            for k in MANAGED_KEYS {
                if map.get(k).is_some_and(|x| x.as_object().is_some_and(|o| o.is_empty())) {
                    map.remove(k);
                }
            }
        }
        v
    }
    norm(a) == norm(b)
}

/// Impostazioni gestite dall'organizzazione lette dai file di sistema (fonte nel blueprint §13 e
/// in `docs/phase-5-results.md`). Il registro di Windows e le impostazioni dal server non sono
/// leggibili da qui: per quelli fa fede il rifiuto del comando ufficiale.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Managed {
    pub files: Vec<String>,
    pub unreadable: Vec<String>,
    pub strict_known_marketplaces: Option<Value>,
    pub blocked_marketplaces: Option<Value>,
    pub enabled_plugins: serde_json::Map<String, Value>,
}

/// Cartella di sistema delle impostazioni gestite.
pub fn managed_dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Program Files\ClaudeCode")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/Library/Application Support/ClaudeCode")
    } else {
        PathBuf::from("/etc/claude-code")
    }
}

pub fn read_managed(dir: &Path) -> Managed {
    let mut m = Managed::default();
    let mut paths = vec![dir.join("managed-settings.json")];
    if let Ok(rd) = std::fs::read_dir(dir.join("managed-settings.d")) {
        let mut extra: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        extra.sort();
        paths.extend(extra);
    }
    for p in paths {
        match read_json(&p) {
            FileState::Absent => {}
            FileState::Unreadable { .. } => m.unreadable.push(p.display().to_string()),
            FileState::Json { value, .. } => {
                m.files.push(p.display().to_string());
                if let Some(v) = value.get("strictKnownMarketplaces") {
                    m.strict_known_marketplaces = Some(v.clone());
                }
                if let Some(v) = value.get("blockedMarketplaces") {
                    m.blocked_marketplaces = Some(v.clone());
                }
                if let Some(o) = value.get("enabledPlugins").and_then(Value::as_object) {
                    m.enabled_plugins.extend(o.clone());
                }
            }
        }
    }
    m
}

impl Managed {
    /// Motivo per cui l'organizzazione impedirebbe a Plutonio di usare il suo marketplace
    /// o di attivare un plugin; `None` se dai file non risulta alcun blocco.
    pub fn blocks(&self, plugin_id: Option<&str>) -> Option<String> {
        if !self.unreadable.is_empty() {
            return Some("Un file di impostazioni dell'organizzazione non si legge: Claude Code potrebbe non avviarsi.".into());
        }
        if let Some(list) = &self.strict_known_marketplaces {
            let allows_directory = list.as_array().into_iter().flatten().any(|e| {
                e.get("source").and_then(Value::as_str) == Some("directory")
            });
            if !allows_directory {
                return Some("L'organizzazione ammette solo alcuni elenchi di plugin (strictKnownMarketplaces): quello di Plutonio non c'è.".into());
            }
        }
        if let Some(list) = &self.blocked_marketplaces {
            let blocked = list.as_array().into_iter().flatten().any(|e| {
                e.get("name").and_then(Value::as_str) == Some(MARKETPLACE) || e.get("source").and_then(Value::as_str) == Some("directory")
            });
            if blocked {
                return Some("L'organizzazione blocca gli elenchi di plugin da cartelle locali (blockedMarketplaces).".into());
            }
        }
        if let Some(id) = plugin_id {
            if self.enabled_plugins.get(id) == Some(&Value::Bool(false)) {
                return Some(format!("L'organizzazione ha spento il plugin {id}."));
            }
        }
        None
    }
}

/// `detect_runtime` + `inspect_environment` del contratto: versione, cartella di configurazione,
/// impostazioni dell'utente (solo le chiavi che Plutonio cambia), impostazioni gestite.
/// Nessun valore delle impostazioni oltre a quelle chiavi esce da qui.
pub fn inspect_environment(cli: Option<&dyn PluginCli>, config: Option<&ConfigDir>, managed: &Managed) -> Value {
    let runtime = cli.and_then(|c| c.version());
    let mut op = Op::new("inspect_environment", runtime.clone());
    if runtime.is_none() {
        op.error("RUNTIME_NOT_FOUND", "Claude Code non è stato trovato su questo computer.", true);
        return not_verified(op, "runtime_not_found");
    }
    let Some(config) = config else {
        op.error("PATH_NOT_AUTHORIZED", "Plutonio non trova la cartella delle impostazioni di Claude Code.", true);
        return op.finish("failed");
    };
    let settings_path = config.path.join("settings.json");
    let settings = read_json(&settings_path);
    op.data.insert("config_dir".into(), json!(config.path.display().to_string()));
    op.data.insert("config_dir_source".into(), json!(config.source));
    let state = match &settings {
        FileState::Absent => json!({"state": "absent"}),
        FileState::Unreadable { reason } => json!({"state": "unreadable", "reason": reason}),
        FileState::Json { value, sha256, .. } => {
            let keys: serde_json::Map<String, Value> =
                MANAGED_KEYS.iter().filter_map(|k| value.get(*k).map(|v| ((*k).to_string(), v.clone()))).collect();
            op.evidence.push(json!({"kind": "file_hash", "ref": format!("settings.json {sha256}")}));
            json!({"state": "ok", "sha256": sha256, "plugin_keys": keys})
        }
    };
    op.data.insert("user_settings".into(), state);
    op.data.insert("managed".into(), json!({
        "files": managed.files, "unreadable": managed.unreadable,
        "blocks_plutonio": managed.blocks(None),
        "registry_and_server": "not_verified",
    }));
    if let FileState::Unreadable { reason } = &settings {
        op.error("VALIDATION_FAILED", &format!("Il file delle impostazioni di Claude Code non si legge: {reason}"), true);
        return op.finish("failed");
    }
    if let Some(why) = managed.blocks(None) {
        op.error("BLOCKED_BY_MANAGED_POLICY", &why, false);
        return op.finish("failed");
    }
    op.evidence.push(json!({"kind": "file_listing", "ref": settings_path.display().to_string()}));
    op.finish("ok")
}

/// Un plugin come lo riporta `claude plugin list --json`.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub id: String,
    pub version: String,
    pub scope: String,
    pub enabled: bool,
    pub project_path: Option<String>,
    pub read_from_folder: Option<String>,
    /// Cartella del plugin (`installPath`), se Claude Code la dà: serve al contatore dello spazio (1.3.0).
    pub install_path: Option<String>,
}

pub fn parse_list(stdout: &str) -> Option<Vec<Listed>> {
    let v: Value = serde_json::from_str(stdout.trim()).ok()?;
    Some(
        v.as_array()?
            .iter()
            .filter_map(|p| {
                Some(Listed {
                    id: p.get("id")?.as_str()?.to_string(),
                    version: p.get("version").and_then(Value::as_str).unwrap_or("unknown").to_string(),
                    scope: p.get("scope").and_then(Value::as_str).unwrap_or("unknown").to_string(),
                    enabled: p.get("enabled").and_then(Value::as_bool).unwrap_or(false),
                    project_path: p.get("projectPath").and_then(Value::as_str).map(str::to_string),
                    read_from_folder: p.get("readFromFolder").and_then(Value::as_str).map(str::to_string),
                    install_path: p.get("installPath").and_then(Value::as_str).map(str::to_string),
                })
            })
            .collect(),
    )
}

fn skill_dirs(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(root)
        .map(|rd| rd.flatten().filter(|e| e.path().join("SKILL.md").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    out.sort();
    out
}

/// `list_installed_components`: plugin che Claude Code elenca, più le skill sciolte nelle cartelle
/// `skills/` dell'utente e dei progetti indicati. Ciò che non viene dal marketplace di Plutonio
/// ha provenienza `unknown` ed è solo in lettura.
pub fn list_installed(cli: Option<&dyn PluginCli>, target: &CliTarget, config: Option<&ConfigDir>, project_dirs: &[PathBuf], timeout: Duration) -> Value {
    let runtime = cli.and_then(|c| c.version());
    let mut op = Op::new("list_installed_components", runtime.clone());
    let Some(cli) = cli.filter(|_| runtime.is_some()) else {
        op.error("RUNTIME_NOT_FOUND", "Claude Code non è stato trovato su questo computer.", true);
        return not_verified(op, "runtime_not_found");
    };
    let out = match cli.plugin_at(&PluginCommand::List, target, timeout) {
        Ok(out) => out,
        Err(e) => {
            op.error(if e.outcome == Outcome::NotInstalled { "RUNTIME_NOT_FOUND" } else { "APPLY_FAILED" }, &e.message, true);
            return op.finish("failed");
        }
    };
    op.output("list", "claude plugin list --json", &out);
    let Some(list) = parse_list(&out.stdout).filter(|_| out.code == Some(0)) else {
        op.error("VALIDATION_FAILED", "Claude Code non ha restituito un elenco leggibile dei plugin.", true);
        return op.finish("failed");
    };
    let suffix = format!("@{MARKETPLACE}");
    let plugins: Vec<Value> = list
        .iter()
        .map(|p| json!({
            "id": p.id, "version": p.version, "scope": p.scope, "enabled": p.enabled, "project_path": p.project_path, "install_path": p.install_path,
            "managed_by_plutonio": p.id.ends_with(&suffix),
            "provenance": if p.id.ends_with(&suffix) { "plutonio" } else { "unknown" },
        }))
        .collect();
    let mut loose = vec![];
    if let Some(c) = config {
        for s in skill_dirs(&c.path.join("skills")) {
            loose.push(json!({"name": s, "where": "user", "provenance": "unknown"}));
        }
    }
    for d in project_dirs {
        for s in skill_dirs(&d.join(".claude").join("skills")) {
            loose.push(json!({"name": s, "where": d.display().to_string(), "provenance": "unknown"}));
        }
    }
    op.data.insert("plugins".into(), json!(plugins));
    op.data.insert("loose_skills".into(), json!(loose));
    op.finish("ok")
}

/// Risultato atteso per il controllo di salute.
#[derive(Debug, Clone)]
pub struct Expected<'a> {
    pub plugin: &'a str,
    pub version: &'a str,
    pub scope: Scope,
    pub project_dir: Option<&'a Path>,
    pub enabled: bool,
    /// Nomi dei componenti attesi (skill, agent, comandi).
    pub components: &'a [String],
    /// Cartella del plugin nel marketplace di Plutonio e impronte attese (percorso relativo → sha256).
    pub plugin_dir: &'a Path,
    pub files: &'a [(String, String)],
}

fn file_hashes_ok(dir: &Path, files: &[(String, String)]) -> Result<(), String> {
    for (rel, want) in files {
        let path = dir.join(rel);
        match std::fs::read(&path) {
            Ok(bytes) if &sha256_hex(&bytes) == want => {}
            Ok(_) => return Err(format!("{rel} è stato modificato")),
            Err(_) => return Err(format!("{rel} manca")),
        }
    }
    Ok(())
}

/// Stessa cartella anche se scritta in modo diverso: su Windows `canonicalize` dà la forma `\\?\C:\…`
/// mentre Claude Code riporta `C:\…`, e su macOS `/tmp` è un collegamento a `/private/tmp`.
/// Si confrontano le forme canoniche quando esistono, altrimenti i percorsi così come sono.
pub fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// `health_check`: il plugin risulta a Claude Code nell'ambito giusto, nella versione giusta,
/// attivo o no come previsto, con i componenti attesi; i file del marketplace hanno le impronte
/// registrate. Limite dichiarato: non prova che Claude usi davvero il plugin in una conversazione.
pub fn health_check(cli: Option<&dyn PluginCli>, target: &CliTarget, want: &Expected, timeout: Duration) -> Value {
    let runtime = cli.and_then(|c| c.version());
    let mut op = Op::new("health_check", runtime.clone());
    let Some(cli) = cli.filter(|_| runtime.is_some()) else {
        op.error("RUNTIME_NOT_FOUND", "Claude Code non è stato trovato: il controllo non è stato fatto.", true);
        return not_verified(op, "runtime_not_found");
    };
    let id = format!("{}@{MARKETPLACE}", want.plugin);
    let mut checks = vec![];
    let mut push = |name: &str, ok: bool, detail: String| checks.push(json!({"name": name, "ok": ok, "detail": detail}));

    let listed = cli.plugin_at(&PluginCommand::List, target, timeout).ok().filter(|o| o.code == Some(0)).and_then(|o| parse_list(&o.stdout));
    let entry = listed.as_ref().and_then(|l| {
        l.iter().find(|p| {
            p.id == id && p.scope == want.scope.as_str()
                && (want.scope == Scope::User || match (p.project_path.as_deref(), want.project_dir) {
                    (Some(a), Some(b)) => same_dir(Path::new(a), b),
                    _ => false,
                })
        })
    });
    push("listed", entry.is_some(), if entry.is_some() { format!("{id} ({})", want.scope.as_str()) } else { format!("{id} non risulta a Claude Code") });
    if let Some(e) = entry {
        push("version", e.version == want.version, format!("attesa {}, trovata {}", want.version, e.version));
        push("enabled_state", e.enabled == want.enabled, format!("attivo: {}", e.enabled));
    }
    // `claude plugin details` non trova i plugin in ambito `local` (provato con 2.1.337, anche lanciato
    // dalla cartella del progetto): per quell'ambito i componenti si controllano sui file del marketplace.
    let details = if want.scope == Scope::Local {
        None
    } else {
        Some(cli.plugin_at(&PluginCommand::Details { plugin: want.plugin.into(), marketplace: MARKETPLACE.into() }, target, timeout))
    };
    match details {
        None => {
            let missing: Vec<&String> = want.components.iter().filter(|c| {
                !want.files.iter().any(|(rel, _)| {
                    rel == &format!("skills/{c}/SKILL.md") || rel == &format!("agents/{c}.md") || rel == &format!("commands/{c}.md")
                })
            }).collect();
            push("components", missing.is_empty(), if missing.is_empty() {
                "presenti nei file dell'elenco di plugin di Plutonio (Claude Code non mostra i dettagli dei plugin installati solo per un progetto)".into()
            } else {
                format!("mancano: {missing:?}")
            });
        }
        Some(Ok(out)) if out.code == Some(0) => {
            let missing: Vec<&String> = want.components.iter().filter(|c| !out.stdout.contains(c.as_str())).collect();
            push("components", missing.is_empty(), if missing.is_empty() { "tutti presenti".into() } else { format!("mancano: {missing:?}") });
            op.output("details", "claude plugin details", &out);
        }
        Some(_) => push("components", false, "claude plugin details non riuscito".into()),
    }
    match file_hashes_ok(want.plugin_dir, want.files) {
        Ok(()) => push("marketplace_hashes", true, format!("{} file con l'impronta registrata", want.files.len())),
        Err(e) => push("marketplace_hashes", false, e),
    }
    let all_ok = checks.iter().all(|c| c["ok"] == true);
    op.data.insert("checks".into(), json!(checks));
    op.data.insert("limit".into(), json!("Il controllo è strutturale: non prova che Claude usi il plugin in una conversazione."));
    op.data.insert("reload_hint".into(), json!("Le sessioni di Claude Code già aperte vedono il cambiamento dopo /reload-plugins o un riavvio."));
    if all_ok {
        op.evidence.push(json!({"kind": "command_output", "ref": "claude plugin list --json"}));
        op.finish("ok")
    } else {
        op.error("HEALTH_CHECK_FAILED", "Il controllo dopo l'installazione non è riuscito.", true);
        op.finish("failed")
    }
}
