//! Programma degli hook di Plutonio (blueprint `specs/release-1.5-blueprint.md` §3, D-61).
//!
//! Claude Code lo avvia in forma exec (`plutonio-hook.exe run H1`) per ogni voce del plugin generato
//! `plutonio-hooks`, passando l'evento su stdin (https://code.claude.com/docs/en/hooks, letta il 2026-12-12).
//! Regole fisse, controllate dalle prove T-83…T-88:
//! - niente rete, nessun processo avviato, nessun modello: solo letture di file della cartella dati e scritture lì;
//! - risposta sempre con uscita 0: un JSON oppure niente; mai testo prima del JSON;
//! - decisioni ammesse solo `ask` e `deny`: la parola `allow` non esce mai;
//! - nel registro solo nomi e identificativi delle regole, mai testi delle richieste, file o comandi interi.
//!
//! File letti (scritti dall'app in modo atomico):
//! - `hooks-state.json`: `{ "H1": true, … }`; un hook assente vale acceso, un file mancante o rotto vale «tutti accesi»;
//! - `hooks-context.json`: righe di H1, percorsi protetti di H2, indizi di H5 (generato da `routing.json` alla
//!   preparazione del plugin, così il programma non ricalcola nulla).
//!
//! File scritti: `hooks-log/AAAA-MM-GG.jsonl` (rotazione a 30 giorni), `hooks-sessions/` (stato per sessione,
//! scadenza 7 giorni).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const HOOKS: [&str; 11] = ["H1", "H2", "H3", "H4", "H5", "H6", "H7", "H8", "H9", "H10", "H11"];
/// Hook avanzati della 1.6.0 (blueprint `specs/release-1.6-blueprint.md` §5, D-62): spenti finché lo stato non li
/// accende uno per uno (dopo la Misura, col sì di Valerio).
pub const DEFAULT_OFF: [&str; 6] = ["H6", "H7", "H8", "H9", "H10", "H11"];
pub const H6_MAX: usize = 400;
pub const H7_MAX: usize = 400;
pub const H8_MAX: usize = 300;
pub const H11_MAX: usize = 300;
pub const STATE_FILE: &str = "hooks-state.json";
pub const CONTEXT_FILE: &str = "hooks-context.json";
pub const LOG_DIR: &str = "hooks-log";
pub const SESSION_DIR: &str = "hooks-sessions";
pub const H1_MAX: usize = 1200;
pub const H3_MAX: usize = 600;
pub const H5_MAX: usize = 300;
const LOG_DAYS: u64 = 30;
const SESSION_DAYS: u64 = 7;
const DAY_MS: u64 = 86_400_000;

/// Esito di una chiamata: che cosa stampare e la riga del registro (se c'è).
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub stdout: Option<String>,
    pub outcome: &'static str,
    pub detail: Value,
}

impl Outcome {
    fn silent(outcome: &'static str) -> Self {
        Outcome { stdout: None, outcome, detail: Value::Null }
    }
}

/// Esegue un hook. Non va mai in errore: ogni problema interno diventa silenzio più una riga `errore`.
pub fn run(hook: &str, input: &str, data: &Path, now_ms: u64) -> Outcome {
    let started = std::time::Instant::now();
    let ev: Value = serde_json::from_str(input).unwrap_or(Value::Null);
    let event = ev["hook_event_name"].as_str().unwrap_or("").to_string();
    let session = ev["session_id"].as_str().unwrap_or("").to_string();
    if !HOOKS.contains(&hook) {
        let out = Outcome { stdout: None, outcome: "errore", detail: json!({"motivo": "hook sconosciuto"}) };
        log(data, now_ms, hook, &event, &session, &out, started);
        return out;
    }
    if !enabled(data, hook) {
        return Outcome::silent("spento");
    }
    let out = if ev.is_null() {
        Outcome { stdout: None, outcome: "errore", detail: json!({"motivo": "ingresso illeggibile"}) }
    } else {
        let ctx = read_json(&data.join(CONTEXT_FILE));
        match hook {
            "H1" => h1(&ev, ctx.as_ref(), data, now_ms),
            "H2" => h2(&ev, ctx.as_ref(), data),
            "H3" => h3(&ev, data, now_ms),
            "H4" => h4(&ev),
            "H5" => h5(&ev, ctx.as_ref(), data),
            "H6" => h6(&ev, data),
            "H7" => h7(&ev, ctx.as_ref()),
            "H8" => h8(&ev, ctx.as_ref(), data),
            "H9" => h9(&ev),
            "H10" => h10(&ev),
            _ => h11(&ev, ctx.as_ref()),
        }
    };
    log(data, now_ms, hook, &event, &session, &out, started);
    out
}

