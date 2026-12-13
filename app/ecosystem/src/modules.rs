//! Moduli Avanzati (blueprint `specs/release-1.6-blueprint.md` §3–§4, D-62): un plugin generato per modulo,
//! `plutonio-mod-<id>`, di solo testo: lo specialista del settore e un «kit», cioè una sola skill che contiene come
//! file di riferimento le skill scelte dai pacchetti grandi (riconfezionamento).
//!
//! Regole del riconfezionamento (§3.2, controllate da T-95):
//! - solo testi (`.md`, `.txt`): una skill con file di ruolo `script` o con altri tipi di file si rifiuta;
//! - solo con una licenza che permette di ridistribuire (`ALLOWED_LICENSES`); `unknown` si rifiuta;
//! - ogni testo copiato porta in testa repository, commit, licenza; il kit ha `LICENSES.md`;
//! - un modulo acceso aggiunge al più `MAX_LISTING` caratteri all'elenco (SK-01, T-94).
//!
//! Nessuna funzione qui avvia programmi o tocca Claude Code: l'installazione passa dall'installatore.
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SEED: &str = include_str!("../seed/modules.json");
/// Tetto dei caratteri che un modulo acceso aggiunge all'elenco (descrizioni del kit e dello specialista).
pub const MAX_LISTING: usize = 1500;
/// Tetto della descrizione del kit (blueprint §3.1).
pub const MAX_KIT_DESCRIPTION: usize = 300;
/// Licenze che permettono di copiare e ridistribuire i testi con la nota di licenza (verificate sui testi SPDX).
pub const ALLOWED_LICENSES: [&str; 9] = ["MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "0BSD", "Unlicense", "CC-BY-4.0", "CC-BY-SA-4.0"];
const TEXT_EXT: [&str; 3] = ["md", "markdown", "txt"];

/// Moduli in uso (1.7.0, D-67): quelli della base aggiornata e firmata, se c'è; altrimenti quelli interni.
static ACTIVE_SEED: std::sync::RwLock<Option<std::sync::Arc<str>>> = std::sync::RwLock::new(None);

pub fn seed_text() -> std::sync::Arc<str> {
    ACTIVE_SEED.read().ok().and_then(|g| g.clone()).unwrap_or_else(|| std::sync::Arc::from(SEED))
}

pub fn set_active_seed(text: Option<String>) {
    if let Ok(mut g) = ACTIVE_SEED.write() {
        *g = text.map(std::sync::Arc::from);
    }
}

pub fn seed() -> Value {
    serde_json::from_str(&seed_text()).unwrap_or_else(|_| serde_json::from_str(SEED).expect("modules.json valido"))
}

pub fn module(id: &str) -> Option<Value> {
    seed()["modules"].as_array()?.iter().find(|m| m["id"] == id).cloned()
}

/// Cartella in cui si genera il plugin di un modulo.
pub fn plugin_dir(data: &Path, module_id: &str) -> PathBuf {
    data.join("modules").join(format!("plutonio-mod-{module_id}"))
}

/// Una skill candidata al riconfezionamento, come la trova Plutonio nel catalogo.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub skill: String,
    pub repo_url: String,
    pub commit: String,
    pub license: String,
    pub description: String,
    /// (percorso relativo alla cartella della skill, ruolo, testo; `None` se il file non è testo)
    pub files: Vec<(String, String, Option<String>)>,
    /// Programmi tolti per nome dalla scheda del modulo (campo `drop`): non si copiano, al loro posto una nota (D-64).
    pub drop: Vec<String>,
}

/// Licenza ammessa? Confronto sugli identificativi SPDX (anche «MIT OR Apache-2.0»: basta una ammessa).
pub fn license_ok(license: &str) -> bool {
    let parts: Vec<&str> = license.split(|c: char| c.is_whitespace() || c == '(' || c == ')').filter(|p| !p.is_empty() && !p.eq_ignore_ascii_case("or")).collect();
    if license.to_ascii_uppercase().contains(" AND ") {
        return parts.iter().filter(|p| !p.eq_ignore_ascii_case("and")).all(|p| ALLOWED_LICENSES.iter().any(|a| a.eq_ignore_ascii_case(p)));
    }
    parts.iter().any(|p| ALLOWED_LICENSES.iter().any(|a| a.eq_ignore_ascii_case(p)))
}

/// File che non sono istruzioni né codice e nel kit non servono: scheda per Codex `agents/openai.yaml`, logo in
/// `assets/` (Trail of Bits, verificato sul PC il 2026-12-13), casi di prova dell'autore `evals/*.json` (Marketing
/// Skills, D-64). Non si copiano.
pub fn display_only(path: &str) -> bool {
    path == "agents/openai.yaml"
        || path.strip_prefix("evals/").is_some_and(|r| !r.contains('/') && r.ends_with(".json"))
        || path.strip_prefix("assets/").is_some_and(|r| !r.contains('/') && Path::new(r).extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "svg" | "png" | "jpg" | "jpeg" | "webp")))
}

