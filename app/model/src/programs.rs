//! Programmi d'installazione dei canali ufficiali (blueprint Fase 9 §5-bis, D-36, D-40; tappa 9.7).
//!
//! Oltre a `claude`, Plutonio può avviare solo tre programmi, e solo con gli argomenti costruiti qui:
//! `winget` (Microsoft), `npm` (Node.js) e `uv` (Astral, `uv tool` = ambiente Python separato per ogni
//! programma). Versioni sempre fissate. Nomi di pacchetto e versioni passano da controlli stretti:
//! niente spazi, virgolette, caratteri di shell o opzioni travestite. Nessuna shell.
//!
//! Fonti verificate il 2026-12-08: winget install (https://learn.microsoft.com/en-us/windows/package-manager/winget/install),
//! npm install/uninstall/ls (https://docs.npmjs.com/cli/commands), uv tool (https://docs.astral.sh/uv/concepts/tools/).
use crate::{CliOutput, ModelError, Outcome};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Canale d'installazione di un programma esterno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Winget,
    Npm,
    Uv,
}

impl Channel {
    pub fn parse(s: &str) -> Option<Channel> {
        match s {
            "winget" => Some(Channel::Winget),
            "npm_global" => Some(Channel::Npm),
            "uv_tool" => Some(Channel::Uv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Winget => "winget",
            Channel::Npm => "npm_global",
            Channel::Uv => "uv_tool",
        }
    }

    /// Nome del programma da avviare.
    pub fn tool(self) -> &'static str {
        match self {
            Channel::Winget => "winget",
            Channel::Npm => "npm",
            Channel::Uv => "uv",
        }
    }
}

/// Che cosa fare con un pacchetto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramCommand {
    Install { channel: Channel, package: String, version: String },
    Uninstall { channel: Channel, package: String },
    /// Controlla se c'è già (qualunque versione).
    Find { channel: Channel, package: String },
}

fn ok_chars(s: &str, extra: &[u8]) -> bool {
    !s.is_empty() && s.len() <= 100 && s.as_bytes()[0].is_ascii_alphanumeric() && s.bytes().all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
}

/// Identificativo di WinGet (`Editore.Nome`), pacchetto npm (anche `@ambito/nome`) o Python.
pub fn is_safe_package(channel: Channel, p: &str) -> bool {
    match channel {
        Channel::Winget => ok_chars(p, b".-_") && p.contains('.'),
        Channel::Npm => match p.strip_prefix('@') {
            Some(rest) => match rest.split_once('/') {
                Some((scope, name)) => ok_chars(scope, b".-_") && ok_chars(name, b".-_"),
                None => false,
            },
            None => ok_chars(p, b".-_") && p.bytes().all(|b| !b.is_ascii_uppercase()),
        },
        Channel::Uv => ok_chars(p, b".-_"),
    }
}

/// Versione fissata: niente intervalli, niente «latest».
pub fn is_pinned_version(v: &str) -> bool {
    ok_chars(v, b".-+_") && v.as_bytes()[0].is_ascii_digit() && v != "latest"
}

impl ProgramCommand {
    pub fn channel(&self) -> Channel {
        match self {
            ProgramCommand::Install { channel, .. } | ProgramCommand::Uninstall { channel, .. } | ProgramCommand::Find { channel, .. } => *channel,
        }
    }