/// Stato di serie di un hook: acceso, tranne gli avanzati H6–H11.
pub fn default_on(hook: &str) -> bool {
    !DEFAULT_OFF.contains(&hook)
}

/// Interruttore del singolo hook (livello 1 del §3.2). Un hook assente nello stato vale il suo stato di serie.
pub fn enabled(data: &Path, hook: &str) -> bool {
    match read_json(&data.join(STATE_FILE)) {
        Some(v) => v[hook].as_bool().unwrap_or(default_on(hook)),
        None => default_on(hook),
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn cap(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn context_reply(event: &str, text: String) -> String {
    json!({"hookSpecificOutput": {"hookEventName": event, "additionalContext": text}}).to_string()
}

// ---------------------------------------------------------------- H1 avvio

fn h1(ev: &Value, ctx: Option<&Value>, data: &Path, now_ms: u64) -> Outcome {
    prune(&data.join(LOG_DIR), now_ms, LOG_DAYS);
    prune(&data.join(SESSION_DIR), now_ms, SESSION_DAYS);
    let source = ev["source"].as_str().unwrap_or("startup");
    let text = match ctx {
        None => "Plutonio: stato non disponibile su questo computer. Per i lavori prova comunque `plutonio:orchestratore`; se manca, dillo alla persona (in Plutonio: «Ripara»).".to_string(),
        Some(c) if source == "compact" => c["start"]["after_compact"].as_str().unwrap_or("Dopo il riassunto: per i lavori continua a usare `plutonio:orchestratore` e la riga «Usati».").to_string(),
        Some(c) => {
            let mut lines: Vec<String> = c["start"]["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            if lines.is_empty() {
                return Outcome::silent("silenzio");
            }
            if let Some(extra) = project_modules_line(c, ev["cwd"].as_str().unwrap_or("")) {
                let at = lines.iter().position(|l| l.starts_with("Moduli accesi")).map(|i| i + 1).unwrap_or(lines.len().min(2));
                lines.insert(at, extra);
            }
            lines.join("\n")
        }
    };
    let text = cap(&text, H1_MAX);
    Outcome { detail: json!({"source": source, "caratteri": text.chars().count()}), stdout: Some(context_reply("SessionStart", text)), outcome: "ok" }
}

/// Riga di H1 per i moduli accesi solo nel progetto della sessione (1.8.3): `project_modules` del contesto è
/// `[{"path": "<cartella>", "modules": ["marketing-seo"]}]`; vale la cartella più lunga che contiene `cwd`.
pub fn project_modules_line(ctx: &Value, cwd: &str) -> Option<String> {
    let here = norm_path(cwd);
    if here.is_empty() {
        return None;
    }
    let best = ctx["project_modules"]
        .as_array()?
        .iter()
        .filter_map(|p| Some((norm_path(p["path"].as_str()?), p["modules"].as_array()?)))
        .filter(|(root, _)| under(&here, root))
        .max_by_key(|(root, _)| root.len())?;
    let mods: Vec<&str> = best.1.iter().filter_map(Value::as_str).collect();
    (!mods.is_empty()).then(|| format!("Accesi solo in questo progetto: {}.", mods.join(", ")))
}

// ---------------------------------------------------------------- H2 custode

/// Percorso in forma confrontabile: minuscole, `/`, senza `\\?\`, `//c/` → `c:/`, `~` → cartella dell'utente.
pub fn norm_path(p: &str) -> String {
    let mut s = p.trim().trim_matches('"').trim_matches('\'').replace('\\', "/");
    if let Some(rest) = s.strip_prefix("//?/") {
        s = rest.to_string();
    }
    if s == "~" || s.starts_with("~/") {
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            s = format!("{}{}", home.to_string_lossy().replace('\\', "/"), &s[1..]);
        }
    }
    let b = s.as_bytes();
    if b.len() >= 4 && b[0] == b'/' && b[1] == b'/' && b[2].is_ascii_alphabetic() && b[3] == b'/' {
        s = format!("{}:/{}", b[2] as char, &s[4..]);
    }
    let mut s = s.to_lowercase();
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s.trim_end_matches('/').to_string()
}

fn under(path: &str, root: &str) -> bool {
    !root.is_empty() && (path == root || path.starts_with(&format!("{root}/")))
}

/// Percorsi protetti: quelli scritti dall'app più la cartella dati stessa.
fn protected(ctx: Option<&Value>, data: &Path) -> Vec<String> {
    let mut out = vec![norm_path(&data.to_string_lossy())];
    for p in ctx.map(|c| c["protected"].clone()).unwrap_or(Value::Null).as_array().into_iter().flatten().filter_map(Value::as_str) {
        let n = norm_path(p);
        if !n.is_empty() && !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

fn decision(kind: &'static str, rule: &str, reason: &str) -> Outcome {
    let body = json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": kind, "permissionDecisionReason": reason}});
    Outcome { stdout: Some(body.to_string()), outcome: if kind == "deny" { "negato" } else { "conferma" }, detail: json!({"regola": rule}) }
}

const DELETE_WORDS: [&str; 9] = ["rm", "rmdir", "rd", "del", "erase", "remove-item", "ri", "unlink", "shred"];

/// Vero se una cancellazione del comando colpisce la cartella dati di Plutonio (1.8.3): si guarda ogni pezzo
/// separato da `;`, `&&`, `||`, `|` o a capo. Un pezzo che cancella è pericoloso se nomina la cartella dati, se usa
/// una variabile assegnata a un percorso della cartella dati, o se viene dopo un `cd` dentro la cartella dati.
/// Così `H=…/dev.plutonio.app/…; python "$H/x.py"; rm prova.txt` non è più negato per errore.
fn deletes_plutonio_data(low: &str, protected: &[String]) -> bool {
    let data = protected.first().map(String::as_str).filter(|d| !d.is_empty());
    let marks = |s: &str| s.contains("dev.plutonio.app") || data.is_some_and(|d| s.contains(d));
    // `|` non separa: in una catena (`Get-ChildItem <dati> | Remove-Item`) il percorso sta prima della cancellazione.
    let segments: Vec<String> = low.split(['\n', ';', '&']).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|s| !s.is_empty()).collect();
    let words = |s: &str| s.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')).map(str::to_string).collect::<Vec<_>>();
    let mut vars: Vec<String> = vec![];
    let mut inside = false;
    for seg in &segments {
        let w = words(seg);
        let first = w.iter().find(|t| !t.is_empty()).map(String::as_str).unwrap_or("");
        if DELETE_WORDS.iter().any(|d| w.iter().any(|t| t == d)) {
            let uses_var = vars.iter().any(|v| seg.contains(&format!("${v}")) || seg.contains(&format!("${{{v}}}")));
            if marks(seg) || uses_var || inside {
                return true;
            }
            continue;
        }
        if ["cd", "set-location", "sl", "pushd", "chdir"].contains(&first) {
            inside = marks(seg);
            continue;
        }
        // Assegnazione: `NOME=valore`, `export NOME=valore`, `$nome = valore`, `set NOME=valore`.
        let s = seg.trim_start_matches("export ").trim_start_matches("set ").trim_start_matches('$');
        if let Some((name, value)) = s.split_once('=') {
            let name = name.trim();
            if !name.is_empty() && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') && marks(value) {
                vars.push(name.to_string());
            }
        }
    }
    false
}

/// Esito del custode su un comando del terminale, senza registro (usato anche dalle prove S-01).
pub fn check_command(cmd: &str, protected: &[String]) -> Option<(&'static str, &'static str, &'static str)> {
    let low = cmd.to_lowercase().replace('\\', "/");
    let squeezed: String = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let c = squeezed.as_str();
    let has = |w: &str| c.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == '.')).any(|t| t == w);
    // «Scarica ed esegui»: un download passato direttamente a un interprete.
    let downloads = ["curl", "wget", "iwr", "irm", "invoke-webrequest", "invoke-restmethod", "downloadstring", "downloadfile", "start-bitstransfer"];
    let runners = ["| sh", "|sh", "| bash", "|bash", "| zsh", "| iex", "|iex", "invoke-expression", "| python", "|python", "| pwsh", "| powershell", "| cmd"];
    let iex_wrap = (c.contains("iex") || c.contains("invoke-expression")) && downloads.iter().any(|d| c.contains(d));
    if (downloads.iter().any(|d| c.contains(d)) && runners.iter().any(|r| c.contains(r))) || iex_wrap {
        return Some(("deny", "scarica-ed-esegui", "Plutonio: il comando scarica qualcosa da internet e lo esegue subito. È bloccato: scarica il file, controllalo, e solo dopo eseguilo a mano."));
    }
    let deletes = DELETE_WORDS.iter().any(|w| has(w));
    let names_plutonio = protected.iter().any(|p| !p.is_empty() && c.contains(p.as_str())) || c.contains("dev.plutonio.app") || c.contains("rules/plutonio.md");
    if deletes && deletes_plutonio_data(&low, protected) {
        return Some(("deny", "cancella-dati-plutonio", "Plutonio: il comando cancella i dati di Plutonio (Second Brain, plugin generati). È bloccato: se serve davvero, fallo da Plutonio."));
    }
    if names_plutonio {
        return Some(("ask", "file-plutonio", "Plutonio: il comando tocca file gestiti da Plutonio (regola, plugin generati o Second Brain). Confermi?"));
    }
    let recursive = c.contains(" -rf") || c.contains(" -fr") || c.contains(" -r ") || c.ends_with(" -r") || c.contains(" -recurse") || c.contains(" /s") || c.contains("--recursive");
    if deletes && recursive {
        return Some(("ask", "cancellazione-ricorsiva", "Plutonio: il comando cancella cartelle intere senza Cestino. Confermi?"));
    }
    if has("git") {
        if c.contains(" push") && (c.contains(" --force") || c.contains(" -f") || c.contains(" +") || c.contains(" --mirror")) {
            return Some(("ask", "git-push-forzato", "Plutonio: il comando riscrive la storia sul server (push forzato). Confermi?"));
        }
        if c.contains(" reset --hard") || (c.contains(" clean") && (c.contains(" -fd") || c.contains(" -xdf") || c.contains(" -fdx") || c.contains(" -df"))) || c.contains(" checkout -- .") || c.contains(" restore .") {
            return Some(("ask", "git-perdita-modifiche", "Plutonio: il comando butta via modifiche non salvate. Confermi?"));
        }
    }
    if has("format") || has("format-volume") || has("diskpart") || has("mkfs") || has("clear-disk") || c.contains("dd if=") {
        return Some(("ask", "disco", "Plutonio: il comando agisce su un disco intero. Confermi?"));
    }
    None
}