/// Perché una skill non si può riconfezionare (`None` = si può).
pub fn refusal(c: &Candidate) -> Option<String> {
    if !license_ok(&c.license) {
        return Some(format!("{}: licenza «{}» che non permette di copiare i testi (o sconosciuta).", c.skill, c.license));
    }
    if c.commit.trim().is_empty() {
        return Some(format!("{}: commit non fissato.", c.skill));
    }
    if !c.files.iter().any(|(p, _, _)| p == "SKILL.md") {
        return Some(format!("{}: manca SKILL.md.", c.skill));
    }
    for (path, role, text) in &c.files {
        if c.drop.iter().any(|d| d == path) {
            continue;
        }
        if role == "script" {
            return Some(format!("{}: contiene uno script ({path}); resta il plugin dell'autore.", c.skill));
        }
        if role == "license" || display_only(path) {
            continue;
        }
        let ext_ok = Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| TEXT_EXT.contains(&e.to_ascii_lowercase().as_str()));
        if !ext_ok || text.is_none() {
            return Some(format!("{}: file non di solo testo ({path}).", c.skill));
        }
        if path.contains("..") || path.starts_with('/') {
            return Some(format!("{}: percorso non ammesso ({path}).", c.skill));
        }
    }
    None
}

fn strip_frontmatter(text: &str) -> &str {
    let t = text.trim_start_matches('\u{feff}');
    if let Some(rest) = t.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            let after = &rest[end + 4..];
            return after.trim_start_matches(['\r', '\n']);
        }
    }
    t
}

fn yaml_line(s: &str) -> String {
    // Una riga YAML sicura: tra doppi apici, senza a capo.
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\r', '\n'], " "))
}

fn one_line(s: &str, max: usize) -> String {
    let s: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max { s } else { format!("{}…", s.chars().take(max - 1).collect::<String>()) }
}

/// Esito della generazione in memoria.
pub struct Rendered {
    pub files: Vec<(String, String)>,
    pub refused: Vec<String>,
    /// Caratteri dichiarati che il modulo aggiunge all'elenco (kit + specialista).
    pub listing_chars: usize,
}

