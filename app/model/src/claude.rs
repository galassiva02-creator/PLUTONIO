//! Avvio di Claude Code (ADR-011). Unico punto di PLUTONIO che crea un processo.
use crate::{is_offline_retry, parse_result, Control, OFFLINE_MESSAGE, OFFLINE_RETRIES, ModelError, ModelProvider, ModelReply, ModelRequest, Outcome, RuntimeInfo, StepEnd, StepRun, StepRunner, StepSpec, STEP_TOOLS};
use std::io::BufRead;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Versione più vecchia di Claude Code con cui gli argomenti di ADR-011 sono stati provati.
/// Non è la minima teorica: è la minima verificata (invariante 7).
pub const MIN_VERSION: Version = Version(2, 1, 332);

/// Variabili che farebbero usare una chiave a consumo al posto dell'abbonamento (D-08).
const REMOVED_ENV: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

/// Cartella del profilo di Claude Code (pagina ufficiale delle impostazioni; provata nella Fase 0, ADR-005).
const CONFIG_DIR_ENV: &str = "CLAUDE_CONFIG_DIR";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Legge l'uscita di `claude -v`, per esempio «2.1.337 (Claude Code)».
    pub fn parse(text: &str) -> Option<Version> {
        let first = text.split_whitespace().next()?;
        let mut parts = first.split('.').map(|p| p.parse::<u32>().ok());
        let v = Version(parts.next()??, parts.next()??, parts.next()??);
        if parts.next().is_some() {
            return None;
        }
        Some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Cerca l'eseguibile nel PATH. Su Windows si accetta solo `claude.exe`: un `.cmd` o `.bat`
/// passerebbe dall'interprete dei comandi, e le regole di quotatura non sono le stesse.
pub fn find_claude(path_var: Option<&OsStr>) -> Option<PathBuf> {
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    std::env::split_paths(path_var?).map(|dir| dir.join(name)).find(|p| p.is_file())
}

pub struct ClaudeCodeProvider {
    exe: PathBuf,
    /// Cartella di Plutonio dove crea, per ogni chiamata, una cartella vuota e la poi cancella.
    work_root: PathBuf,
    counter: AtomicU64,
    /// «Ferma»: se diventa vero, il processo in corso viene chiuso.
    cancel: Arc<AtomicBool>,
}

/// Risultato grezzo di un processo.
struct RunOutput {
    code: Option<i32>,
    stdout: String,
    stderr: String,
    timed_out: bool,
    /// Chiuso perché Claude Code ha segnalato tentativi senza risposta dalla rete.
    offline: bool,
    duration_ms: u64,
}

impl ClaudeCodeProvider {
    pub fn new(exe: PathBuf, work_root: PathBuf) -> Self {
        ClaudeCodeProvider { exe, work_root, counter: AtomicU64::new(0), cancel: Arc::new(AtomicBool::new(false)) }
    }

    /// Interruttore condiviso con l'interfaccia: vero = chiudi il processo in corso.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub fn exe(&self) -> &Path {
        &self.exe
    }

    /// Argomenti fissi di ADR-011, nell'ordine in cui vengono passati. Nessun testo dell'utente
    /// finisce sulla riga di comando: la richiesta arriva dallo standard input.
    pub fn call_args(schema: &str, system_prompt_file: &Path, model: &str) -> Vec<OsString> {
        let mut a: Vec<OsString> = [
            "-p", "--output-format", "stream-json", "--verbose", "--json-schema", schema,
            "--tools", "", "--disallowedTools", "mcp__*",
            "--permission-mode", "dontAsk", "--strict-mcp-config", "--disable-slash-commands",
            "--setting-sources", "", "--no-session-persistence", "--model", model,
            "--system-prompt-file",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        a.push(system_prompt_file.as_os_str().to_owned());
        a
    }

    fn fresh_dir(&self) -> Result<PathBuf, ModelError> {
        let n = self.counter.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = self.work_root.join(format!("run-{}-{nanos}-{n}", std::process::id()));
        std::fs::create_dir_all(dir.join("cwd")).map_err(|e| {
            ModelError::new(Outcome::ProcessError, "Plutonio non riesce a preparare la cartella di lavoro.", e.to_string())
        })?;
        Ok(dir)
    }

    fn run(&self, args: &[OsString], stdin: &[u8], cwd: &Path, timeout: Duration) -> Result<RunOutput, ModelError> {
        self.run_env(args, stdin, cwd, timeout, None)
    }

    fn run_env(&self, args: &[OsString], stdin: &[u8], cwd: &Path, timeout: Duration, config_dir: Option<&Path>) -> Result<RunOutput, ModelError> {
        let mut cmd = Command::new(&self.exe);
        cmd.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        for k in REMOVED_ENV {
            cmd.env_remove(k);
        }
        if let Some(dir) = config_dir {
            cmd.env(CONFIG_DIR_ENV, dir);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let start = Instant::now();
        let mut child = cmd.spawn().map_err(|e| {
            ModelError::new(Outcome::NotInstalled, "Plutonio non riesce ad avviare Claude Code.", e.to_string())
        })?;
        let mut input = child.stdin.take().expect("stdin piped");
        let data = stdin.to_vec();
        let writer = std::thread::spawn(move || {
            let _ = input.write_all(&data);
        });
        // L'uscita arriva riga per riga: così si vede subito se Claude Code non raggiunge la rete.
        let out = child.stdout.take().expect("stdout piped");
        let offline_seen = Arc::new(AtomicU64::new(0));
        let seen = offline_seen.clone();
        let reader = std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(out);
            let mut all = Vec::new();
            loop {
                let mut line = Vec::new();
                match r.read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if is_offline_retry(&String::from_utf8_lossy(&line)) {
                            seen.fetch_add(1, Ordering::SeqCst);
                        }
                        all.extend_from_slice(&line);
                    }
                }
            }
            all
        });
        let mut err = child.stderr.take().expect("stderr piped");
        let err_reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf);
            buf
        });
        let mut timed_out = false;
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) if self.cancel.load(Ordering::Relaxed) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ModelError::new(Outcome::ProcessError, "Fermato da te.", "cancelled"));
                }
                Ok(None) if start.elapsed() >= timeout => {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                Ok(None) if offline_seen.load(Ordering::SeqCst) >= OFFLINE_RETRIES as u64 => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Ok(RunOutput { code: None, stdout: String::new(), stderr: String::new(), timed_out: false, offline: true, duration_ms: start.elapsed().as_millis() as u64 });
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return Err(ModelError::new(Outcome::ProcessError, "Claude Code si è interrotto in modo imprevisto.", e.to_string())),
            }
        };
        if timed_out {
            // Un processo figlio di Claude Code può tenere aperti i canali: non si aspetta oltre.
            return Ok(RunOutput { code, stdout: String::new(), stderr: String::new(), timed_out, offline: false, duration_ms: start.elapsed().as_millis() as u64 });
        }
        let _ = writer.join();
        let stdout = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
        let stderr = String::from_utf8_lossy(&err_reader.join().unwrap_or_default()).into_owned();
        Ok(RunOutput { code, stdout, stderr, timed_out, offline: false, duration_ms: start.elapsed().as_millis() as u64 })
    }
}

