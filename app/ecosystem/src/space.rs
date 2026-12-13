//! Contatore dello spazio in Claude Code (blueprint 1.3.0 §3, FR-048, NFR-19).
//!
//! Conta in sola lettura, senza avviare Claude, quanto occupano nel contesto le descrizioni delle skill accese,
//! gli agenti, gli hook e il testo sempre caricato. Metodo dell'inventario di NZXT dell'11 dicembre 2026
//! (`.tmp\audit-claude-code\report.md` §2): skill = cartelle indicate da `skills` nel `plugin.json`, altrimenti
//! `skills/*/SKILL.md` più un eventuale `SKILL.md` in radice; caratteri = `description` + `when_to_use`;
//! escluse le skill con `disable-model-invocation`.
//!
//! Fonti verificate il 2026-12-12 (code.claude.com/docs/en/skills): `description` + `when_to_use` tagliati a 1.536
//! caratteri per skill nell'elenco; l'elenco vale l'1% della finestra di contesto. Con 200.000 token l'1% è circa
//! 8.000 caratteri [INF: 4 caratteri per token], da cui le soglie.
use plutonio_import::text::{split_frontmatter, Frontmatter};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Taglio di Claude Code per skill (`skillListingMaxDescChars` predefinito).
pub const DESC_CAP: usize = 1536;
/// Riferimento predefinito (approvazione 9 di Valerio): modello da 200.000 token.
pub const DEFAULT_REFERENCE: u64 = 200_000;

/// Una skill contata.
#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub chars: usize,
    pub capped: usize,
    pub manual_only: bool,
}

/// Peso di una sorgente (un plugin o le skill personali).
#[derive(Debug, Clone)]
pub struct Source {
    pub id: String,
    /// `plutonio`, `claude_ai`, `builtin`, `personal`, `other`.
    pub origin: String,
    pub enabled: bool,
    pub skills: Vec<Skill>,
    pub agents: usize,
    pub agent_chars: usize,
    pub commands: usize,
    pub hooks: BTreeMap<String, usize>,
    /// 1.8.0: ambito dell'elenco di Claude Code (`user`, `local`, `project`…) e cartella del progetto, così
    /// l'interfaccia mostra una voce sola per plugin («spento per tutti, acceso in N progetti»).
    pub scope: String,
    pub project: Option<String>,
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn fm_str(fm: &Frontmatter, key: &str) -> String {
    fm.str(key).unwrap_or_default()
}

fn truthy(fm: &Frontmatter, key: &str) -> bool {
    fm.map().and_then(|m| m.get(key)).is_some_and(|v| v == &Value::Bool(true) || v.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case("true")))
}

/// Legge un `SKILL.md`: nome, caratteri di `description` + `when_to_use`, taglio, solo a comando.
pub fn skill(path: &Path) -> Option<Skill> {
    let text = read(path)?;
    let (fm, _) = split_frontmatter(&text);
    let dir_name = path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let name = fm.str("name").unwrap_or(dir_name);
    let chars = fm_str(&fm, "description").chars().count() + fm_str(&fm, "when_to_use").chars().count();
    Some(Skill { name, chars, capped: chars.min(DESC_CAP), manual_only: truthy(&fm, "disable-model-invocation") })
}

fn skill_files_in(dir: &Path) -> Vec<PathBuf> {
    if dir.join("SKILL.md").is_file() {
        return vec![dir.join("SKILL.md")];
    }
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path().join("SKILL.md")).filter(|p| p.is_file()).collect();
    out.sort();
    out
}

fn manifest(root: &Path) -> Value {
    read(&root.join(".claude-plugin").join("plugin.json")).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

fn paths_of(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => vec![],
    }
}

/// Skill di un plugin, con il metodo dell'inventario.
pub fn plugin_skills(root: &Path) -> Vec<Skill> {
    let m = manifest(root);
    let mut files: Vec<PathBuf> = vec![];
    let declared = paths_of(&m["skills"]);
    if declared.is_empty() {
        files.extend(skill_files_in(&root.join("skills")).into_iter().filter(|p| p.parent() != Some(&root.join("skills"))));
        if root.join("SKILL.md").is_file() {
            files.push(root.join("SKILL.md"));
        }
    } else {
        for d in declared {
            files.extend(skill_files_in(&root.join(d.trim_start_matches("./"))));
        }
    }
    files.dedup();
    files.iter().filter_map(|p| skill(p)).collect()
}

