//! Guardiano (blueprint Fase 6 §4): controlla ogni sessione all'avvio, durante e alla fine.
//!
//! Claude Code impedisce (strumenti tolti, `--restricted`, `dontAsk`); il guardiano controlla che
//! l'impedimento abbia funzionato e ferma il passo al primo uso fuori piano. Il formato degli eventi è
//! quello registrato dal vero alla P6-00 (Claude Code 2.1.332): un campo che manca ferma, non lascia passare.
use crate::workdir::{Change, Snapshot};
use plutonio_model::Control;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// Che cosa può fare il passo: lo scrive Plutonio dal piano.
#[derive(Debug, Clone)]
pub struct Allowed {
    /// Cartella di lavoro, come Claude Code la scrive negli eventi.
    pub workdir: String,
    pub tools: BTreeSet<String>,
    /// Plugin di Plutonio caricati per il passo.
    pub plugins: BTreeSet<String>,
    /// Nomi completi (`plugin:nome`) delle skill/comandi e degli agent del passo.
    pub skills: BTreeSet<String>,
    pub agents: BTreeSet<String>,
    pub write: bool,
    pub write_paths: BTreeSet<String>,
}

/// Esito della lettura di una sessione.
#[derive(Debug, Clone, Default)]
pub struct Guard {
    pub allowed: Option<Allowed>,
    /// Eventi da registrare (forma `task-step-event` senza i campi che aggiunge l'esecutore).
    pub events: Vec<Value>,
    pub violation: Option<Value>,
    pub init_seen: bool,
    /// Skill e agent elencati all'avvio che non sono del piano (quelli interni di Claude Code).
    pub builtin_skills: Vec<String>,
    pub builtin_agents: Vec<String>,
    pub session_id: Option<String>,
    pub result: Option<Value>,
}

/// Normalizza un percorso degli eventi e lo rende relativo alla cartella di lavoro.
/// `None` se esce dalla cartella. Le lettere di unità di Windows si confrontano senza maiuscole.
pub fn relative_to(workdir: &str, path: &str) -> Option<String> {
    let norm = |s: &str| s.replace('\\', "/");
    let (w, p) = (norm(workdir), norm(path));
    let is_abs = |s: &str| s.starts_with('/') || (s.len() >= 2 && s.as_bytes()[1] == b':');
    let rest = if is_abs(&p) {
        let w = w.trim_end_matches('/');
        let windows = w.len() >= 2 && w.as_bytes()[1] == b':';
        let (pl, wl) = if windows { (p.to_lowercase(), w.to_lowercase()) } else { (p.clone(), w.to_string()) };
        if pl == wl {
            String::new()
        } else if pl.starts_with(&format!("{wl}/")) {
            p[w.len() + 1..].to_string()
        } else {
            return None;
        }
    } else {
        p
    };
    let mut parts: Vec<&str> = vec![];
    for seg in rest.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(if parts.is_empty() { ".".into() } else { parts.join("/") })
}

/// Nome dello strumento come lo usa il piano (`Task` è il vecchio nome di `Agent`, P6-00).
fn canon(tool: &str) -> String {
    if tool == "Task" { "Agent".into() } else { tool.into() }
}

impl Guard {
    pub fn new(allowed: Allowed) -> Self {
        Guard { allowed: Some(allowed), ..Default::default() }
    }

    fn a(&self) -> &Allowed {
        self.allowed.as_ref().expect("allowed")
    }

    fn stop(&mut self, reason: &str, detail: String) -> Control {
        let v = json!({"kind": "guard_violation", "reason": reason, "detail": detail});
        self.events.push(v.clone());
        if self.violation.is_none() {
            self.violation = Some(v);
        }
        Control::Stop
    }

    /// Una riga di `stream-json`.
    pub fn on_line(&mut self, line: &str) -> Control {
        let Ok(e) = serde_json::from_str::<Value>(line) else {
            return self.stop("unknown_event_shape", "riga non JSON".into());
        };
        match (e["type"].as_str(), e["subtype"].as_str()) {
            (Some("system"), Some("init")) => self.on_init(&e),
            (Some("assistant"), _) => {
                if !self.init_seen {
                    return self.stop("unknown_event_shape", "attività prima dell'evento di avvio".into());
                }
                for c in e["message"]["content"].as_array().into_iter().flatten() {
                    if c["type"] == "tool_use" && self.on_tool(c) == Control::Stop {
                        return Control::Stop;
                    }
                }
                Control::Continue
            }
            (Some("result"), _) => {
                for d in e["permission_denials"].as_array().into_iter().flatten() {
                    let tool = canon(d["tool_name"].as_str().unwrap_or("unknown"));
                    self.events.push(json!({"kind": "permission_denied", "tool": tool}));
                }
                self.result = Some(e);
                Control::Continue
            }
            (Some(_), _) => Control::Continue,
            (None, _) => self.stop("unknown_event_shape", "evento senza tipo".into()),
        }
    }

