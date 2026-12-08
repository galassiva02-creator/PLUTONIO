//! Rilevamento di Gemini CLI e Codex (blueprint Fase 8 §3). Nessun processo avviato e nessuna credenziale
//! letta: si cerca l'eseguibile nel PATH, si legge la versione dal `package.json` del pacchetto npm accanto
//! (dove `npm` installa i programmi globali) e si guarda se le cartelle delle skill esistono.
//!
//! Cartelle verificate alla fonte il 7 dicembre 2026 (vedi `docs/phase-8-results.md`, tappa 8.0):
//! - Gemini CLI 0.72.1: `~/.gemini/skills`, alias `~/.agents/skills`; progetto `.gemini/skills`, `.agents/skills`;
//! - Codex 0.174.0: `$CODEX_HOME/skills` (predefinito `~/.codex/skills`) e `~/.agents/skills`; progetto `.agents/skills`.
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runtime {
    Gemini,
    Codex,
}

impl Runtime {
    pub fn parse(s: &str) -> Option<Runtime> {
        match s {
            "gemini_cli" => Some(Runtime::Gemini),
            "codex" => Some(Runtime::Codex),
            _ => None,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Runtime::Gemini => "gemini_cli",
            Runtime::Codex => "codex",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Runtime::Gemini => "Gemini CLI",
            Runtime::Codex => "Codex",
        }
    }
    fn exe_name(self) -> &'static str {
        match self {
            Runtime::Gemini => "gemini",
            Runtime::Codex => "codex",
        }
    }
    fn npm_package(self) -> &'static str {
        match self {
            Runtime::Gemini => "@google/gemini-cli",
            Runtime::Codex => "@openai/codex",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// `~/.agents/skills` o `.agents/skills`: cartella comune, letta da Gemini CLI e Codex.
    SharedAgents,
    GeminiOwn,
    CodexOwn,
}

impl Target {
    pub fn parse(s: &str) -> Option<Target> {
        match s {
            "shared_agents" => Some(Target::SharedAgents),
            "gemini_own" => Some(Target::GeminiOwn),
            "codex_own" => Some(Target::CodexOwn),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Target::SharedAgents => "shared_agents",
            Target::GeminiOwn => "gemini_own",
            Target::CodexOwn => "codex_own",
        }
    }
    /// Programmi che leggono questa cartella.
    pub fn readers(self) -> Vec<&'static str> {
        match self {
            Target::SharedAgents => vec!["gemini_cli", "codex"],
            Target::GeminiOwn => vec!["gemini_cli"],
            Target::CodexOwn => vec!["codex"],
        }
    }
    /// La cartella è adatta a quel programma?
    pub fn fits(self, rt: Runtime) -> bool {
        matches!((self, rt), (Target::SharedAgents, _) | (Target::GeminiOwn, Runtime::Gemini) | (Target::CodexOwn, Runtime::Codex))
    }
}

/// Dove guardare. Nelle prove tutto punta a cartelle temporanee.
#[derive(Debug, Clone)]
pub struct Env {
    pub home: PathBuf,
    pub path_var: Option<OsString>,
    pub codex_home: Option<PathBuf>,
}

impl Env {
    pub fn from_system() -> Option<Env> {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
        Some(Env {
            home: PathBuf::from(home),
            path_var: std::env::var_os("PATH"),
            codex_home: std::env::var_os("CODEX_HOME").map(PathBuf::from).filter(|p| p.is_dir()),
        })
    }

    /// Cartella delle skill per programma, cartella e ambito. `project` è la radice del progetto.
    pub fn skills_dir(&self, rt: Runtime, target: Target, project: Option<&Path>) -> Option<PathBuf> {
        if !target.fits(rt) {
            return None;
        }
        match (target, project) {
            (Target::SharedAgents, None) => Some(self.home.join(".agents").join("skills")),
            (Target::SharedAgents, Some(p)) => Some(p.join(".agents").join("skills")),
            (Target::GeminiOwn, None) => Some(self.home.join(".gemini").join("skills")),
            (Target::GeminiOwn, Some(p)) => Some(p.join(".gemini").join("skills")),
            (Target::CodexOwn, None) => Some(self.codex_home.clone().unwrap_or_else(|| self.home.join(".codex")).join("skills")),
            // Codex legge le skill di progetto solo in `.agents/skills`.
            (Target::CodexOwn, Some(_)) => None,
        }
    }
}

/// Cerca l'eseguibile nel PATH. Su Windows `npm` crea `gemini.cmd`: lo si cerca ma non lo si avvia.
pub fn find_exe(rt: Runtime, path_var: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd"].iter().map(|e| format!("{}.{e}", rt.exe_name())).collect()
    } else {
        vec![rt.exe_name().to_string()]
    };
    std::env::split_paths(path_var?).find_map(|dir| names.iter().map(|n| dir.join(n)).find(|p| p.is_file()))
}

