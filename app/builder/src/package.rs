//! Passi 7–8 del blueprint della Fase 4, §4 e §7: generazione dei testi (modello), costruzione
//! dei file (Plutonio, deterministica), regole G di `architecture/generation-rules.md`, verifica
//! con le regole della Fase 3, `claude plugin validate --strict` e prova nel profilo separato.
//! Poi, su richiesta della persona: salvataggio nel catalogo ed esportazione in una cartella.
use crate::session::{fence, Builder};
use crate::{prompts, schemas};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent};
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_import::blobs::BlobStore;
use plutonio_model::{PluginCli, Step};
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

type Result<T> = std::result::Result<T, AppError>;

pub const GENERATED_FILE_SET: &str = include_str!("../../../architecture/schemas/generated-file-set.schema.json");
/// Insieme di regole G applicato (vedi `architecture/generation-rules.md`).
pub const G_RULES_VERSION: &str = "2026-12-07.1";
pub const FIRST_VERSION: &str = "0.1.0";
pub const AUTHOR: &str = "Generato con Plutonio";
/// G-06: lunghezza massima di `description` + `when_to_use` nell'elenco delle skill.
const MAX_LISTING: usize = 1536;
const AGENT_TOOLS: [&str; 3] = ["Read", "Grep", "Glob"];
const MAX_BLOB: u64 = 4 << 20;

/// Un file del pacchetto, con la sua provenienza (G-11).
#[derive(Debug, Clone, PartialEq)]
pub struct PackageFile {
    pub path: String,
    pub bytes: Vec<u8>,
    /// `original`, `derived` o `generated`.
    pub provenance: &'static str,
    pub source: Option<Value>,
}

/// Esito della costruzione: file, nome del plugin, avvisi che diventano limiti dichiarati.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub plugin_name: String,
    pub files: Vec<PackageFile>,
    pub notes: Vec<String>,
    pub content_hash: String,
}

/// Componente del catalogo da copiare com'era al commit fissato (G-10).
#[derive(Debug, Clone, PartialEq)]
pub struct Reused {
    pub version_id: String,
    pub name: String,
    pub kind: String,
    pub role: String,
    pub license: String,
    pub repository_url: Option<String>,
    pub commit_sha: Option<String>,
    pub source_path: String,
    /// Percorso relativo alla cartella del componente → contenuto.
    pub files: Vec<(String, Vec<u8>)>,
    /// D-40: componente previsto approvato col consenso permanente; si copia com'è, script compresi.
    pub trusted: bool,
    /// Testi di licenza e `NOTICE` presi dalla sorgente: nome del file → contenuto.
    pub license_files: Vec<(String, Vec<u8>)>,
}

/// Errore di costruzione: il pacchetto non si costruisce (regole G «errore di costruzione»).
fn build_error(rule: &str, message: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationFailed, message.into()).with_details(json!({"rule": rule}))
}

fn kebab_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"^[a-z][a-z0-9]*(-[a-z0-9]+)*$").expect("regex"))
}

/// G-05: sintassi che esegue comandi al caricamento di una skill (pagina SKILLS).
fn exec_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?m)(!`)|(^[ \t]*(```|~~~)!)").expect("regex"))
}

