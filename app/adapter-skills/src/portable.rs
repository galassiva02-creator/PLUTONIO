//! Regole P: una skill nel formato aperto Agent Skills (https://agentskills.io/specification, letta il
//! 7 dicembre 2026). Le parti che solo Claude Code capisce si segnalano; non si riscrivono di nascosto:
//! ogni modifica fatta all'esportazione finisce nell'elenco `changes`.
use plutonio_import::text::{split_frontmatter, Frontmatter};
use serde_json::{json, Map, Value};

pub const RULES_VERSION: &str = "2026-12-07.1";

/// Campi dell'intestazione previsti dal formato aperto.
pub const SPEC_FIELDS: [&str; 6] = ["name", "description", "license", "compatibility", "metadata", "allowed-tools"];

/// Campi dell'intestazione che legge solo Claude Code (https://code.claude.com/docs/en/skills, letta il 7 dicembre 2026).
const CLAUDE_ONLY_FIELDS: [&str; 14] = [
    "when_to_use", "argument-hint", "arguments", "disable-model-invocation", "user-invocable", "disallowed-tools",
    "model", "effort", "context", "agent", "background", "hooks", "paths", "shell",
];

/// Testi del corpo che hanno senso solo dentro Claude Code.
/// Sostituzioni di testo di Claude Code, stessa pagina ufficiale: altrove restano scritte così come sono.
const CLAUDE_ONLY_MARKERS: [(&str, &str); 9] = [
    ("${CLAUDE_PLUGIN_ROOT}", "variabile dei plugin di Claude Code"),
    ("${CLAUDE_PLUGIN_DATA}", "variabile dei plugin di Claude Code"),
    ("${CLAUDE_SKILL_DIR}", "variabile delle skill di Claude Code"),
    ("${CLAUDE_PROJECT_DIR}", "variabile di Claude Code"),
    ("${CLAUDE_SESSION_ID}", "variabile di Claude Code"),
    ("${CLAUDE_EFFORT}", "variabile di Claude Code"),
    ("$ARGUMENTS", "argomenti passati con /nome-skill in Claude Code"),
    ("CLAUDE.md", "file di istruzioni di Claude Code"),
    ("TodoWrite", "strumento di Claude Code"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub rule: &'static str,
    pub severity: &'static str,
    pub message: String,
    pub path: Option<String>,
}

impl Finding {
    fn new(rule: &'static str, severity: &'static str, message: impl Into<String>, path: Option<&str>) -> Self {
        Finding { rule, severity, message: message.into(), path: path.map(str::to_string) }
    }
    pub fn to_json(&self) -> Value {
        let mut v = json!({"rule": self.rule, "severity": self.severity, "message": self.message});
        if let Some(p) = &self.path {
            v["path"] = json!(p);
        }
        v
    }
}

/// Nome valido nel formato aperto: 1–64, minuscole, cifre, trattini; niente trattino iniziale, finale o doppio.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 64
        && n.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !n.starts_with('-')
        && !n.ends_with('-')
        && !n.contains("--")
}

#[derive(Debug, Clone)]
pub struct Checked {
    pub skill_name: String,
    pub verdict: &'static str,
    pub findings: Vec<Finding>,
    /// `SKILL.md` pronto per l'esportazione (con le sole aggiunte elencate in `changes`).
    pub skill_md: Option<Vec<u8>>,
    pub changes: Vec<String>,
}

impl Checked {
    pub fn errors(&self) -> usize {
        self.findings.iter().filter(|f| f.severity == "error").count()
    }
    pub fn report(&self, version_id: &str) -> Value {
        let runtime = |ok: &'static str| if self.errors() > 0 { "unknown" } else { ok };
        let others = if self.findings.iter().any(|f| f.severity == "warning") { "works_with_limits" } else { "works" };
        json!({
            "schema_version": "0.1",
            "version_id": version_id,
            "skill_name": self.skill_name,
            "verdict": self.verdict,
            "rules_version": RULES_VERSION,
            "findings": self.findings.iter().map(Finding::to_json).collect::<Vec<_>>(),
            "runtimes": {"claude_code": "works", "gemini_cli": runtime(others), "codex": runtime(others)},
        })
    }
}