/// I file del plugin di modulo. Le skill rifiutate restano fuori, con il motivo.
pub fn render(m: &Value, candidates: &[Candidate], version: &str) -> Result<Rendered> {
    let plugin = m["plugin"].as_str().ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, "Modulo senza plugin generato."))?;
    let spec = &m["specialist"];
    let kit = &m["kit"];
    let kit_name = kit["name"].as_str().unwrap_or("kit");
    let kit_desc = one_line(kit["description"].as_str().unwrap_or(""), MAX_KIT_DESCRIPTION);
    let agent_name = spec["name"].as_str().unwrap_or("specialista");
    let agent_desc = one_line(spec["description"].as_str().unwrap_or(""), 400);
    let mut files: Vec<(String, String)> = vec![];
    let mut refused = vec![];
    let mut index = vec![];
    let mut licenses: std::collections::BTreeMap<(String, String, String), Vec<String>> = Default::default();
    for c in candidates {
        if let Some(r) = refusal(c) {
            refused.push(r);
            continue;
        }
        let header = |path: &str| format!(
            "<!-- Testo riconfezionato da Plutonio, non modificato sotto questa nota.\n     Fonte: {} (commit {}), file {}.\n     Licenza: {}. Vedi LICENSES.md nel kit. -->\n\n",
            c.repo_url, c.commit, path, c.license
        );
        let dropped: Vec<&String> = c.drop.iter().filter(|d| c.files.iter().any(|(p, _, _)| p == *d)).collect();
        for (path, role, text) in &c.files {
            let Some(text) = text else { continue };
            if role == "license" || display_only(path) || c.drop.iter().any(|d| d == path) {
                continue;
            }
            let rel = if path == "SKILL.md" { format!("skills/{kit_name}/references/{}.md", c.skill) } else { format!("skills/{kit_name}/references/{}/{}", c.skill, path) };
            let body = if path == "SKILL.md" { strip_frontmatter(text) } else { text.as_str() };
            let note = if path == "SKILL.md" && !dropped.is_empty() {
                format!(
                    "> **Nota di Plutonio:** il programma {} citato in questa guida non è stato copiato (i kit contengono solo testo). Quel passo si fa a mano: leggi le pagine o i file con WebFetch o con il browser e applica gli stessi controlli.\n\n",
                    dropped.iter().map(|d| format!("`{d}`")).collect::<Vec<_>>().join(", ")
                )
            } else {
                String::new()
            };
            files.push((rel, header(path) + &note + body));
        }
        index.push(format!("- `references/{}.md`: {}", c.skill, one_line(&c.description, 200)));
        licenses.entry((c.repo_url.clone(), c.commit.clone(), c.license.clone())).or_default().push(c.skill.clone());
        // Il testo della licenza dell'autore, se importato, accanto ai suoi testi.
        if let Some((_, _, Some(t))) = c.files.iter().find(|(_, r, _)| r == "license") {
            files.push((format!("skills/{kit_name}/references/{}/LICENSE.txt", c.skill), t.clone()));
        }
    }
    // 1.6.3 (D-65): un modulo può non avere kit (le skill utili hanno programmi e arrivano col plugin dell'autore).
    let has_kit = kit.is_object();
    let skill_md = format!(
        "---\nname: {kit_name}\ndescription: {}\n---\n\nKit del modulo «{}» di Plutonio. Ogni file in `references/` è una guida completa: apri **solo** quella che serve al passo che stai facendo, poi seguila.\n\n{}\n\nI testi sono degli autori indicati in testa a ogni file; licenze in `LICENSES.md`.\n",
        yaml_line(&kit_desc),
        m["label"].as_str().unwrap_or(""),
        if index.is_empty() { "Nessun riferimento disponibile su questo computer.".to_string() } else { index.join("\n") }
    );
    if has_kit {
        files.push((format!("skills/{kit_name}/SKILL.md"), skill_md));
    }
    let mut lic = String::from("# Licenze dei testi del kit\n\nPlutonio ha copiato questi testi senza modificarli, dal commit indicato, perché la loro licenza lo permette.\n");
    for ((repo, commit, license), skills) in &licenses {
        lic.push_str(&format!("\n## {repo}\n- Commit: {commit}\n- Licenza: {license}\n- Testi: {}\n", skills.join(", ")));
    }
    if licenses.keys().any(|(_, _, l)| l.to_ascii_uppercase().contains("CC-BY-SA")) {
        lic.push_str("\n## Condividi allo stesso modo\nI testi con licenza CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/) restano sotto la stessa licenza, con l'indicazione degli autori qui sopra e in testa a ogni file; Plutonio non li ha modificati.\n");
    }
    if has_kit {
        files.push((format!("skills/{kit_name}/LICENSES.md"), lic));
    }
    let tools: Vec<&str> = spec["tools"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let skills_line = if has_kit { format!("skills: {plugin}:{kit_name}\n") } else { String::new() };
    let agent = format!(
        "---\nname: {agent_name}\ndescription: {}\ntools: {}\n{skills_line}---\n\n{}",
        yaml_line(&agent_desc),
        tools.join(", "),
        spec["body"].as_str().unwrap_or("")
    );
    files.push((format!("agents/{agent_name}.md"), agent));
    let manifest = json!({
        "name": plugin, "version": version,
        "description": if has_kit {
            format!("Modulo «{}» generato da Plutonio: lo specialista e il kit di testi scelti, solo testo.", m["label"].as_str().unwrap_or(""))
        } else {
            format!("Modulo «{}» generato da Plutonio: lo specialista del settore, solo testo.", m["label"].as_str().unwrap_or(""))
        },
        "author": {"name": "Plutonio"}
    });
    files.push((".claude-plugin/plugin.json".into(), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n"));
    files.sort();
    Ok(Rendered { listing_chars: if has_kit { kit_desc.chars().count() } else { 0 } + agent_desc.chars().count(), files, refused })
}

/// Percorsi ammessi nel plugin di modulo: manifesto, un agente, un kit con `SKILL.md`, `LICENSES.md` e
/// riferimenti di solo testo. Niente hook, connettori, comandi o programmi.
pub fn allowed_path(path: &str) -> bool {
    if path == ".claude-plugin/plugin.json" {
        return true;
    }
    if let Some(rest) = path.strip_prefix("agents/") {
        return rest.ends_with(".md") && !rest.contains('/');
    }
    let Some(rest) = path.strip_prefix("skills/") else { return false };
    let mut parts = rest.splitn(2, '/');
    let (_kit, inner) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    if inner == "SKILL.md" || inner == "LICENSES.md" {
        return true;
    }
    inner.strip_prefix("references/").is_some_and(|r| !r.contains("..") && Path::new(r).extension().and_then(|e| e.to_str()).is_some_and(|e| TEXT_EXT.contains(&e)))
}

/// Peso misurato del plugin scritto su disco (SK-01): caratteri delle descrizioni delle skill e degli agenti,
/// con lo stesso metodo del contatore dello spazio.
pub fn measured_listing(dir: &Path) -> usize {
    let skills: usize = crate::space::plugin_skills(dir).iter().map(|s| s.chars).sum();
    let agents: usize = std::fs::read_dir(dir.join("agents")).into_iter().flatten().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).map(|t| {
        let (fm, _) = plutonio_import::text::split_frontmatter(&t);
        fm.str("description").unwrap_or_default().chars().count()
    }).sum();
    skills + agents
}

/// Le skill scelte per un modulo, cercate nel catalogo (ultima versione importata, file e licenza).
pub fn candidates(store: &Store, m: &Value) -> Result<(Vec<Candidate>, Vec<String>)> {
    let base: Value = serde_json::from_str(&plutonio_multipc::align::base_json()).unwrap_or(Value::Null);
    let mut out = vec![];
    let mut missing = vec![];
    for t in m["texts"].as_array().into_iter().flatten() {
        let base_id = t["base_id"].as_str().unwrap_or("");
        let skill = t["skill"].as_str().unwrap_or("");
        let entry = base["entries"].as_array().into_iter().flatten().find(|e| e["id"] == base_id);
        let repo = base_id.split('/').take(2).collect::<Vec<_>>().join("/");
        let base_license = entry.and_then(|e| e["license"].as_str()).unwrap_or("unknown").to_string();
        let row: Option<(String, String, String, Option<String>, String)> = store
            .conn()
            .query_row(
                "SELECT v.id, r.url, v.description, i.commit_sha, v.license_value
                 FROM component c JOIN component_version v ON v.component_id = c.id
                 JOIN source_repository r ON r.id = c.source_repository_id
                 LEFT JOIN import i ON i.id = v.import_id
                 WHERE c.component_type = 'skill' AND c.name = ?1 AND c.archived_at IS NULL
                   AND lower(r.url) LIKE '%github.com/' || lower(?2) || '%'
                 ORDER BY v.created_at DESC, v.id DESC LIMIT 1",
                rusqlite::params![skill, repo],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .ok();
        let Some((vid, url, description, commit, license)) = row else {
            missing.push(format!("{skill} ({repo}): non è nel catalogo di Plutonio."));
            continue;
        };
        // La licenza propria del testo, se il seed la indica (materiale OWASP CC BY-SA in un repository Apache-2.0),
        // poi quella del componente, poi quella della base (letta alla fonte, r12).
        let license = effective_license(t["license"].as_str(), &license, &base_license);
        let mut q = store.conn().prepare("SELECT path, role, blob_hash FROM component_file WHERE version_id = ?1 ORDER BY path").map_err(AppError::storage)?;
        let rows: Vec<(String, String, String)> = q.query_map([&vid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(AppError::storage)?.collect::<std::result::Result<_, _>>().map_err(AppError::storage)?;
        // Percorsi relativi alla cartella della skill (quella del suo SKILL.md).
        let root = rows.iter().find(|(p, r, _)| r == "definition" && p.ends_with("SKILL.md")).map(|(p, _, _)| p.trim_end_matches("SKILL.md").to_string()).unwrap_or_default();
        let mut files = vec![];
        for (path, role, hash) in rows {
            let rel = path.strip_prefix(&root).unwrap_or(&path).to_string();
            let text = plutonio_core::import::file_text(store, &hash, Some(512 * 1024)).ok().filter(|v| v["truncated"] != true).and_then(|v| v["text"].as_str().map(str::to_string));
            files.push((if role == "definition" { "SKILL.md".into() } else { rel }, role, text));
        }
        let drop = t["drop"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        out.push(Candidate { skill: skill.into(), repo_url: url, commit: commit.unwrap_or_default(), license, description, files, drop });
    }
    Ok((out, missing))
}

/// Licenza di un testo del kit: quella propria indicata nel seed, poi quella dichiarata dal componente, poi quella
/// della scheda della base.
pub fn effective_license(own: Option<&str>, component: &str, base: &str) -> String {
    match own {
        Some(o) => o.to_string(),
        None if component == "unknown" || component.is_empty() => base.to_string(),
        None => component.to_string(),
    }
}

/// Esito della generazione su disco.
pub struct Generated {
    pub version: String,
    pub changed: bool,
    pub refused: Vec<String>,
    pub missing: Vec<String>,
    pub listing_chars: usize,
}

fn state_path(data: &Path, id: &str) -> PathBuf {
    data.join("modules").join(format!("{id}-state.json"))
}

/// Genera il plugin di un modulo nella cartella dati (`modules/plutonio-mod-<id>`), versione `1.6.N` che cresce
/// solo quando cambia il contenuto. Errore se il modulo non ha ancora un plugin (moduli delle 1.6.x).
pub fn generate(store: &Store, id: &str) -> Result<Generated> {
    let m = module(id).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Modulo sconosciuto."))?;
    if m["plugin"].is_null() {
        return Err(AppError::new(ErrorCode::ValidationFailed, format!("Il modulo «{}» arriva con la versione {}.", m["label"].as_str().unwrap_or(id), m["release"].as_str().unwrap_or("successiva"))));
    }
    let data = store.data_dir().to_path_buf();
    let (cands, missing) = candidates(store, &m)?;
    let probe = render(&m, &cands, "0.0.0")?;
    if probe.listing_chars > MAX_LISTING {
        return Err(AppError::new(ErrorCode::ValidationFailed, format!("Il modulo aggiungerebbe {} caratteri all'elenco (tetto {MAX_LISTING}).", probe.listing_chars)));
    }
    let hash = sha256_hex(probe.files.iter().map(|(p, c)| format!("{p}\n{c}")).collect::<Vec<_>>().join("\n--\n").as_bytes());
    let st: Value = std::fs::read_to_string(state_path(&data, id)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let n = st["n"].as_u64().unwrap_or(0);
    let dir = plugin_dir(&data, id);
    if st["hash"].as_str() == Some(hash.as_str()) && dir.join(".claude-plugin/plugin.json").is_file() {
        return Ok(Generated { version: format!("1.6.{n}"), changed: false, refused: probe.refused, missing, listing_chars: probe.listing_chars });
    }
    let n = n + 1;
    let version = format!("1.6.{n}");
    let out = render(&m, &cands, &version)?;
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(AppError::io)?;
    }
    for (rel, text) in &out.files {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&dir)).map_err(AppError::io)?;
        std::fs::write(&p, text).map_err(AppError::io)?;
    }
    let files: serde_json::Map<String, Value> = out.files.iter().map(|(p, c)| (p.clone(), json!(sha256_hex(c.as_bytes())))).collect();
    std::fs::write(state_path(&data, id), json!({"n": n, "hash": hash, "files": files, "refused": out.refused, "missing": missing, "listing_chars": out.listing_chars}).to_string()).map_err(AppError::io)?;
    Ok(Generated { version, changed: true, refused: out.refused, missing, listing_chars: out.listing_chars })
}

// ---- 1.6.4: accensione per tutto Claude Code o per un progetto, stato e peso (blueprint §3.3, T-96…T-98) ----

pub const STATE_FILE: &str = "modules-state.json";

/// Dove sono accesi i moduli, come li ha accesi Plutonio: `{ "<id>": {"user": bool, "projects": {"<cartella>": true}} }`.
pub fn state(data: &Path) -> Value {
    std::fs::read_to_string(data.join(STATE_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}))
}

fn save_state(data: &Path, v: &Value) -> Result<()> {
    let p = data.join(STATE_FILE);
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).map_err(AppError::io)?;
    std::fs::rename(&tmp, &p).map_err(AppError::io)
}

/// Moduli accesi per tutto Claude Code (righe di H1).
pub fn on_globally(data: &Path) -> Vec<String> {
    let st = state(data);
    st.as_object().into_iter().flatten().filter(|(_, v)| v["user"] == true).map(|(k, _)| k.clone()).collect()
}

/// Moduli accesi solo in un progetto e non per tutto Claude Code (1.8.3, riga di H1 nel progetto):
/// `[{"path": "<cartella>", "modules": ["<id>", …]}]`, in ordine di cartella.
pub fn on_in_projects_only(data: &Path) -> Value {
    let st = state(data);
    let mut by_path: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (id, v) in st.as_object().into_iter().flatten() {
        if v["user"] == true {
            continue;
        }
        for (path, on) in v["projects"].as_object().into_iter().flatten() {
            if *on == true {
                by_path.entry(path.clone()).or_default().push(id.clone());
            }
        }
    }
    Value::Array(by_path.into_iter().map(|(path, mut modules)| {
        modules.sort();
        json!({"path": path, "modules": modules})
    }).collect())
}

fn project_root(store: &Store, project_id: &str) -> Result<PathBuf> {
    let root: Option<String> = store
        .conn()
        .query_row("SELECT root_path FROM project WHERE id = ?1 AND archived_at IS NULL", [project_id], |r| r.get(0))
        .map_err(|_| AppError::new(ErrorCode::NotFound, "Progetto non trovato."))?;
    let root = root.filter(|r| !r.trim().is_empty()).ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, "Il progetto non ha una cartella: aggiungila in Progetti."))?;
    Ok(PathBuf::from(root))
}