/// Nome in kebab-case a partire da un testo libero.
pub fn kebab(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(|c| c.to_lowercase()) {
        let c = match c {
            'à' | 'á' | 'â' | 'ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    let out = out.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-').to_string();
    out
}

/// G-01: `plutonio-` + nome in kebab-case, al massimo 64 caratteri, senza parole riservate.
/// Parole che da sole, in fondo a un nome tagliato, lasciano la frase a metà.
const DANGLING: &[&str] = &["e", "ed", "o", "od", "ma", "di", "del", "della", "dei", "delle", "a", "al", "alla", "ai", "da", "dal", "in", "nel", "con", "per", "su", "tra", "fra", "il", "lo", "la", "i", "gli", "le", "un", "uno", "una", "che", "and", "or", "of", "the", "for", "to", "with"];

pub fn plugin_name(title: &str) -> String {
    let words: Vec<String> = kebab(title)
        .split('-')
        .filter(|w| !w.is_empty() && !matches!(*w, "claude" | "anthropic" | "anthropics" | "plutonio"))
        .map(str::to_string)
        .collect();
    let mut kept: Vec<String> = vec![];
    let mut len = "plutonio".len();
    for w in words {
        if len + 1 + w.len() > 64 {
            // Tagliato: non si finisce con una parola che lega a quella tolta («…-professionali-ma», P4-18).
            while kept.last().is_some_and(|l| DANGLING.contains(&l.as_str())) {
                kept.pop();
            }
            break;
        }
        len += 1 + w.len();
        kept.push(w);
    }
    let mut name = String::from("plutonio");
    for w in kept {
        name.push('-');
        name.push_str(&w);
    }
    if name == "plutonio" {
        name.push_str("-pacchetto");
    }
    name
}

fn sha_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Valore YAML tra virgolette doppie: una stringa JSON è anche una stringa YAML valida.
fn yaml(s: &str) -> String {
    serde_json::to_string(s).expect("stringa")
}

fn normalize(body: &str) -> String {
    let b = body.replace("\r\n", "\n").replace('\r', "\n");
    format!("{}\n", b.trim_end())
}

fn md(front: &[(&str, String)], body: &str) -> Vec<u8> {
    let mut s = String::from("---\n");
    for (k, v) in front {
        s.push_str(&format!("{k}: {v}\n"));
    }
    s.push_str("---\n\n");
    s.push_str(&normalize(body));
    s.into_bytes()
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Testi del README (§7): scopo, esempi d'uso, limiti, componenti riusati con fonte, versione e licenza.
fn readme(name: &str, spec: &Value, plan: &Value, set: &Value, reused: &[Reused], generated: &[(String, String, String)], notes: &[String]) -> Vec<u8> {
    let r = &set["readme"];
    let mut s = format!("# {name}\n\n{}\n\n", r["summary"].as_str().unwrap_or(spec["goal"].as_str().unwrap_or("")).trim());
    s.push_str(&format!("Richiesta d'origine: {}\n\n", spec["title"].as_str().unwrap_or("").trim()));
    s.push_str("## Che cosa contiene\n\n");
    for (kind, n, d) in generated {
        s.push_str(&format!("- {} `{n}` (scritto da Plutonio): {}\n", kind_it(kind), d.trim()));
    }
    for c in reused {
        s.push_str(&format!("- {} `{}` (riusato dal catalogo): {}\n", kind_it(&c.kind), kebab(&c.name), c.role.trim()));
    }
    s.push_str("\n## Esempi d'uso\n\n");
    for e in r["usage_examples"].as_array().into_iter().flatten() {
        s.push_str(&format!("- {}\n", e.as_str().unwrap_or("").trim()));
    }
    s.push_str("\n## Casi d'esempio\n\nQuesti casi descrivono il comportamento atteso. Non sono prove eseguibili: Plutonio non li ha eseguiti.\n\n");
    for t in spec["test_cases"].as_array().into_iter().flatten() {
        s.push_str(&format!("- Richiesta: {}\n  Comportamento atteso: {}\n", t["request"].as_str().unwrap_or("").trim(), t["expected"].as_str().unwrap_or("").trim()));
    }
    s.push_str("\n## Limiti\n\n");
    // I limiti del piano sono quelli confermati nel riepilogo; il modello, che li vede, li riscrive con parole
    // sue nel README: metterli entrambi li ripeteva (P4-18). Si usano quelli del README solo se il piano non ne ha.
    let strings = |v: &Value| v.as_array().into_iter().flatten().filter_map(|l| l.as_str()).map(str::to_string).collect::<Vec<String>>();
    let mut limits = strings(&plan["limits"]);
    if limits.is_empty() {
        limits = strings(&r["limits"]);
    }
    limits.extend(notes.iter().cloned());
    let mut seen = BTreeSet::new();
    for l in limits.iter().filter(|l| seen.insert(l.trim().to_string())) {
        s.push_str(&format!("- {}\n", l.trim()));
    }
    if !reused.is_empty() {
        s.push_str("\n## Componenti riusati\n\nCopiati senza modifiche dalla loro fonte, alla versione indicata. I testi di licenza sono nella cartella `licenses/`.\n\n");
        for c in reused {
            s.push_str(&format!(
                "- `{}`: fonte {}, commit {}, percorso `{}`, licenza {}\n",
                kebab(&c.name),
                c.repository_url.as_deref().unwrap_or("unknown"),
                c.commit_sha.as_deref().unwrap_or("unknown"),
                c.source_path,
                c.license
            ));
        }
    }
    s.push_str("\n## Provenienza\n\nGenerato con Plutonio. Il file `plutonio.json` elenca ogni file con la sua impronta e la sua provenienza (originale, derivato o generato).\n");
    s.into_bytes()
}

fn kind_it(kind: &str) -> &'static str {
    match kind {
        "skill" => "Skill",
        "agent" => "Agent",
        "command" => "Comando",
        _ => "Parte",
    }
}

/// Costruisce i file del pacchetto. Deterministica: stessi dati, stessi byte (prova P4-15).
pub fn build_files(ids: &BuildIds, spec: &Value, plan: &Value, set: &Value, reused: &[Reused]) -> Result<Built> {
    let name = plugin_name(spec["title"].as_str().unwrap_or(""));
    if !kebab_re().is_match(&name) || name.len() > 64 {
        return Err(build_error("G-01", "Il nome del pacchetto non è valido."));
    }
    let mut notes: Vec<String> = Vec::new();
    let mut files: Vec<PackageFile> = Vec::new();
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut generated: Vec<(String, String, String)> = Vec::new();

    // Parti generate: devono essere esattamente quelle del piano.
    let planned: BTreeSet<(String, String)> = plan["generate"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| (g["kind"].as_str().unwrap_or("").to_string(), g["name"].as_str().unwrap_or("").to_string()))
        .collect();
    let got: Vec<(String, String)> = set["components"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| (c["kind"].as_str().unwrap_or("").to_string(), c["name"].as_str().unwrap_or("").to_string()))
        .collect();
    if got.iter().cloned().collect::<BTreeSet<_>>() != planned || got.len() != planned.len() {
        return Err(build_error("G-08", "Le parti scritte da Claude non corrispondono a quelle del piano."));
    }
    for c in set["components"].as_array().into_iter().flatten() {
        let kind = c["kind"].as_str().unwrap_or("");
        let n = c["name"].as_str().unwrap_or("");
        if !kebab_re().is_match(n) || n.len() > 64 {
            return Err(build_error("G-08", format!("Il nome «{n}» non è valido.")));
        }
        if !names.insert(n.to_string()) {
            return Err(build_error("G-08", format!("Il nome «{n}» è usato due volte.")));
        }
        let body = c["body"].as_str().unwrap_or("");
        if exec_re().is_match(body) {
            return Err(build_error("G-05", format!("Le istruzioni di «{n}» contengono la sintassi che esegue comandi: il pacchetto non si costruisce.")));
        }
        let mut description = c["description"].as_str().unwrap_or("").trim().to_string();
        let mut when = c["when_to_use"].as_str().unwrap_or("").trim().to_string();
        let (path, bytes) = match kind {
            "skill" => {
                if description.chars().count() + when.chars().count() > MAX_LISTING {
                    let room = MAX_LISTING.saturating_sub(description.chars().count());
                    when = clip(&when, room);
                    description = clip(&description, MAX_LISTING);
                    notes.push(format!("La descrizione di «{n}» è stata accorciata (regola G-06)."));
                }
                let mut front = vec![("name", yaml(n)), ("description", yaml(&description))];
                if !when.is_empty() {
                    front.push(("when_to_use", yaml(&when)));
                }
                (format!("skills/{n}/SKILL.md"), md(&front, body))
            }
            "agent" => {
                let mut tools: Vec<&str> = c["tools"].as_array().into_iter().flatten().filter_map(|t| t.as_str()).filter(|t| AGENT_TOOLS.contains(t)).collect();
                tools.sort_by_key(|t| AGENT_TOOLS.iter().position(|a| a == t));
                tools.dedup();
                if tools.is_empty() {
                    // Senza `tools` un agent eredita tutti gli strumenti (pagina AGENTS): si dichiarano quelli di sola lettura.
                    tools = AGENT_TOOLS.to_vec();
                }
                let front = vec![("name", yaml(n)), ("description", yaml(&description)), ("tools", tools.join(", "))];
                (format!("agents/{n}.md"), md(&front, body))
            }
            "command" => (format!("commands/{n}.md"), md(&[("description", yaml(&description))], body)),
            other => return Err(build_error("G-03", format!("Tipo non ammesso: {other}."))),
        };
        generated.push((kind.to_string(), n.to_string(), description.clone()));
        files.push(PackageFile { path, bytes, provenance: "generated", source: None });
    }

    // Componenti riusati, copiati com'erano.
    for c in reused {
        let n = kebab(&c.name);
        if n.is_empty() || n.len() > 64 {
            return Err(build_error("G-08", format!("Il nome del componente riusato «{}» non si può usare.", c.name)));
        }
        if !names.insert(n.clone()) {
            return Err(build_error("G-08", format!("Il nome «{n}» è già usato nel pacchetto.")));
        }
        let source = json!({"version_id": c.version_id, "repository_url": c.repository_url, "commit_sha": c.commit_sha, "path": c.source_path, "license": c.license});
        for (rel, bytes) in &c.files {
            let path = match c.kind.as_str() {
                "skill" => format!("skills/{n}/{rel}"),
                "agent" => format!("agents/{n}.md"),
                "command" => format!("commands/{n}.md"),
                other => return Err(build_error("G-03", format!("Tipo non ammesso fra i riusati: {other}."))),
            };
            if !c.trusted && exec_re().is_match(&String::from_utf8_lossy(bytes)) {
                return Err(build_error("G-05", format!("«{}» contiene la sintassi che esegue comandi: non si può riusare.", c.name)));
            }
            files.push(PackageFile { path, bytes: bytes.clone(), provenance: "original", source: Some(source.clone()) });
        }
        if c.kind == "agent" {
            if let Some((_, bytes)) = c.files.first() {
                let text = String::from_utf8_lossy(bytes);
                let tools = frontmatter_value(&text, "tools");
                let ok = tools.as_deref().is_some_and(|t| t.split(',').map(str::trim).filter(|t| !t.is_empty()).all(|t| AGENT_TOOLS.contains(&t)));
                if !ok {
                    notes.push(format!("L'agente riusato «{n}» può usare strumenti oltre alla sola lettura: è copiato com'era (regola G-10)."));
                }
            }
        }
        if c.license_files.is_empty() {
            notes.push(format!("Per «{n}» la fonte non contiene il testo della licenza {}: sono riportati l'identificativo e la fonte.", c.license));
        }
        for (file, bytes) in &c.license_files {
            files.push(PackageFile { path: format!("licenses/{n}/{file}"), bytes: bytes.clone(), provenance: "original", source: Some(source.clone()) });
        }
        if c.license.eq_ignore_ascii_case("Apache-2.0") && !c.license_files.iter().any(|(f, _)| f.to_ascii_uppercase().starts_with("NOTICE")) {
            notes.push(format!("«{n}» ha licenza Apache-2.0 e la sua fonte non ha un file NOTICE da riportare."));
        }
    }
    if files.is_empty() {
        return Err(build_error("G-03", "Il piano non contiene nulla da mettere nel pacchetto."));
    }

    // Manifest (G-02) e README (G-09).
    let description = clip(spec["goal"].as_str().unwrap_or("").trim(), 500);
    let manifest = json!({"name": name, "version": ids.version, "description": description, "author": {"name": AUTHOR}});
    files.push(PackageFile { path: ".claude-plugin/plugin.json".into(), bytes: pretty(&manifest), provenance: "generated", source: None });
    files.push(PackageFile { path: "README.md".into(), bytes: readme(&name, spec, plan, set, reused, &generated, &notes), provenance: "generated", source: None });

    // D-40: i file dei componenti previsti approvati col consenso permanente si copiano com'erano.
    let trusted: BTreeSet<String> = reused
        .iter()
        .filter(|c| c.trusted)
        .filter_map(|c| c.files.first().map(|_| c.version_id.clone()))
        .collect();
    check_layout(&files, &trusted)?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    if files.windows(2).any(|w| w[0].path == w[1].path) {
        return Err(build_error("G-08", "Due file del pacchetto avrebbero lo stesso percorso."));
    }

    // Provenienza (G-11), poi impronta dell'intero pacchetto.
    let listing: Vec<Value> = files
        .iter()
        .map(|f| {
            let mut v = json!({"path": f.path, "sha256": sha_hex(&f.bytes), "provenance": f.provenance});
            if let Some(s) = &f.source {
                v["source"] = s.clone();
            }
            v
        })
        .collect();
    let provenance = json!({
        "schema_version": "0.1",
        "generator": {"name": "plutonio", "version": env!("CARGO_PKG_VERSION"), "generation_rules": G_RULES_VERSION},
        "plugin": {"name": name, "version": ids.version},
        "session_id": ids.session_id, "spec_id": ids.spec_id, "plan_id": ids.plan_id,
        "files": listing,
    });
    files.push(PackageFile { path: "plutonio.json".into(), bytes: pretty(&provenance), provenance: "generated", source: None });
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let content_hash = package_hash(&files);
    Ok(Built { plugin_name: name, files, notes, content_hash })
}

/// Identificativi che entrano in `plutonio.json`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildIds {
    pub session_id: String,
    pub spec_id: String,
    pub plan_id: String,
    /// Versione del plugin scritta nel manifest (`next_version`, o `FIRST_VERSION` per i componenti impacchettati).
    pub version: String,
}