impl ModelProvider for ClaudeCodeProvider {
    fn name(&self) -> &'static str {
        "claude_code"
    }

    fn preflight(&self) -> Result<RuntimeInfo, ModelError> {
        if !self.exe.is_file() {
            return Err(ModelError::new(Outcome::NotInstalled, "Claude Code non è installato su questo computer.", self.exe.display().to_string()));
        }
        let dir = self.fresh_dir()?;
        let cwd = dir.join("cwd");
        let result = (|| {
            let v = self.run(&["-v".into()], b"", &cwd, Duration::from_secs(30))?;
            let version = Version::parse(&v.stdout).ok_or_else(|| {
                ModelError::new(Outcome::ProcessError, "Plutonio non riesce a leggere la versione di Claude Code.", v.stdout.chars().take(80).collect::<String>())
            })?;
            if version < MIN_VERSION {
                return Err(ModelError::new(Outcome::TooOld, "La versione di Claude Code è troppo vecchia. Aggiornala e riprova.", format!("{version} < {MIN_VERSION}")));
            }
            let a = self.run(&["auth".into(), "status".into()], b"", &cwd, Duration::from_secs(30))?;
            let j: serde_json::Value = serde_json::from_str(a.stdout.trim()).unwrap_or_default();
            let method = j["authMethod"].as_str().map(str::to_string);
            match method.as_deref() {
                Some("claude.ai") if a.code == Some(0) => {}
                Some("api_key") | Some("api_key_helper") => {
                    return Err(ModelError::new(Outcome::ApiKeyAuth, "Claude Code è collegato con una chiave a consumo, non con l'abbonamento. Plutonio non la usa: accedi con il tuo account Claude.", method.clone().unwrap_or_default()));
                }
                Some("none") | None => {
                    return Err(ModelError::new(Outcome::NotLoggedIn, "Claude Code non ha un accesso attivo. Apri Claude Code e accedi con il tuo account, poi riprova.", format!("exit={:?}", a.code)));
                }
                Some(other) => {
                    return Err(ModelError::new(Outcome::ApiKeyAuth, "Claude Code usa un tipo di accesso diverso dall'abbonamento Claude. Plutonio lo usa solo con l'abbonamento.", other.to_string()));
                }
            }
            Ok(RuntimeInfo { provider: "claude_code", version: Some(version.to_string()), auth_method: method })
        })();
        let _ = std::fs::remove_dir_all(&dir);
        result
    }

    fn call(&self, req: &ModelRequest) -> Result<ModelReply, ModelError> {
        let dir = self.fresh_dir()?;
        let result = (|| {
            let sys = dir.join("system.txt");
            std::fs::write(&sys, req.system.as_bytes()).map_err(|e| {
                ModelError::new(Outcome::ProcessError, "Plutonio non riesce a preparare le istruzioni per Claude.", e.to_string())
            })?;
            let schema = serde_json::to_string(&model_schema(&req.schema)).unwrap_or_default();
            let args = Self::call_args(&schema, &sys, &req.model);
            let out = self.run(&args, req.prompt.as_bytes(), &dir.join("cwd"), req.timeout)?;
            if out.offline {
                return Err(ModelError::new(Outcome::Offline, OFFLINE_MESSAGE, format!("{} ms", out.duration_ms)));
            }
            if out.timed_out {
                return Err(ModelError::new(Outcome::Timeout, "Claude ci sta mettendo troppo a rispondere. Riprova tra poco.", format!("{} ms", out.duration_ms)));
            }
            match parse_result(&out.stdout, out.duration_ms) {
                Err(e) if e.outcome == Outcome::ProcessError && out.code != Some(0) => Err(ModelError { detail: format!("{} (exit {:?})", e.detail, out.code), ..e }),
                other => other,
            }
        })();
        let _ = std::fs::remove_dir_all(&dir);
        result
    }
}

