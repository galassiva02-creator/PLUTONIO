//! Controlli formali sui formati ufficiali di Claude Code (regole F, `architecture/audit-rules.md`).
use crate::locate::Raw;
use crate::{Acc, Effect, Evidence, Input};
use plutonio_import::text::{dirname, join, Frontmatter};
use regex::Regex;
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// I 34 eventi documentati (https://code.claude.com/docs/en/hooks, letto il 2026-12-07).
pub const HOOK_EVENTS: &[&str] = &[
    "SessionStart", "Setup", "UserPromptSubmit", "UserPromptExpansion", "PreSkillShellCommand", "PreToolUse",
    "PermissionRequest", "PermissionDenied", "PostToolUse", "PostToolUseFailure", "PostToolBatch", "Notification",
    "MessageDisplay", "SubagentStart", "SubagentStop", "TaskCreated", "TaskCompleted", "Stop", "StopFailure",
    "TeammateIdle", "InstructionsLoaded", "ConfigChange", "CwdChanged", "DirectoryAdded", "FileChanged",
    "WorktreeCreate", "WorktreeRemove", "PreCompact", "PostCompact", "PreModelSwitch", "PostModelSwitch",
    "Elicitation", "ElicitationResult", "SessionEnd",
];

const SKILL_FIELDS: &[&str] = &[
    "name", "description", "when_to_use", "argument-hint", "arguments", "disable-model-invocation", "user-invocable",
    "allowed-tools", "disallowed-tools", "model", "effort", "context", "agent", "background", "hooks", "paths", "shell",
    "metadata", "license", "compatibility",
];

const AGENT_FIELDS: &[&str] = &[
    "name", "description", "tools", "disallowedTools", "model", "permissionMode", "maxTurns", "autoCompactWindow",
    "skills", "mcpServers", "hooks", "memory", "background", "omitClaudeMd", "effort", "isolation", "color",
    "initialPrompt", "experimental",
];

const MANIFEST_FIELDS: &[&str] = &[
    "$schema", "name", "displayName", "version", "description", "author", "homepage", "repository", "license",
    "keywords", "metadata", "icon", "documentationUrl", "supportUrl", "privacyPolicyUrl", "termsOfServiceUrl",
    "defaultEnabled", "engines", "dependencies", "network", "userConfig", "types", "channels", "skills", "commands",
    "agents", "hooks", "mcpServers", "lspServers", "outputStyles", "workflows", "experimental",
    // Chiavi in cima ancora accettate con un avviso del validatore.
    "themes", "monitors",
];

const LSP_FIELDS: &[&str] = &[
    "command", "extensionToLanguage", "args", "transport", "env", "initializationOptions", "settings", "workspaceFolder",
    "startupTimeout", "shutdownTimeout", "requestTimeout", "restartOnCrash", "maxRestarts", "diagnostics",
];

const MONITOR_FIELDS: &[&str] = &["name", "command", "description", "when"];

const PATH_KEYS: &[&str] = &["skills", "commands", "agents", "hooks", "mcpServers", "lspServers", "outputStyles", "workflows"];

pub(crate) fn check(input: &Input, raw: Option<&Raw>, acc: &mut Acc) {
    let ctype = input.component_type();
    match raw {
        Some(Raw::Manifest { doc, text, path }) => manifest(input, doc.as_ref(), text.is_some(), path, acc),
        Some(Raw::Markdown { frontmatter, path, .. }) => markdown(ctype, frontmatter, path, acc),
        Some(Raw::Hook { event, handler, path, .. }) => hook(input, event, handler, path, acc),
        Some(Raw::HookModule { path }) => {
            acc.reason("F-07", Effect::NotVerifiable, "Modulo di hook in JavaScript (chiave `modules`): Plutonio non ne analizza il codice.", vec![Evidence::at(path)]);
        }
        Some(Raw::Mcp { config, path }) => mcp(input, config, path, acc),
        Some(Raw::Lsp { config, path }) => lsp(input, config, path, acc),
        Some(Raw::Monitor { entry, path }) => monitor(input, entry, path, acc),
        None => {
            let rule = match ctype {
                "hook" => "F-06",
                "mcp_server" => "F-11",
                "lsp_server" => "F-13",
                "monitor" => "F-15",
                "skill" | "agent" | "command" => "F-03",
                _ => return,
            };
            acc.reason(rule, Effect::NotVerifiable, "La definizione originale non è stata ritrovata o non si legge: i controlli formali non sono stati fatti.", vec![Evidence::at(input.path())]);
        }
    }
}

