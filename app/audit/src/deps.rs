//! Dipendenze, rete e compatibilità con Windows (regole D e W, `architecture/audit-rules.md`).
use crate::locate::Raw;
use crate::{Acc, Evidence, Input};
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

/// Programmi riconosciuti come requisiti (D-01).
const PROGRAMS: &[&str] = &[
    "node", "npx", "npm", "python", "python3", "pip", "pip3", "uv", "uvx", "bun", "bunx", "deno", "docker", "bash", "sh",
    "git", "pwsh", "powershell", "go", "cargo", "java", "ruby", "jq", "curl", "wget",
];

/// Variabili della shell che non sono un requisito di configurazione.
const SHELL_VARS: &[&str] = &["HOME", "PATH", "PWD", "OLDPWD", "USER", "SHELL", "TMPDIR", "TEMP", "TMP", "IFS", "RANDOM", "LANG"];

/// Comando eseguibile del componente, con la sua forma.
struct Exec {
    text: String,
    /// Forma shell (interpretata da una shell) o forma exec / binario diretto.
    shell_form: bool,
    /// Il comando principale è esso stesso un requisito (server MCP e LSP).
    main_is_requirement: bool,
    path: String,
}

fn executables(input: &Input, raw: Option<&Raw>) -> Vec<Exec> {
    let join_args = |cmd: &str, args: Option<&Value>| {
        let mut t = cmd.to_string();
        for a in args.and_then(Value::as_array).into_iter().flatten() {
            t.push(' ');
            t.push_str(a.as_str().unwrap_or(""));
        }
        t
    };
    match raw {
        Some(Raw::Hook { handler, path, .. }) if handler.get("type").and_then(Value::as_str).unwrap_or("command") == "command" => {
            let cmd = handler.get("command").and_then(Value::as_str).unwrap_or("");
            let exec_form = handler.get("args").is_some_and(Value::is_array);
            let powershell = handler.get("shell").and_then(Value::as_str) == Some("powershell");
            vec![Exec { text: join_args(cmd, handler.get("args")), shell_form: !exec_form && !powershell, main_is_requirement: false, path: path.clone() }]
        }
        Some(Raw::Mcp { config, path }) | Some(Raw::Lsp { config, path }) => match config.get("command").and_then(Value::as_str) {
            Some(cmd) => vec![Exec { text: join_args(cmd, config.get("args")), shell_form: false, main_is_requirement: true, path: path.clone() }],
            None => vec![],
        },
        Some(Raw::Monitor { entry, path }) => match entry.get("command").and_then(Value::as_str) {
            Some(cmd) => vec![Exec { text: cmd.to_string(), shell_form: true, main_is_requirement: false, path: path.clone() }],
            None => vec![],
        },
        _ => {
            // Definizione non ritrovata: si usano le superfici registrate all'importazione.
            if raw.is_some() {
                return vec![];
            }
            input.record["version"]["executable_surfaces"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["command"].as_str())
                .filter(|c| !c.is_empty())
                .map(|c| Exec { text: c.to_string(), shell_form: true, main_is_requirement: false, path: input.path().to_string() })
                .collect()
        }
    }
}

fn strip_quotes(s: &str) -> &str {
    s.trim_matches(|c| c == '"' || c == '\'')
}

fn program_name(token: &str) -> String {
    let t = strip_quotes(token);
    let base = t.rsplit(['/', '\\']).next().unwrap_or(t);
    base.strip_suffix(".exe").unwrap_or(base).to_string()
}

/// Interprete richiesto da uno script, dall'estensione.
fn interpreter(token: &str) -> Option<&'static str> {
    let t = strip_quotes(token).to_ascii_lowercase();
    if t.ends_with(".sh") || t.ends_with(".bash") {
        Some("bash")
    } else if t.ends_with(".py") {
        Some("python")
    } else if t.ends_with(".js") || t.ends_with(".mjs") || t.ends_with(".cjs") {
        Some("node")
    } else if t.ends_with(".ps1") {
        Some("powershell")
    } else {
        None
    }
}

fn segments(text: &str) -> Vec<Vec<&str>> {
    static SPLIT: OnceLock<Regex> = OnceLock::new();
    let re = SPLIT.get_or_init(|| Regex::new(r"&&|\|\||[;|\n]|\$\(|`").expect("pattern valido"));
    re.split(text).map(|s| s.split_whitespace().collect()).filter(|v: &Vec<&str>| !v.is_empty()).collect()
}

fn env_ref() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_.]*)(?::-[^}]*)?\}|\$([A-Z_][A-Z0-9_]{2,})").expect("pattern valido"))
}

fn unix_path() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r#"(?:^|[\s"'=:])(/(?:usr|etc|opt|tmp|var|bin|home|Users|private)/[^\s"']*)"#).expect("pattern valido"))
}

fn bash_syntax(text: &str) -> bool {
    text.contains("$(") || text.contains('`') || text.contains("[[") || text.contains("export ") || text.contains("source ") || text.contains(" 2>/dev/null") || text.contains(">/dev/null")
}

fn is_credential(name: &str) -> bool {
    let u = name.to_ascii_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD"].iter().any(|k| u.contains(k))
}