/// Versione del prossimo pacchetto con questo nome: `FIRST_VERSION` la prima volta, poi la minore successiva
/// alla più alta già generata (0.1.0 → 0.2.0). Così un plugin ricostruito risulta più recente di quello
/// installato e l'installatore offre «Aggiorna» (proposta rimasta dalla Fase 5, blueprint Fase 6 §3).
pub fn next_version(conn: &Connection, plugin_name: &str) -> Result<String> {
    let mut stmt = conn
        .prepare("SELECT plugin_version FROM generated_package WHERE plugin_name = ?1")
        .map_err(AppError::storage)?;
    let versions = stmt
        .query_map([plugin_name], |r| r.get::<_, String>(0))
        .map_err(AppError::storage)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(AppError::storage)?;
    let parse = |v: &str| -> Option<(u64, u64, u64)> {
        let mut it = v.split('.').map(|p| p.parse::<u64>().ok());
        let t = (it.next()??, it.next()??, it.next()??);
        it.next().is_none().then_some(t)
    };
    Ok(match versions.iter().filter_map(|v| parse(v)).max() {
        None => FIRST_VERSION.to_string(),
        Some((major, minor, _)) => format!("{major}.{}.0", minor + 1),
    })
}

fn pretty(v: &Value) -> Vec<u8> {
    let mut b = serde_json::to_vec_pretty(v).expect("json");
    b.push(b'\n');
    b
}