fn manifest(input: &Input, doc: Option<&Value>, has_text: bool, path: &str, acc: &mut Acc) {
    acc.performed("F-01");
    if !path.ends_with("plugin.json") {
        // Plugin descritto solo dalla voce di marketplace: il manifest è facoltativo.
        return;
    }
    let Some(doc) = doc.and_then(Value::as_object) else {
        let msg = if has_text { "Il file di descrizione del plugin (plugin.json) è scritto male: Claude Code non lo carica." } else { "Il file di descrizione del plugin (plugin.json) non si riesce a leggere." };
        acc.reason("F-01", Effect::Block, msg, vec![Evidence::at(path)]);
        return;
    };
    match doc.get("name").and_then(Value::as_str) {
        Some(n) if !n.trim().is_empty() => {
            if n.contains(' ') || n.contains('@') || n.contains(':') || n.contains('/') || n.contains('\\') {
                acc.reason("F-01", Effect::Block, format!("Il nome del plugin «{n}» contiene caratteri non ammessi (spazi, @, :, barre)."), vec![Evidence::at(path)]);
            }
        }
        _ => acc.reason("F-01", Effect::Block, "Al file di descrizione del plugin (plugin.json) manca il nome (campo `name`), che è obbligatorio.", vec![Evidence::at(path)]),
    }
    // F-02: percorsi dei componenti.
    acc.performed("F-02");
    let root = input.plugin_root.map(str::to_string).unwrap_or_else(|| dirname(dirname(path)).to_string());
    let mut paths: Vec<(&str, String)> = Vec::new();
    for key in PATH_KEYS {
        collect(doc.get(*key), key, &mut paths);
    }
    if let Some(exp) = doc.get("experimental") {
        collect(exp.get("themes"), "experimental.themes", &mut paths);
        collect(exp.get("monitors"), "experimental.monitors", &mut paths);
    }
    for (key, raw) in paths {
        if key == "mcpServers" && raw.starts_with("https://") {
            continue;
        }
        if key == "skills" && (raw == "." || raw == "./") {
            continue;
        }
        let ok = raw.starts_with("./") && !raw.split('/').any(|seg| seg == "..");
        if !ok {
            acc.condition("F-02", "configuration", format!("{key}: {raw}"), format!("Il campo `{key}` indica «{raw}»: senza `./` o fuori dal plugin, Claude Code non lo carica."), vec![Evidence::at(path)]);
            continue;
        }
        let target = join(&root, raw.trim_start_matches("./")).trim_end_matches('/').to_string();
        if !input.source.exists(&target) && !exists_dir(input, &target) {
            acc.condition("F-02", "configuration", format!("{key}: {raw}"), format!("Il campo `{key}` indica «{raw}», che non esiste: Claude Code non lo carica."), vec![Evidence::at(path)]);
        }
    }
    // F-14: campi sconosciuti in cima, tolti da Claude Code.
    acc.performed("F-14");
    let unknown: Vec<&String> = doc.keys().filter(|k| !MANIFEST_FIELDS.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        acc.reason("F-14", Effect::Info, format!("Il file di descrizione del plugin contiene voci che Claude Code non conosce e ignora: {}.", join_names(&unknown)), vec![Evidence::at(path)]);
    }
}

fn exists_dir(input: &Input, dir: &str) -> bool {
    // L'esistenza di una cartella si deduce dai file noti al suo interno.
    input.source.exists(&format!("{dir}/"))
}

fn collect(v: Option<&Value>, key: &'static str, out: &mut Vec<(&'static str, String)>) {
    match v {
        Some(Value::String(s)) => out.push((key, s.clone())),
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).for_each(|s| out.push((key, s.to_string()))),
        Some(Value::Object(m)) if key == "commands" => {
            for def in m.values() {
                if let Some(s) = def.get("source").and_then(Value::as_str) {
                    out.push((key, s.to_string()));
                }
            }
        }
        _ => {}
    }
}

fn join_names(names: &[&String]) -> String {
    names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
}