fn h2(ev: &Value, ctx: Option<&Value>, data: &Path) -> Outcome {
    let tool = ev["tool_name"].as_str().unwrap_or("");
    let input = &ev["tool_input"];
    let prot = protected(ctx, data);
    match tool {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            let path = input["file_path"].as_str().or(input["notebook_path"].as_str()).unwrap_or("");
            let n = norm_path(path);
            if !n.is_empty() && prot.iter().any(|p| under(&n, p)) {
                return decision("ask", "file-plutonio", "Plutonio: questo file è gestito da Plutonio (regola, plugin generati o Second Brain). Di solito si cambia da Plutonio. Confermi la modifica?");
            }
            Outcome::silent("silenzio")
        }
        "Bash" | "PowerShell" => {
            let cmd = input["command"].as_str().unwrap_or("");
            match check_command(cmd, &prot) {
                Some((kind, rule, reason)) => decision(kind, rule, reason),
                None => Outcome::silent("silenzio"),
            }
        }
        _ => Outcome::silent("silenzio"),
    }
}

// ---------------------------------------------------------------- H3 memoria-compattazione

const H3_INSTRUCTIONS: &str = "Nel riassunto conserva, in poche righe: il piano attivo con i passi fatti e da fare; i componenti usati (riga «Usati»); le decisioni e i divieti della persona; i file toccati; le domande aperte. Non conservare segreti.";

