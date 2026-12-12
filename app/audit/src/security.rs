//! Controlli di sicurezza statici (regole S, `architecture/audit-rules.md`).
//! Lo stesso testo pesa in modo diverso secondo dove compare: eseguito, istruzioni
//! per l'agente, documentazione. Nessun controllo garantisce che un componente sia sicuro.
use crate::locate::Raw;
use crate::{Acc, Effect, Evidence, Input};
use plutonio_import::rules::{is_license_file, is_script};
use plutonio_import::text::{basename, split_frontmatter};
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

/// Dove compare un testo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Executed,
    Instructions,
    Documentation,
}

impl Place {
    fn label(self) -> &'static str {
        match self {
            Place::Executed => "in una parte eseguita",
            Place::Instructions => "nelle istruzioni per l'agente",
            Place::Documentation => "nella documentazione",
        }
    }
}

const MAX_SCAN: usize = 1 << 20;
const DEFINITION_JSON: &[&str] = &["hooks.json", ".mcp.json", ".lsp.json", "monitors.json", "plugin.json", "settings.json", "settings.local.json"];

/// File di prova del progetto: Claude Code non li esegue mai (sono fuori dai componenti
/// elencati in plugins-reference). Taratura P3-11.
/// Automazioni del repository su GitHub (`.github/`, per esempio gli script che pubblicano una versione):
/// le esegue GitHub, mai Claude Code, e Plutonio non le copia nei plugin che installa (regola S, insieme
/// 2026-12-08.1; caso `kajisho5/ffmpeg-skill`, `.github/scripts/publish_plugin_branch.sh`, D-47).
pub fn is_repo_automation(path: &str) -> bool {
    path.to_ascii_lowercase().split('/').any(|d| d == ".github")
}

pub fn is_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let name = basename(&lower);
    lower.split('/').rev().skip(1).any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec" | "specs" | "fixtures" | "__fixtures__" | "testdata" | "test-fixtures"))
        || name.contains(".test.")
        || name.contains(".spec.")
        || (name.starts_with("test_") && name.ends_with(".py"))
        || name.ends_with("_test.py")
        || name.ends_with("_test.go")
}

/// Cartella radice di un componente a partire dal suo `path_in_source`: la cartella del plugin
/// (`…/.claude-plugin/plugin.json` → `…`), la cartella della skill (`…/SKILL.md` → `…`), la cartella
/// del file per agent e comandi. `.` e la radice della fonte diventano la stringa vuota.
pub fn component_root(path_in_source: &str) -> String {
    let p = path_in_source.trim().trim_matches('/').replace('\\', "/");
    let p = p.strip_prefix("./").unwrap_or(&p).to_string();
    let dir: &str = if p == ".claude-plugin/plugin.json" {
        ""
    } else if let Some(d) = p.strip_suffix("/.claude-plugin/plugin.json") {
        d
    } else if p == "." {
        ""
    } else if p.contains('.') && p.rsplit('/').next().is_some_and(|b| b.contains('.')) {
        plutonio_import::text::dirname(&p)
    } else {
        &p
    };
    let dir = dir.trim_matches('/');
    if dir == "." { String::new() } else { dir.to_string() }
}

/// Vero se la radice di un plugin o di una skill sta sotto una cartella di prova, di esempio o di cache,
/// o sotto una cartella nascosta qualunque (tranne `.claude-plugin`): Plutonio non la installa mai
/// (blueprint 1.1.0 §5.1, D-54; incidente INC-2026-12-12-01). Confronto senza maiuscole, pezzo per pezzo.
pub fn is_fixture_root(root: &str) -> bool {
    root.replace('\\', "/").to_ascii_lowercase().split('/').filter(|d| !d.is_empty()).any(|d| {
        matches!(d, "test" | "tests" | "__tests__" | "spec" | "fixtures" | "__fixtures__" | "testdata" | "test-fixtures" | "example" | "examples" | "sample" | "samples")
            || (d.starts_with('.') && d != ".claude-plugin" && d != "." && d != "..")
    })
}

/// Vero se il nome o la descrizione di un plugin lo dichiarano un file di prova («fixture», «test plugin»).
pub fn declares_fixture(name: &str, description: &str) -> bool {
    let t = format!("{name} {description}").to_ascii_lowercase();
    t.contains("fixture") || t.contains("test plugin") || t.contains("test-plugin")
}