/// Schema da passare a `--json-schema`. Provato sul PC il 7 dicembre 2026 (Claude Code 2.1.332):
/// - con `"$schema": "https://json-schema.org/draft/2020-12/schema"` il comando rifiuta lo schema
///   («no schema with key or ref»);
/// - l'API rifiuta `oneOf`, `allOf` e `anyOf` al primo livello («input_schema does not support
///   oneOf, allOf, or anyOf at the top level»).
///
/// Si tolgono quindi queste chiavi (e `if`/`then`/`else`, che hanno senso solo con esse). Le regole
/// tolte restano nello schema completo, con cui Plutonio controlla sempre la risposta.
pub fn model_schema(schema: &serde_json::Value) -> serde_json::Value {
    let mut s = schema.clone();
    if let Some(o) = s.as_object_mut() {
        for k in ["$schema", "$id", "allOf", "anyOf", "oneOf", "if", "then", "else"] {
            o.remove(k);
        }
    }
    s
}

/// Sottocomandi `claude plugin` che Plutonio può avviare: elenco chiuso (blueprint §6).
/// Si usano solo con un profilo separato (`CLAUDE_CONFIG_DIR`), mai con quello vero dell'utente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginCommand {
    /// `claude plugin validate --strict <cartella>`
    Validate(PathBuf),
    /// `claude plugin validate <cartella>` senza `--strict`: per i plugin previsti copiati com'è (D-40),
    /// dove gli avvisi dell'autore non sono errori; gli errori veri fanno fallire lo stesso.
    ValidateLenient(PathBuf),
    /// `claude plugin marketplace add <cartella>`
    MarketplaceAdd(PathBuf),
    /// `claude plugin install <plugin>@<marketplace> --scope user`
    Install { plugin: String, marketplace: String },
    /// `claude plugin list --json`
    List,
    // ---- Fase 5 (blueprint §2): operazioni sul profilo indicato da `CliTarget`, sempre con `--json`. ----
    /// `claude plugin marketplace add <cartella> --scope user --json`
    MarketplaceAddUser(PathBuf),
    /// `claude plugin marketplace remove <nome> --scope user --json`
    MarketplaceRemove(String),
    /// `claude plugin marketplace list --json`
    MarketplaceList,
    /// `claude plugin install <plugin>@<marketplace> --scope <ambito> --json`
    InstallScoped { plugin: String, marketplace: String, scope: Scope },
    /// `claude plugin uninstall <plugin>@<marketplace> --scope <ambito> --json`
    Uninstall { plugin: String, marketplace: String, scope: Scope },
    /// `claude plugin enable <plugin>@<marketplace> --scope <ambito> --json`
    Enable { plugin: String, marketplace: String, scope: Scope },
    /// `claude plugin disable <plugin>@<marketplace> --scope <ambito> --json`
    Disable { plugin: String, marketplace: String, scope: Scope },
    /// `claude plugin update <plugin>@<marketplace> --scope <ambito> --json`
    Update { plugin: String, marketplace: String, scope: Scope },
    /// `claude plugin details <plugin>@<marketplace>` (non ha `--json`)
    Details { plugin: String, marketplace: String },
    // ---- Fase 9 (D-36, tappa 9.6): connettori remoti, sempre in ambito utente. ----
    /// `claude mcp add --transport http --scope user <nome> <indirizzo>` (solo https, nessuna intestazione).
    McpAddHttp { name: String, url: String },
    /// `claude mcp remove --scope user <nome>`
    McpRemove { name: String },
    /// `claude mcp get <nome>` (stato del collegamento, in testo)
    McpGet { name: String },
    /// `claude mcp add --scope user <nome> -- <programma> <argomenti…>` (connettore locale stdio, tappa 9.9:
    /// solo il connettore `plutonio-brain` di Plutonio stesso). Programma con percorso assoluto, argomenti senza
    /// caratteri di controllo; nessuna variabile d'ambiente, nessuna intestazione.
    McpAddStdio { name: String, command: PathBuf, args: Vec<OsString> },
    /// `claude mcp list` (tutti i connettori che Claude Code vede, in testo; tappa 9.10).
    McpList,
    /// `claude mcp add-json --scope user <nome> <json>`: rimette un connettore tolto, con la sua configurazione di prima (tappa 9.10).
    McpAddJson { name: String, json: String },
    // ---- 1.6.1 (D-63): connettore di un modulo solo in un progetto, dalla sua cartella (`CliTarget.cwd`). ----
    /// `claude mcp add --scope local <nome> -- <programma> <argomenti…>`: programma solo `npx` o `cmd` (per `npx`
    /// su Windows), argomenti senza caratteri di controllo; nessuna variabile d'ambiente, nessuna intestazione.
    McpAddLocal { name: String, command: Vec<String> },
    /// `claude mcp remove --scope local <nome>`
    McpRemoveLocal { name: String },
    // ---- 1.6.4 (D-66): connettore remoto di un modulo solo in un progetto, dalla sua cartella. ----
    /// `claude mcp add --transport http --scope local <nome> <indirizzo>` (solo https, nessuna intestazione).
    McpAddHttpLocal { name: String, url: String },
}