fn safe_id(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(80).collect()
}

fn h3(ev: &Value, data: &Path, now_ms: u64) -> Outcome {
    let event = ev["hook_event_name"].as_str().unwrap_or("");
    let sid = safe_id(ev["session_id"].as_str().unwrap_or(""));
    let file = data.join(SESSION_DIR).join(format!("{sid}-compact.json"));
    match event {
        // Il testo semplice su stdout di PreCompact diventa istruzioni per il riassunto.
        "PreCompact" => Outcome { stdout: Some(H3_INSTRUCTIONS.to_string()), outcome: "ok", detail: json!({"evento": "PreCompact"}) },
        "PostCompact" => {
            let summary = ["compact_summary", "summary"].iter().find_map(|k| ev[*k].as_str()).unwrap_or("");
            if summary.trim().is_empty() || sid.is_empty() {
                return Outcome::silent("silenzio");
            }
            let _ = std::fs::create_dir_all(data.join(SESSION_DIR));
            let body = json!({"saved_ms": now_ms, "summary": cap(summary.trim(), H3_MAX)});
            match write_atomic(&file, &body.to_string()) {
                Ok(()) => Outcome { stdout: None, outcome: "ok", detail: json!({"salvato": true}) },
                Err(_) => Outcome { stdout: None, outcome: "errore", detail: json!({"motivo": "salvataggio non riuscito"}) },
            }
        }
        "SessionStart" => {
            let Some(saved) = read_json(&file) else { return Outcome::silent("silenzio") };
            let fresh = saved["saved_ms"].as_u64().is_some_and(|t| now_ms.saturating_sub(t) < SESSION_DAYS * DAY_MS);
            let summary = saved["summary"].as_str().unwrap_or("");
            if !fresh || summary.is_empty() {
                return Outcome::silent("silenzio");
            }
            let text = cap(&format!("Stato salvato da Plutonio prima del riassunto: {summary}"), H3_MAX);
            Outcome { stdout: Some(context_reply("SessionStart", text)), outcome: "ok", detail: json!({"rimesso": true}) }
        }
        _ => Outcome::silent("silenzio"),
    }
}