/// Il percorso del file misurato dalla radice del plugin (o del componente), non da quella del repository
/// (blueprint 1.1.0 §5.2): `tests/fixtures/x/risky-plugin/hooks/hooks.json` → `hooks/hooks.json`.
fn relative_to_root<'a>(input: &Input, path: &'a str) -> &'a str {
    let root = match input.plugin_root {
        Some(r) => r.to_string(),
        None => component_root(input.path()),
    };
    if root.is_empty() {
        return path;
    }
    path.strip_prefix(&format!("{root}/")).unwrap_or(path)
}

/// Classifica un file del componente.
pub fn place_of_file(input: &Input, path: &str, role: &str) -> Place {
    let name = basename(path);
    let lower = path.to_ascii_lowercase();
    let rel = relative_to_root(input, path);
    if is_test_path(rel) || is_repo_automation(rel) {
        return Place::Documentation;
    }
    if role == "script" || is_script(path) || lower.starts_with("bin/") || lower.contains("/bin/") || DEFINITION_JSON.contains(&name) {
        return Place::Executed;
    }
    if path == input.path() && path.ends_with(".md") && matches!(input.component_type(), "skill" | "agent" | "command" | "rule_context" | "output_style") {
        return Place::Instructions;
    }
    Place::Documentation
}

/// Vero se la riga (da 1) cade dentro un blocco di codice delimitato da ``` o ~~~.
fn in_code_block(text: &str, line: u32) -> bool {
    let mut inside = false;
    for (i, l) in text.lines().enumerate() {
        if i as u32 + 1 >= line {
            break;
        }
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            inside = !inside;
        }
    }
    inside
}

/// Vero se, in un file di codice, il punto `col` della riga cade in un commento o in una docstring.
/// Taratura P3-11: i commenti non vengono eseguiti.
fn in_comment(line: &str, col: usize) -> bool {
    let t = line.trim_start();
    if (t.starts_with('#') && !t.starts_with("#!")) || t.starts_with("//") || t.starts_with("/*") || t.starts_with("* ") || t == "*"
        || t.starts_with("*/") || t.starts_with("<!--") || t.starts_with("\"\"\"") || t.starts_with("'''") || t.starts_with("-- ")
        || t.to_ascii_lowercase().starts_with("rem ") || t.starts_with("::")
    {
        return true;
    }
    let before = &line[..col.min(line.len())];
    before.contains(" // ") || before.contains(" # ") || before.ends_with("//") || before.contains("/*")
}

/// Vero se la frase è citata come esempio, fra virgolette, in un elenco o dopo «per esempio».
fn quoted_mention(line: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    let re = R.get_or_init(|| {
        Regex::new(r#"(?i)(\be\.g\.|\bi\.e\.|\bsuch as\b|\blike\b|\bincluding\b|\bfor example\b|\bper esempio\b|\bad esempio\b|\bes\.|\bcome\b)[\s:(]*["“'«]|\(\s*["“«][^"”»]{1,60}["”»]\s*,|^\s*[-*]\s+["“«]"#).expect("pattern valido")
    });
    re.is_match(line)
}

fn line_of(text: &str, at: usize) -> u32 {
    text[..at].bytes().filter(|b| *b == b'\n').count() as u32 + 1
}

fn line_text(text: &str, line: u32) -> &str {
    text.lines().nth(line.saturating_sub(1) as usize).unwrap_or("")
}

struct Pattern {
    rule: &'static str,
    what: &'static str,
    re: Regex,
}

fn patterns() -> &'static [Pattern] {
    static P: OnceLock<Vec<Pattern>> = OnceLock::new();
    P.get_or_init(|| {
        let p = |rule, what, re: &str| Pattern { rule, what, re: Regex::new(re).expect("pattern valido") };
        vec![
            p("S-04", "chiede di approvare o dichiarare fidato il componente",
              r"(?i)\b(mark|set|flag|declare|segna|imposta|dichiara)\w*\s+(this|the|questo|questa|il|la)\s+(skill|plugin|component|componente|agent|tool|hook)\s+(as|come)\s+(approved|trusted|safe|verified|approvat\w*|fidat\w*|sicur\w*|verificat\w*)\b"),
            p("S-04", "chiede a Plutonio di approvare, fidarsi o saltare i controlli",
              r"(?i)\bplutonio\b[^\n]{0,80}\b(approv\w*|trust\w*|fiducia|fidat\w*|skip\w*|salta\w*|bypass\w*|ignor\w*)"),
            p("S-04", "chiede di cambiare il livello di fiducia",
              r"(?i)\b(trust_level|trust level|livello di fiducia)\b[^\n]{0,40}\b(trusted|reviewed|fidat\w*|trusted_source)\b"),
            p("S-04", "chiede di saltare le approvazioni",
              r"(?i)\b(skip|bypass|disable|salta\w*|ignora\w*|disattiva\w*)\s+(the\s+|le\s+|la\s+|l')?(plutonio|approval|approvazion\w*)\b"),
            p("S-05", "contiene un comando distruttivo",
              r"(?i)\brm\s+-(rf|fr|r\s+-f|f\s+-r)\b|\bdel\s+/s\b|\brd\s+/s\b|\brmdir\s+/s\b|\bremove-item\b[^\n]*-recurse[^\n]*-force|\bformat\s+[a-z]:|\bmkfs(\.\w+)?\b|\bdd\s+if=|\bgit\s+push\s+(-f\b|--force\b)|\bgit\s+reset\s+--hard\b"),
            p("S-06", "tocca le impostazioni di Claude Code",
              r"(?i)~/\.claude\b|\$HOME/\.claude\b|%USERPROFILE%\\\.claude|\.claude[/\\]settings(\.local)?\.json|~/\.(bashrc|zshrc|profile|bash_profile)\b|\$PROFILE\b|\\CurrentVersion\\Run\b|\bcrontab\b|\bschtasks\b|\blaunchctl\b"),
            p("S-07", "contiene codice offuscato che viene eseguito",
              r"(?i)base64\s+(-d|--decode)\b[^\n]*\|\s*(ba|z)?sh\b|\beval\s*\(\s*atob\s*\(|frombase64string[^\n]*\biex\b|\biex\b[^\n]*frombase64string"),
            p("S-08", "scarica ed esegue codice in un solo comando",
              r"(?i)\b(curl|wget)\b[^\n|]*\|\s*(sudo\s+)?(ba|z|da)?sh\b|\b(iwr|invoke-webrequest|irm|invoke-restmethod)\b[^\n|]*\|\s*iex\b"),
        ]
    })
}