fn md_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect();
    out.sort();
    out
}

fn agents(dir: &Path) -> (usize, usize) {
    let files = md_files(dir);
    let chars = files.iter().filter_map(|p| read(p)).map(|t| fm_str(&split_frontmatter(&t).0, "description").chars().count()).sum();
    (files.len(), chars)
}

/// Hook per evento in un oggetto `{"hooks": {"Evento": [{"hooks": [..]}]}}` (forma di `hooks.json` e di `settings.json`).
pub fn hooks_of(v: &Value) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let Some(events) = v["hooks"].as_object() else { return out };
    for (event, groups) in events {
        let n: usize = groups.as_array().into_iter().flatten().map(|g| g["hooks"].as_array().map_or(1, Vec::len)).sum();
        if n > 0 {
            *out.entry(event.clone()).or_default() += n;
        }
    }
    out
}

fn plugin_hooks(root: &Path) -> BTreeMap<String, usize> {
    hooks_of(&plugin_hooks_value(root))
}

/// L'oggetto `{"hooks": {..}}` di un plugin: `hooks/hooks.json` oppure la chiave `hooks` del manifest
/// (oggetto o percorso). `Null` se il plugin non ha hook.
pub fn plugin_hooks_value(root: &Path) -> Value {
    let m = manifest(root);
    let mut v = read(&root.join("hooks").join("hooks.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
    if m["hooks"].is_object() {
        v = json!({"hooks": m["hooks"]});
    } else if let Some(p) = m["hooks"].as_str() {
        if let Some(x) = read(&root.join(p.trim_start_matches("./"))).and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            v = x;
        }
    }
    v
}

/// Provenienza dal nome `plugin@marketplace` e dall'ambito.
pub fn origin(id: &str, scope: &str) -> &'static str {
    if id.ends_with("@plutonio-local") {
        "plutonio"
    } else if id.ends_with("@synced") || scope == "synced" {
        "claude_ai"
    } else if id.ends_with("@builtin") {
        "builtin"
    } else {
        "other"
    }
}

/// Le sorgenti: i plugin dell'elenco di `claude plugin list` (con `install_path`) e le skill personali.
pub fn sources(plugins: &[Value], config_dir: Option<&Path>) -> Vec<Source> {
    let mut out = vec![];
    for p in plugins {
        let Some(id) = p["id"].as_str() else { continue };
        let scope = p["scope"].as_str().unwrap_or("");
        let root = p["install_path"].as_str().or(p["installPath"].as_str()).map(PathBuf::from);
        let (skills, (agents_n, agent_chars), commands, hooks) = match &root {
            Some(r) if r.is_dir() => (plugin_skills(r), agents(&r.join("agents")), md_files(&r.join("commands")).len(), plugin_hooks(r)),
            _ => (vec![], (0, 0), 0, BTreeMap::new()),
        };
        out.push(Source {
            id: id.to_string(),
            origin: origin(id, scope).to_string(),
            enabled: p["enabled"] == true,
            skills,
            agents: agents_n,
            agent_chars,
            commands,
            hooks,
            scope: scope.to_string(),
            project: p["project_path"].as_str().or(p["projectPath"].as_str()).map(str::to_string),
        });
    }
    if let Some(c) = config_dir {
        let skills: Vec<Skill> = skill_files_in(&c.join("skills")).iter().filter(|p| p.parent() != Some(&c.join("skills"))).filter_map(|p| skill(p)).collect();
        let (agents_n, agent_chars) = agents(&c.join("agents"));
        let settings = read(&c.join("settings.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or(Value::Null);
        out.push(Source {
            id: "personali".into(),
            origin: "personal".into(),
            enabled: true,
            skills,
            agents: agents_n,
            agent_chars,
            commands: md_files(&c.join("commands")).len(),
            hooks: hooks_of(&settings),
            scope: "user".into(),
            project: None,
        });
    }
    out
}

/// Testo che Claude carica sempre: `CLAUDE.md` personale e regole senza `paths:`.
pub fn always_loaded(config_dir: Option<&Path>) -> usize {
    let Some(c) = config_dir else { return 0 };
    let mut n = read(&c.join("CLAUDE.md")).map_or(0, |t| t.chars().count());
    let mut stack = vec![c.join("rules")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                if let Some(t) = read(&p) {
                    let (fm, _) = split_frontmatter(&t);
                    if fm.map().and_then(|m| m.get("paths")).is_none() {
                        n += t.chars().count();
                    }
                }
            }
        }
    }
    n
}