    fn on_init(&mut self, e: &Value) -> Control {
        if self.init_seen {
            return self.stop("unknown_event_shape", "secondo evento di avvio".into());
        }
        self.init_seen = true;
        self.session_id = e["session_id"].as_str().map(String::from);
        let a = self.a().clone();
        self.events.push(json!({"kind": "session_started", "detail": format!("Claude Code {}", e["claude_code_version"].as_str().unwrap_or("?"))}));
        let (Some(tools), Some(mcp), Some(plugins)) = (e["tools"].as_array(), e["mcp_servers"].as_array(), e["plugins"].as_array()) else {
            return self.stop("missing_field", "tools, mcp_servers o plugins assenti all'avvio".into());
        };
        let got: BTreeSet<String> = tools.iter().filter_map(Value::as_str).map(canon).collect();
        if got != a.tools {
            return self.stop("unexpected_tools_at_start", format!("attesi {:?}, presenti {:?}", a.tools, got));
        }
        if !mcp.is_empty() {
            return self.stop("unexpected_mcp_server", format!("{} server MCP", mcp.len()));
        }
        if e["permissionMode"] != "dontAsk" {
            return self.stop("missing_field", format!("modo dei permessi {}", e["permissionMode"]));
        }
        if e.get("plugin_errors").is_some_and(|x| !x.is_null() && x.as_array().is_none_or(|v| !v.is_empty())) {
            return self.stop("plugin_load_error", e["plugin_errors"].to_string().chars().take(500).collect());
        }
        let mut loaded = BTreeSet::new();
        for p in plugins {
            let src = p["source"].as_str().unwrap_or("");
            if src.ends_with("@builtin") {
                continue;
            }
            match src.strip_suffix("@inline") {
                Some(name) if a.plugins.contains(name) => {
                    loaded.insert(name.to_string());
                }
                _ => return self.stop("unexpected_plugin", src.chars().take(200).collect()),
            }
        }
        if loaded != a.plugins {
            return self.stop("plugin_load_error", format!("plugin non caricati: {:?}", a.plugins.difference(&loaded).collect::<Vec<_>>()));
        }
        let skills: Vec<String> = e["skills"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        let agents: Vec<String> = e["agents"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        // I componenti del piano devono esserci con il nome previsto.
        let missing: Vec<&String> = a.skills.iter().filter(|s| !skills.contains(s)).chain(a.agents.iter().filter(|s| !agents.contains(s))).collect();
        if !missing.is_empty() {
            return self.stop("plugin_load_error", format!("componenti non trovati: {missing:?}"));
        }
        let ours = |n: &str| a.plugins.iter().any(|p| n.starts_with(&format!("{p}:")));
        self.builtin_skills = skills.iter().filter(|s| !ours(s)).cloned().collect();
        self.builtin_agents = agents.iter().filter(|s| !ours(s)).cloned().collect();
        self.events.push(json!({"kind": "init_checked", "detail": format!("strumenti {:?}; plugin {:?}", got, loaded)}));
        Control::Continue
    }

    fn on_tool(&mut self, c: &Value) -> Control {
        let a = self.a().clone();
        let tool = canon(c["name"].as_str().unwrap_or(""));
        let input = &c["input"];
        if !a.tools.contains(&tool) {
            return self.stop("tool_not_allowed", tool);
        }
        match tool.as_str() {
            "Skill" => {
                let name = input["skill"].as_str().unwrap_or("").to_string();
                if !a.skills.contains(&name) {
                    return self.stop("skill_not_in_plan", name);
                }
                self.events.push(json!({"kind": "skill_used", "name": name}));
                return Control::Continue;
            }
            "Agent" => {
                let name = input["subagent_type"].as_str().unwrap_or("").to_string();
                if !a.agents.contains(&name) {
                    return self.stop("agent_not_in_plan", name);
                }
                self.events.push(json!({"kind": "agent_used", "name": name}));
                return Control::Continue;
            }
            _ => {}
        }
        // Strumenti sui file: il percorso deve stare nella cartella di lavoro.
        let (field, required) = match tool.as_str() {
            "Read" | "Edit" | "Write" => ("file_path", true),
            "Glob" | "Grep" => ("path", false),
            _ => return self.stop("tool_not_allowed", tool),
        };
        let mut paths: Vec<&str> = vec![];
        match input[field].as_str() {
            Some(p) => paths.push(p),
            None if required => return self.stop("missing_field", format!("{tool} senza {field}")),
            None => {}
        }
        if tool == "Glob" {
            if let Some(p) = input["pattern"].as_str() {
                paths.push(p);
            }
        }
        let mut rel_main: Option<String> = None;
        for p in paths {
            match relative_to(&a.workdir, p) {
                Some(r) => {
                    rel_main.get_or_insert(r);
                }
                None => return self.stop("path_outside_workdir", format!("{tool}: {}", p.chars().take(300).collect::<String>())),
            }
        }
        if matches!(tool.as_str(), "Edit" | "Write") {
            let r = rel_main.clone().unwrap_or_default();
            if !a.write || !a.write_paths.contains(&r) {
                return self.stop(if a.write { "write_outside_paths" } else { "write_in_read_step" }, r);
            }
        }
        let mut ev = json!({"kind": "tool_used", "tool": tool});
        if let Some(r) = rel_main.filter(|r| r != "." && !r.contains('*')) {
            ev["path"] = json!(r);
        }
        self.events.push(ev);
        Control::Continue
    }

    /// Controllo alla fine (blueprint §4 punto 3): i file cambiati sono solo quelli permessi.
    pub fn check_changes(&mut self, changes: &[(String, Change, Option<String>, Option<String>)]) {
        let a = self.a().clone();
        for (path, _, _, _) in changes {
            if !a.write {
                self.stop("write_in_read_step", path.clone());
                return;
            }
            if !a.write_paths.contains(path) {
                self.stop("write_outside_paths", path.clone());
                return;
            }
        }
    }
}

/// Fotografia «prima» e «dopo» di una cartella: comoda per le prove.
pub fn changes(before: &Snapshot, after: &Snapshot) -> Vec<(String, Change, Option<String>, Option<String>)> {
    crate::workdir::diff(before, after)
}