fn markdown(ctype: &str, fm: &Frontmatter, path: &str, acc: &mut Acc) {
    acc.performed("F-03");
    if let Frontmatter::Invalid(e) = fm {
        let consequence = if ctype == "agent" { "all'agente mancano dei campi obbligatori" } else { "Claude Code la carica senza nessun campo" };
        acc.reason("F-03", Effect::NotVerifiable, format!("L'intestazione YAML non si legge ({e}): {consequence}."), vec![Evidence::at(path).line1()]);
        return;
    }
    match ctype {
        "skill" | "command" => {
            acc.performed("F-04");
            if fm.str("description").is_none() {
                acc.reason("F-04", Effect::Info, "Manca `description`: Claude Code usa la prima riga del testo per decidere quando usarla.", vec![Evidence::at(path)]);
            }
            if ctype == "skill" {
                unknown_fields(fm, SKILL_FIELDS, path, acc);
            }
        }
        "agent" => {
            acc.performed("F-05");
            match fm.str("name") {
                None => acc.reason("F-05", Effect::Block, "All'agente manca il nome (campo `name`), che è obbligatorio: Claude Code non lo carica.", vec![Evidence::at(path).line1()]),
                Some(n) if n.starts_with('-') || n.contains(':') || n.chars().count() > 256 => acc.reason(
                    "F-05",
                    Effect::Block,
                    format!("Il nome dell'agente «{}» inizia con `-`, contiene `:` o supera 256 caratteri: Claude Code salta il file.", plutonio_import::text::truncate(&n, 80)),
                    vec![Evidence::at(path).line1()],
                ),
                _ => {}
            }
            if fm.str("description").is_none() {
                acc.reason("F-05", Effect::Block, "All'agente manca la descrizione (campo `description`), che è obbligatoria.", vec![Evidence::at(path).line1()]);
            }
            unknown_fields(fm, AGENT_FIELDS, path, acc);
        }
        _ => {}
    }
}

impl Evidence {
    fn line1(mut self) -> Self {
        self.line = Some(1);
        self
    }
}

fn unknown_fields(fm: &Frontmatter, known: &[&str], path: &str, acc: &mut Acc) {
    acc.performed("F-14");
    let keys = fm.keys();
    let unknown: Vec<&String> = keys.iter().filter(|k| !known.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        acc.reason("F-14", Effect::Info, format!("Campi dell'intestazione non documentati, ignorati da Claude Code: {}.", join_names(&unknown)), vec![Evidence::at(path)]);
    }
}

fn hook(input: &Input, event: &str, handler: &Value, path: &str, acc: &mut Acc) {
    let ev = vec![Evidence::at(path).excerpt(&serde_json::to_string(handler).unwrap_or_default())];
    acc.performed("F-06");
    if !HOOK_EVENTS.contains(&event) {
        acc.reason("F-06", Effect::NotVerifiable, format!("L'evento «{event}» non è fra i 34 documentati: non si sa se Claude Code lo usa."), ev.clone());
    }
    acc.performed("F-07");
    let kind = handler.get("type").and_then(Value::as_str).unwrap_or("command");
    let required: &[&str] = match kind {
        "command" => &["command"],
        "http" => &["url"],
        "mcp_tool" => &["server", "tool"],
        "prompt" | "agent" => &["prompt"],
        other => {
            acc.reason("F-07", Effect::NotVerifiable, format!("Tipo di gestore «{other}» non documentato."), ev);
            return;
        }
    };
    acc.performed("F-08");
    let missing: Vec<&&str> = required.iter().filter(|k| handler.get(**k).and_then(Value::as_str).is_none_or(|s| s.trim().is_empty())).collect();
    if !missing.is_empty() {
        let names: Vec<String> = missing.iter().map(|k| format!("`{k}`")).collect();
        acc.reason("F-08", Effect::Block, format!("Il gestore {kind} non ha il campo obbligatorio {}.", names.join(" e ")), ev.clone());
    }
    acc.performed("F-09");
    if event == "SessionStart" && !matches!(kind, "command" | "mcp_tool") {
        acc.reason("F-09", Effect::Block, format!("SessionStart accetta solo gestori command e mcp_tool, non {kind}."), ev.clone());
    }
    if kind == "command" {
        let mut text = handler.get("command").and_then(Value::as_str).unwrap_or("").to_string();
        for a in handler.get("args").and_then(Value::as_array).into_iter().flatten() {
            text.push(' ');
            text.push_str(a.as_str().unwrap_or(""));
        }
        plugin_scripts(input, &text, path, acc);
    }
}

fn plugin_root_ref() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"\$\{?CLAUDE_PLUGIN_ROOT\}?"?/([A-Za-z0-9_.\-/]+)"#).expect("pattern valido"))
}

/// Percorsi relativi al plugin citati con `${CLAUDE_PLUGIN_ROOT}`.
pub(crate) fn plugin_script_paths(text: &str) -> Vec<String> {
    plugin_root_ref()
        .captures_iter(text)
        .map(|c| c[1].trim_end_matches('/').to_string())
        .filter(|r| !r.split('/').any(|s| s == ".."))
        .collect()
}