/// Colore di un valore rispetto a due soglie: verde fino a `green`, giallo fino a `yellow`, poi rosso.
pub fn color(value: usize, green: usize, yellow: usize) -> &'static str {
    if value <= green {
        "green"
    } else if value <= yellow {
        "yellow"
    } else {
        "red"
    }
}

fn worst<'a>(colors: impl IntoIterator<Item = &'a str>) -> &'a str {
    let mut w = "green";
    for c in colors {
        if c == "red" {
            return "red";
        }
        if c == "yellow" {
            w = "yellow";
        }
    }
    w
}

/// Conteggio completo. `reference_tokens`: 200.000 (predefinito) o 1.000.000 (soglie delle descrizioni ×5).
pub fn count(sources: &[Source], always_chars: usize, reference_tokens: u64) -> Value {
    let k = if reference_tokens >= 1_000_000 { 5 } else { 1 };
    let on: Vec<&Source> = sources.iter().filter(|s| s.enabled).collect();
    let listed = |s: &Source| s.skills.iter().filter(|k| !k.manual_only).cloned().collect::<Vec<_>>();
    let skills: usize = on.iter().map(|s| listed(s).len()).sum();
    let chars: usize = on.iter().map(|s| listed(s).iter().map(|k| k.chars).sum::<usize>()).sum();
    let capped: usize = on.iter().map(|s| listed(s).iter().map(|k| k.capped).sum::<usize>()).sum();
    let agent_chars: usize = on.iter().map(|s| s.agent_chars).sum();
    let agents: usize = on.iter().map(|s| s.agents).sum();
    let commands: usize = on.iter().map(|s| s.commands).sum();
    let hook = |e: &str| on.iter().map(|s| s.hooks.get(e).copied().unwrap_or(0)).sum::<usize>();
    let (start, prompt) = (hook("SessionStart"), hook("UserPromptSubmit"));

    // Doppioni: stesso nome di skill in più sorgenti accese.
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for s in &on {
        for k in listed(s) {
            let v = by_name.entry(k.name.clone()).or_default();
            if !v.contains(&s.id) {
                v.push(s.id.clone());
            }
        }
    }
    let duplicates: Vec<Value> = by_name.into_iter().filter(|(_, v)| v.len() > 1).map(|(n, v)| json!({"skill": n, "sources": v})).collect();

    let mut breakdown: Vec<Value> = sources
        .iter()
        .map(|s| {
            let l = listed(s);
            let c: usize = l.iter().map(|k| k.capped).sum();
            json!({
                "id": s.id, "origin": s.origin, "enabled": s.enabled, "skills": l.len(), "chars": c,
                "share": if capped > 0 && s.enabled { (c as f64 * 1000.0 / capped as f64).round() / 10.0 } else { 0.0 },
                "agents": s.agents, "commands": s.commands, "hooks": s.hooks, "scope": s.scope, "project": s.project,
                "skill_names": l.iter().map(|k| k.name.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    breakdown.sort_by(|a, b| b["enabled"].as_bool().cmp(&a["enabled"].as_bool()).then(b["chars"].as_u64().cmp(&a["chars"].as_u64())));

    let rows = json!({
        "descriptions": {"value": capped, "raw": chars, "color": color(capped, 6_400 * k, 8_000 * k), "green": 6_400 * k, "yellow": 8_000 * k},
        "skills": {"value": skills, "color": color(skills, 40, 80)},
        "agents": {"value": agent_chars, "count": agents, "color": color(agent_chars, 20_000, 60_000)},
        "session_start": {"value": start, "color": color(start, 2, 4)},
        "user_prompt": {"value": prompt, "color": color(prompt, 0, 1)},
        "always_loaded": {"value": always_chars, "color": color(always_chars, 4_000, 10_000)},
        "commands": {"value": commands},
    });
    let status = worst(["descriptions", "skills", "agents", "session_start", "user_prompt", "always_loaded"].iter().map(|r| rows[r]["color"].as_str().unwrap_or("green")));
    json!({"reference_tokens": reference_tokens, "status": status, "rows": rows, "breakdown": breakdown, "duplicates": duplicates})
}

// ------------------------------------------------------------------ Proposte (blueprint 1.3.0 §4, FR-049)

pub const BASE: &str = include_str!("../../core/seed/ecosystem-base.json");

fn kebab(s: &str) -> String {
    let mut k = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            k.push(c.to_ascii_lowercase());
        } else if !k.ends_with('-') && !k.is_empty() {
            k.push('-');
        }
    }
    k.trim_end_matches('-').to_string()
}

/// Livello della base per nome di plugin: nome della voce, con e senza `plutonio-`, ultimo pezzo della fonte e
/// nomi dei componenti nominati. Il nome più preciso (componente) vince sul nome del repository.
pub fn base_levels() -> BTreeMap<String, String> {
    let base: Value = serde_json::from_str(&plutonio_multipc::align::base_json()).unwrap_or(Value::Null);
    let mut broad = BTreeMap::new();
    let mut exact = BTreeMap::new();
    for e in base["entries"].as_array().into_iter().flatten() {
        let Some(level) = e["level"].as_str() else { continue };
        let mut names = vec![];
        if let Some(n) = e["name"].as_str() {
            names.push(kebab(n));
        }
        for src in [e["source"]["url"].as_str(), e["id"].as_str()].into_iter().flatten() {
            if let Some(last) = src.trim_end_matches('/').rsplit('/').next() {
                names.push(kebab(last));
            }
        }
        for n in names {
            broad.entry(n.clone()).or_insert(level.to_string());
            broad.entry(format!("plutonio-{n}")).or_insert(level.to_string());
        }
        for c in e["components"].as_array().into_iter().flatten() {
            if let Some(n) = c.as_str().or(c["name"].as_str()) {
                let n = kebab(n.rsplit('/').next().unwrap_or(n));
                exact.insert(n.clone(), level.to_string());
                exact.insert(format!("plutonio-{n}"), level.to_string());
            }
        }
    }
    broad.extend(exact);
    broad
}

/// Skill aperte negli ultimi `days` giorni, dalle conversazioni salvate di Claude Code (`projects/**/*.jsonl`),
/// in sola lettura: chiamate allo strumento `Skill` con il loro nome. `None` se la cartella non c'è.
pub fn usage(config_dir: Option<&Path>, days: u64) -> Option<BTreeMap<String, usize>> {
    let root = config_dir?.join("projects");
    if !root.is_dir() {
        return None;
    }
    let limit = std::time::SystemTime::now().checked_sub(std::time::Duration::from_secs(days * 86_400))?;
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    let mut stack = vec![root];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let recent = e.metadata().and_then(|m| m.modified()).map(|t| t >= limit).unwrap_or(false);
            if !recent || p.extension().is_none_or(|x| x != "jsonl") {
                continue;
            }
            let Some(text) = read(&p) else { continue };
            for line in text.lines().filter(|l| l.contains("\"Skill\"")) {
                let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
                for c in v["message"]["content"].as_array().into_iter().flatten() {
                    if c["type"] == "tool_use" && c["name"] == "Skill" {
                        if let Some(s) = c["input"]["skill"].as_str() {
                            *out.entry(s.to_string()).or_default() += 1;
                        }
                    }
                }
            }
        }
    }
    Some(out)
}

fn plugin_name(id: &str) -> &str {
    id.split('@').next().unwrap_or(id)
}

/// Un plugin è «pesante» solo se pesa davvero: almeno il 10% delle descrizioni **e** almeno 1.000 caratteri.
pub const HEAVY_MIN_CHARS: usize = 1_000;

/// Proposte di spegnimento, nell'ordine fisso del blueprint: pesanti non usati, doppioni, voci Specialistiche o
/// Escluse. Mai le voci Standard, il plugin `plutonio`, i plugin integrati e le skill personali. I plugin di
/// claude.ai compaiono con `who: "you"`: li spegne Valerio (approvazione 9).
pub fn proposals(space: &Value, levels: &BTreeMap<String, String>, used: Option<&BTreeMap<String, usize>>) -> Value {
    let rows: Vec<&Value> = space["breakdown"].as_array().into_iter().flatten().filter(|b| b["enabled"] == true).collect();
    let uses = |b: &Value| -> Option<usize> {
        let name = plugin_name(b["id"].as_str().unwrap_or(""));
        let names: Vec<String> = b["skill_names"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        used.map(|u| u.iter().filter(|(k, _)| k.split_once(':').map_or(names.contains(k), |(p, _)| p == name)).map(|(_, n)| *n).sum())
    };
    let level = |b: &Value| levels.get(plugin_name(b["id"].as_str().unwrap_or(""))).cloned();
    let eligible = |b: &Value| {
        let name = plugin_name(b["id"].as_str().unwrap_or(""));
        !matches!(b["origin"].as_str(), Some("builtin") | Some("personal")) && name != "plutonio" && level(b).as_deref() != Some("STANDARD") && b["skills"].as_u64().unwrap_or(0) + b["agents"].as_u64().unwrap_or(0) > 0
    };
    // Per ogni plugin, quante delle sue skill esistono anche in un'altra sorgente accesa (e quale).
    let mut dup_of: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    for d in space["duplicates"].as_array().into_iter().flatten() {
        let src: Vec<String> = d["sources"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        for s in &src {
            let e = dup_of.entry(s.clone()).or_default();
            e.0 += 1;
            for o in src.iter().filter(|o| *o != s) {
                if !e.1.contains(o) {
                    e.1.push(o.clone());
                }
            }
        }
    }
    // Nella base: i plugin installati da Plutonio (vengono dalla base) e quelli che la base nomina.
    let origin_of: BTreeMap<String, String> = rows.iter().map(|b| (b["id"].as_str().unwrap_or("").to_string(), b["origin"].as_str().unwrap_or("").to_string())).collect();
    let in_base = |id: &str| origin_of.get(id).is_some_and(|o| o == "plutonio") || levels.contains_key(plugin_name(id));
    let mut out: Vec<Value> = vec![];
    let mut seen: Vec<String> = vec![];
    let mut add = |b: &Value, category: &str, reason: String, out: &mut Vec<Value>| {
        let id = b["id"].as_str().unwrap_or("").to_string();
        if seen.contains(&id) {
            return;
        }
        seen.push(id.clone());
        let lose: Vec<Value> = b["skill_names"].as_array().cloned().unwrap_or_default().into_iter().take(12).collect();
        out.push(json!({
            "plugin": id, "category": category, "reason": reason,
            "who": if b["origin"] == "claude_ai" { "you" } else { "plutonio" },
            "skills": b["skills"], "chars": b["chars"], "share": b["share"], "level": level(b), "used_30d": uses(b), "lose": lose,
        }));
    };
    // 1. Pesanti (almeno il 10% delle descrizioni e 1.000 caratteri) e non usati negli ultimi 30 giorni (o uso non misurabile).
    let mut heavy: Vec<&Value> = rows.iter().copied().filter(|b| eligible(b) && b["share"].as_f64().unwrap_or(0.0) >= 10.0 && b["chars"].as_u64().unwrap_or(0) >= HEAVY_MIN_CHARS as u64 && uses(b).unwrap_or(0) == 0).collect();
    heavy.sort_by(|a, b| b["chars"].as_u64().cmp(&a["chars"].as_u64()));
    for b in heavy {
        let u = if used.is_some() { "mai usato negli ultimi 30 giorni" } else { "uso non misurabile [INF]" };
        add(b, "heavy", format!("Occupa il {}% dello spazio delle descrizioni ({} skill), {u}.", b["share"], b["skills"]), &mut out);
    }
    // 2. Doppioni: plugin con almeno metà delle skill già presenti altrove; si spegne la copia fuori dalla base.
    for b in rows.iter().copied().filter(|b| eligible(b)) {
        let id = b["id"].as_str().unwrap_or("");
        let Some((n, others)) = dup_of.get(id) else { continue };
        let total = b["skills"].as_u64().unwrap_or(0) as usize;
        if total == 0 || *n * 2 < total {
            continue;
        }
        // Se l'altra copia è fuori dalla base e questa è dentro, si propone l'altra (quando arriva il suo turno).
        if in_base(id) && others.iter().any(|o| !in_base(o)) {
            continue;
        }
        add(b, "duplicate", format!("{n} delle sue {total} skill ci sono già in {}.", others.join(", ")), &mut out);
    }
    // 3. Voci della base diventate Specialistiche o Escluse con la 1.2.0, ancora accese.
    for b in rows.iter().copied().filter(|b| eligible(b)) {
        if let Some(l @ ("SPECIALISTICO" | "ESCLUSO")) = level(b).as_deref() {
            let why = if l == "ESCLUSO" { "esclusa dalla base" } else { "specialistica: si accende solo quando serve" };
            add(b, "level", format!("Voce {why} (decisione della nuova architettura)."), &mut out);
        }
    }
    Value::Array(out)
}

// ------------------------------------------------------------------ Spegni e Riaccendi (blueprint 1.3.0 §4, V-1)

fn installation_of(store: &plutonio_core::Store, plugin: &str, state: &str) -> Option<String> {
    store
        .conn()
        .query_row(
            "SELECT i.id FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE p.plugin_name = ?1 AND i.state = ?2 ORDER BY i.rowid DESC LIMIT 1",
            [plugin, state],
            |r| r.get::<_, String>(0),
        )
        .ok()
}

fn one(ops: &mut dyn crate::prepare::Ops, id: &str, enable: bool) -> plutonio_core::error::Result<Value> {
    use plutonio_core::error::{AppError, ErrorCode};
    let name = plugin_name(id).to_string();
    if !enable && (name == "plutonio" || base_levels().get(&name).map(String::as_str) == Some("STANDARD")) {
        return Err(AppError::new(ErrorCode::IoDenied, "Questa voce fa parte dello Standard: Plutonio non la spegne."));
    }
    if id.ends_with("@plutonio-local") {
        // Installato da Plutonio: si passa dal ciclo di vita dell'installatore, così l'installazione resta coerente.
        let (from, action) = if enable { ("disabled", "enable") } else { ("installed", "disable") };
        let Some(current) = installation_of(ops.store(), &name, from) else {
            // Orfano: in Claude Code ma senza installazione in Plutonio (1.4.0 §6, T-80) → comandi diretti.
            if name == "plutonio" || installation_of(ops.store(), &name, if enable { "installed" } else { "disabled" }).is_some() {
                return Err(AppError::new(ErrorCode::NotFound, format!("Non trovo l'installazione di «{name}» in Plutonio.")));
            }
            return ops.call("install_plugin_toggle", json!({"plugin": id, "enable": enable, "confirmed": !enable}));
        };
        let p = ops.call("install_prepare", json!({"action": action, "installation_id": current}))?;
        let new_id = p["installation_id"].as_str().unwrap_or_default().to_string();
        let r = ops.call("install_run", json!({"installation_id": new_id, "confirmed_plan_hash": p["plan_hash"]}))?;
        let ok = r["installation"]["state"] == if enable { "installed" } else { "disabled" };
        if !ok {
            return Err(AppError::new(ErrorCode::ModelFailed, r["result"]["error"]["message"].as_str().unwrap_or("Claude Code non ha eseguito il comando.").to_string()));
        }
        Ok(json!({"plugin": id, "enabled": enable}))
    } else {
        ops.call("install_plugin_toggle", json!({"plugin": id, "enable": enable, "confirmed": !enable}))
    }
}

/// «Spegni i selezionati»: un esito per voce, una voce che non riesce non ferma le altre.
pub fn disable(ops: &mut dyn crate::prepare::Ops, plugins: &[String], confirmed: bool) -> plutonio_core::error::Result<Value> {
    if !confirmed {
        return Err(plutonio_core::error::AppError::new(plutonio_core::error::ErrorCode::ApprovalRequired, "Scegli nell'elenco che cosa spegnere, poi premi «Spegni i selezionati»."));
    }
    let results: Vec<Value> = plugins
        .iter()
        .map(|p| match one(ops, p, false) {
            Ok(_) => json!({"plugin": p, "ok": true}),
            Err(e) => json!({"plugin": p, "ok": false, "message": e.message}),
        })
        .collect();
    Ok(json!({"results": results}))
}

/// «Riaccendi».
pub fn enable(ops: &mut dyn crate::prepare::Ops, plugin: &str) -> plutonio_core::error::Result<Value> {
    one(ops, plugin, true)
}

/// Quanto aggiunge ogni modulo Avanzato se acceso (blueprint 1.3.0 §5): voci e caratteri delle descrizioni misurati
/// al commit fissato (`weight` della base; `null` dove non misurato).
pub fn modules() -> Value {
    let base: Value = serde_json::from_str(&plutonio_multipc::align::base_json()).unwrap_or(Value::Null);
    let mut m: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for e in base["entries"].as_array().into_iter().flatten().filter(|e| e["level"] == "AVANZATO") {
        let Some(module) = e["module"].as_str() else { continue };
        let x = m.entry(module.to_string()).or_default();
        x.0 += 1;
        match e["weight"]["description_chars"].as_u64().filter(|_| e["weight"]["measured"] == true) {
            Some(c) => x.1 += c as usize,
            None => x.2 += 1,
        }
    }
    Value::Array(m.into_iter().map(|(k, (n, c, unknown))| json!({"module": k, "entries": n, "chars": c, "unmeasured": unknown})).collect())
}