fn env_vars(text: &str, out: &mut Vec<String>) {
    for cap in env_ref().captures_iter(text) {
        let name = cap.get(1).or(cap.get(2)).map(|m| m.as_str()).unwrap_or("");
        if name.starts_with("CLAUDE_") || name.starts_with("user_config.") || SHELL_VARS.contains(&name) {
            continue;
        }
        if !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
}

pub(crate) fn check(input: &Input, raw: Option<&Raw>, acc: &mut Acc) {
    let execs = executables(input, raw);
    let mut vars: Vec<String> = Vec::new();
    for ex in &execs {
        let ev = || vec![Evidence::at(&ex.path).excerpt(&ex.text)];
        acc.performed("D-01");
        acc.performed("W-01");
        acc.performed("W-02");
        let mut needs_bash = false;
        for (i, seg) in segments(&ex.text).iter().enumerate() {
            // Salta le assegnazioni iniziali (VAR=valore) e i prefissi neutri.
            let mut words = seg.iter().copied().skip_while(|w| w.contains('=') && !w.starts_with('-') && !w.contains('/'));
            let Some(first) = words.next() else { continue };
            let first = if matches!(first, "exec" | "env" | "sudo" | "command") { words.next().unwrap_or(first) } else { first };
            let prog = program_name(first);
            let main = i == 0 && ex.main_is_requirement;
            if let Some(int) = interpreter(first) {
                acc.condition("D-01", "program", int, format!("Esegue uno script {int}: serve {int} installato."), ev());
                needs_bash |= int == "bash";
            } else if PROGRAMS.contains(&prog.as_str()) || (main && !prog.contains("${") && !prog.is_empty()) {
                acc.condition("D-01", "program", prog.clone(), format!("Avvia «{prog}»: deve essere installato sul PC."), ev());
                needs_bash |= prog == "bash" || prog == "sh";
            }
            // Script passato a un interprete: node script.js, bash script.sh.
            for w in seg.iter().skip(1) {
                if let Some(int) = interpreter(w) {
                    if PROGRAMS.contains(&prog.as_str()) || int == "bash" {
                        acc.condition("D-01", "program", int, format!("Esegue uno script {int}: serve {int} installato."), ev());
                        needs_bash |= int == "bash";
                    }
                }
            }
        }
        // W-01: forma shell con sintassi bash, o script bash.
        if needs_bash || (ex.shell_form && bash_syntax(&ex.text)) {
            acc.condition("W-01", "windows_shell", "bash", "Usa la shell bash: su Windows serve Git Bash, altrimenti Claude Code usa PowerShell.", ev());
        }
        // W-02: percorsi Unix assoluti.
        if let Some(cap) = unix_path().captures(&ex.text) {
            let p = cap[1].to_string();
            acc.condition("W-02", "unix_path", p.clone(), format!("Usa il percorso Unix «{p}», che su Windows non esiste."), ev());
        }
        acc.performed("D-02");
        env_vars(&ex.text, &mut vars);
    }
    // Variabili richieste dalla configurazione dei server.
    if let Some(Raw::Mcp { config, .. }) | Some(Raw::Lsp { config, .. }) = raw {
        acc.performed("D-02");
        for section in ["env", "headers"] {
            for v in config.get(section).and_then(Value::as_object).into_iter().flat_map(|m| m.values()) {
                env_vars(v.as_str().unwrap_or(""), &mut vars);
            }
        }
        if let Some(url) = config.get("url").and_then(Value::as_str) {
            env_vars(url, &mut vars);
        }
    }
    if let Some(Raw::Hook { handler, .. }) = raw {
        if let Some(url) = handler.get("url").and_then(Value::as_str) {
            acc.performed("D-02");
            env_vars(url, &mut vars);
        }
        for v in handler.get("headers").and_then(Value::as_object).into_iter().flat_map(|m| m.values()) {
            env_vars(v.as_str().unwrap_or(""), &mut vars);
        }
    }
    vars.sort();
    for v in vars {
        let ev = vec![Evidence::at(input.path())];
        if is_credential(&v) {
            acc.condition("D-02", "credential", v.clone(), format!("Richiede la credenziale «{v}» come variabile d'ambiente."), ev);
        } else {
            acc.condition("D-02", "env_var", v.clone(), format!("Richiede la variabile d'ambiente «{v}»."), ev);
        }
    }
    // D-03 e D-04 dalle superfici registrate all'importazione.
    let executable = matches!(input.component_type(), "hook" | "mcp_server" | "lsp_server" | "monitor");
    if executable {
        acc.performed("D-03");
        acc.performed("D-04");
    }
    for s in input.record["version"]["executable_surfaces"].as_array().into_iter().flatten() {
        if s["pinned"] == Value::Bool(false) {
            let cmd = s["command"].as_str().unwrap_or("");
            acc.condition(
                "D-03",
                "package_unpinned",
                plutonio_import::text::truncate(cmd, 120),
                "Scarica ed esegue un pacchetto senza versione fissata: il codice può cambiare a ogni avvio.",
                vec![Evidence::at(input.path()).excerpt(cmd)],
            );
        }
    }
    if executable {
        for d in input.record["version"]["network_domains"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            acc.condition("D-04", "network", d, format!("Accede alla rete: {d}."), vec![Evidence::at(input.path())]);
        }
        if let Some(Raw::Hook { handler, .. }) = raw {
            if handler.get("type").and_then(Value::as_str) == Some("http") {
                let url = handler.get("url").and_then(Value::as_str).unwrap_or("");
                let host = url.split("//").nth(1).and_then(|r| r.split(['/', ':']).next()).unwrap_or(url);
                acc.condition("D-04", "network", host, format!("L'azione automatica (hook) manda i dati dell'evento a {host}."), vec![Evidence::at(input.path())]);
            }
        }
    }
}