/// Peso di un plugin intero della base (caratteri delle descrizioni misurati al commit fissato).
fn base_weight(base_id: &str) -> Option<u64> {
    let base: Value = serde_json::from_str(&plutonio_multipc::align::base_json()).ok()?;
    let e = base["entries"].as_array()?.iter().find(|e| e["id"] == base_id)?;
    e["weight"]["description_chars"].as_u64().filter(|_| e["weight"]["measured"] == true)
}

/// Stato dei sette moduli per la scheda Moduli: che cosa contengono, quanto pesano, dove sono accesi.
/// `space_chars`: caratteri attuali dell'elenco (dal contatore), per l'avviso «elenco rosso».
/// `claude_ai_on`: plugin di claude.ai accesi secondo l'ultimo conto dello spazio (per l'avviso dei doppioni, D-64).
pub fn status(store: &Store, space_chars: Option<u64>, claude_ai_on: &[String]) -> Result<Value> {
    let data = store.data_dir();
    let st = state(data);
    let projects: Vec<Value> = {
        let mut q = store.conn().prepare("SELECT id, name, root_path FROM project WHERE archived_at IS NULL ORDER BY name").map_err(AppError::storage)?;
        let rows = q
            .query_map([], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "root": r.get::<_, Option<String>>(2)?})))
            .map_err(AppError::storage)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(AppError::storage)?;
        rows
    };
    let mut out = vec![];
    for m in seed()["modules"].as_array().into_iter().flatten() {
        let id = m["id"].as_str().unwrap_or("");
        let gen: Value = std::fs::read_to_string(state_path(data, id)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let listing = gen["listing_chars"].as_u64().or_else(|| {
            m["plugin"].is_string().then(|| render(m, &[], "0.0.0").map(|r| r.listing_chars as u64).ok()).flatten()
        });
        let whole: Vec<Value> = m["whole"].as_array().into_iter().flatten().filter_map(Value::as_str).map(|b| json!({"id": b, "chars": base_weight(b)})).collect();
        let per_project: Vec<Value> = m["per_project"].as_array().into_iter().flatten().map(|p| {
            let b = p["base_id"].as_str().unwrap_or("");
            json!({"id": b, "plugin": p["plugin"], "chars": base_weight(b), "install": p["install"] == true})
        }).collect();
        let programs: Vec<Value> = m["programs"].as_array().into_iter().flatten().map(|p| json!({"id": p["base_id"], "label": p["label"]})).collect();
        let connectors: Vec<Value> = m["connectors"].as_array().into_iter().flatten().map(|c| json!({"id": c["base_id"], "name": c["name"], "label": c["label"]})).collect();
        let on_projects: Vec<Value> = st[id]["projects"].as_object().into_iter().flatten().filter(|(_, v)| **v == true).map(|(root, _)| {
            let name = projects.iter().find(|p| p["root"] == root.as_str()).and_then(|p| p["name"].as_str()).unwrap_or(root);
            let extras = &st[id]["extras"][root.as_str()];
            json!({"root": root, "name": name, "plugins": extras["plugins"].as_array().cloned().unwrap_or_default(), "connectors": extras["connectors"].as_array().cloned().unwrap_or_default()})
        }).collect();
        let doubles_on: Vec<&str> = m["doubles"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|d| claude_ai_on.iter().any(|c| c == d)).collect();
        out.push(json!({
            "id": id, "label": m["label"], "summary": m["summary"], "release": m["release"], "doubles_on": doubles_on,
            "available": m["plugin"].is_string(), "plugin": m["plugin"],
            "listing_chars": listing, "whole": whole, "per_project": per_project, "connectors": connectors, "programs": programs,
            "on_user": st[id]["user"] == true, "on_projects": on_projects,
            "generated": gen["n"].as_u64().map(|n| format!("1.6.{n}")),
            "refused": gen["refused"], "missing": gen["missing"],
        }));
    }
    // Su 200.000 token l'elenco ha circa 8.000 caratteri (documento 05 §1.4): oltre, il consiglio è «per progetto».
    let red = space_chars.is_some_and(|c| c > 8000);
    Ok(json!({
        "modules": out,
        "projects": projects.into_iter().filter(|p| p["root"].as_str().is_some_and(|r| !r.is_empty())).collect::<Vec<_>>(),
        "space_chars": space_chars, "space_red": red,
        "advice": if red { "L'elenco delle skill è già oltre il limite: accendi i moduli solo nei progetti che li usano." } else { "Su 200.000 token conviene un modulo per progetto." },
    }))
}

