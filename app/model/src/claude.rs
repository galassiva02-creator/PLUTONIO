//! Avvio di Claude Code (ADR-011). Unico punto di PLUTONIO che crea un processo.
use crate::{parse_result, ModelError, ModelProvider, ModelReply, ModelRequest, Outcome, RuntimeInfo};
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Versione più vecchia di Claude Code con cui gli argomenti di ADR-011 sono stati provati.
/// Non è la minima teorica: è la minima verificata (invariante 7).
pub const MIN_VERSION: Version = Version(2, 1, 332);

/// Variabili che farebbero usare una chiave a consumo al posto dell'abbonamento (D-08).
const REMOVED_ENV: [&str; 2] = ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"];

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
}

/// Risultato grezzo di un processo.
struct RunOutput {
    code: Option<i32>,
    stdout: String,
    timed_out: bool,
    duration_ms: u64,
}

impl ClaudeCodeProvider {
    pub fn new(exe: PathBuf, work_root: PathBuf) -> Self {
        ClaudeCodeProvider { exe, work_root, counter: AtomicU64::new(0) }
    }

    /// Argomenti fissi di ADR-011, nell'ordine in cui vengono passati. Nessun testo dell'utente
    /// finisce sulla riga di comando: la richiesta arriva dallo standard input.
    pub fn call_args(schema: &str, system_prompt_file: &Path, model: &str) -> Vec<OsString> {
        let mut a: Vec<OsString> = [
            "-p", "--output-format", "json", "--json-schema", schema,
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
        let mut cmd = Command::new(&self.exe);
        cmd.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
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
        let mut child = cmd.spawn().map_err(|e| {
            ModelError::new(Outcome::NotInstalled, "Plutonio non riesce ad avviare Claude Code.", e.to_string())
        })?;
        let mut input = child.stdin.take().expect("stdin piped");
        let data = stdin.to_vec();
        let writer = std::thread::spawn(move || {
            let _ = input.write_all(&data);
        });
        let mut out = child.stdout.take().expect("stdout piped");
        let reader = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = out.read_to_end(&mut buf);
            buf
        });
        let mut err = child.stderr.take().expect("stderr piped");
        let err_reader = std::thread::spawn(move || {
            let mut sink = Vec::new();
            let _ = err.read_to_end(&mut sink);
        });
        let mut timed_out = false;
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) if start.elapsed() >= timeout => {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => return Err(ModelError::new(Outcome::ProcessError, "Claude Code si è interrotto in modo imprevisto.", e.to_string())),
            }
        };
        if timed_out {
            // Un processo figlio di Claude Code può tenere aperti i canali: non si aspetta oltre.
            return Ok(RunOutput { code, stdout: String::new(), timed_out, duration_ms: start.elapsed().as_millis() as u64 });
        }
        let _ = writer.join();
        let stdout = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
        let _ = err_reader.join();
        Ok(RunOutput { code, stdout, timed_out, duration_ms: start.elapsed().as_millis() as u64 })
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