    pub fn args(&self) -> Result<Vec<OsString>, ModelError> {
        let bad = |what: &str| ModelError::new(Outcome::ProcessError, "Nome o versione del programma non ammessi.", what.to_string());
        let (channel, package) = match self {
            ProgramCommand::Install { channel, package, .. } | ProgramCommand::Uninstall { channel, package } | ProgramCommand::Find { channel, package } => (*channel, package.as_str()),
        };
        if !is_safe_package(channel, package) {
            return Err(bad(package));
        }
        let v: Vec<String> = match self {
            ProgramCommand::Install { version, .. } if !is_pinned_version(version) => return Err(bad(version)),
            ProgramCommand::Install { channel: Channel::Winget, package, version } => [
                "install", "--id", package, "--exact", "--version", version, "--source", "winget", "--scope", "user", "--silent",
                "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity",
            ].iter().map(|s| s.to_string()).collect(),
            ProgramCommand::Install { channel: Channel::Npm, package, version } => vec!["install".into(), "--global".into(), "--no-fund".into(), "--no-audit".into(), format!("{package}@{version}")],
            ProgramCommand::Install { channel: Channel::Uv, package, version } => vec!["tool".into(), "install".into(), format!("{package}=={version}")],
            ProgramCommand::Uninstall { channel: Channel::Winget, package } => ["uninstall", "--id", package, "--exact", "--source", "winget", "--silent", "--disable-interactivity", "--accept-source-agreements"].iter().map(|s| s.to_string()).collect(),
            ProgramCommand::Uninstall { channel: Channel::Npm, package } => vec!["uninstall".into(), "--global".into(), package.clone()],
            ProgramCommand::Uninstall { channel: Channel::Uv, package } => vec!["tool".into(), "uninstall".into(), package.clone()],
            ProgramCommand::Find { channel: Channel::Winget, package } => ["list", "--id", package, "--exact", "--source", "winget", "--accept-source-agreements", "--disable-interactivity"].iter().map(|s| s.to_string()).collect(),
            ProgramCommand::Find { channel: Channel::Npm, package } => vec!["ls".into(), "--global".into(), "--json".into(), "--depth=0".into(), package.clone()],
            ProgramCommand::Find { channel: Channel::Uv, .. } => vec!["tool".into(), "list".into()],
        };
        Ok(v.into_iter().map(OsString::from).collect())
    }

    /// Il comando come lo vede la persona nel registro.
    pub fn display(&self) -> String {
        let args = self.args().map(|a| a.iter().map(|s| s.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        format!("{} {args}", self.channel().tool())
    }
}

/// Esito di «c'è già?» letto dall'uscita del comando `Find`.
pub fn parse_find(channel: Channel, package: &str, out: &CliOutput) -> Option<String> {
    match channel {
        Channel::Winget => {
            if out.code != Some(0) {
                return None;
            }
            // Tabella: Nome  Id  Versione  [Disponibile]  Origine. Si cerca la riga con l'Id esatto.
            out.stdout.lines().find_map(|l| {
                let cols: Vec<&str> = l.split_whitespace().collect();
                let i = cols.iter().position(|c| c.eq_ignore_ascii_case(package))?;
                Some(cols.get(i + 1).map(|v| v.to_string()).unwrap_or_else(|| "unknown".into()))
            })
        }
        Channel::Npm => {
            let v: serde_json::Value = serde_json::from_str(&out.stdout).ok()?;
            v["dependencies"][package]["version"].as_str().map(str::to_string)
        }
        Channel::Uv => out.stdout.lines().find_map(|l| {
            let (name, ver) = l.trim().split_once(' ')?;
            (name.eq_ignore_ascii_case(package) || name.replace('_', "-").eq_ignore_ascii_case(&package.replace('_', "-")))
                .then(|| ver.trim().trim_start_matches('v').to_string())
        }),
    }
}

/// Chi avvia i programmi d'installazione: il sistema vero o, nelle prove, uno finto.
pub trait ProgramRunner {
    /// Dov'è il programma del canale; None se manca (per esempio npm senza Node.js).
    fn locate(&self, channel: Channel) -> Option<PathBuf>;
    fn run(&self, cmd: &ProgramCommand, timeout: Duration) -> Result<CliOutput, ModelError>;
}

/// I programmi veri del PC. Cerca nel PATH e nelle cartelle dove WinGet e uv mettono i comandi.
pub struct SystemPrograms {
    pub path: Option<OsString>,
    pub extra_dirs: Vec<PathBuf>,
    pub work_dir: PathBuf,
}

impl SystemPrograms {
    /// Cartelle in più dove guardare su Windows (servono subito dopo un'installazione, prima che il PATH si aggiorni).
    pub fn default_extra_dirs() -> Vec<PathBuf> {
        let mut v = vec![];
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            v.push(Path::new(&local).join("Microsoft").join("WindowsApps"));
            v.push(Path::new(&local).join("Microsoft").join("WinGet").join("Links"));
        }
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            v.push(Path::new(&home).join(".local").join("bin"));
        }
        if let Some(app) = std::env::var_os("APPDATA") {
            v.push(Path::new(&app).join("npm"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            v.push(Path::new(&pf).join("nodejs"));
        }
        v
    }
}

fn names(channel: Channel) -> &'static [&'static str] {
    if cfg!(windows) {
        match channel {
            Channel::Winget => &["winget.exe"],
            // npm su Windows è un file .cmd: gli argomenti sono già controllati (niente caratteri speciali).
            Channel::Npm => &["npm.cmd"],
            Channel::Uv => &["uv.exe"],
        }
    } else {
        match channel {
            Channel::Winget => &["winget"],
            Channel::Npm => &["npm"],
            Channel::Uv => &["uv"],
        }
    }
}

impl ProgramRunner for SystemPrograms {
    fn locate(&self, channel: Channel) -> Option<PathBuf> {
        let mut dirs: Vec<PathBuf> = self.path.as_deref().map(|p| std::env::split_paths(p).collect()).unwrap_or_default();
        dirs.extend(self.extra_dirs.iter().cloned());
        dirs.iter().flat_map(|d| names(channel).iter().map(move |n| d.join(n))).find(|p| p.is_file())
    }