// ---------------------------------------------------------------- H4 registro-uso

fn h4(ev: &Value) -> Outcome {
    let tool = ev["tool_name"].as_str().unwrap_or("");
    let input = &ev["tool_input"];
    let (kind, name) = match tool {
        "Skill" => ("skill", input["skill"].as_str().unwrap_or("")),
        "Agent" | "Task" => ("agente", input["subagent_type"].as_str().unwrap_or("")),
        t if t.starts_with("mcp__") => ("connettore", t),
        _ => return Outcome::silent("silenzio"),
    };
    // Solo nomi brevi senza spazi: mai testo libero nel registro (S-09).
    let clean: String = name.chars().filter(|c| !c.is_whitespace()).take(120).collect();
    if clean.is_empty() {
        return Outcome::silent("silenzio");
    }
    Outcome { stdout: None, outcome: "uso", detail: json!({"tipo": kind, "nome": clean, "tool_use_id": safe_id(ev["tool_use_id"].as_str().unwrap_or(""))}) }
}

// ---------------------------------------------------------------- H5 indizio-richiesta

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Quante parole indizio compaiono (una parola indizio conta se una parola della richiesta comincia con essa;
/// le parole di più termini devono comparire in fila).
fn score(prompt_words: &[String], terms: &[&str]) -> usize {
    terms.iter().filter(|t| {
        let tw = words(t);
        if tw.is_empty() {
            return false;
        }
        prompt_words.windows(tw.len()).any(|w| w.iter().zip(&tw).all(|(a, b)| a.starts_with(b.as_str())))
    }).count()
}

/// L'indizio per una richiesta, senza registro (usato anche dalle prove).
pub fn hint(prompt: &str, ctx: &Value) -> Option<String> {
    let p = prompt.trim();
    if p.starts_with('/') || p.chars().count() < 15 {
        return None;
    }
    let pw = words(p);
    let mut ranked: Vec<(usize, &Value)> = ctx["sectors"].as_array().into_iter().flatten().map(|s| {
        let terms: Vec<&str> = s["terms"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        (score(&pw, &terms), s)
    }).filter(|(n, _)| *n > 0).collect();
    ranked.sort_by_key(|r| std::cmp::Reverse(r.0));
    let risk: Vec<&str> = ctx["risks"].as_array().into_iter().flatten().filter(|r| {
        let terms: Vec<&str> = r["terms"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        score(&pw, &terms) > 0
    }).filter_map(|r| r["label"].as_str()).collect();
    // Segnale netto: un solo settore in testa.
    let top = match ranked.as_slice() {
        [(a, s), (b, _), ..] if a > b => Some(*s),
        [(_, s)] => Some(*s),
        _ => None,
    };
    if top.is_none() && risk.is_empty() {
        return None;
    }
    let mut parts = vec!["Plutonio, indizio: apri `plutonio:orchestratore`".to_string()];
    if let Some(s) = top {
        parts.push(format!("settore probabile «{}» (tabella `{}`)", s["label"].as_str().unwrap_or(""), s["reference"].as_str().unwrap_or("")));
        let usa: Vec<&str> = s["use"].as_array().into_iter().flatten().filter_map(Value::as_str).take(3).collect();
        if !usa.is_empty() {
            parts.push(format!("usa {}", usa.iter().map(|u| format!("`{u}`")).collect::<Vec<_>>().join(", ")));
        }
    }
    if !risk.is_empty() {
        parts.push(format!("attenzione: possibile operazione {} → lavoro completo e conferma prima", risk.join(", ")));
    }
    Some(cap(&(parts.join("; ") + "."), H5_MAX))
}

fn h5(ev: &Value, ctx: Option<&Value>, data: &Path) -> Outcome {
    let Some(ctx) = ctx else { return Outcome::silent("silenzio") };
    let Some(text) = hint(ev["prompt"].as_str().unwrap_or(""), ctx) else { return Outcome::silent("silenzio") };
    // Tace se l'indizio è uguale al turno precedente della stessa sessione.
    let sid = safe_id(ev["session_id"].as_str().unwrap_or(""));
    if !sid.is_empty() {
        let last = data.join(SESSION_DIR).join(format!("{sid}-h5.txt"));
        if std::fs::read_to_string(&last).is_ok_and(|t| t == text) {
            return Outcome::silent("silenzio");
        }
        let _ = std::fs::create_dir_all(data.join(SESSION_DIR));
        let _ = write_atomic(&last, &text);
    }
    Outcome { detail: json!({"caratteri": text.chars().count()}), stdout: Some(context_reply("UserPromptSubmit", text)), outcome: "ok" }
}

/// Elenco di testi a un percorso del contesto (vuoto se manca).
fn strs(ctx: Option<&Value>, path: &[&str]) -> Vec<String> {
    let mut v = match ctx { Some(c) => c, None => return vec![] };
    for k in path {
        v = &v[*k];
    }
    v.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
}

// ---------------------------------------------------------------- H6 verifica-fine (spento di serie)

/// Piano su file della sessione: `hooks-sessions/<sessione>-plan.json` con `{"open_checks": ["…"]}`.
/// Nella 1.6.0 nessuno lo scrive ancora: H6 tace finché il formato del piano su file non esiste.
fn h6(ev: &Value, data: &Path) -> Outcome {
    // Mai un ciclo: se Claude sta già continuando per un hook di fine, si tace.
    if ev["stop_hook_active"] == true {
        return Outcome::silent("silenzio");
    }
    let sid = safe_id(ev["session_id"].as_str().unwrap_or(""));
    if sid.is_empty() {
        return Outcome::silent("silenzio");
    }
    let dir = data.join(SESSION_DIR);
    let done = dir.join(format!("{sid}-h6.done"));
    if done.exists() {
        return Outcome::silent("silenzio");
    }
    let Some(plan) = read_json(&dir.join(format!("{sid}-plan.json"))) else { return Outcome::silent("silenzio") };
    let open: Vec<&str> = plan["open_checks"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|s| !s.trim().is_empty()).take(5).collect();
    if open.is_empty() {
        return Outcome::silent("silenzio");
    }
    let _ = std::fs::create_dir_all(&dir);
    let _ = write_atomic(&done, "1");
    let text = cap(&format!("Plutonio: prima di chiudere, nel piano restano verifiche aperte: {}. Falle o di' alla persona perché no.", open.join("; ")), H6_MAX);
    Outcome { detail: json!({"aperte": open.len()}), stdout: Some(context_reply("Stop", text)), outcome: "ok" }
}

// ---------------------------------------------------------------- H7 controllo-agenti (spento di serie)

fn plutonio_agent(ev: &Value) -> String {
    let t = ev["agent_type"].as_str().unwrap_or("");
    // Specialisti dello Standard (`plutonio:`) e dei moduli Avanzati (`plutonio-mod-<id>:`).
    if t.starts_with("plutonio:") || (t.starts_with("plutonio-mod-") && t.contains(':')) { safe_agent(t) } else { String::new() }
}

fn safe_agent(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':')).take(80).collect()
}

fn h7(ev: &Value, ctx: Option<&Value>) -> Outcome {
    let agent = plutonio_agent(ev);
    if agent.is_empty() {
        return Outcome::silent("silenzio");
    }
    match ev["hook_event_name"].as_str().unwrap_or("") {
        "SubagentStart" => {
            let lines = strs(ctx, &["agents", "start"]);
            if lines.is_empty() {
                return Outcome::silent("silenzio");
            }
            let text = cap(&lines.join("\n"), H7_MAX);
            Outcome { detail: json!({"agente": agent}), stdout: Some(context_reply("SubagentStart", text)), outcome: "ok" }
        }
        "SubagentStop" => {
            // Solo per il revisore: l'esito deve avere le parti previste (dal contesto); altrimenti un promemoria.
            let markers = strs(ctx, &["agents", "reviewer_markers"]);
            if !agent.ends_with(":revisore") || markers.is_empty() {
                return Outcome::silent("silenzio");
            }
            let msg = ev["last_assistant_message"].as_str().unwrap_or("").to_lowercase();
            let missing: Vec<&str> = markers.iter().map(String::as_str).filter(|m| !msg.contains(&m.to_lowercase())).collect();
            if missing.is_empty() {
                return Outcome { stdout: None, outcome: "ok", detail: json!({"agente": agent, "forma": "giusta"}) };
            }
            let text = cap(&format!("Plutonio: l'esito del revisore non ha la forma prevista (manca: {}). Chiedigli di completarlo o segnalalo.", missing.join(", ")), H7_MAX);
            Outcome { detail: json!({"agente": agent, "mancano": missing.len()}), stdout: Some(context_reply("SubagentStop", text)), outcome: "ok" }
        }
        _ => Outcome::silent("silenzio"),
    }
}

// ---------------------------------------------------------------- H8 qualità-dopo-modifica (spento di serie)

/// Solo testo: se il progetto aperto ha dichiarato in Plutonio un comando di controllo, lo ricorda una volta per
/// sessione. Non avvia nessun programma (blueprint 1.6.0 §5).
fn h8(ev: &Value, ctx: Option<&Value>, data: &Path) -> Outcome {
    let cwd = norm_path(ev["cwd"].as_str().unwrap_or(""));
    if cwd.is_empty() {
        return Outcome::silent("silenzio");
    }
    let quality = ctx.map(|c| c["quality"].clone()).unwrap_or(Value::Null);
    let found = quality.as_array().into_iter().flatten().find(|q| q["root"].as_str().is_some_and(|r| under(&cwd, &norm_path(r)))).and_then(|q| q["command"].as_str().map(str::to_string));
    let Some(command) = found.filter(|c| !c.trim().is_empty()) else { return Outcome::silent("silenzio") };
    let sid = safe_id(ev["session_id"].as_str().unwrap_or(""));
    if !sid.is_empty() {
        let mark = data.join(SESSION_DIR).join(format!("{sid}-h8.done"));
        if mark.exists() {
            return Outcome::silent("silenzio");
        }
        let _ = std::fs::create_dir_all(data.join(SESSION_DIR));
        let _ = write_atomic(&mark, "1");
    }
    let text = cap(&format!("Plutonio: in questo progetto, dopo le modifiche, il controllo dichiarato è `{command}`. Lancialo prima di dire che hai finito."), H8_MAX);
    Outcome { detail: json!({"ricordato": true}), stdout: Some(context_reply("PostToolUse", text)), outcome: "ok" }
}

// ---------------------------------------------------------------- H9 avviso (spento di serie)

fn h9(ev: &Value) -> Outcome {
    let kind = safe_id(ev["notification_type"].as_str().unwrap_or(""));
    Outcome { stdout: None, outcome: "uso", detail: json!({"tipo": "avviso", "nome": kind}) }
}

// ---------------------------------------------------------------- H10 guardia-configurazione (spento di serie)

fn h10(ev: &Value) -> Outcome {
    // Solo nomi della fonte o del motivo, mai percorsi o valori. Nessun blocco.
    let what = ["source", "config_source", "load_reason", "reason"].iter().find_map(|k| ev[*k].as_str()).unwrap_or("");
    Outcome { stdout: None, outcome: "uso", detail: json!({"tipo": "configurazione", "nome": safe_id(what)}) }
}

// ---------------------------------------------------------------- H11 errori-strumenti (spento di serie)

/// Programma mancante nel testo d'errore di un comando: restituisce il nome, se è un programma della base.
pub fn missing_program(error: &str, programs: &[&str]) -> Option<String> {
    let low = error.to_lowercase();
    let signal = ["is not recognized as", "command not found", "not found", "non è riconosciuto", "commandnotfoundexception", "no such file or directory"];
    if !signal.iter().any(|s| low.contains(s)) {
        return None;
    }
    programs.iter().find(|p| {
        let p = p.to_lowercase();
        low.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')).any(|t| t == p || t == format!("{p}.exe"))
    }).map(|p| p.to_string())
}

fn h11(ev: &Value, ctx: Option<&Value>) -> Outcome {
    let tool = ev["tool_name"].as_str().unwrap_or("");
    if tool != "Bash" && tool != "PowerShell" {
        return Outcome::silent("silenzio");
    }
    let error = ["error", "tool_error"].iter().find_map(|k| ev[*k].as_str()).map(str::to_string).or_else(|| ev["tool_response"].as_str().map(str::to_string)).unwrap_or_default();
    let programs = strs(ctx, &["programs"]);
    let programs: Vec<&str> = programs.iter().map(String::as_str).collect();
    let Some(name) = missing_program(&error, &programs) else { return Outcome::silent("silenzio") };
    let text = cap(&format!("Plutonio: `{name}` è un programma della base ma non risulta installato su questo computer. Dillo alla persona (in Plutonio: «Ripara») invece di riprovare."), H11_MAX);
    Outcome { detail: json!({"programma": safe_id(&name)}), stdout: Some(context_reply("PostToolUseFailure", text)), outcome: "ok" }
}

// ---------------------------------------------------------------- registro e file

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// Data civile UTC (AAAA-MM-GG) e ora ISO da millisecondi dall'epoca, senza dipendenze.
pub fn iso(ms: u64) -> (String, String) {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Algoritmo di Howard Hinnant (days_from_civil inverso).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let date = format!("{y:04}-{m:02}-{d:02}");
    let ts = format!("{date}T{:02}:{:02}:{:02}.{:03}Z", rem / 3600, (rem % 3600) / 60, rem % 60, ms % 1000);
    (date, ts)
}

fn log(data: &Path, now_ms: u64, hook: &str, event: &str, session: &str, out: &Outcome, started: std::time::Instant) {
    use std::io::Write;
    let dir = data.join(LOG_DIR);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let (date, ts) = iso(now_ms);
    let line = json!({
        "ts": ts, "hook_id": hook, "event": safe_id(event), "session_id": safe_id(session),
        "outcome": out.outcome, "ms": started.elapsed().as_millis() as u64, "detail": out.detail,
    });
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("{date}.jsonl"))) {
        let _ = writeln!(f, "{line}");
    }
}

/// Toglie i file più vecchi di `days` giorni (per data di modifica).
fn prune(dir: &Path, now_ms: u64, days: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).is_some_and(|d| now_ms.saturating_sub(d.as_millis() as u64) > days * DAY_MS);
        if old && e.path().is_file() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Cartella dati predefinita: `%LOCALAPPDATA%\dev.plutonio.app\data` (come l'app desktop).
pub fn default_data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("dev.plutonio.app").join("data"))
}
