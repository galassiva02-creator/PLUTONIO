//! Hook di Plutonio (blueprint `specs/release-1.5-blueprint.md` §3–§5, D-61): registro, plugin generato
//! `plutonio-hooks`, file letti dal programma `plutonio-hook.exe` (`hooks-context.json`, `hooks-state.json`).
//!
//! Il registro (`seed/hooks-registry.json`) è la fonte unica: da lì nascono `hooks/hooks.json` e la scheda
//! «Hook» della Panoramica. Nessuna funzione qui avvia programmi o tocca Claude Code: l'installazione passa
//! dall'installatore (`install_hooks_deploy`), che usa i comandi ufficiali `claude plugin`.
//! Fonti: https://code.claude.com/docs/en/hooks e /permissions (lette il 2026-12-12); misure `r15` su NZXT.
use plutonio_core::error::{AppError, Result};
use plutonio_core::store::{sha256_hex, Store};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const REGISTRY: &str = include_str!("../seed/hooks-registry.json");
pub const PLUGIN: &str = "plutonio-hooks";
pub use plutonio_hook::{CONTEXT_FILE, DEFAULT_OFF, HOOKS, STATE_FILE};
/// File del registro scritto nei dati di Plutonio (copia del registro con lo stato calcolato).
pub const REGISTRY_FILE: &str = "hooks-registry.json";
const GEN_STATE: &str = "hooks-plugin-state.json";

pub fn registry() -> Value {
    serde_json::from_str(REGISTRY).expect("hooks-registry.json valido")
}

/// Cartella in cui si genera il plugin (la stessa che legge l'installatore).
pub fn plugin_dir(data: &Path) -> PathBuf {
    data.join("bridge").join(PLUGIN)
}

/// Un percorso nel formato delle regole di permesso: `//` + percorso assoluto, con `/` (Windows: `//c/Users/…`).
pub fn rule_path(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).to_string();
    let b = s.as_bytes();
    if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' {
        format!("//{}{}", (b[0] as char).to_ascii_lowercase(), &s[2..])
    } else {
        format!("//{}", s.trim_start_matches('/'))
    }
}

/// Atomico: file temporaneo, poi rinomina (il programma degli hook non legge mai un file a metà).
fn write_atomic(path: &Path, text: &str) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(AppError::io)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(AppError::io)?;
    std::fs::rename(&tmp, path).map_err(AppError::io)
}