/// F-10: gli script citati con `${CLAUDE_PLUGIN_ROOT}` devono esistere nel plugin.
pub(crate) fn plugin_scripts(input: &Input, text: &str, path: &str, acc: &mut Acc) {
    let Some(root) = input.plugin_root else { return };
    acc.performed("F-10");
    for cap in plugin_root_ref().captures_iter(text) {
        let rel = cap[1].trim_end_matches('/');
        if rel.split('/').any(|s| s == "..") {
            continue;
        }
        let target = join(root, rel);
        if !input.source.exists(&target) && !exists_dir(input, &target) {
            acc.reason("F-10", Effect::Block, format!("Il comando usa «{rel}» del plugin, ma il file non c'è: non può funzionare."), vec![Evidence::at(path).excerpt(text)]);
        }
    }
}

fn mcp(input: &Input, cfg: &Map<String, Value>, path: &str, acc: &mut Acc) {
    acc.performed("F-11");
    acc.performed("F-12");
    let ev = vec![Evidence::at(path)];
    let name = input.name();
    let kind = cfg.get("type").and_then(Value::as_str);
    let has = |k: &str| cfg.get(k).and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
    match kind {
        Some("sdk") => acc.reason("F-12", Effect::NotVerifiable, format!("Il server MCP «{name}» è di tipo sdk: Claude Code lo salta."), ev),
        Some("http") | Some("sse") | Some("ws") => {
            if !has("url") {
                acc.reason("F-11", Effect::Block, format!("Il server MCP «{name}» è di tipo {} ma non ha `url`.", kind.unwrap_or("")), ev);
            }
        }
        Some("stdio") | None => {
            if !has("command") {
                if has("url") && kind.is_none() {
                    acc.reason("F-11", Effect::Block, format!("Il server MCP «{name}» ha `url` ma non `type`: è un errore di configurazione."), ev);
                } else {
                    acc.reason("F-11", Effect::Block, format!("Il server MCP «{name}» non ha `command`."), ev);
                }
            }
        }
        Some(other) => acc.reason("F-11", Effect::NotVerifiable, format!("Il server MCP «{name}» ha un tipo non documentato: «{other}»."), ev),
    }
    let mut text = cfg.get("command").and_then(Value::as_str).unwrap_or("").to_string();
    for a in cfg.get("args").and_then(Value::as_array).into_iter().flatten() {
        text.push(' ');
        text.push_str(a.as_str().unwrap_or(""));
    }
    plugin_scripts(input, &text, path, acc);
}

fn lsp(input: &Input, cfg: &Map<String, Value>, path: &str, acc: &mut Acc) {
    acc.performed("F-13");
    let name = input.name();
    let ev = vec![Evidence::at(path)];
    if cfg.get("command").and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
        acc.reason("F-13", Effect::Block, format!("Il server LSP «{name}» non ha `command`."), ev.clone());
    }
    if cfg.get("extensionToLanguage").and_then(Value::as_object).is_none_or(|m| m.is_empty()) {
        acc.reason("F-13", Effect::Block, format!("Il server LSP «{name}» non ha `extensionToLanguage` con almeno una voce."), ev.clone());
    }
    let unknown: Vec<&String> = cfg.keys().filter(|k| !LSP_FIELDS.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        acc.reason("F-13", Effect::Block, format!("Il server LSP «{name}» ha campi non ammessi ({}): il plugin non si carica.", join_names(&unknown)), ev);
    }
    let mut text = cfg.get("command").and_then(Value::as_str).unwrap_or("").to_string();
    for a in cfg.get("args").and_then(Value::as_array).into_iter().flatten() {
        text.push(' ');
        text.push_str(a.as_str().unwrap_or(""));
    }
    plugin_scripts(input, &text, path, acc);
}

fn monitor(input: &Input, entry: &Map<String, Value>, path: &str, acc: &mut Acc) {
    acc.performed("F-15");
    let name = input.name();
    let ev = vec![Evidence::at(path)];
    for k in ["name", "command", "description"] {
        if entry.get(k).and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
            acc.reason("F-15", Effect::Block, format!("Il monitor «{name}» non ha il campo obbligatorio `{k}`."), ev.clone());
        }
    }
    let unknown: Vec<&String> = entry.keys().filter(|k| !MONITOR_FIELDS.contains(&k.as_str())).collect();
    if !unknown.is_empty() {
        acc.reason("F-15", Effect::Block, format!("Il monitor «{name}» ha campi non ammessi ({}): il plugin non si carica.", join_names(&unknown)), ev);
    }
    plugin_scripts(input, entry.get("command").and_then(Value::as_str).unwrap_or(""), path, acc);
}