/// Indirizzo di un connettore remoto: solo https, senza credenziali, spazi o caratteri di controllo.
pub fn is_safe_mcp_url(url: &str) -> bool {
    url.starts_with("https://") && url.len() <= 300 && !url.contains('@') && url.bytes().all(|b| b.is_ascii_graphic())
}

/// Ambiti ammessi in Fase 5: `project` e `managed` sono esclusi (blueprint §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    User,
    Local,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Local => "local",
        }
    }
}

/// Dove gira un sottocomando: profilo di Claude Code e cartella di lavoro.
/// `config_dir: None` = profilo vero dell'utente (non si imposta `CLAUDE_CONFIG_DIR`);
/// `cwd: None` = cartella vuota creata da Plutonio; per l'ambito `local` è la cartella del progetto.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CliTarget {
    pub config_dir: Option<PathBuf>,
    pub cwd: Option<PathBuf>,
}

/// Nomi accettati per plugin e marketplace: minuscole, cifre e trattini.
fn is_kebab(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !s.starts_with('-')
}

/// Nomi di connettori che si possono leggere o togliere: anche quelli messi a mano (lettere, cifre, `-`, `_`, `.`),
/// mai con spazi o un trattino iniziale (non deve sembrare un'opzione).
fn is_mcp_name(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn check_names(plugin: &str, marketplace: &str) -> Result<(), ModelError> {
    if is_kebab(plugin) && is_kebab(marketplace) {
        Ok(())
    } else {
        Err(ModelError::new(Outcome::ProcessError, "Nome del plugin non ammesso.", format!("{plugin}@{marketplace}")))
    }
}

/// 1.8.7 (D-69): per **togliere** valgono anche i nomi messi da altri programmi (maiuscole, `_`, `.`), come per i
/// connettori; per installare o accendere restano solo i nomi in minuscolo con trattini.
fn check_names_for_removal(plugin: &str, marketplace: &str) -> Result<(), ModelError> {
    if is_mcp_name(plugin) && is_mcp_name(marketplace) {
        Ok(())
    } else {
        Err(ModelError::new(Outcome::ProcessError, "Nome del plugin non ammesso.", format!("{plugin}@{marketplace}")))
    }
}

fn scoped(a: &mut Vec<OsString>, verb: &str, plugin: &str, marketplace: &str, scope: Scope) -> Result<(), ModelError> {
    if verb == "uninstall" {
        check_names_for_removal(plugin, marketplace)?;
    } else {
        check_names(plugin, marketplace)?;
    }
    a.extend([verb.into(), format!("{plugin}@{marketplace}").into(), "--scope".into(), scope.as_str().into(), "--json".into()]);
    Ok(())
}

impl PluginCommand {
    pub fn args(&self) -> Result<Vec<OsString>, ModelError> {
        let bad_mcp = |n: &str| ModelError::new(Outcome::ProcessError, "Nome o indirizzo del connettore non ammesso.", n.to_string());
        match self {
            PluginCommand::McpAddHttp { name, url } => {
                if !is_kebab(name) || !is_safe_mcp_url(url) {
                    return Err(bad_mcp(name));
                }
                return Ok(["mcp", "add", "--transport", "http", "--scope", "user", name, url].iter().map(OsString::from).collect());
            }
            PluginCommand::McpRemove { name } => {
                if !is_mcp_name(name) {
                    return Err(bad_mcp(name));
                }
                return Ok(["mcp", "remove", "--scope", "user", name].iter().map(OsString::from).collect());
            }
            PluginCommand::McpGet { name } => {
                if !is_mcp_name(name) {
                    return Err(bad_mcp(name));
                }
                return Ok(["mcp", "get", name].iter().map(OsString::from).collect());
            }
            PluginCommand::McpList => return Ok(["mcp", "list"].iter().map(OsString::from).collect()),
            PluginCommand::McpAddJson { name, json } => {
                let ok = serde_json::from_str::<serde_json::Value>(json).map(|v| v.is_object()).unwrap_or(false);
                if !is_mcp_name(name) || !ok || json.len() > 16_000 {
                    return Err(bad_mcp(name));
                }
                return Ok(vec!["mcp".into(), "add-json".into(), "--scope".into(), "user".into(), name.into(), json.into()]);
            }
            PluginCommand::McpAddLocal { name, command } => {
                let clean = |t: &str| !t.is_empty() && t.len() <= 256 && !t.chars().any(char::is_control);
                let prog_ok = command.first().is_some_and(|p| p == "npx" || p == "cmd");
                if !is_kebab(name) || !prog_ok || command.len() > 10 || !command.iter().all(|a| clean(a)) {
                    return Err(bad_mcp(name));
                }
                let mut a: Vec<OsString> = ["mcp", "add", "--scope", "local", name.as_str(), "--"].iter().map(OsString::from).collect();
                a.extend(command.iter().map(OsString::from));
                return Ok(a);
            }
            PluginCommand::McpAddHttpLocal { name, url } => {
                if !is_kebab(name) || !is_safe_mcp_url(url) {
                    return Err(bad_mcp(name));
                }
                return Ok(["mcp", "add", "--transport", "http", "--scope", "local", name, url].iter().map(OsString::from).collect());
            }
            PluginCommand::McpRemoveLocal { name } => {
                if !is_mcp_name(name) {
                    return Err(bad_mcp(name));
                }
                return Ok(["mcp", "remove", "--scope", "local", name].iter().map(OsString::from).collect());
            }
            PluginCommand::McpAddStdio { name, command, args } => {
                let clean = |s: &std::ffi::OsStr| {
                    let t = s.to_string_lossy();
                    !t.is_empty() && t.len() <= 1024 && !t.chars().any(char::is_control) && !t.contains('\u{fffd}')
                };
                if !is_kebab(name) || !command.is_absolute() || !clean(command.as_os_str()) || args.len() > 8 || !args.iter().all(|a| clean(a)) {
                    return Err(bad_mcp(name));
                }
                let mut a: Vec<OsString> = ["mcp", "add", "--scope", "user", name.as_str(), "--"].iter().map(OsString::from).collect();
                a.push(command.as_os_str().to_owned());
                a.extend(args.iter().cloned());
                return Ok(a);
            }
            _ => {}
        }
        let mut a: Vec<OsString> = vec!["plugin".into()];
        match self {
            PluginCommand::McpAddHttp { .. } | PluginCommand::McpRemove { .. } | PluginCommand::McpGet { .. } | PluginCommand::McpAddStdio { .. } | PluginCommand::McpList | PluginCommand::McpAddJson { .. } | PluginCommand::McpAddLocal { .. } | PluginCommand::McpRemoveLocal { .. } | PluginCommand::McpAddHttpLocal { .. } => unreachable!(),
            PluginCommand::Validate(dir) => {
                a.extend(["validate".into(), "--strict".into(), dir.as_os_str().to_owned()]);
            }
            PluginCommand::ValidateLenient(dir) => {
                a.extend(["validate".into(), dir.as_os_str().to_owned()]);
            }
            PluginCommand::MarketplaceAdd(dir) => {
                a.extend(["marketplace".into(), "add".into(), dir.as_os_str().to_owned()]);
            }
            PluginCommand::Install { plugin, marketplace } => {
                if !is_kebab(plugin) || !is_kebab(marketplace) {
                    return Err(ModelError::new(Outcome::ProcessError, "Nome del plugin non ammesso.", format!("{plugin}@{marketplace}")));
                }
                a.extend(["install".into(), format!("{plugin}@{marketplace}").into(), "--scope".into(), "user".into()]);
            }
            PluginCommand::List => {
                a.extend(["list".into(), "--json".into()]);
            }
            PluginCommand::MarketplaceAddUser(dir) => {
                a.extend(["marketplace".into(), "add".into(), dir.as_os_str().to_owned(), "--scope".into(), "user".into(), "--json".into()]);
            }
            PluginCommand::MarketplaceRemove(name) => {
                check_names_for_removal(name, name)?;
                a.extend(["marketplace".into(), "remove".into(), name.into(), "--scope".into(), "user".into(), "--json".into()]);
            }
            PluginCommand::MarketplaceList => {
                a.extend(["marketplace".into(), "list".into(), "--json".into()]);
            }
            PluginCommand::InstallScoped { plugin, marketplace, scope } => scoped(&mut a, "install", plugin, marketplace, *scope)?,
            PluginCommand::Uninstall { plugin, marketplace, scope } => scoped(&mut a, "uninstall", plugin, marketplace, *scope)?,
            PluginCommand::Enable { plugin, marketplace, scope } => scoped(&mut a, "enable", plugin, marketplace, *scope)?,
            PluginCommand::Disable { plugin, marketplace, scope } => scoped(&mut a, "disable", plugin, marketplace, *scope)?,
            PluginCommand::Update { plugin, marketplace, scope } => scoped(&mut a, "update", plugin, marketplace, *scope)?,
            PluginCommand::Details { plugin, marketplace } => {
                check_names(plugin, marketplace)?;
                a.extend(["details".into(), format!("{plugin}@{marketplace}").into()]);
            }
        }
        Ok(a)
    }
}

/// Uscita di un sottocomando `claude plugin`.
#[derive(Debug, Clone, PartialEq)]
pub struct CliOutput {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub duration_ms: u64,
}

/// Chi può avviare i sottocomandi `claude plugin`: Claude Code vero o, nelle prove, uno finto.
pub trait PluginCli {
    fn version(&self) -> Option<String>;
    fn plugin(&self, cmd: &PluginCommand, config_dir: &Path, timeout: Duration) -> Result<CliOutput, ModelError>;
    /// Come [`PluginCli::plugin`], ma con profilo e cartella di lavoro scelti (Fase 5).
    /// L'implementazione predefinita accetta solo un profilo separato senza cartella di lavoro.
    fn plugin_at(&self, cmd: &PluginCommand, target: &CliTarget, timeout: Duration) -> Result<CliOutput, ModelError> {
        match (&target.config_dir, &target.cwd) {
            (Some(dir), None) => self.plugin(cmd, dir, timeout),
            _ => Err(ModelError::new(Outcome::ProcessError, "Operazione non disponibile.", "plugin_at")),
        }
    }
}

impl PluginCli for ClaudeCodeProvider {
    fn version(&self) -> Option<String> {
        if !self.exe.is_file() {
            return None;
        }
        let dir = self.fresh_dir().ok()?;
        let out = self.run(&["-v".into()], b"", &dir.join("cwd"), Duration::from_secs(30)).ok();
        let _ = std::fs::remove_dir_all(&dir);
        Version::parse(&out?.stdout).map(|v| v.to_string())
    }

    fn plugin(&self, cmd: &PluginCommand, config_dir: &Path, timeout: Duration) -> Result<CliOutput, ModelError> {
        if !self.exe.is_file() {
            return Err(ModelError::new(Outcome::NotInstalled, "Claude Code non è installato su questo computer.", self.exe.display().to_string()));
        }
        self.plugin_at(cmd, &CliTarget { config_dir: Some(config_dir.to_path_buf()), cwd: None }, timeout)
    }

    fn plugin_at(&self, cmd: &PluginCommand, target: &CliTarget, timeout: Duration) -> Result<CliOutput, ModelError> {
        if !self.exe.is_file() {
            return Err(ModelError::new(Outcome::NotInstalled, "Claude Code non è installato su questo computer.", self.exe.display().to_string()));
        }
        let args = cmd.args()?;
        let dir = self.fresh_dir()?;
        let cwd = match &target.cwd {
            Some(project) if project.is_dir() => project.clone(),
            Some(project) => {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(ModelError::new(Outcome::ProcessError, "La cartella del progetto non esiste.", project.display().to_string()));
            }
            None => dir.join("cwd"),
        };
        let out = self.run_env(&args, b"", &cwd, timeout, target.config_dir.as_deref());
        let _ = std::fs::remove_dir_all(&dir);
        let out = out?;
        Ok(CliOutput { code: out.code, stdout: out.stdout, stderr: out.stderr, timed_out: out.timed_out, duration_ms: out.duration_ms })
    }
}

/// Argomenti di una sessione di un passo (blueprint Fase 6 §2), nell'ordine provato sul PC alla P6-00
/// (Claude Code 2.1.332). Nessun testo dell'utente: la richiesta va nello standard input.
/// Errore se uno strumento non è fra quelli ammessi o una regola di esclusione non ha la forma attesa.
pub fn step_args(spec: &StepSpec) -> Result<Vec<OsString>, ModelError> {
    let bad = |d: String| ModelError::new(Outcome::ProcessError, "Plutonio ha preparato un passo non ammesso.", d);
    if spec.tools.is_empty() || spec.tools.iter().any(|t| !STEP_TOOLS.contains(&t.as_str())) || !spec.tools.iter().any(|t| t == "Read") {
        return Err(bad(format!("tools={:?}", spec.tools)));
    }
    let rule_ok = |r: &str| {
        let inner = r.strip_prefix("Skill(").or_else(|| r.strip_prefix("Agent(")).and_then(|x| x.strip_suffix(')'));
        inner.is_some_and(|n| !n.is_empty() && n.len() <= 130 && n.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':' | b'.')))
    };
    if let Some(r) = spec.disallowed.iter().find(|r| !rule_ok(r)) {
        return Err(bad(format!("disallowed={r}")));
    }
    if !(spec.max_turns >= 1 && spec.max_turns <= 100 && spec.max_budget_usd > 0.0 && spec.max_budget_usd <= 20.0) {
        return Err(bad("limits".into()));
    }
    if !spec.model.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_')) || spec.model.is_empty() {
        return Err(bad("model".into()));
    }
    let mut a: Vec<OsString> = ["-p", "--restricted"].iter().map(OsString::from).collect();
    for d in &spec.plugin_dirs {
        a.push("--plugin-dir".into());
        a.push(d.as_os_str().to_owned());
    }
    for x in [
        "--setting-sources", "", "--strict-mcp-config", "--permission-mode", "dontAsk",
        "--max-turns", &spec.max_turns.to_string(), "--max-budget-usd", &format!("{:.2}", spec.max_budget_usd),
        "--no-session-persistence", "--output-format", "stream-json", "--verbose", "--model", &spec.model,
        "--tools", &spec.tools.join(","),
    ] {
        a.push(x.into());
    }
    // Con `dontAsk` le modifiche vanno consentite esplicitamente (P6-00, sessione «scrittura»).
    let writes: Vec<&String> = spec.tools.iter().filter(|t| *t == "Edit" || *t == "Write").collect();
    if !writes.is_empty() {
        a.push("--allowedTools".into());
        a.extend(writes.iter().map(|t| OsString::from(t.as_str())));
    }
    // Per ultimo, perché accetta più valori: niente MCP, più le esclusioni di skill e agent interni.
    a.push("--disallowedTools".into());
    a.push("mcp__*".into());
    a.extend(spec.disallowed.iter().map(OsString::from));
    Ok(a)
}