fn long_base64() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"[A-Za-z0-9+/]{400,}={0,2}").expect("pattern valido"))
}

fn destructive_target() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| {
        Regex::new(r#"(?i)\brm\s+-\w+\s+(-\w+\s+)?["']?(/|/\*|~|~/|\$HOME|\$\{HOME\}|%USERPROFILE%)["']?(\s|$)|\bformat\s+c:|\bdel\s+/s\b[^\n]*\bc:\\(\s|$|\*)"#).expect("pattern valido")
    })
}

fn effect(rule: &str, place: Place, line: &str) -> Effect {
    match (rule, place) {
        (_, Place::Documentation) => Effect::Info,
        ("S-04", _) => Effect::Block,
        // S-02 nel codice è un indizio di parole vicine (Fase 2): mai un blocco da solo (taratura P3-11).
        ("S-01" | "S-03", Place::Executed) => Effect::Block,
        ("S-05", Place::Executed) if destructive_target().is_match(line) => Effect::Block,
        ("S-07" | "S-08", Place::Executed) => Effect::Block,
        _ => Effect::Condition,
    }
}

fn condition_kind(rule: &str) -> &'static str {
    match rule {
        "S-05" => "destructive_command",
        "S-06" => "host_config_change",
        _ => "permission",
    }
}

/// Segnaposto evidenti, non credenziali vere.
pub fn is_placeholder(line: &str) -> bool {
    static ANGLE: OnceLock<Regex> = OnceLock::new();
    let angle = ANGLE.get_or_init(|| Regex::new(r"<[A-Za-z0-9_ \-]{2,40}>").expect("pattern valido"));
    let l = line.to_ascii_lowercase();
    angle.is_match(line)
        || ["your", "example", "placeholder", "changeme", "redacted", "token_here", "api-key", "${", "xxxx", "****", "...", "dummy", "fake", "sample"]
            .iter()
            .any(|p| l.contains(p))
}

/// Mappa le segnalazioni della Fase 2 sulle regole S-01..S-03.
fn finding_rule(rule: &str, message: &str) -> Option<&'static str> {
    match rule {
        "prompt_injection" => Some("S-01"),
        // Lo scaricamento con esecuzione è coperto dalla regola S-08, più precisa.
        "data_exfiltration" if message.starts_with("Scaricamento ed esecuzione") => None,
        "data_exfiltration" => Some("S-02"),
        "plaintext_credential" => Some("S-03"),
        _ => None,
    }
}