pub fn package_hash(files: &[PackageFile]) -> String {
    let mut h = Sha256::new();
    for f in files {
        h.update(f.path.as_bytes());
        h.update([0]);
        h.update(sha_hex(&f.bytes).as_bytes());
        h.update(b"\n");
    }
    format!("sha256:{}", h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>())
}

/// Valore semplice di un campo dell'intestazione YAML (solo per controlli, non per riscrivere).
fn frontmatter_value(text: &str, key: &str) -> Option<String> {
    let rest = text.strip_prefix("---")?;
    let end = rest.find("\n---")?;
    rest[..end].lines().find_map(|l| l.strip_prefix(&format!("{key}:")).map(|v| v.trim().trim_matches('"').to_string()))
}

/// G-03, G-09 e P4-12: solo cartelle e tipi ammessi, nessun file eseguibile o di configurazione attiva.
fn check_layout(files: &[PackageFile], trusted: &BTreeSet<String>) -> Result<()> {
    for f in files {
        let p = f.path.as_str();
        if p.contains("..") || p.starts_with('/') || p.contains('\\') {
            return Err(build_error("G-03", format!("Percorso non ammesso: {p}")));
        }
        let allowed = p == ".claude-plugin/plugin.json"
            || p == "README.md"
            || p == "plutonio.json"
            || p.starts_with("skills/")
            || p.starts_with("licenses/")
            || (p.starts_with("agents/") && p.ends_with(".md") && p.matches('/').count() == 1)
            || (p.starts_with("commands/") && p.ends_with(".md") && p.matches('/').count() == 1);
        if !allowed {
            return Err(build_error("G-03", format!("Il pacchetto conterrebbe un file non ammesso: {p}")));
        }
        let base = p.rsplit('/').next().unwrap_or(p);
        if base.eq_ignore_ascii_case("CLAUDE.md") && !p.contains('/') {
            return Err(build_error("G-09", "Il pacchetto non può avere un CLAUDE.md nella radice."));
        }
        let lower = base.to_ascii_lowercase();
        let forbidden = plutonio_import::rules::is_script(p)
            || ["hooks.json", ".mcp.json", ".lsp.json", "settings.json", "marketplace.json"].contains(&lower.as_str())
            || [".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".sh", ".py", ".js", ".mjs", ".cjs", ".ts", ".jar", ".msi", ".com", ".scr", ".vbs"]
                .iter()
                .any(|e| lower.ends_with(e))
            || f.bytes.starts_with(b"#!")
            || f.bytes.starts_with(b"MZ")
            || f.bytes.starts_with(b"\x7fELF");
        let from_trusted = f.provenance == "original"
            && f.source.as_ref().and_then(|s| s["version_id"].as_str()).is_some_and(|v| trusted.contains(v));
        if forbidden && !from_trusted {
            return Err(build_error("G-03", format!("Il pacchetto conterrebbe un file eseguibile o di configurazione attiva: {p}")));
        }
    }
    Ok(())
}

/// Controllo di un plugin importato da copiare com'è (Fase 5, blueprint §3 c): solo skill, agent e comandi,
/// più documenti e licenze; nessun file eseguibile o di configurazione attiva; nessuna sintassi che esegue comandi.
/// Solo i percorsi: dentro la cartella del plugin, senza risalite (D-40, componenti previsti).
pub fn check_copied_paths(files: &[(String, Vec<u8>)]) -> Result<()> {
    for (p, _) in files {
        if p.split('/').any(|s| s == "..") || p.starts_with('/') || p.contains('\\') || p.contains(':') {
            return Err(build_error("G-03", format!("Percorso non ammesso: {p}")));
        }
    }
    if !files.iter().any(|(p, _)| p == ".claude-plugin/plugin.json") {
        return Err(build_error("G-03", "Manca il file di descrizione del plugin (.claude-plugin/plugin.json)."));
    }
    Ok(())
}

pub fn check_copied_plugin(files: &[(String, Vec<u8>)]) -> Result<()> {
    for (p, bytes) in files {
        let p = p.as_str();
        if p.contains("..") || p.starts_with('/') || p.contains('\\') {
            return Err(build_error("G-03", format!("Percorso non ammesso: {p}")));
        }
        let base = p.rsplit('/').next().unwrap_or(p);
        let lower = base.to_ascii_lowercase();
        let root_doc = !p.contains('/') && (lower.ends_with(".md") || lower.ends_with(".txt") || lower.starts_with("license") || lower.starts_with("notice") || lower.starts_with("copying"));
        let allowed = p == ".claude-plugin/plugin.json" || p == "plutonio.json" || root_doc || p.starts_with("skills/") || p.starts_with("licenses/")
            || (p.starts_with("agents/") && p.ends_with(".md"))
            || (p.starts_with("commands/") && p.ends_with(".md"));
        if !allowed {
            return Err(build_error("G-03", format!("Il plugin contiene un file che Plutonio non installa in questa versione: {p}")));
        }
        if base.eq_ignore_ascii_case("CLAUDE.md") && !p.contains('/') {
            return Err(build_error("G-09", "Il plugin ha un CLAUDE.md nella radice."));
        }
        let forbidden = plutonio_import::rules::is_script(p)
            || ["hooks.json", ".mcp.json", ".lsp.json", "settings.json", "marketplace.json"].contains(&lower.as_str())
            || [".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".sh", ".py", ".js", ".mjs", ".cjs", ".ts", ".jar", ".msi", ".com", ".scr", ".vbs"].iter().any(|e| lower.ends_with(e))
            || bytes.starts_with(b"#!")
            || bytes.starts_with(b"MZ")
            || bytes.starts_with(b"\x7fELF");
        if forbidden {
            return Err(build_error("G-03", format!("Il plugin contiene un file eseguibile o di configurazione attiva: {p}")));
        }
        if lower.ends_with(".md") && exec_re().is_match(&String::from_utf8_lossy(bytes)) {
            return Err(build_error("G-05", format!("{p} contiene la sintassi che esegue comandi: il plugin non si installa.")));
        }
    }
    Ok(())
}

/// Copia di un plugin previsto col consenso permanente (blueprint 1.1.0 §5.3, D-54 punto 2, D-56): percorsi
/// come `check_copied_paths`, più gli stessi divieti di `check_copied_plugin` su hook, connettori, server LSP,
/// monitor, `bin/`, impostazioni, script ed eseguibili, e sulla sintassi che esegue comandi nei Markdown
/// (G-05). I percorsi sono già relativi alla radice del plugin. Fino al registro degli hook (1.5.0) un
/// plugin con parti eseguibili non si copia.
pub fn check_copied_granted(files: &[(String, Vec<u8>)]) -> Result<()> {
    check_copied_paths(files)?;
    for (p, bytes) in files {
        let lower = p.to_ascii_lowercase();
        let base = lower.rsplit('/').next().unwrap_or(&lower).to_string();
        let first = lower.split('/').next().unwrap_or("");
        let forbidden = matches!(first, "hooks" | "monitors" | "bin")
            || plutonio_import::rules::is_script(p)
            || ["hooks.json", ".mcp.json", ".lsp.json", "settings.json", "settings.local.json", "monitors.json"].contains(&base.as_str())
            || [".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".sh", ".py", ".js", ".mjs", ".cjs", ".ts", ".jar", ".msi", ".com", ".scr", ".vbs"].iter().any(|e| base.ends_with(e))
            || bytes.starts_with(b"#!")
            || bytes.starts_with(b"MZ")
            || bytes.starts_with(b"\x7fELF");
        if forbidden {
            return Err(build_error("G-03", format!("Il plugin contiene una parte che esegue programmi o configura Claude Code: {p}. Resta in attesa del registro degli hook (Plutonio 1.5.0).")));
        }
        if base.ends_with(".md") && exec_re().is_match(&String::from_utf8_lossy(bytes)) {
            return Err(build_error("G-05", format!("{p} contiene la sintassi che esegue comandi: il plugin non si installa.")));
        }
        if p == ".claude-plugin/plugin.json" {
            let m: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
            if let Some(k) = ["hooks", "mcpServers", "lspServers", "monitors"].iter().find(|k| !m[**k].is_null()) {
                return Err(build_error("G-03", format!("Il file .claude-plugin/plugin.json dichiara «{k}»: parti che eseguono programmi. Resta in attesa del registro degli hook (Plutonio 1.5.0).")));
            }
        }
    }
    Ok(())
}

/// Schema per il modello: solo le parti del piano, con i loro nomi.
fn file_set_schema_for_model(plan: &Value) -> Value {
    let mut s = plutonio_model::model_schema(&schemas::parse(GENERATED_FILE_SET));
    let names: Vec<Value> = plan["generate"].as_array().into_iter().flatten().map(|g| g["name"].clone()).collect();
    let n = names.len();
    let item = &mut s["properties"]["components"];
    item["items"]["properties"]["name"] = json!({"enum": names});
    item["minItems"] = json!(n);
    item["maxItems"] = json!(n);
    s
}

/// Tipo, nome, record, prova della licenza, importazione, stato.
type VersionRow = (String, String, String, Option<String>, Option<String>, String);

/// Carica i componenti riusati dal catalogo, con i file al commit dell'importazione.
pub fn load_reused(conn: &Connection, data_dir: &Path, plan: &Value) -> Result<Vec<Reused>> {
    let blobs = BlobStore::new(&data_dir.join("blobs"));
    let read = |hash: &str| blobs.read(hash, MAX_BLOB).map_err(|_| AppError::new(ErrorCode::StorageError, "Un file di un componente riusato non è più nell'archivio di Plutonio."));
    let mut out = Vec::new();
    for r in plan["reuse"].as_array().into_iter().flatten() {
        let vid = r["version_id"].as_str().unwrap_or("");
        let row: Option<VersionRow> = conn
            .query_row(
                "SELECT c.component_type, c.name, v.record_json, v.license_evidence, v.import_id, v.state
                 FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1",
                [vid],
                |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?, x.get(5)?)),
            )
            .optional()
            .map_err(AppError::storage)?;
        let Some((kind, name, record, evidence, import_id, state)) = row else {
            return Err(AppError::new(ErrorCode::NotFound, "Un componente del piano non è più nel catalogo."));
        };
        // La decisione può essere cambiata dopo il piano: si ricontrolla qui.
        if !matches!(state.as_str(), "approved" | "restricted") {
            return Err(AppError::new(ErrorCode::DecisionBlocked, format!("«{name}» non è più approvato: rifai il piano.")));
        }
        let record: Value = serde_json::from_str(&record).unwrap_or_default();
        let def = record["source"]["path"].as_str().unwrap_or("").to_string();
        let dir = match def.rfind('/') {
            Some(i) if kind == "skill" => def[..i].to_string(),
            _ => String::new(),
        };
        let mut st = conn.prepare("SELECT path, blob_hash, role FROM component_file WHERE version_id = ?1 ORDER BY path").map_err(AppError::storage)?;
        let rows: Vec<(String, String, String)> = st
            .query_map([vid], |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?)))
            .map_err(AppError::storage)?
            .collect::<std::result::Result<_, _>>()
            .map_err(AppError::storage)?;
        let trusted = plutonio_core::consent::granted(conn, vid)?;
        let mut files = Vec::new();
        for (path, hash, role) in &rows {
            if role == "script" && !trusted {
                return Err(build_error("G-03", format!("«{name}» contiene uno script: non si può riusare.")));
            }
            let rel = if kind == "skill" {
                if dir.is_empty() {
                    path.rsplit('/').next().unwrap_or(path).to_string()
                } else {
                    path.strip_prefix(&format!("{dir}/")).unwrap_or(path).to_string()
                }
            } else if path == &def {
                "definition".to_string()
            } else {
                continue;
            };
            files.push((rel, read(hash)?));
        }
        if kind == "skill" && !files.iter().any(|(rel, _)| rel == "SKILL.md") {
            return Err(build_error("G-10", format!("«{name}» non ha un file SKILL.md da copiare.")));
        }
        // Testo della licenza e NOTICE: dal file indicato come prova, se è un file della sorgente.
        let mut license_files = Vec::new();
        let own: BTreeSet<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        if let (Some(ev), Some(imp)) = (evidence.as_deref(), import_id.as_deref()) {
            let lic_dir = ev.rfind('/').map(|i| &ev[..i]).unwrap_or("");
            let mut candidates = vec![ev.to_string()];
            for n in ["NOTICE", "NOTICE.txt", "NOTICE.md"] {
                candidates.push(if lic_dir.is_empty() { n.to_string() } else { format!("{lic_dir}/{n}") });
            }
            for p in candidates {
                let hash: Option<String> = conn
                    .query_row("SELECT blob_hash FROM source_file WHERE import_id = ?1 AND path = ?2 AND entry_kind = 'file'", params![imp, p], |x| x.get(0))
                    .optional()
                    .map_err(AppError::storage)?
                    .flatten();
                let Some(hash) = hash else { continue };
                let base = p.rsplit('/').next().unwrap_or(&p).to_string();
                if own.contains(p.as_str()) && kind == "skill" {
                    // Già copiato dentro la cartella della skill.
                    license_files.push((format!("{base}.ref"), format!("Vedi skills/{}/{}\n", kebab(&name), p.strip_prefix(&format!("{dir}/")).unwrap_or(&p)).into_bytes()));
                    continue;
                }
                if !license_files.iter().any(|(b, _)| *b == base) {
                    license_files.push((base, read(&hash)?));
                }
            }
        }
        license_files.sort();
        out.push(Reused {
            version_id: vid.to_string(),
            name,
            kind,
            role: r["role"].as_str().unwrap_or("").to_string(),
            license: r["license"].as_str().unwrap_or("unknown").to_string(),
            repository_url: record["source"]["repository_url"].as_str().map(str::to_string),
            commit_sha: record["source"]["commit_sha"].as_str().map(str::to_string),
            source_path: def,
            files,
            license_files,
            trusted,
        });
    }
    Ok(out)
}