impl StepRunner for ClaudeCodeProvider {
    fn run_step(&self, spec: &StepSpec, on_line: &mut dyn FnMut(&str) -> Control) -> Result<StepRun, ModelError> {
        if !self.exe.is_file() {
            return Err(ModelError::new(Outcome::NotInstalled, "Claude Code non è installato su questo computer.", self.exe.display().to_string()));
        }
        if !spec.cwd.is_dir() {
            return Err(ModelError::new(Outcome::ProcessError, "La copia di lavoro non esiste.", spec.cwd.display().to_string()));
        }
        let args = step_args(spec)?;
        let mut cmd = Command::new(&self.exe);
        cmd.args(&args).current_dir(&spec.cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        for k in REMOVED_ENV {
            cmd.env_remove(k);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let start = Instant::now();
        let mut child = cmd.spawn().map_err(|e| ModelError::new(Outcome::NotInstalled, "Plutonio non riesce ad avviare Claude Code.", e.to_string()))?;
        let mut input = child.stdin.take().expect("stdin piped");
        let data = spec.prompt.clone().into_bytes();
        std::thread::spawn(move || {
            let _ = input.write_all(&data);
        });
        // Le righe arrivano da un filo separato, così il tempo massimo e «Ferma» valgono anche se Claude tace.
        let out = child.stdout.take().expect("stdout piped");
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut r = std::io::BufReader::new(out);
            loop {
                let mut buf = Vec::new();
                match r.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(buf).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let mut bytes: u64 = 0;
        let mut offline: u32 = 0;
        let mut end = StepEnd::Exited;
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                end = StepEnd::Cancelled;
                break;
            }
            let left = spec.timeout.checked_sub(start.elapsed());
            let Some(left) = left else {
                end = StepEnd::TimedOut;
                break;
            };
            match rx.recv_timeout(left.min(Duration::from_millis(100))) {
                Ok(line) => {
                    bytes += line.len() as u64;
                    if bytes > spec.max_output_bytes {
                        end = StepEnd::OutputTooLarge;
                        break;
                    }
                    let text = String::from_utf8_lossy(&line);
                    if !text.trim().is_empty() && on_line(text.trim_end()) == Control::Stop {
                        end = StepEnd::Stopped;
                        break;
                    }
                    if is_offline_retry(&text) {
                        offline += 1;
                        if offline >= OFFLINE_RETRIES {
                            end = StepEnd::Offline;
                            break;
                        }
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        if end != StepEnd::Exited {
            let _ = child.kill();
        }
        let code = child.wait().ok().and_then(|s| s.code());
        Ok(StepRun { end, code, duration_ms: start.elapsed().as_millis() as u64, output_bytes: bytes })
    }
}