/// Accende o spegne un modulo: genera e installa (spento) il suo plugin se serve, poi lo accende o lo spegne per
/// tutto Claude Code (`project_id = None`) o per un progetto. Non tocca lo Standard (T-97).
pub fn set(ops: &mut dyn crate::prepare::Ops, id: &str, enable: bool, project_id: Option<&str>) -> Result<Value> {
    let m = module(id).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Modulo sconosciuto."))?;
    let plugin = m["plugin"].as_str().map(str::to_string).ok_or_else(|| {
        AppError::new(ErrorCode::ValidationFailed, format!("Il modulo «{}» arriva con la versione {}.", m["label"].as_str().unwrap_or(id), m["release"].as_str().unwrap_or("successiva")))
    })?;
    let root = match project_id {
        Some(p) => Some(project_root(ops.store(), p)?),
        None => None,
    };
    let mut deployed = Value::Null;
    if enable {
        let g = generate(ops.store(), id)?;
        let st = ops.call("install_module_status", json!({"plugin": plugin}))?;
        if g.changed || st["installed"].is_null() {
            deployed = ops.call("install_module_deploy", json!({"plugin": plugin}))?;
            if deployed["state"] != "installed" {
                return Err(AppError::new(ErrorCode::ModelFailed, deployed["message"].as_str().unwrap_or("Installazione del modulo non riuscita.").to_string()).with_details(deployed));
            }
        }
    }
    let r = ops.call("install_module_toggle", json!({"plugin": plugin, "enable": enable, "project_root": root.as_ref().map(|p| p.to_string_lossy().to_string())}))?;
    let data = ops.store().data_dir().to_path_buf();
    // Spento in un progetto: si spengono lì anche i plugin altrui e i connettori accesi con lui.
    if let (false, Some(p)) = (enable, &root) {
        let key = p.to_string_lossy().to_string();
        let extras = state(&data)[id]["extras"][key.as_str()].clone();
        for name in extras["plugins"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let _ = ops.call("install_module_foreign_toggle", json!({"plugin": name, "enable": false, "project_root": key}));
        }
        for name in extras["connectors"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let _ = ops.call("install_module_connector", json!({"name": name, "enable": false, "project_root": key}));
        }
        let mut st = state(&data);
        if let Some(o) = st[id]["extras"].as_object_mut() {
            o.remove(&key);
        }
        save_state(&data, &st)?;
    }
    let mut st = state(&data);
    if !st[id].is_object() {
        st[id] = json!({"user": false, "projects": {}});
    }
    match &root {
        None => st[id]["user"] = json!(enable),
        Some(p) => {
            let key = p.to_string_lossy().to_string();
            if enable {
                st[id]["projects"][key] = json!(true);
            } else if let Some(o) = st[id]["projects"].as_object_mut() {
                o.remove(&key);
            }
        }
    }
    save_state(&data, &st)?;
    // 1.7.0 (D-67, V-2): nell'ecosistema si condividono solo i moduli accesi o spenti per tutto Claude Code.
    if root.is_none() && !ECHO_OFF.with(|f| f.get()) && plutonio_multipc::current(ops.store())?.is_some() {
        // La scelta qui è già fatta: se l'ecosistema non la prende (chiave mancante, dati vecchi) non si annulla, si
        // registra soltanto, e «Allinea» sugli altri computer non la vedrà.
        if let Err(e) = plutonio_multipc::record_change(ops.store(), "module.user", json!({"module": id, "enabled": enable})) {
            use plutonio_core::audit_log::{append, Actor, NewEvent, Outcome};
            let masker = ops.store().masker().clone();
            let _ = append(ops.store().conn(), &masker, NewEvent { actor: Actor::User, action: "module.share_failed", subject_type: Some("module"), subject_id: Some(id), outcome: Outcome::Failed, details: json!({"error": e.message}) });
        }
    }
    Ok(json!({"module": id, "plugin": plugin, "enabled": enable, "scope": if root.is_some() { "project" } else { "user" }, "toggle": r, "deployed": deployed}))
}