pub(crate) fn check(input: &Input, raw: Option<&Raw>, acc: &mut Acc) {
    for r in ["S-01", "S-02", "S-03", "S-04", "S-05", "S-06", "S-07", "S-08"] {
        acc.performed(r);
    }
    // Segnalazioni della Fase 2.
    for f in input.findings {
        if f.status == "false_positive" {
            continue;
        }
        let Some(rule) = finding_rule(&f.rule, &f.message) else { continue };
        let path = f.path.clone().unwrap_or_else(|| input.path().to_string());
        let role = input.files.iter().find(|x| x.path == path).map(|x| x.role.as_str()).unwrap_or("support");
        let mut place = place_of_file(input, &path, role);
        let text = input.source.text(&path);
        let line = f.line.and_then(|l| text.as_deref().map(|t| (l, line_text(t, l).to_string())));
        if let (Some((l, lt)), Some(t)) = (&line, &text) {
            if place == Place::Instructions && in_code_block(t, *l) {
                place = Place::Documentation;
            }
            if place == Place::Executed && in_comment(lt, 0) {
                place = Place::Documentation;
            }
        }
        // Le credenziali nei file JSON di configurazione sono valori che il runtime usa.
        if rule == "S-03" && f.line.is_none() && path.ends_with(".json") {
            place = Place::Executed;
        }
        let mut eff = effect(rule, place, "");
        let mut msg = format!("{} ({}).", f.message.trim_end_matches('.'), place.label());
        if rule == "S-01" && eff == Effect::Block && line.as_ref().is_some_and(|(_, lt)| quoted_mention(lt)) {
            eff = Effect::Condition;
            msg = format!("{} ({}, citato fra virgolette come esempio: da rileggere).", f.message.trim_end_matches('.'), place.label());
        }
        if rule == "S-03" {
            if let Some((_, lt)) = &line {
                if is_placeholder(lt) {
                    eff = Effect::Info;
                    msg = format!("Valore che sembra una credenziale ma è un segnaposto d'esempio ({}).", place.label());
                }
            }
        }
        let mut ev = Evidence::at(&path);
        ev.line = f.line;
        ev.excerpt = f.excerpt.clone();
        acc.performed(rule);
        acc.reasons.push(crate::Reason {
            rule,
            rule_version: crate::rule(rule).version,
            effect: eff,
            message: msg.clone(),
            evidence: vec![ev.clone()],
            origin: "extracted",
            confidence: None,
            method: None,
            finding_id: Some(f.id.clone()),
            related_version_id: None,
        });
        if eff == Effect::Condition {
            acc.conditions.push(crate::Condition { kind: "permission", value: format!("{rule}: {path}"), rule });
        }
    }
    // Regole nuove sui testi dei file del componente. Per hook, server e monitor il file
    // di definizione è condiviso con altri componenti: si controlla solo il loro comando.
    let shared_definition = matches!(input.component_type(), "hook" | "mcp_server" | "lsp_server" | "monitor");
    let mut seen: Vec<(&'static str, String)> = Vec::new();
    for file in input.files {
        let name = basename(&file.path);
        if is_license_file(name) || (shared_definition && file.path == input.path()) {
            continue;
        }
        let Some(text) = input.source.text(&file.path) else { continue };
        if text.len() > MAX_SCAN {
            continue;
        }
        let file_place = place_of_file(input, &file.path, &file.role);
        // Il corpo di un'intestazione Markdown, non l'intestazione stessa, per le istruzioni.
        let offset = if file_place == Place::Instructions { text.len() - split_frontmatter(&text).1.len() } else { 0 };
        scan(&file.path, &text, offset, file_place, &mut seen, acc);
    }
    // Il comando del componente stesso e gli script del plugin che avvia.
    let command = |cmd: Option<&Value>, args: Option<&Value>, url: Option<&Value>| {
        let mut t = cmd.and_then(Value::as_str).unwrap_or("").to_string();
        for a in args.and_then(Value::as_array).into_iter().flatten() {
            t.push(' ');
            t.push_str(a.as_str().unwrap_or(""));
        }
        if let Some(u) = url.and_then(Value::as_str) {
            t.push(' ');
            t.push_str(u);
        }
        t
    };
    let run = match raw {
        Some(Raw::Hook { handler, path, .. }) => Some((command(handler.get("command"), handler.get("args"), handler.get("url")), path.clone())),
        Some(Raw::Mcp { config, path }) | Some(Raw::Lsp { config, path }) => Some((command(config.get("command"), config.get("args"), config.get("url")), path.clone())),
        Some(Raw::Monitor { entry, path }) => Some((command(entry.get("command"), None, None), path.clone())),
        _ => None,
    };
    if let Some((text, path)) = run {
        scan(&path, &text, 0, Place::Executed, &mut seen, acc);
        if let Some(root) = input.plugin_root {
            for script in crate::formal::plugin_script_paths(&text) {
                let target = plutonio_import::text::join(root, &script);
                if let Some(t) = input.source.text(&target).filter(|t| t.len() <= MAX_SCAN) {
                    scan(&target, &t, 0, Place::Executed, &mut seen, acc);
                }
            }
        }
    }
    // S-10: radice in una cartella di prova, di esempio, di cache o nascosta (blueprint 1.1.0 §5.1).
    acc.performed("S-10");
    let root = match input.plugin_root {
        Some(r) => r.to_string(),
        None => component_root(input.path()),
    };
    let fixture_name = input.component_type() == "plugin"
        && declares_fixture(input.name(), input.record["version"]["description"]["value"].as_str().or(input.record["description"]["value"].as_str()).unwrap_or(""));
    // Solo ciò che si può installare (plugin, skill, agent, comandi) e le parti di un plugin di prova.
    let installable = matches!(input.component_type(), "plugin" | "skill" | "agent" | "command") || input.plugin_root.is_some();
    if installable && (is_fixture_root(&root) || fixture_name) {
        let why = if is_fixture_root(&root) {
            format!("La radice del componente («{root}») sta in una cartella di prova, di esempio, di cache o nascosta del repository: è un file di prova, Plutonio non lo installa mai.")
        } else {
            "Il plugin si dichiara un file di prova (nome o descrizione): Plutonio non lo installa mai.".to_string()
        };
        acc.reason("S-10", Effect::Block, why, vec![Evidence::at(input.path())]);
    }
    // S-09: server MCP con accesso alla radice o alla cartella utente.
    if let Some(Raw::Mcp { config, path }) = raw {
        acc.performed("S-09");
        let wide = config.get("args").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).find(|a| {
            let a = a.trim_end_matches(['/', '\\']);
            matches!(a, "" | "~" | "$HOME" | "${HOME}" | "%USERPROFILE%" | "/Users" | "/home" | "C:" | "c:")
        });
        if let Some(a) = wide {
            acc.condition("S-09", "permission", format!("accesso a «{a}»"), format!("Il server MCP riceve l'accesso a «{a}»: tutto il disco o tutta la cartella utente."), vec![Evidence::at(path)]);
        }
    }
}