/// I file del plugin `plutonio-hooks` (manifesto e `hooks/hooks.json`, senza BOM). `exe` è il programma degli
/// hook, `data` la cartella dati, `protected` i percorsi protetti dei gestori di H2 sui file di Plutonio.
pub fn render(exe: &Path, data: &Path, protected: &[PathBuf], version: &str) -> Vec<(String, String)> {
    let exe_s = exe.to_string_lossy().to_string();
    let data_s = data.to_string_lossy().to_string();
    let mut events: serde_json::Map<String, Value> = serde_json::Map::new();
    let on = state(data);
    for h in registry()["hooks"].as_array().into_iter().flatten() {
        let id = h["id"].as_str().unwrap_or("");
        // Gli hook avanzati spenti (H6–H11, 1.6.0) restano nel registro e nella scheda, ma non entrano in
        // `hooks.json`: niente processo a ogni evento finché non li accendi (vale dalla sessione dopo il «Ripara»).
        if !plutonio_hook::default_on(id) && on.get(id) != Some(&json!(true)) {
            continue;
        }
        let base = |extra: Value| {
            let mut v = json!({"type": "command", "command": exe_s, "args": ["run", id, "--data", data_s], "timeout": h["timeout_s"]});
            if h["async"] == true {
                v["async"] = json!(true);
            }
            if let Some(o) = extra.as_object() {
                for (k, x) in o {
                    v[k] = x.clone();
                }
            }
            v
        };
        for e in h["events"].as_array().into_iter().flatten() {
            let event = e["event"].as_str().unwrap_or("").to_string();
            let mut handlers = vec![];
            if e["if"] == "plutonio-files" {
                // Un gestore per ogni regola (una sola `if` per gestore): Edit e Write su ogni percorso protetto,
                // con blocco in caso di guasto (risposta 11 del registro delle approvazioni).
                for p in protected {
                    let rp = rule_path(p);
                    let glob = if p.extension().is_some() { rp.clone() } else { format!("{rp}/**") };
                    for tool in ["Edit", "Write"] {
                        handlers.push(base(json!({"if": format!("{tool}({glob})"), "onFailure": "block"})));
                    }
                }
            } else {
                handlers.push(base(json!({})));
            }
            let mut group = json!({"hooks": handlers});
            if let Some(m) = e["matcher"].as_str() {
                group["matcher"] = json!(m);
            }
            events.entry(event).or_insert_with(|| json!([])).as_array_mut().unwrap().push(group);
        }
    }
    let manifest = json!({
        "name": PLUGIN, "version": version,
        "description": "Hook di Plutonio: stato all'avvio, custode dei file e dei comandi pericolosi, memoria nella compattazione, registro d'uso, indizio a ogni richiesta.",
        "author": {"name": "Plutonio"}
    });
    vec![
        (".claude-plugin/plugin.json".into(), serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n"),
        ("hooks/hooks.json".into(), serde_json::to_string_pretty(&json!({"hooks": events})).unwrap_or_default() + "\n"),
    ]
}

/// Interruttori attuali (stato di serie se il file manca: Standard acceso, H6–H11 spenti).
pub fn state(data: &Path) -> serde_json::Map<String, Value> {
    let v: Value = std::fs::read_to_string(data.join(STATE_FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    HOOKS.iter().map(|h| (h.to_string(), json!(v[*h].as_bool().unwrap_or(plutonio_hook::default_on(h))))).collect()
}

/// Accende o spegne un hook (livello 1: vale subito, anche a sessione aperta).
pub fn set_enabled(data: &Path, hook: &str, on: bool) -> Result<Value> {
    if !HOOKS.contains(&hook) {
        return Err(AppError::new(plutonio_core::error::ErrorCode::ValidationFailed, "Hook sconosciuto."));
    }
    let mut s = state(data);
    s.insert(hook.into(), json!(on));
    write_atomic(&data.join(STATE_FILE), &Value::Object(s.clone()).to_string())?;
    Ok(Value::Object(s))
}

/// Testo tra i primi apici inversi di un'etichetta del ponte («plugin `x`» → `x`).
fn inner(label: &str) -> Option<String> {
    let mut it = label.split('`');
    it.next()?;
    it.next().filter(|s| !s.is_empty()).map(str::to_string)
}

/// Contesto per il programma degli hook, da `routing.json` e dallo stato di Plutonio.
/// `config_dir`: cartella di Claude Code (per il percorso della regola); `plutonio_ok`: plugin `plutonio` installato.
pub fn context(doc: &Value, label: &dyn Fn(&str) -> Option<String>, config_dir: Option<&Path>, plutonio_ok: bool, brain: bool, problems: Option<u64>, version: &str) -> Value {
    let mut lines = vec![format!("Plutonio {version} è attivo su questo computer.")];
    lines.push(if plutonio_ok {
        "Per ogni richiesta di lavoro apri prima `plutonio:orchestratore`; per domande generali bastano gli strumenti normali.".into()
    } else {
        "Il plugin `plutonio` (orchestratore) non risulta installato: se servirebbe, dillo alla persona (in Plutonio: «Ripara»).".into()
    });
    let modules: Vec<&str> = doc["modules_on"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !modules.is_empty() {
        lines.push(format!("Moduli accesi: {}.", modules.join(", ")));
    }
    lines.push(if brain { "Second Brain collegato (`plutonio-brain`).".into() } else { "Second Brain non collegato.".to_string() });
    if let Some(n) = problems.filter(|n| *n > 0) {
        lines.push(if n == 1 {
            "Nella Panoramica di Plutonio c'è 1 problema aperto: se tocca il lavoro, dillo alla persona.".to_string()
        } else {
            format!("Nella Panoramica di Plutonio ci sono {n} problemi aperti: se toccano il lavoro, dillo alla persona.")
        });
    }
    let sectors: Vec<Value> = doc["sectors"].as_array().into_iter().flatten().filter(|s| s["skills"].as_array().is_some_and(|a| !a.is_empty())).map(|s| {
        let mut usa: Vec<String> = s["specialists"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
        for k in s["skills"].as_array().into_iter().flatten() {
            if usa.len() >= 3 {
                break;
            }
            if let Some(n) = k["source"].as_str().and_then(label).and_then(|l| inner(&l)) {
                if !usa.contains(&n) {
                    usa.push(n);
                }
            }
        }
        json!({"id": s["id"], "label": s["label"], "reference": s["reference"], "terms": s["hint_terms"], "use": usa})
    }).collect();
    let risks: Vec<Value> = doc["risk_rules"].as_array().into_iter().flatten().map(|r| json!({"label": r["stop_condition"], "terms": r["hint_terms"]})).collect();
    let protected: Vec<String> = config_dir.map(|c| vec![c.join(crate::bridge::RULE_FILE).to_string_lossy().to_string()]).unwrap_or_default();
    let mut agent_start = vec![format!("Stato reale da Plutonio {version}: {}.", if modules.is_empty() { "nessun modulo Avanzato acceso".to_string() } else { format!("moduli accesi {}", modules.join(", ")) })];
    agent_start.push("Usa solo i componenti che hai davvero; chiudi con il formato richiesto da chi ti ha affidato il lavoro.".into());
    json!({
        "start": {"lines": lines, "after_compact": "Dopo il riassunto: per i lavori continua a usare `plutonio:orchestratore` e chiudi con la riga «Usati»."},
        "protected": protected, "sectors": sectors, "risks": risks,
        // 1.6.0 (H7, H8, H11; spenti di serie).
        "agents": {"start": agent_start, "reviewer_markers": ["ESITO:", "PROBLEMI:", "PROVE CONTROLLATE:"]},
        "quality": doc["quality"].as_array().cloned().unwrap_or_default(),
        "programs": BASE_PROGRAMS,
    })
}

/// Nomi dei programmi della base che H11 riconosce in un errore «non trovato» (canali ufficiali, D-36).
pub const BASE_PROGRAMS: [&str; 11] = ["ffmpeg", "uv", "uvx", "node", "npm", "npx", "git", "python", "rtk", "graphify", "typescript-language-server"];

/// Esito della generazione.
pub struct Generated {
    pub version: String,
    pub changed: bool,
}

/// Percorsi protetti dai gestori di H2 con blocco: la regola di Plutonio e la cartella dati.
pub fn protected_paths(data: &Path, config_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut v = vec![];
    if let Some(c) = config_dir {
        v.push(c.join(crate::bridge::RULE_FILE));
    }
    v.push(data.to_path_buf());
    v
}

/// Scrive `hooks-context.json`, il registro con lo stato e, se cambiato, il plugin `plutonio-hooks` in versione
/// `1.5.N` (cresce solo quando cambia il contenuto).
pub fn generate(store: &Store, exe: &Path, config_dir: Option<&Path>) -> Result<Generated> {
    let data = store.data_dir().to_path_buf();
    let (mut doc, _) = crate::routing::current(store)?;
    // Moduli Avanzati accesi per tutto Claude Code (1.6.0): li dice H1.
    for m in crate::modules::on_globally(&data) {
        if let Some(a) = doc["modules_on"].as_array_mut() {
            if !a.iter().any(|x| x == m.as_str()) {
                a.push(json!(m));
            }
        }
    }
    let label = crate::bridge::route_labeler(store)?;
    let plutonio_ok = crate::bridge::installed(store)?.is_some();
    let brain = crate::bridge::brain_connected(store);
    let problems = crate::health::last(store).and_then(|r| r["problems"].as_u64());
    let mut ctx = context(&doc, &*label, config_dir, plutonio_ok, brain, problems, plutonio_core::consent::PLUTONIO_VERSION);
    // 1.8.3: i moduli accesi solo in un progetto; H1 li aggiunge quando la sessione parte in quella cartella.
    ctx["project_modules"] = crate::modules::on_in_projects_only(&data);
    write_atomic(&data.join(CONTEXT_FILE), &serde_json::to_string_pretty(&ctx).unwrap_or_default())?;
    let protected = protected_paths(&data, config_dir);
    let probe = render(exe, &data, &protected, "0.0.0");
    let hash = sha256_hex(probe.iter().map(|(p, c)| format!("{p}\n{c}")).collect::<Vec<_>>().join("\n--\n").as_bytes());
    let st: Value = std::fs::read_to_string(data.join(GEN_STATE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({}));
    let n = st["n"].as_u64().unwrap_or(0);
    let dir = plugin_dir(&data);
    if st["hash"].as_str() == Some(hash.as_str()) && dir.join("hooks/hooks.json").is_file() {
        return Ok(Generated { version: format!("1.5.{n}"), changed: false });
    }
    let n = n + 1;
    let version = format!("1.5.{n}");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(AppError::io)?;
    }
    for (rel, text) in render(exe, &data, &protected, &version) {
        let p = dir.join(&rel);
        std::fs::create_dir_all(p.parent().unwrap_or(&dir)).map_err(AppError::io)?;
        std::fs::write(&p, text).map_err(AppError::io)?;
    }
    write_atomic(&data.join(GEN_STATE), &json!({"n": n, "hash": hash}).to_string())?;
    Ok(Generated { version, changed: true })
}

/// Versione dell'ultima generazione (`None` se mai generato).
pub fn generated_version(data: &Path) -> Option<String> {
    let st: Value = std::fs::read_to_string(data.join(GEN_STATE)).ok().and_then(|t| serde_json::from_str(&t).ok())?;
    st["n"].as_u64().map(|n| format!("1.5.{n}"))
}

// ---- 1.5.0 §5: inventario degli hook di terzi e accettazione per plugin (fine del D-56) ----

const ACCEPTED_FILE: &str = "hooks-accepted.json";

/// Che cosa esegue un hook, in breve: programma e argomenti come scritti (variabili non espanse), al più 160 caratteri.
fn describe(h: &Value) -> String {
    let t = h["type"].as_str().unwrap_or("command");
    let s = match t {
        "command" => {
            let mut c = h["command"].as_str().unwrap_or("").to_string();
            for a in h["args"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                c.push(' ');
                c.push_str(a);
            }
            c
        }
        "http" => format!("chiamata web a {}", h["url"].as_str().unwrap_or("?").split('/').take(3).collect::<Vec<_>>().join("/")),
        "prompt" | "agent" => "domanda al modello".into(),
        other => other.to_string(),
    };
    let short: String = s.chars().take(160).collect();
    if short.len() < s.len() { format!("{short}…") } else { short }
}

/// Le voci di un oggetto `{"hooks": {..}}`: evento, filtro, tipo e che cosa esegue.
pub fn entries(v: &Value) -> Vec<Value> {
    let mut out = vec![];
    for (event, groups) in v["hooks"].as_object().into_iter().flatten() {
        for g in groups.as_array().into_iter().flatten() {
            for h in g["hooks"].as_array().into_iter().flatten() {
                out.push(json!({
                    "event": event, "matcher": g["matcher"].as_str().unwrap_or(""), "type": h["type"].as_str().unwrap_or("command"),
                    "run": describe(h), "async": h["async"] == true,
                }));
            }
        }
    }
    out
}

fn accepted(data: &Path) -> serde_json::Map<String, Value> {
    std::fs::read_to_string(data.join(ACCEPTED_FILE)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["plugins"].as_object().cloned()).unwrap_or_default()
}

/// Impronta degli hook di un plugin: cambia se cambia un evento, un filtro o un comando.
pub fn fingerprint(v: &Value) -> String {
    sha256_hex(v["hooks"].to_string().as_bytes()).trim_start_matches("sha256:").to_string()
}

/// Inventario: per ogni plugin (e per `settings.json` personale) gli hook, l'impronta e lo stato
/// `plutonio`, `accettato`, `cambiato`, `da_decidere` o `spento`; più i conti per la Panoramica.
pub fn inventory(plugins: &[Value], config_dir: Option<&Path>, data: &Path) -> Value {
    let acc = accepted(data);
    let mut sources: Vec<(String, String, bool, Value)> = vec![];
    for p in plugins {
        let Some(id) = p["id"].as_str() else { continue };
        let Some(root) = p["install_path"].as_str().or(p["installPath"].as_str()).map(PathBuf::from).filter(|r| r.is_dir()) else { continue };
        let v = crate::space::plugin_hooks_value(&root);
        sources.push((id.to_string(), crate::space::origin(id, p["scope"].as_str().unwrap_or("")).to_string(), p["enabled"] == true, v));
    }
    if let Some(c) = config_dir {
        let v = std::fs::read_to_string(c.join("settings.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        sources.push(("settings.json personale".into(), "personal".into(), true, json!({"hooks": v["hooks"]})));
    }
    let (mut at_start, mut ours, mut to_decide) = (0usize, 0usize, 0usize);
    let mut rows = vec![];
    for (id, origin, enabled, v) in sources {
        let list = entries(&v);
        if list.is_empty() {
            continue;
        }
        let fp = fingerprint(&v);
        let mine = id.split('@').next() == Some(PLUGIN) && origin == "plutonio";
        let status = if mine {
            "plutonio"
        } else if !enabled {
            "spento"
        } else {
            match acc.get(&id).and_then(|a| a["fingerprint"].as_str()) {
                Some(f) if f == fp => "accettato",
                Some(_) => "cambiato",
                None => "da_decidere",
            }
        };
        if enabled {
            at_start += list.len();
            if mine {
                ours += list.len();
            }
        }
        if matches!(status, "cambiato" | "da_decidere") {
            to_decide += 1;
        }
        rows.push(json!({"id": id, "origin": origin, "enabled": enabled, "status": status, "fingerprint": fp, "count": list.len(), "hooks": list}));
    }
    json!({"at_start": at_start, "plutonio": ours, "to_decide": to_decide, "plugins": rows})
}

/// «Accetta»: vale solo per gli hook visti (stessa impronta); se poi cambiano, il plugin torna «cambiato».
pub fn accept(data: &Path, id: &str, fp: &str, at: &str) -> Result<Value> {
    if id.trim().is_empty() || fp.len() != 64 {
        return Err(AppError::new(plutonio_core::error::ErrorCode::ValidationFailed, "Manca il plugin o l'impronta dei suoi hook."));
    }
    let mut acc = accepted(data);
    acc.insert(id.to_string(), json!({"fingerprint": fp, "at": at}));
    write_atomic(&data.join(ACCEPTED_FILE), &json!({"plugins": acc}).to_string())?;
    Ok(json!({"plugin": id, "accepted": true}))
}

/// L'ultimo esito di ogni hook di Plutonio (dagli ultimi due giorni di registro).
pub fn last_outcomes(data: &Path) -> serde_json::Map<String, Value> {
    let dir = data.join(plutonio_hook::LOG_DIR);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).collect();
    files.sort();
    let mut out = serde_json::Map::new();
    for f in files.iter().rev().take(2).rev() {
        for line in std::fs::read_to_string(f).unwrap_or_default().lines() {
            if let Ok(v) = serde_json::from_str::<Value>(line) {
                if let Some(h) = v["hook_id"].as_str() {
                    out.insert(h.to_string(), json!({"ts": v["ts"], "outcome": v["outcome"], "ms": v["ms"]}));
                }
            }
        }
    }
    out
}

/// La scheda «Hook» della Panoramica: hook di Plutonio (interruttore, ultimo esito) e inventario dei terzi.
pub fn panel(plugins: &[Value], config_dir: Option<&Path>, data: &Path) -> Value {
    let st = state(data);
    let last = last_outcomes(data);
    let own: Vec<Value> = registry()["hooks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            let id = h["id"].as_str().unwrap_or("");
            json!({"id": id, "name": h["name"], "description": h["description"], "package": h["package"], "default_enabled": h["default_enabled"], "enabled": st.get(id).cloned().unwrap_or(json!(plutonio_hook::default_on(id))), "last": last.get(id).cloned().unwrap_or(Value::Null)})
        })
        .collect();
    json!({"own": own, "generated": generated_version(data), "inventory": inventory(plugins, config_dir, data), "permissions": crate::permissions::status(config_dir, data)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_paths() {
        assert_eq!(rule_path(Path::new("C:\\Users\\a\\AppData\\Local\\dev.plutonio.app\\data")), "//c/Users/a/AppData/Local/dev.plutonio.app/data");
        assert_eq!(rule_path(Path::new("/home/a/.local/data")), "//home/a/.local/data");
    }
}