/// Moduli da allineare: quelli che gli altri PC hanno acceso o spento per tutto Claude Code in modo diverso da qui.
pub fn align_preview(store: &Store, wanted: &std::collections::BTreeMap<String, bool>) -> Vec<Value> {
    let st = state(store.data_dir());
    wanted
        .iter()
        .filter(|(id, on)| module(id).is_some_and(|m| m["plugin"].is_string()) && (st[id.as_str()]["user"] == true) != **on)
        .map(|(id, on)| json!({"module": id, "label": module(id).map(|m| m["label"].clone()), "enabled": on}))
        .collect()
}

/// Accende o spegne un modulo per tutto Claude Code perché lo ha scelto un altro PC dell'ecosistema: come `set`,
/// ma senza ripubblicare la scelta (eviterebbe un rimbalzo fra i PC).
pub fn set_from_ecosystem(ops: &mut dyn crate::prepare::Ops, id: &str, enable: bool) -> Result<Value> {
    let eco = plutonio_multipc::current(ops.store())?;
    if eco.is_none() {
        return Err(AppError::new(ErrorCode::NotFound, "Questo computer non fa parte di un ecosistema."));
    }
    ECHO_OFF.with(|f| f.set(true));
    let r = set(ops, id, enable, None);
    ECHO_OFF.with(|f| f.set(false));
    r
}