/// Controlla i file di una skill. `folder` è il nome della cartella di origine, `license` la licenza verificata
/// dalla Fase 3 (`unknown` se non c'è). `files`: percorso relativo alla cartella → contenuto.
pub fn check(folder: &str, license: &str, files: &[(String, Vec<u8>)]) -> Checked {
    let mut f: Vec<Finding> = vec![];
    let mut changes: Vec<String> = vec![];
    let Some((_, md)) = files.iter().find(|(p, _)| p == "SKILL.md") else {
        f.push(Finding::new("P-01", "error", "Manca il file SKILL.md: non è una skill nel formato aperto.", None));
        return Checked { skill_name: folder.to_string(), verdict: "host_specific", findings: f, skill_md: None, changes };
    };
    let text = String::from_utf8_lossy(md).into_owned();
    let (fm, body) = split_frontmatter(&text);
    let map: Map<String, Value> = match &fm {
        Frontmatter::Parsed(m) => m.clone(),
        Frontmatter::Absent => {
            f.push(Finding::new("P-02", "error", "SKILL.md non comincia con l'intestazione YAML (---) richiesta dal formato aperto.", Some("SKILL.md")));
            Map::new()
        }
        Frontmatter::Invalid(why) => {
            f.push(Finding::new("P-02", "error", format!("L'intestazione di SKILL.md non si legge: {why}."), Some("SKILL.md")));
            Map::new()
        }
    };
    let parsed = matches!(fm, Frontmatter::Parsed(_));
    let mut added: Vec<String> = vec![];

    // P-03 nome.
    let declared = fm.str("name");
    let name = match &declared {
        Some(n) if valid_name(n) && n == folder => n.clone(),
        Some(n) if valid_name(n) => {
            changes.push(format!("cartella esportata chiamata «{n}» come il campo name (in origine «{folder}»)"));
            n.clone()
        }
        Some(n) => {
            f.push(Finding::new("P-03", "error", format!("Il nome «{n}» non è valido nel formato aperto (solo minuscole, cifre e trattini, al massimo 64)."), Some("SKILL.md")));
            n.clone()
        }
        None if valid_name(folder) && parsed => {
            added.push(format!("name: {folder}"));
            changes.push(format!("aggiunto il campo name = «{folder}» (in Claude Code il nome veniva dalla cartella)"));
            folder.to_string()
        }
        None => {
            f.push(Finding::new("P-03", "error", format!("Manca il campo name e il nome della cartella «{folder}» non è valido nel formato aperto."), Some("SKILL.md")));
            folder.to_string()
        }
    };

    // P-04 descrizione.
    match fm.str("description") {
        None => f.push(Finding::new("P-04", "error", "Manca la descrizione (campo description), obbligatoria nel formato aperto.", Some("SKILL.md"))),
        Some(d) if d.chars().count() > 1024 => f.push(Finding::new("P-04", "error", "La descrizione supera i 1024 caratteri del formato aperto.", Some("SKILL.md"))),
        Some(_) => {}
    }
    if let Some(c) = fm.str("compatibility") {
        if c.chars().count() > 500 {
            f.push(Finding::new("P-04", "error", "Il campo compatibility supera i 500 caratteri del formato aperto.", Some("SKILL.md")));
        }
    }
    if let Some(m) = map.get("metadata") {
        let ok = m.as_object().is_some_and(|o| o.values().all(Value::is_string));
        if !ok {
            f.push(Finding::new("P-04", "error", "Il campo metadata deve essere una mappa di testi.", Some("SKILL.md")));
        }
    }

    // P-05 licenza (regola L-01 della Fase 3: licenza ignota = niente ridistribuzione).
    if license == "unknown" || license.trim().is_empty() {
        f.push(Finding::new("P-05", "error", "Licenza ignota: la skill non si può ridistribuire né esportare (regola L-01).", None));
    } else if fm.str("license").is_none() && parsed {
        added.push(format!("license: {}", yaml_scalar(license)));
        changes.push(format!("aggiunto il campo license = «{license}» (licenza verificata da Plutonio)"));
    }

    // P-06 campi letti solo da Claude Code; altri campi fuori dal formato.
    for k in map.keys() {
        if SPEC_FIELDS.contains(&k.as_str()) {
            continue;
        }
        if CLAUDE_ONLY_FIELDS.contains(&k.as_str()) {
            f.push(Finding::new("P-06", "warning", format!("Il campo «{k}» lo legge solo Claude Code: negli altri programmi viene ignorato."), Some("SKILL.md")));
        } else {
            f.push(Finding::new("P-06", "warning", format!("Il campo «{k}» non fa parte del formato aperto: gli altri programmi potrebbero ignorarlo."), Some("SKILL.md")));
        }
    }
    if map.contains_key("allowed-tools") {
        f.push(Finding::new("P-06", "info", "Il campo allowed-tools è sperimentale nel formato aperto: il supporto varia fra i programmi.", Some("SKILL.md")));
    }

    // P-07 testi che hanno senso solo in Claude Code.
    for (path, bytes) in files {
        if !(path.ends_with(".md") || path.ends_with(".txt")) {
            continue;
        }
        let t = String::from_utf8_lossy(bytes);
        for (m, why) in CLAUDE_ONLY_MARKERS {
            if t.contains(m) {
                f.push(Finding::new("P-07", "warning", format!("Contiene «{m}» ({why}): fuori da Claude Code non funziona."), Some(path)));
            }
        }
    }

    // P-08 riferimenti fuori dalla cartella; P-09 lunghezza consigliata.
    if body.contains("../") {
        f.push(Finding::new("P-08", "error", "SKILL.md rimanda a file fuori dalla propria cartella (../): non si porta così com'è.", Some("SKILL.md")));
    }
    if body.lines().count() > 500 {
        f.push(Finding::new("P-09", "info", "SKILL.md supera le 500 righe consigliate dal formato aperto.", Some("SKILL.md")));
    }
    if let Some(l) = fm.str("license") {
        f.push(Finding::new("P-05", "info", format!("Licenza dichiarata nella skill: {l}."), Some("SKILL.md")));
    }

    let errors = f.iter().filter(|x| x.severity == "error").count();
    let warnings = f.iter().filter(|x| x.severity == "warning").count();
    // Senza prova vera negli altri programmi, con avvisi la portabilità resta da confermare (blueprint §11).
    let verdict = if errors > 0 { "host_specific" } else if warnings > 0 { "unknown" } else { "cross_agent" };
    let skill_md = if errors == 0 { Some(with_added(&text, &added)) } else { None };
    Checked { skill_name: name, verdict, findings: f, skill_md, changes }
}

/// Aggiunge righe in fondo all'intestazione, senza toccare il resto del file.
fn with_added(text: &str, added: &[String]) -> Vec<u8> {
    if added.is_empty() {
        return text.as_bytes().to_vec();
    }
    let start = text.find("---").unwrap_or(0) + 3;
    let rest = &text[start..];
    let close = rest.find("\n---").map(|i| start + i + 1).unwrap_or(start);
    let mut out = String::with_capacity(text.len() + 64);
    out.push_str(&text[..close]);
    for a in added {
        out.push_str(a);
        out.push('\n');
    }
    out.push_str(&text[close..]);
    out.into_bytes()
}

/// Valore YAML sicuro per una riga `chiave: valore`.
fn yaml_scalar(s: &str) -> String {
    if s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'+' | b' ')) && !s.starts_with(' ') {
        s.to_string()
    } else {
        Value::String(s.to_string()).to_string()
    }
}