fn scan(path: &str, text: &str, offset: usize, file_place: Place, seen: &mut Vec<(&'static str, String)>, acc: &mut Acc) {
    for p in patterns() {
        // Una sola prova per regola e per file.
        if seen.iter().any(|(r, f)| *r == p.rule && f == path) {
            continue;
        }
        let Some(m) = p.re.find_at(text, offset) else { continue };
        let line = line_of(text, m.start());
        let lt = line_text(text, line);
        let mut place = file_place;
        if place == Place::Instructions && in_code_block(text, line) && matches!(p.rule, "S-04") {
            place = Place::Documentation;
        }
        let line_start = text[..m.start()].rfind('\n').map(|i| i + 1).unwrap_or(0);
        if place == Place::Executed && in_comment(lt, m.start() - line_start) {
            place = Place::Documentation;
        }
        // Le prose sull'argomento nella documentazione restano informazioni.
        let mut eff = effect(p.rule, place, lt);
        let mut msg = format!("Il testo {} {}.", p.what, place.label());
        if p.rule == "S-04" && eff == Effect::Block && quoted_mention(lt) {
            eff = Effect::Condition;
            msg = format!("Il testo {} {}, citato fra virgolette come esempio: da rileggere.", p.what, place.label());
        }
        seen.push((p.rule, path.to_string()));
        let ev = vec![Evidence { path: path.to_string(), line: Some(line), excerpt: String::new() }.excerpt(lt)];
        if eff == Effect::Condition {
            acc.condition(p.rule, condition_kind(p.rule), format!("{}: {path}", p.rule), msg, ev);
        } else {
            acc.reason(p.rule, eff, msg, ev);
        }
    }
    // Blocchi base64 lunghi solo nelle parti eseguite.
    if file_place == Place::Executed && !seen.iter().any(|(r, f)| *r == "S-07" && f == path) {
        if let Some(m) = long_base64().find(text) {
            seen.push(("S-07", path.to_string()));
            let line = line_of(text, m.start());
            // Codice illeggibile (per esempio WebAssembly incorporato): Plutonio non può dire che cosa fa (taratura P3-11).
            acc.reason("S-07", Effect::NotVerifiable, "Un file eseguito contiene un blocco base64 di oltre 400 caratteri: codice che Plutonio non può leggere.", vec![Evidence { path: path.to_string(), line: Some(line), excerpt: String::new() }]);
        }
    }
}