thread_local! {
    static ECHO_OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// ---- 1.6.1 (blueprint `specs/release-1.6.1-blueprint.md` §4, D-63): plugin altrui e connettore per progetto ----

/// Accende o spegne in un progetto un plugin altrui (`kind = "plugin"`) o un connettore (`kind = "connector"`)
/// nominato nel modulo. Serve che il modulo sia acceso in quel progetto (per accenderli); non installa nulla.
pub fn set_extra(ops: &mut dyn crate::prepare::Ops, id: &str, kind: &str, name: &str, enable: bool, project_id: &str) -> Result<Value> {
    let m = module(id).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Modulo sconosciuto."))?;
    let named = match kind {
        "plugin" => m["per_project"].as_array().into_iter().flatten().any(|p| p["plugin"] == name),
        "connector" => m["connectors"].as_array().into_iter().flatten().any(|c| c["name"] == name),
        _ => false,
    };
    if !named {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questa voce non fa parte del modulo."));
    }
    let root = project_root(ops.store(), project_id)?;
    let key = root.to_string_lossy().to_string();
    let data = ops.store().data_dir().to_path_buf();
    if enable && state(&data)[id]["projects"][key.as_str()] != true {
        return Err(AppError::new(ErrorCode::ValidationFailed, format!("Prima accendi il modulo «{}» in questo progetto.", m["label"].as_str().unwrap_or(id))));
    }
    // 1.6.2 (D-64, V-1): un plugin altrui con `"install": true` nel modulo si installa (spento) la prima volta.
    let mut installed_now = Value::Null;
    if kind == "plugin" && enable {
        let entry = m["per_project"].as_array().into_iter().flatten().find(|p| p["plugin"] == name).cloned().unwrap_or(Value::Null);
        let st = ops.call("install_module_foreign_status", json!({"plugin": name}))?;
        if st["installed"] != true && entry["install"] == true {
            installed_now = install_foreign(ops, entry["base_id"].as_str().unwrap_or(""), name)?;
        } else if st["enabled_user"] == true {
            // Già installato e acceso per tutto Claude Code (da una versione precedente): il modulo lo vuole solo
            // nel progetto, quindi prima si spegne in ambito utente (1.6.2 sul PC; regola generale dalla 1.6.3, D-65 V-1).
            ops.call("install_module_foreign_toggle", json!({"plugin": name, "enable": false}))?;
            installed_now = json!({"plugin": name, "state": "already_installed", "enabled_user": false});
        }
    }
    let r = if kind == "plugin" {
        ops.call("install_module_foreign_toggle", json!({"plugin": name, "enable": enable, "project_root": key}))?
    } else {
        ops.call("install_module_connector", json!({"name": name, "enable": enable, "project_root": key}))?
    };
    let mut st = state(&data);
    let field = if kind == "plugin" { "plugins" } else { "connectors" };
    let mut list: Vec<String> = st[id]["extras"][key.as_str()][field].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).filter(|n| n != name).collect();
    if enable {
        list.push(name.to_string());
    }
    if !st[id].is_object() {
        st[id] = json!({"user": false, "projects": {}});
    }
    if !st[id]["extras"].is_object() {
        st[id]["extras"] = json!({});
    }
    if !st[id]["extras"][key.as_str()].is_object() {
        st[id]["extras"][key.as_str()] = json!({});
    }
    st[id]["extras"][key.as_str()][field] = json!(list);
    save_state(&data, &st)?;
    Ok(json!({"module": id, "kind": kind, "name": name, "enabled": enable, "result": r, "installed": installed_now}))
}