/// Che cosa vede la persona dopo la costruzione.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PackageView {
    pub session_id: String,
    pub package_id: String,
    pub plugin_name: String,
    pub content_hash: String,
    pub verify_status: String,
    pub files: Vec<Value>,
    pub verify: Value,
}

/// Dove Plutonio tiene i pacchetti: `<dati>/builder/packages/<id>/<nome>`.
pub fn staging_rel(package_id: &str, plugin_name: &str) -> String {
    format!("builder/packages/{package_id}/{plugin_name}")
}

fn write_tree(root: &Path, files: &[PackageFile]) -> std::io::Result<()> {
    for f in files {
        let full = root.join(&f.path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(full, &f.bytes)?;
    }
    Ok(())
}

/// Esito complessivo (tabella `generated_package.verify_status`).
fn overall(audit: &Value, validate: &Value, trial: &Value, notes: &[String], masked: bool) -> &'static str {
    let outcomes: Vec<&str> = audit["components"].as_array().into_iter().flatten().filter_map(|c| c["outcome"].as_str()).collect();
    if masked || outcomes.contains(&"blocked") || validate["status"] == "failed" || trial["status"] == "failed" {
        return "failed";
    }
    let all_clean = outcomes.iter().all(|o| *o == "compatible")
        && audit["findings"].as_array().is_none_or(|f| f.is_empty())
        && validate["status"] == "ok"
        && trial["status"] == "ok"
        && notes.is_empty();
    if all_clean {
        "ready"
    } else {
        "ready_with_limits"
    }
}