    fn run(&self, cmd: &ProgramCommand, timeout: Duration) -> Result<CliOutput, ModelError> {
        let args = cmd.args()?;
        let exe = self.locate(cmd.channel()).ok_or_else(|| {
            ModelError::new(Outcome::NotInstalled, &format!("Su questo computer manca {}.", cmd.channel().tool()), cmd.channel().tool().to_string())
        })?;
        std::fs::create_dir_all(&self.work_dir).map_err(|e| ModelError::new(Outcome::ProcessError, "Cartella di lavoro non disponibile.", e.to_string()))?;
        run_plain(&exe, &args, &self.work_dir, timeout, self.path.as_deref())
    }
}

fn run_plain(exe: &Path, args: &[OsString], cwd: &Path, timeout: Duration, path: Option<&OsStr>) -> Result<CliOutput, ModelError> {
    let mut c = Command::new(exe);
    c.args(args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(p) = path {
        c.env("PATH", p);
    }
    // npm e uv non devono fermarsi a chiedere nulla.
    c.env("CI", "1").env("NO_COLOR", "1").env("npm_config_yes", "false").env("UV_NO_PROGRESS", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let start = Instant::now();
    let mut child = c.spawn().map_err(|e| ModelError::new(Outcome::NotInstalled, "Plutonio non riesce ad avviare il programma d'installazione.", e.to_string()))?;
    let mut out = child.stdout.take().expect("stdout");
    let mut err = child.stderr.take().expect("stderr");
    let r1 = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = out.read_to_end(&mut b);
        b
    });
    let r2 = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = err.read_to_end(&mut b);
        b
    });
    let code = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s.code(),
            Ok(None) if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(CliOutput { code: None, stdout: String::new(), stderr: String::new(), timed_out: true, duration_ms: start.elapsed().as_millis() as u64 });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(ModelError::new(Outcome::ProcessError, "Il programma d'installazione si è interrotto.", e.to_string())),
        }
    };
    let stdout = String::from_utf8_lossy(&r1.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&r2.join().unwrap_or_default()).into_owned();
    Ok(CliOutput { code, stdout, stderr, timed_out: false, duration_ms: start.elapsed().as_millis() as u64 })
}