/// Installa in ambito user, e spegne subito per tutto Claude Code, un plugin altrui con programmi nominato nel modulo
/// (Instagram Agent, D-64 V-1). Prende la versione importata da «Ripara»; l'approvazione è quella di Valerio, data
/// premendo il pulsante (consenso nominato); l'installatore controlla il commit fissato (`FOREIGN_INSTALLABLE`).
pub fn install_foreign(ops: &mut dyn crate::prepare::Ops, base_id: &str, plugin: &str) -> Result<Value> {
    let repo = base_id.split('/').take(2).collect::<Vec<_>>().join("/");
    let vid: Option<String> = ops
        .store()
        .conn()
        .query_row(
            "SELECT v.id FROM component c JOIN component_version v ON v.component_id = c.id
             JOIN source_repository r ON r.id = c.source_repository_id
             WHERE c.component_type = 'plugin' AND c.name = ?1 AND c.archived_at IS NULL
               AND lower(r.url) LIKE '%github.com/' || lower(?2) || '%'
             ORDER BY v.created_at DESC, v.id DESC LIMIT 1",
            rusqlite::params![plugin, repo],
            |r| r.get(0),
        )
        .ok();
    let Some(vid) = vid else {
        return Err(AppError::new(ErrorCode::NotFound, format!("«{plugin}» non è ancora nel catalogo: premi «Ripara» nella Panoramica, poi riprova.")));
    };
    let preview = ops.call("component_decide_preview", json!({"version_id": vid}))?;
    if !matches!(preview["state"].as_str(), Some("approved" | "restricted")) {
        if let Some(msg) = preview["blocked_reason"]["message"].as_str() {
            return Err(AppError::new(ErrorCode::DecisionBlocked, format!("«{plugin}» non si può approvare: {msg}")));
        }
        ops.call("component_decide", json!({"version_id": vid, "plan_hash": preview["plan_hash"], "decision": "approved"}))?;
    }
    let prep = ops.call("install_prepare", json!({"action": "install", "version_id": vid, "scope": "user"}))?;
    let run = ops.call("install_run", json!({"installation_id": prep["installation_id"]}))?;
    if run["installation"]["state"] != "installed" {
        return Err(AppError::new(ErrorCode::ModelFailed, run["result"]["error"]["message"].as_str().unwrap_or("Installazione non riuscita.").to_string()).with_details(run));
    }
    ops.call("install_module_foreign_toggle", json!({"plugin": plugin, "enable": false}))?;
    Ok(json!({"plugin": plugin, "version_id": vid, "state": "installed", "enabled_user": false}))
}