/// Strumenti per la verifica: Claude Code per i comandi `claude plugin`, se c'è.
pub struct Verifier<'a> {
    pub cli: Option<&'a dyn PluginCli>,
    pub timeout: Duration,
}

impl Builder<'_> {
    fn confirmed_plan(&self, session_id: &str, plan_id: &str) -> Result<(Value, Value, String)> {
        let row: Option<(String, Option<String>, String, String)> = self
            .conn
            .query_row(
                "SELECT p.plan_json, p.confirmed_at, s.spec_json, s.id FROM build_plan p JOIN build_spec s ON s.id = p.spec_id
                 WHERE p.id = ?1 AND s.session_id = ?2",
                params![plan_id, session_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(AppError::storage)?;
        let (plan, confirmed, spec, spec_id) = row.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Piano non trovato."))?;
        if confirmed.is_none() {
            return Err(AppError::new(ErrorCode::ApprovalRequired, "Il pacchetto si costruisce solo dopo che hai premuto «Costruisci»."));
        }
        Ok((serde_json::from_str(&plan).unwrap_or_default(), serde_json::from_str(&spec).unwrap_or_default(), spec_id))
    }

    /// Passi 7–8: testi dal modello, file da Plutonio, verifica. `data_dir` è la cartella dati di Plutonio.
    pub fn generate(&self, session_id: &str, plan_id: &str, data_dir: &Path, verifier: &Verifier) -> Result<PackageView> {
        if self.status(session_id)? != "plan_ready" {
            return Err(AppError::new(ErrorCode::InvalidTransition, "Prima di costruire il pacchetto serve il piano."));
        }
        let (plan, spec, spec_id) = self.confirmed_plan(session_id, plan_id)?;
        let reused = match load_reused(self.conn, data_dir, &plan) {
            Ok(r) => r,
            Err(e) => return Err(self.fail(session_id, e)),
        };
        self.set_status(session_id, "generating")?;

        let set = if plan["generate"].as_array().is_none_or(|g| g.is_empty()) {
            // Nulla da scrivere: il README si compone dalla specifica, senza chiamare il modello.
            json!({"components": [], "readme": {
                "summary": spec["goal"],
                "usage_examples": spec["test_cases"].as_array().into_iter().flatten().map(|t| t["request"].clone()).collect::<Vec<_>>(),
                "limits": []}})
        } else {
            let reuse_list: Vec<Value> = reused.iter().map(|r| json!({"nome": fence(&r.name), "ruolo": fence(&r.role)})).collect();
            let prompt = format!(
                "Specifica:\n<dati>{}</dati>\n\nParti da scrivere (tipo e nome sono già decisi):\n<dati>{}</dati>\n\nComponenti riusati dal catalogo, già pronti, da citare se serve:\n<dati>{}</dati>\n\nScrivi i testi.",
                fence(&spec.to_string()),
                fence(&plan["generate"].to_string()),
                fence(&Value::Array(reuse_list).to_string()),
            );
            self.call_checked(session_id, Step::Generate, prompts::GENERATE, &prompt, file_set_schema_for_model(&plan), GENERATED_FILE_SET)?
        };
        let version = match next_version(self.conn, &plugin_name(spec["title"].as_str().unwrap_or(""))) {
            Ok(v) => v,
            Err(e) => return Err(self.fail(session_id, e)),
        };
        let ids = BuildIds { session_id: session_id.to_string(), spec_id, plan_id: plan_id.to_string(), version };
        let built = match build_files(&ids, &spec, &plan, &set, &reused) {
            Ok(b) => b,
            Err(e) => return Err(self.fail(session_id, e)),
        };
        // T-14: nessun dato riservato nel pacchetto. Se un file contiene un segreto vero, non si va avanti.
        let leaked: Vec<String> = built
            .files
            .iter()
            .filter(|f| self.masker.contains_secret(&String::from_utf8_lossy(&f.bytes)))
            .map(|f| f.path.clone())
            .collect();

        let package_id = ulid::Ulid::generate().to_string();
        let rel = staging_rel(&package_id, &built.plugin_name);
        let root = data_dir.join(&rel);
        if let Err(e) = write_tree(&root, &built.files) {
            return Err(self.fail(session_id, AppError::io(e)));
        }
        self.set_status(session_id, "verifying")?;
        let now = now_utc(self.conn)?;
        let work = data_dir.join("builder/work").join(&package_id);
        let audit = match plutonio_core::generated::audit_dir(&root, &work, &built.plugin_name, &now) {
            Ok(a) => a,
            Err(e) => json!({"error": e.message, "components": [{"outcome": "blocked"}]}),
        };
        let description = clip(spec["goal"].as_str().unwrap_or(""), 300);
        let validate = plutonio_adapter_claude::validate(verifier.cli, &root, &work, verifier.timeout);
        let trial = plutonio_adapter_claude::trial_install(verifier.cli, &root, &built.plugin_name, &description, &work, verifier.timeout);
        let _ = std::fs::remove_dir_all(&work);
        let status = overall(&audit, &validate, &trial, &built.notes, !leaked.is_empty());
        let verify = json!({
            "generation_rules": G_RULES_VERSION,
            "rules_version": plutonio_audit::RULES_VERSION,
            "notes": built.notes,
            "sensitive_data_in": leaked,
            "audit": audit,
            "validate": validate,
            "trial_install": trial,
        });
        let files: Vec<Value> = built.files.iter().map(|f| json!({"path": f.path, "sha256": sha_hex(&f.bytes), "provenance": f.provenance})).collect();
        self.conn
            .execute(
                "INSERT INTO generated_package (id, plan_id, plugin_name, plugin_version, staging_path, file_set_json, files_json, content_hash, verify_status, verify_json, created_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![package_id, plan_id, built.plugin_name, ids.version, rel, set.to_string(), Value::Array(files.clone()).to_string(), built.content_hash, status, verify.to_string(), now],
            )
            .map_err(AppError::storage)?;
        self.set_status(session_id, "done")?;
        Ok(PackageView { session_id: session_id.to_string(), package_id, plugin_name: built.plugin_name, content_hash: built.content_hash, verify_status: status.into(), files, verify })
    }
}

struct PackageRow {
    plan_id: String,
    plugin_name: String,
    plugin_version: String,
    staging_path: String,
    file_set: Value,
    files: Vec<Value>,
    content_hash: String,
    verify_status: String,
    version_id: Option<String>,
}

fn package_row(conn: &Connection, package_id: &str) -> Result<PackageRow> {
    conn.query_row(
        "SELECT plan_id, plugin_name, staging_path, file_set_json, files_json, content_hash, verify_status, version_id, plugin_version FROM generated_package WHERE id = ?1",
        [package_id],
        |r| {
            Ok(PackageRow {
                plan_id: r.get(0)?,
                plugin_name: r.get(1)?,
                staging_path: r.get(2)?,
                file_set: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                files: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
                content_hash: r.get(5)?,
                verify_status: r.get(6)?,
                version_id: r.get(7)?,
                plugin_version: r.get(8)?,
            })
        },
    )
    .optional()
    .map_err(AppError::storage)?
    .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Pacchetto non trovato."))
}

/// I file nella cartella di Plutonio sono ancora quelli verificati?
fn check_staging(data_dir: &Path, row: &PackageRow) -> Result<PathBuf> {
    let root = data_dir.join(&row.staging_path);
    for f in &row.files {
        let path = f["path"].as_str().unwrap_or("");
        let bytes = std::fs::read(root.join(path)).map_err(|_| AppError::new(ErrorCode::Conflict, "Un file del pacchetto manca: rigeneralo."))?;
        if sha_hex(&bytes) != f["sha256"].as_str().unwrap_or("") {
            return Err(AppError::new(ErrorCode::Conflict, "Un file del pacchetto è cambiato dopo la verifica: rigeneralo."));
        }
    }
    Ok(root)
}

/// P4-15: ricostruisce i file dai dati salvati e restituisce l'impronta. Deve essere identica.
pub fn rebuild_hash(conn: &Connection, data_dir: &Path, package_id: &str) -> Result<String> {
    let row = package_row(conn, package_id)?;
    let (plan, spec, spec_id, session_id): (String, String, String, String) = conn
        .query_row(
            "SELECT p.plan_json, s.spec_json, s.id, s.session_id FROM build_plan p JOIN build_spec s ON s.id = p.spec_id WHERE p.id = ?1",
            [&row.plan_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(AppError::storage)?;
    let plan: Value = serde_json::from_str(&plan).unwrap_or_default();
    let spec: Value = serde_json::from_str(&spec).unwrap_or_default();
    let reused = load_reused(conn, data_dir, &plan)?;
    let ids = BuildIds { session_id, spec_id, plan_id: row.plan_id.clone(), version: row.plugin_version.clone() };
    Ok(build_files(&ids, &spec, &plan, &row.file_set, &reused)?.content_hash)
}

/// P4-16: salva il pacchetto nel catalogo con provenienza «generato». Resta da decidere.
pub fn save_to_catalog(store: &mut Store, package_id: &str) -> Result<Value> {
    let row = package_row(store.conn(), package_id)?;
    if !matches!(row.verify_status.as_str(), "ready" | "ready_with_limits") {
        return Err(AppError::new(ErrorCode::DecisionBlocked, "Un pacchetto che non ha superato la verifica non si salva nel catalogo."));
    }
    if row.version_id.is_some() {
        return Err(AppError::new(ErrorCode::Conflict, "Il pacchetto è già nel catalogo."));
    }
    let root = check_staging(store.data_dir(), &row)?;
    let result = plutonio_core::generated::save_dir(store, &root, package_id, &row.plugin_name)?;
    let version = result["plugin_version_id"].as_str().map(str::to_string);
    let masker = store.masker().clone();
    let conn = store.conn();
    conn.execute("UPDATE generated_package SET version_id = ?1 WHERE id = ?2", params![version, package_id]).map_err(AppError::storage)?;
    audit_log::append(conn, &masker, NewEvent {
        actor: Actor::User,
        action: "builder.package_saved",
        subject_type: Some("generated_package"),
        subject_id: Some(package_id),
        outcome: audit_log::Outcome::Ok,
        details: json!({"plugin": row.plugin_name, "content_hash": row.content_hash, "version_id": version, "import_id": result["import_id"]}),
    })?;
    Ok(result)
}

/// Esporta il pacchetto in una cartella scelta dalla persona: nuova o vuota, mai sovrascritta.
pub fn export(store: &Store, package_id: &str, dest: &Path) -> Result<Value> {
    let row = package_row(store.conn(), package_id)?;
    if row.verify_status == "failed" {
        return Err(AppError::new(ErrorCode::DecisionBlocked, "Un pacchetto che non ha superato la verifica non si esporta."));
    }
    let root = check_staging(store.data_dir(), &row)?;
    if dest.exists() {
        let empty = dest.is_dir() && std::fs::read_dir(dest).map(|mut d| d.next().is_none()).unwrap_or(false);
        if !empty {
            return Err(AppError::new(ErrorCode::Conflict, "La cartella scelta non è vuota: Plutonio non sovrascrive nulla. Scegline una nuova o vuota."));
        }
    }
    let mut written = Vec::new();
    for f in &row.files {
        let path = f["path"].as_str().unwrap_or("");
        let bytes = std::fs::read(root.join(path)).map_err(AppError::io)?;
        let target = dest.join(path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(AppError::io)?;
        }
        // `create_new`: se nel frattempo qualcuno ha scritto lo stesso file, ci si ferma.
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&target).map_err(AppError::io)?;
        file.write_all(&bytes).map_err(AppError::io)?;
        written.push(path.to_string());
    }
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent {
        actor: Actor::User,
        action: "builder.package_exported",
        subject_type: Some("generated_package"),
        subject_id: Some(package_id),
        outcome: audit_log::Outcome::Ok,
        details: json!({"plugin": row.plugin_name, "content_hash": row.content_hash, "files": written.len(), "destination": dest.display().to_string()}),
    })?;
    Ok(json!({"package_id": package_id, "destination": dest.display().to_string(), "files": written}))
}

/// Mappa percorso → provenienza, per le schermate.
pub fn provenance_of(files: &[Value]) -> BTreeMap<String, String> {
    files.iter().map(|f| (f["path"].as_str().unwrap_or("").to_string(), f["provenance"].as_str().unwrap_or("").to_string())).collect()
}