/// Versione dal `package.json` del pacchetto npm: accanto all'eseguibile su Windows
/// (`%APPDATA%\npm\node_modules\…`), in `../lib/node_modules/…` su Linux e macOS.
pub fn npm_version(rt: Runtime, exe: &Path) -> Option<String> {
    let dir = exe.parent()?;
    let pkg: PathBuf = rt.npm_package().split('/').collect();
    let candidates = [dir.join("node_modules").join(&pkg), dir.parent()?.join("lib").join("node_modules").join(&pkg)];
    for c in candidates {
        let Ok(text) = std::fs::read_to_string(c.join("package.json")) else { continue };
        let v: Value = serde_json::from_str(&text).ok()?;
        if v["name"] != rt.npm_package() {
            continue;
        }
        let ver = v["version"].as_str()?.to_string();
        let ok = ver.split('.').take(3).count() == 3 && ver.split('.').take(3).all(|x| !x.is_empty() && x.bytes().take_while(|b| b.is_ascii_digit()).count() > 0);
        return ok.then_some(ver);
    }
    None
}

/// Schema `runtime-info`. `now` in UTC ISO-8601.
pub fn detect(env: &Env, rt: Runtime, now: &str) -> Value {
    let exe = find_exe(rt, env.path_var.as_deref());
    let version = exe.as_deref().and_then(|e| npm_version(rt, e));
    let mut dirs = vec![];
    for target in [Target::GeminiOwn, Target::CodexOwn, Target::SharedAgents] {
        if let Some(p) = env.skills_dir(rt, target, None) {
            dirs.push(json!({"target": target.as_str(), "scope": "user", "path": p.display().to_string(), "exists": p.is_dir()}));
        }
    }
    let found = exe.is_some();
    let install = if found { "supported" } else { "unsupported" };
    json!({
        "schema_version": "0.1",
        "runtime": rt.id(),
        "found": found,
        "version": if found { json!(version) } else { Value::Null },
        "skill_dirs": dirs,
        "capabilities": {
            "install_skill": install,
            "remove_skill": install,
            "disable_skill": install,
            // Plutonio non avvia gli altri programmi: che la skill sia vista lo prova la P8-14.
            "list_skills": if found { "not_verified" } else { "unsupported" },
            "install_plugin": "unsupported",
            "export_plugin": "export_only",
            "run_agent": "unsupported",
        },
        "detected_at": now,
    })
}

/// Rileva entrambi i programmi e aggiorna la tabella `runtime`.
pub fn detect_all(store: &plutonio_core::store::Store, env: &Env) -> plutonio_core::error::Result<Vec<Value>> {
    let conn = store.conn();
    let now = plutonio_core::audit_log::now_utc(conn)?;
    let mut out = vec![];
    for rt in [Runtime::Gemini, Runtime::Codex] {
        let info = detect(env, rt, &now);
        let exe = find_exe(rt, env.path_var.as_deref()).map(|p| p.display().to_string());
        conn.execute(
            "INSERT INTO runtime (id, found, version, exe_path, dirs_json, capabilities_json, detected_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET found = excluded.found, version = excluded.version, exe_path = excluded.exe_path,
               dirs_json = excluded.dirs_json, capabilities_json = excluded.capabilities_json, detected_at = excluded.detected_at",
            rusqlite::params![rt.id(), info["found"].as_bool().unwrap_or(false) as i64, info["version"].as_str(), exe, info["skill_dirs"].to_string(), info["capabilities"].to_string(), now],
        )
        .map_err(plutonio_core::error::AppError::storage)?;
        out.push(info);
    }
    Ok(out)
}

/// Cartelle delle skill degli altri programmi che esistono sul PC, da importare in sola lettura nel catalogo
/// (blueprint Fase 8 §3, «Importazione dai programmi»). Per ogni cartella: chi la legge e quante skill contiene.
pub fn skill_sources(env: &Env) -> Vec<Value> {
    let mut seen: Vec<PathBuf> = vec![];
    let mut out = vec![];
    for (rt, target) in [(Runtime::Gemini, Target::GeminiOwn), (Runtime::Codex, Target::CodexOwn), (Runtime::Gemini, Target::SharedAgents)] {
        let Some(dir) = env.skills_dir(rt, target, None) else { continue };
        if !dir.is_dir() || seen.contains(&dir) {
            continue;
        }
        let skills = std::fs::read_dir(&dir)
            .map(|rd| rd.flatten().filter(|e| e.path().join("SKILL.md").is_file()).count())
            .unwrap_or(0);
        out.push(json!({"target": target.as_str(), "readers": target.readers(), "path": dir.display().to_string(), "skills": skills}));
        seen.push(dir);
    }
    out
}
