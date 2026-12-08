//! Riconoscimento dei componenti a partire dall'inventario (blueprint §6–§9).
//!
//! Le regole seguono la documentazione ufficiale di Claude Code letta il
//! 7 dicembre 2026 (elenco in `specs/phase-2-blueprint.md` §16). Tutto ciò che
//! si legge è un dato: nessun comando, percorso o variabile viene risolto o eseguito.
use crate::blobs::BlobStore;
use crate::inventory::{safe_relative, EntryKind, Inventory};
use crate::rules::{self, Finding, Tri};
use crate::text::{basename, dirname, first_line, join, slugify, split_frontmatter, truncate, Frontmatter};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const MAX_TEXT: u64 = 2 * 1024 * 1024;
const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Da dove viene ciò che si sta importando.
#[derive(Debug, Clone)]
pub struct SourceMeta {
    /// `github`, `local_dir` o `archive`.
    pub kind: &'static str,
    pub repository_url: Option<String>,
    pub commit_sha: Option<String>,
    /// Chiave stabile della sorgente: gli identificatori dei componenti ne derivano,
    /// così una reimportazione ritrova gli stessi componenti.
    pub identity: String,
    pub display_name: String,
    /// Orario UTC ISO-8601.
    pub imported_at: String,
    /// Licenza dichiarata dal servizio che ospita il repository: (valore, evidenza).
    pub hosted_license: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileRef {
    pub path: String,
    pub hash: String,
    /// `definition`, `manifest`, `support`, `script` o `license`.
    pub role: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LicenseEvidence {
    pub scope: &'static str,
    pub scope_path: String,
    pub value: String,
    pub evidence: String,
    pub origin: &'static str,
    pub confidence: Option<f64>,
    pub method: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketEntry {
    pub marketplace: String,
    pub plugin: String,
    pub source_type: &'static str,
    pub source: Value,
    pub fetched: bool,
}

#[derive(Debug, Default)]
pub struct Parsed {
    /// Record conformi a `component.schema.json`.
    pub records: Vec<Value>,
    /// Identificatore del componente → file che lo compongono.
    pub files: BTreeMap<String, Vec<FileRef>>,
    pub findings: Vec<Finding>,
    pub licenses: Vec<LicenseEvidence>,
    pub marketplace: Vec<MarketEntry>,
    /// Appartenenza dichiarata (plugin, componente): una skill può stare in più plugin.
    pub contains: Vec<(String, String)>,
}

pub fn stable_id(parts: &[&str]) -> String {
    let digest = Sha256::digest(parts.join("\0").as_bytes());
    // 130 bit → 26 caratteri Crockford.
    let mut n: u128 = 0;
    for b in &digest[..16] {
        n = (n << 8) | *b as u128;
    }
    let extra = (digest[16] >> 6) as u128; // 2 bit in più
    let mut out = [0u8; 26];
    let mut hi = n >> 126; // i 2 bit più alti
    let mut lo = (n << 2) | extra; // i 128 bit bassi dei 130
    for slot in out.iter_mut().rev() {
        *slot = CROCKFORD[(lo & 31) as usize];
        lo = (lo >> 5) | ((hi & 31) << 123);
        hi >>= 5;
    }
    String::from_utf8(out.to_vec()).expect("alfabeto ASCII")
}

struct Comp {
    id: String,
    ctype: &'static str,
    name: String,
    path: String,
    /// Cartella a cui si applicano licenza e contenuto.
    dir: String,
    files: Vec<(String, &'static str)>,
    description: Option<(String, &'static str)>,
    content_hash: String,
    surfaces: Vec<Value>,
    extras: Map<String, Value>,
    domains: Vec<String>,
    plugin_dir: Option<String>,
    declared_license: Option<(String, String)>,
    declared_version: Option<String>,
    /// Testo usato per la classificazione (corpo del file di definizione).
    body: String,
    type_rule: &'static str,
}

struct Ctx<'a> {
    inv: &'a Inventory,
    store: &'a BlobStore,
    meta: &'a SourceMeta,
    comps: Vec<Comp>,
    findings: Vec<Finding>,
    licenses: Vec<LicenseEvidence>,
    market: Vec<MarketEntry>,
    /// Cartella → (file di licenza, licenza riconosciuta).
    license_files: BTreeMap<String, (String, Option<&'static str>)>,
    /// Cartella del plugin → nome.
    plugins: BTreeMap<String, String>,
    used_ids: BTreeSet<String>,
    /// Cartella → voci di marketplace che la indicano (più plugin nella stessa cartella).
    shared: BTreeMap<String, Vec<(String, Value)>>,
    contains: Vec<(String, String)>,
}

pub fn parse(inv: &Inventory, store: &BlobStore, meta: &SourceMeta) -> Parsed {
    let mut cx = Ctx {
        inv,
        store,
        meta,
        comps: Vec::new(),
        findings: Vec::new(),
        licenses: Vec::new(),
        market: Vec::new(),
        license_files: BTreeMap::new(),
        plugins: BTreeMap::new(),
        used_ids: BTreeSet::new(),
        shared: BTreeMap::new(),
        contains: Vec::new(),
    };
    cx.collect_licenses();
    let from_market = cx.read_marketplaces();
    cx.find_plugins(from_market);
    cx.walk_files();
    cx.split_shared_plugins();
    cx.scan_texts();
    cx.finish()
}

impl<'a> Ctx<'a> {
    // ------------------------------------------------------------ lettura

    fn text(&self, path: &str) -> Option<String> {
        let e = self.inv.file(path)?;
        if !e.stored || !e.is_text || e.size > MAX_TEXT {
            return None;
        }
        self.store.read_text(e.hash.as_deref()?, MAX_TEXT).ok()
    }

    fn json(&mut self, path: &str) -> Option<Value> {
        let text = self.text(path)?;
        match serde_json::from_str::<Value>(text.strip_prefix('\u{feff}').unwrap_or(&text)) {
            Ok(v) => Some(v),
            Err(e) => {
                self.findings.push(Finding::new("unreadable_format", "medium", path, format!("JSON non valido: {e}. Il file è stato inventariato ma non interpretato.")));
                None
            }
        }
    }

    fn hash_of(&self, path: &str) -> String {
        self.inv.file(path).and_then(|e| e.hash.clone()).unwrap_or_else(|| crate::sha256_tagged(path.as_bytes()))
    }

    fn exists(&self, path: &str) -> bool {
        self.inv.file(path).is_some()
    }

    fn has_dir(&self, dir: &str) -> bool {
        dir.is_empty() || self.inv.files_under(dir).next().is_some()
    }

    fn plugin_of(&self, path: &str) -> Option<String> {
        self.plugins
            .keys()
            .filter(|d| d.is_empty() || path.starts_with(&format!("{d}/")))
            .max_by_key(|d| d.len())
            .cloned()
    }

    fn new_id(&mut self, ctype: &str, path: &str, name: &str) -> String {
        let mut id = stable_id(&[&self.meta.identity, ctype, path, name]);
        let mut n = 1;
        while !self.used_ids.insert(id.clone()) {
            n += 1;
            id = stable_id(&[&self.meta.identity, ctype, path, name, &n.to_string()]);
        }
        id
    }

    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, ctype: &'static str, type_rule: &'static str, name: &str, path: &str, dir: &str, content_hash: String) -> &mut Comp {
        let name = if name.trim().is_empty() { "senza-nome" } else { name.trim() };
        let name = truncate(name, 200);
        let id = self.new_id(ctype, path, &name);
        let plugin_dir = if ctype == "plugin" { None } else { self.plugin_of(path) };
        self.comps.push(Comp {
            id,
            ctype,
            name,
            path: path.to_string(),
            dir: dir.to_string(),
            files: Vec::new(),
            description: None,
            content_hash,
            surfaces: Vec::new(),
            extras: Map::new(),
            domains: Vec::new(),
            plugin_dir,
            declared_license: None,
            declared_version: None,
            body: String::new(),
            type_rule,
        });
        self.comps.last_mut().expect("appena aggiunto")
    }

    // ------------------------------------------------------------ licenze

    fn collect_licenses(&mut self) {
        let candidates: Vec<String> =
            self.inv.entries.iter().filter(|(p, e)| e.kind == EntryKind::File && rules::is_license_file(basename(p))).map(|(p, _)| p.clone()).collect();
        for path in candidates {
            let dir = dirname(&path).to_string();
            if self.license_files.contains_key(&dir) {
                continue;
            }
            let detected = self.text(&path).and_then(|t| rules::detect_license(&t));
            self.licenses.push(LicenseEvidence {
                scope: if dir.is_empty() { "repository" } else { "component" },
                scope_path: dir.clone(),
                value: detected.unwrap_or("unknown").to_string(),
                evidence: path.clone(),
                origin: if detected.is_some() { "inferred" } else { "extracted" },
                confidence: detected.map(|_| 0.9),
                method: detected.map(|_| "confronto del testo con un elenco chiuso di licenze note".to_string()),
            });
            self.license_files.insert(dir, (path, detected));
        }
        if let Some((value, evidence)) = &self.meta.hosted_license {
            self.licenses.push(LicenseEvidence {
                scope: "repository",
                scope_path: String::new(),
                value: value.clone(),
                evidence: evidence.clone(),
                origin: "declared",
                confidence: None,
                method: None,
            });
            if let Some((file, Some(detected))) = self.license_files.get("") {
                if !detected.eq_ignore_ascii_case(value) && value != "unknown" {
                    self.findings.push(Finding::new(
                        "license_conflict",
                        "medium",
                        file,
                        format!("Il file di licenza sembra {detected}, ma il servizio che ospita il repository dichiara {value}."),
                    ));
                }
            }
        }
    }

    /// Licenza di un componente: dal più vicino al più lontano (blueprint §8).
    fn license_for(&mut self, comp_id: &str, dir: &str, declared: Option<&(String, String)>) -> Value {
        // File di licenza più vicino, risalendo le cartelle.
        let mut d = dir.to_string();
        let nearest = loop {
            if let Some((file, detected)) = self.license_files.get(&d) {
                break Some((d.clone(), file.clone(), *detected));
            }
            if d.is_empty() {
                break None;
            }
            d = dirname(&d).to_string();
        };
        if let Some((value, evidence)) = declared {
            if let Some((_, file, Some(detected))) = &nearest {
                if !detected.eq_ignore_ascii_case(value) {
                    self.findings.push(
                        Finding::new("license_conflict", "medium", file, format!("Il componente dichiara {value}, ma il file di licenza più vicino sembra {detected}.")).component(comp_id),
                    );
                }
            }
            return json!({"value": value, "evidence": evidence, "scope": "component"});
        }
        match nearest {
            Some((d, file, detected)) => {
                json!({"value": detected.unwrap_or("unknown"), "evidence": file, "scope": if d.is_empty() { "repository" } else { "component" }})
            }
            None => match &self.meta.hosted_license {
                Some((value, evidence)) if value != "unknown" => json!({"value": value, "evidence": evidence, "scope": "repository"}),
                _ => json!({"value": "unknown", "evidence": null, "scope": "unknown"}),
            },
        }
    }

    // ------------------------------------------------------------ marketplace e plugin

    /// Legge i file `marketplace.json`; restituisce cartella del plugin → (nome, voce).
    fn read_marketplaces(&mut self) -> BTreeMap<String, (String, Value)> {
        let mut plugin_dirs: BTreeMap<String, (String, Value)> = BTreeMap::new();
        let files: Vec<String> = self.inv.entries.keys().filter(|p| p.ends_with(".claude-plugin/marketplace.json") || p.as_str() == ".claude-plugin/marketplace.json").cloned().collect();
        for path in files {
            let root = dirname(dirname(&path)).to_string();
            let Some(doc) = self.json(&path) else { continue };
            let market_name = doc["name"].as_str().unwrap_or("senza-nome").to_string();
            let plugin_root = doc["metadata"]["pluginRoot"].as_str().map(str::to_string);
            let Some(entries) = doc["plugins"].as_array() else {
                self.findings.push(Finding::new("unreadable_format", "medium", &path, "L'elenco di plugin non contiene la voce `plugins`."));
                continue;
            };
            for entry in entries {
                let Some(name) = entry["name"].as_str() else { continue };
                let source = &entry["source"];
                let (source_type, fetched): (&'static str, bool) = match source {
                    Value::String(s) => {
                        let rel = if s == "." || s.starts_with("./") {
                            Some(s.clone())
                        } else if !s.contains('/') {
                            plugin_root.as_ref().map(|r| format!("{r}/{s}"))
                        } else {
                            None
                        };
                        let resolved = rel.as_deref().and_then(|r| if r == "." || r == "./" { Some(String::new()) } else { safe_relative(r) });
                        match resolved {
                            Some(sub) => {
                                let dir = join(&root, &sub);
                                let dir = dir.trim_end_matches('/').to_string();
                                if self.has_dir(&dir) {
                                    self.shared.entry(dir.clone()).or_default().push((name.to_string(), entry.clone()));
                                    plugin_dirs.entry(dir).or_insert_with(|| (name.to_string(), entry.clone()));
                                    ("relative", true)
                                } else {
                                    self.findings.push(Finding::new("unreadable_format", "low", &path, format!("La voce «{name}» indica una cartella che non esiste: {s}")));
                                    ("relative", false)
                                }
                            }
                            None => {
                                self.findings.push(Finding::new("path_escape", "medium", &path, format!("La voce «{name}» indica un percorso non valido o fuori dalla fonte: {s}")).excerpt(s));
                                ("relative", false)
                            }
                        }
                    }
                    Value::Object(o) => {
                        let t = match o.get("source").and_then(Value::as_str) {
                            Some("github") => "github",
                            Some("url") => "url",
                            Some("git-subdir") => "git-subdir",
                            Some("npm") => "npm",
                            Some("archive") => "archive",
                            Some("command") => "command",
                            _ => "unknown",
                        };
                        let (severity, note) = if t == "command" {
                            ("medium", "Questa parte si ottiene avviando un comando sul computer: Plutonio la segna, ma non avvia mai il comando.")
                        } else {
                            ("info", "Questa parte sta in un altro posto: Plutonio la segna come riferimento, ma non la scarica.")
                        };
                        self.findings.push(Finding::new("external_source_not_fetched", severity, &path, format!("Voce «{name}» ({t}). {note}")).excerpt(&source.to_string()));
                        (t, false)
                    }
                    _ => ("unknown", false),
                };
                self.market.push(MarketEntry { marketplace: market_name.clone(), plugin: name.to_string(), source_type, source: mask_value(source), fetched });
            }
        }
        plugin_dirs
    }

    fn find_plugins(&mut self, from_market: BTreeMap<String, (String, Value)>) {
        let mut dirs: BTreeMap<String, Option<(String, Value)>> = BTreeMap::new();
        for path in self.inv.entries.keys() {
            if path == ".claude-plugin/plugin.json" || path.ends_with("/.claude-plugin/plugin.json") {
                dirs.insert(dirname(dirname(path)).to_string(), None);
            }
        }
        for (dir, entry) in from_market {
            dirs.insert(dir, Some(entry));
        }
        // Prima i nomi (servono a `plugin_of`), poi i record.
        let mut manifests: Vec<(String, Option<Value>, Option<(String, Value)>)> = Vec::new();
        for (dir, entry) in dirs {
            let mpath = join(&dir, ".claude-plugin/plugin.json");
            let manifest = if self.exists(&mpath) { self.json(&mpath) } else { None };
            let name = manifest
                .as_ref()
                .and_then(|m| m["name"].as_str())
                .map(str::to_string)
                .or_else(|| entry.as_ref().map(|(n, _)| n.clone()))
                .unwrap_or_else(|| if dir.is_empty() { self.meta.display_name.clone() } else { basename(&dir).to_string() });
            self.plugins.insert(dir.clone(), name);
            manifests.push((dir, manifest, entry));
        }
        for (dir, manifest, entry) in manifests {
            self.add_plugin(&dir, manifest, entry);
        }
    }

    fn add_plugin(&mut self, dir: &str, manifest: Option<Value>, entry: Option<(String, Value)>) {
        let mpath = join(dir, ".claude-plugin/plugin.json");
        let has_manifest = self.exists(&mpath);
        let name = self.plugins[dir].clone();
        let hash = self.inv.tree_hash(dir);
        let path = if has_manifest { mpath.clone() } else if dir.is_empty() { ".".to_string() } else { dir.to_string() };
        let effective = manifest.clone().or_else(|| entry.as_ref().map(|(_, e)| e.clone())).unwrap_or(json!({}));
        let description = effective["description"].as_str().map(str::to_string);
        let version = effective["version"].as_str().map(str::to_string);
        let license = effective["license"].as_str().filter(|l| rules::looks_like_spdx(l)).map(|l| (l.to_string(), format!("{path} (campo license)")));
        let files: Vec<(String, &'static str)> = self.inv.files_under(dir).map(|(p, _)| (p.clone(), if *p == mpath { "manifest" } else { "support" })).collect();
        let id = stable_id(&[&self.meta.identity, "plugin", dir, ""]);
        self.used_ids.insert(id.clone());
        let c = self.add("plugin", "cartella con .claude-plugin/plugin.json o indicata da una voce di marketplace", &name, &path, dir, hash);
        c.id = id.clone();
        c.files = files;
        c.description = description.map(|d| (d, "declared"));
        c.declared_version = version;
        c.declared_license = license;
        c.extras.insert("has_manifest".into(), json!(has_manifest));
        if let Some(m) = manifest.as_ref().and_then(Value::as_object) {
            c.extras.insert("manifest_keys".into(), json!(m.keys().collect::<Vec<_>>()));
            if let Some(deps) = m.get("dependencies") {
                c.extras.insert("dependencies".into(), deps.clone());
            }
            if let Some(cfg) = m.get("userConfig").and_then(Value::as_object) {
                c.extras.insert("user_config_keys".into(), json!(cfg.keys().collect::<Vec<_>>()));
            }
        }
        if let Some((entry_name, _)) = &entry {
            c.extras.insert("marketplace_entry".into(), json!(entry_name));
        }
        if self.exists(&join(dir, "CLAUDE.md")) {
            self.findings.push(
                Finding::new("ignored_by_host", "info", &join(dir, "CLAUDE.md"), "Un CLAUDE.md alla radice di un plugin non viene caricato da Claude Code.").component(&id),
            );
        }
        if !has_manifest {
            return;
        }
        let Some(m) = manifest else { return };
        // Percorsi dichiarati: devono iniziare con `./`, senza `..`, dentro il plugin.
        let mut declared_paths: Vec<(&str, String)> = Vec::new();
        for key in ["skills", "commands", "agents", "hooks", "mcpServers", "lspServers", "outputStyles", "workflows"] {
            collect_paths(&m[key], key, &mut declared_paths);
        }
        collect_paths(&m["experimental"]["themes"], "themes", &mut declared_paths);
        collect_paths(&m["experimental"]["monitors"], "monitors", &mut declared_paths);
        for (key, raw) in declared_paths {
            if key == "mcpServers" && raw.starts_with("https://") {
                self.findings.push(Finding::new("external_source_not_fetched", "info", &mpath, "Pacchetto MCP remoto registrato come riferimento, non scaricato.").excerpt(&raw).component(&id));
                continue;
            }
            let ok = raw == "." || raw.starts_with("./");
            let Some(sub) = (if raw == "." || raw == "./" { Some(String::new()) } else { safe_relative(&raw) }).filter(|_| ok) else {
                self.findings.push(Finding::new("path_escape", "medium", &mpath, format!("Il campo `{key}` indica un percorso non valido o che esce dal plugin: non viene letto.")).excerpt(&raw).component(&id));
                continue;
            };
            let target = join(dir, &sub).trim_end_matches('/').to_string();
            match key {
                "hooks" if self.exists(&target) => self.hooks_file(&target),
                "mcpServers" if target.ends_with(".json") && self.exists(&target) => self.mcp_file(&target),
                "lspServers" if self.exists(&target) => self.lsp_file(&target),
                "monitors" if self.exists(&target) => self.monitors_file(&target),
                "agents" if self.exists(&target) => self.agent_file(&target, true),
                "commands" if self.exists(&target) => self.command_file(&target, basename(&target).trim_end_matches(".md")),
                _ => {}
            }
        }
        // Componenti definiti dentro il manifest.
        if let Some(map) = m["hooks"].as_object() {
            self.hooks_map(map, &mpath);
        }
        for item in m["hooks"].as_array().into_iter().flatten() {
            if let Some(map) = item.as_object() {
                self.hooks_map(map, &mpath);
            }
        }
        if let Some(map) = m["mcpServers"].as_object() {
            self.mcp_map(map, &mpath);
        }
        if let Some(map) = m["lspServers"].as_object() {
            self.lsp_map(map, &mpath);
        }
        if let Some(list) = m["experimental"]["monitors"].as_array() {
            self.monitors_list(list, &mpath);
        }
        if let Some(map) = m["commands"].as_object() {
            for (cmd_name, def) in map {
                if let Some(content) = def["content"].as_str() {
                    let hash = crate::sha256_tagged(content.as_bytes());
                    let description = def["description"].as_str().map(str::to_string);
                    let c = self.add("command", "comando definito nel manifest del plugin (campo commands)", cmd_name, &mpath, dir, hash);
                    c.files.push((mpath.clone(), "definition"));
                    c.description = description.map(|d| (d, "declared"));
                    c.body = content.to_string();
                }
            }
        }
    }

    /// Più voci di marketplace sulla stessa cartella, ciascuna con il suo elenco di skill
    /// (`anthropics/skills`): ogni voce diventa un plugin distinto, e l'appartenenza delle
    /// skill si registra come relazione `contains` (blueprint della Fase 3, §10).
    fn split_shared_plugins(&mut self) {
        let shared: Vec<(String, Vec<(String, Value)>)> = std::mem::take(&mut self.shared).into_iter().filter(|(_, e)| e.len() > 1).collect();
        for (dir, entries) in shared {
            let tree = self.inv.tree_hash(&dir);
            let base_id = stable_id(&[&self.meta.identity, "plugin", &dir, ""]);
            let Some(base) = self.comps.iter().position(|c| c.id == base_id) else { continue };
            let base_path = self.comps[base].path.clone();
            for (k, (name, entry)) in entries.iter().enumerate() {
                let hash = crate::sha256_tagged(format!("{tree}\0{}", serde_json::to_string(entry).unwrap_or_default()).as_bytes());
                let listed: Vec<String> = entry["skills"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter_map(|r| if r == "." || r == "./" { Some(String::new()) } else { r.strip_prefix("./").and_then(safe_relative) })
                    .map(|r| join(&dir, &r).trim_end_matches('/').to_string())
                    .collect();
                let members: Vec<(String, Vec<(String, &'static str)>)> = self
                    .comps
                    .iter()
                    .filter(|c| c.ctype == "skill" && listed.iter().any(|l| c.dir == *l))
                    .map(|c| (c.id.clone(), c.files.clone()))
                    .collect();
                let id = if k == 0 {
                    base_id.clone()
                } else {
                    let description = entry["description"].as_str().map(|d| (d.to_string(), "declared"));
                    let declared_license = self.comps[base].declared_license.clone();
                    let c = self.add("plugin", "voce di marketplace che condivide la cartella con altre voci (strict: false)", name, &base_path, &dir, hash.clone());
                    c.description = description;
                    c.declared_license = declared_license;
                    c.extras.insert("marketplace_entry".into(), json!(name));
                    c.id.clone()
                };
                let c = self.comps.iter_mut().find(|c| c.id == id).expect("plugin presente");
                c.content_hash = hash;
                c.extras.insert("shared_directory".into(), json!(true));
                c.extras.insert("listed_skills".into(), json!(listed));
                c.files = members.iter().flat_map(|(_, f)| f.clone()).collect();
                for (member, _) in members {
                    self.contains.push((id.clone(), member));
                }
            }
        }
    }

    // ------------------------------------------------------------ file

    fn walk_files(&mut self) {
        let paths: Vec<String> = self.inv.entries.iter().filter(|(_, e)| e.kind == EntryKind::File).map(|(p, _)| p.clone()).collect();
        // Cartelle delle skill: servono a non contare due volte i loro file.
        let skill_dirs: BTreeSet<String> = paths.iter().filter(|p| basename(p) == "SKILL.md").map(|p| dirname(p).to_string()).filter(|d| !d.is_empty()).collect();
        let in_skill = |p: &str| skill_dirs.iter().any(|d| p.starts_with(&format!("{d}/")));
        let handled: BTreeSet<String> = self.comps.iter().filter(|c| c.ctype != "plugin").flat_map(|c| c.files.iter().map(|(p, _)| p.clone())).collect();

        for p in &paths {
            let name = basename(p);
            let dir = dirname(p);
            let lower = name.to_ascii_lowercase();
            let plugin = self.plugin_of(p);
            // Posizione relativa alla radice del plugin, o alla radice della sorgente.
            let base = plugin.clone().unwrap_or_default();
            let rel = if base.is_empty() { p.as_str() } else { &p[base.len() + 1..] };
            let top = rel.split('/').next().unwrap_or("");
            let depth = rel.matches('/').count();
            let claude_dir = rel.starts_with(".claude/") || p.contains("/.claude/");
            let after_claude = p.rsplit_once(".claude/").map(|(_, r)| r).unwrap_or("");

            if name == "SKILL.md" {
                self.skill(p);
            } else if handled.contains(p) {
                continue;
            } else if lower.ends_with(".md") && lower != "readme.md" && !in_skill(p) && (top == "commands" || (claude_dir && after_claude.starts_with("commands/"))) {
                let rel_cmd = if top == "commands" { &rel["commands/".len()..] } else { &after_claude["commands/".len()..] };
                let cmd_name = rel_cmd.trim_end_matches(".md").trim_end_matches(".MD").replace('/', ":");
                self.command_file(p, &cmd_name);
            } else if lower.ends_with(".md") && lower != "readme.md" && !in_skill(p) && (top == "agents" || (claude_dir && after_claude.starts_with("agents/"))) {
                self.agent_file(p, false);
            } else if name == "hooks.json" && basename(dir) == "hooks" {
                self.hooks_file(p);
            } else if (name == "settings.json" || name == "settings.local.json") && basename(dir) == ".claude" {
                if let Some(doc) = self.json(p) {
                    if let Some(map) = doc["hooks"].as_object() {
                        self.hooks_map(map, p);
                    }
                }
            } else if name == ".mcp.json" {
                self.mcp_file(p);
            } else if name == ".lsp.json" && plugin.is_some() && depth == 0 {
                self.lsp_file(p);
            } else if lower.ends_with(".mcpb") || lower.ends_with(".dxt") {
                self.findings.push(Finding::new("external_source_not_fetched", "info", p, "Pacchetto MCP registrato come file, non aperto."));
            } else if plugin.is_some() && top == "output-styles" && lower.ends_with(".md") {
                self.simple_md(p, "output_style", "file .md sotto output-styles/ di un plugin");
            } else if plugin.is_some() && top == "workflows" && lower.ends_with(".js") {
                let hash = self.hash_of(p);
                let c = self.add("workflow", "file .js sotto workflows/ di un plugin", name.trim_end_matches(".js"), p, dir, hash);
                c.files.push((p.clone(), "definition"));
                c.surfaces.push(json!({"kind": "script", "file_path": p, "pinned": "not_applicable", "fetches_from_network": "unknown"}));
            } else if plugin.is_some() && rel == "monitors/monitors.json" {
                self.monitors_file(p);
            } else if plugin.is_some() && top == "bin" && depth == 1 {
                let hash = self.hash_of(p);
                let c = self.add("executable", "file sotto bin/ di un plugin", name, p, dir, hash);
                c.files.push((p.clone(), "definition"));
                c.surfaces.push(json!({"kind": "bin", "file_path": p, "pinned": "not_applicable", "fetches_from_network": "unknown"}));
            } else if name == "CLAUDE.md" || name == "AGENTS.md" {
                self.simple_md(p, "rule_context", "file di contesto CLAUDE.md o AGENTS.md");
            } else if rules::INSTALL_SCRIPT_NAMES.contains(&lower.as_str()) {
                let hash = self.hash_of(p);
                let c = self.add("executable", "script di installazione riconosciuto dal nome", name, p, dir, hash);
                c.files.push((p.clone(), "script"));
                c.description = Some(("Script di installazione rilevato, non eseguito".to_string(), "extracted"));
                c.surfaces.push(json!({"kind": "install_script", "file_path": p, "pinned": "not_applicable", "fetches_from_network": "unknown"}));
                let id = c.id.clone();
                self.findings.push(Finding::new("install_script", "info", p, "Script di installazione rilevato, non eseguito.").component(&id));
            } else if name == "package.json" && !in_skill(p) {
                self.package_json(p);
            } else if rules::is_script(p) && !in_skill(p) && (depth == 0 || matches!(top, "scripts" | "hooks" | "bin")) {
                let hash = self.hash_of(p);
                let c = self.add("executable", "file di script alla radice o in scripts/, hooks/, bin/", name, p, dir, hash);
                c.files.push((p.clone(), "script"));
                c.description = Some(("Script rilevato, non eseguito".to_string(), "extracted"));
                c.surfaces.push(json!({"kind": "script", "file_path": p, "pinned": "not_applicable", "fetches_from_network": "unknown"}));
            } else if !in_skill(p) && (lower.starts_with("readme") || (lower.ends_with(".md") && (depth == 0 || top == "docs"))) && (lower.ends_with(".md") || lower.ends_with(".txt") || !lower.contains('.')) {
                self.simple_md(p, "documentation", "README o documento .md alla radice o in docs/");
            }
        }
    }

    fn skill(&mut self, path: &str) {
        let dir = dirname(path).to_string();
        let text = self.text(path).unwrap_or_default();
        let (fm, body) = split_frontmatter(&text);
        let plugin = self.plugin_of(path);
        let fallback = if dir.is_empty() {
            plugin.as_ref().map(|d| self.plugins[d].clone()).unwrap_or_else(|| self.meta.display_name.clone())
        } else {
            basename(&dir).to_string()
        };
        let name = fm.str("name").unwrap_or(fallback);
        let description = fm.str("description").map(|d| (d, "declared")).or_else(|| first_line(body).map(|d| (d, "extracted")));
        let (files, hash): (Vec<(String, &'static str)>, String) = if dir.is_empty() {
            (vec![(path.to_string(), "definition")], self.hash_of(path))
        } else {
            let files = self
                .inv
                .files_under(&dir)
                .map(|(p, _)| {
                    let role = if p == path {
                        "definition"
                    } else if rules::is_license_file(basename(p)) {
                        "license"
                    } else if rules::is_script(p) {
                        "script"
                    } else {
                        "support"
                    };
                    (p.clone(), role)
                })
                .collect();
            (files, self.inv.tree_hash(&dir))
        };
        let surfaces: Vec<Value> = files
            .iter()
            .filter(|(_, role)| *role == "script")
            .take(100)
            .map(|(p, _)| json!({"kind": "script", "file_path": p, "pinned": "not_applicable", "fetches_from_network": "unknown"}))
            .collect();
        let license = fm.str("license").filter(|l| rules::looks_like_spdx(l)).map(|l| (l, format!("{path} (campo license dell'intestazione)")));
        let keys = fm.keys();
        let invalid = match &fm {
            Frontmatter::Invalid(why) => Some(why.clone()),
            _ => None,
        };
        let skill_hooks = fm.map().and_then(|m| m.get("hooks")).and_then(Value::as_object).cloned();
        let body = body.to_string();
        let c = self.add("skill", "cartella con SKILL.md", &name, path, &dir, hash);
        c.files = files;
        c.description = description;
        c.surfaces = surfaces;
        c.declared_license = license;
        c.domains = rules::domains(&body);
        c.extras.insert("frontmatter_keys".into(), json!(keys));
        c.body = body;
        let id = c.id.clone();
        if let Some(why) = invalid {
            self.findings.push(Finding::new("unreadable_format", "medium", path, format!("Intestazione della skill non leggibile ({why}): nome e descrizione ricavati dalla cartella e dal testo.")).component(&id));
        }
        if let Some(map) = skill_hooks {
            self.hooks_map(&map, path);
        }
    }

    fn command_file(&mut self, path: &str, name: &str) {
        let text = self.text(path).unwrap_or_default();
        let (fm, body) = split_frontmatter(&text);
        let description = fm.str("description").map(|d| (d, "declared")).or_else(|| first_line(body).map(|d| (d, "extracted")));
        let invalid = matches!(fm, Frontmatter::Invalid(_));
        let (hash, body, keys) = (self.hash_of(path), body.to_string(), fm.keys());
        let c = self.add("command", "file .md sotto commands/ (di un plugin, di .claude/ o alla radice)", name, path, dirname(path), hash);
        c.files.push((path.to_string(), "definition"));
        c.description = description;
        c.domains = rules::domains(&body);
        c.extras.insert("frontmatter_keys".into(), json!(keys));
        c.body = body;
        let id = c.id.clone();
        if invalid {
            self.findings.push(Finding::new("unreadable_format", "medium", path, "Intestazione del comando non leggibile.").component(&id));
        }
    }

    fn agent_file(&mut self, path: &str, listed_in_manifest: bool) {
        let text = self.text(path).unwrap_or_default();
        let (fm, body) = split_frontmatter(&text);
        let file_name = basename(path).trim_end_matches(".md").to_string();
        let in_plugin = self.plugin_of(path).is_some();
        match &fm {
            Frontmatter::Absent if !listed_in_manifest => return, // senza intestazione è un documento, non un agent
            Frontmatter::Parsed(m) if !listed_in_manifest && !m.contains_key("name") && !m.contains_key("description") => return,
            _ => {}
        }
        let name = fm.str("name").filter(|n| n.chars().count() <= 256).unwrap_or(file_name);
        let description = fm.str("description").map(|d| (d, "declared"));
        let invalid = matches!(fm, Frontmatter::Invalid(_));
        let ignored: Vec<String> = fm.keys().into_iter().filter(|k| in_plugin && matches!(k.as_str(), "hooks" | "mcpServers" | "permissionMode" | "initialPrompt")).collect();
        let (hash, body, keys) = (self.hash_of(path), body.to_string(), fm.keys());
        let tools = fm.map().and_then(|m| m.get("tools")).cloned();
        let model = fm.str("model");
        let c = self.add("agent", "file .md con intestazione sotto agents/ (di un plugin, di .claude/ o alla radice)", &name, path, dirname(path), hash);
        c.files.push((path.to_string(), "definition"));
        c.description = description;
        c.domains = rules::domains(&body);
        c.extras.insert("frontmatter_keys".into(), json!(keys));
        if let Some(t) = tools {
            c.extras.insert("tools".into(), t);
        }
        if let Some(m) = model {
            c.extras.insert("model".into(), json!(m));
        }
        c.body = body;
        let id = c.id.clone();
        if invalid {
            self.findings.push(Finding::new("unreadable_format", "medium", path, "L'intestazione dell'agente non si legge: Plutonio usa come nome quello del file.").component(&id));
        }
        if !ignored.is_empty() {
            self.findings.push(
                Finding::new("ignored_by_host", "info", path, format!("Dentro un plugin, Claude Code ignora queste voci dell'agente: {}.", ignored.join(", "))).component(&id),
            );
        }
    }

    fn simple_md(&mut self, path: &str, ctype: &'static str, rule: &'static str) {
        let text = self.text(path).unwrap_or_default();
        let (fm, body) = split_frontmatter(&text);
        let name = fm.str("name").unwrap_or_else(|| {
            let n = basename(path);
            if ctype == "output_style" { n.trim_end_matches(".md").to_string() } else { path.to_string() }
        });
        let description = fm.str("description").map(|d| (d, "declared")).or_else(|| first_line(body).map(|d| (d, "extracted")));
        let (hash, body) = (self.hash_of(path), body.to_string());
        let c = self.add(ctype, rule, &name, path, dirname(path), hash);
        c.files.push((path.to_string(), "definition"));
        c.description = description;
        c.body = body;
    }

    fn package_json(&mut self, path: &str) {
        let Some(doc) = self.json(path) else { return };
        let Some(scripts) = doc["scripts"].as_object() else { return };
        for key in ["preinstall", "install", "postinstall", "prepare"] {
            let Some(cmd) = scripts.get(key).and_then(Value::as_str) else { continue };
            let hash = crate::sha256_tagged(format!("{key}\0{cmd}").as_bytes());
            let (pinned, fetches) = rules::command_traits(cmd);
            let cmd_masked = truncate(&rules::mask(cmd), 2000);
            let c = self.add("executable", "script di ciclo di vita in package.json", &format!("npm {key}"), path, dirname(path), hash);
            c.files.push((path.to_string(), "definition"));
            c.description = Some((format!("Script «{key}» di package.json rilevato, non eseguito"), "extracted"));
            c.surfaces.push(json!({"kind": "package_lifecycle", "event": key, "command": cmd_masked, "file_path": path, "pinned": pinned.json(), "fetches_from_network": fetches.json()}));
            let id = c.id.clone();
            self.findings.push(Finding::new("install_script", "medium", path, format!("Script di ciclo di vita npm «{key}» rilevato, non eseguito.")).excerpt(cmd).component(&id));
        }
    }

    // ------------------------------------------------------------ hook

    fn hooks_file(&mut self, path: &str) {
        if self.comps.iter().any(|c| c.ctype == "hook" && c.path == path) {
            return;
        }
        let Some(doc) = self.json(path) else { return };
        match doc["hooks"].as_object() {
            Some(map) => self.hooks_map(map, path),
            None => self.findings.push(Finding::new("unreadable_format", "medium", path, "Il file di hook non ha la chiave `hooks` in cima: Claude Code non lo carica.")),
        }
        for module in doc["modules"].as_array().into_iter().flatten() {
            let Some(raw) = module.as_str().or_else(|| module["path"].as_str()) else { continue };
            let hash = crate::sha256_tagged(raw.as_bytes());
            let c = self.add("hook", "modulo di hook (chiave modules di hooks/hooks.json)", &format!("module:{raw}"), path, dirname(dirname(path)), hash);
            c.files.push((path.to_string(), "definition"));
            c.description = Some(("Modulo di hook in JavaScript, non eseguito".to_string(), "extracted"));
            c.surfaces.push(json!({"kind": "hook", "event": "module", "command": truncate(raw, 2000), "pinned": "not_applicable", "fetches_from_network": "unknown"}));
        }
    }

    fn hooks_map(&mut self, events: &Map<String, Value>, path: &str) {
        let dir = if basename(dirname(path)) == "hooks" || basename(dirname(path)) == ".claude" || basename(dirname(path)) == ".claude-plugin" {
            dirname(dirname(path)).to_string()
        } else {
            dirname(path).to_string()
        };
        for (event, groups) in events {
            for group in groups.as_array().into_iter().flatten() {
                let matcher = group["matcher"].as_str().filter(|m| !m.is_empty()).unwrap_or("*");
                for handler in group["hooks"].as_array().into_iter().flatten() {
                    let kind = handler["type"].as_str().unwrap_or("command");
                    let (command, fetches): (String, Tri) = match kind {
                        "http" => (format!("POST {}", handler["url"].as_str().unwrap_or("")), Tri::Yes),
                        "mcp_tool" => (format!("mcp_tool {} {}", handler["server"].as_str().unwrap_or(""), handler["tool"].as_str().unwrap_or("")), Tri::Unknown),
                        "prompt" | "agent" => (format!("{kind}: {}", handler["prompt"].as_str().unwrap_or("")), Tri::Unknown),
                        _ => {
                            let mut cmd = handler["command"].as_str().unwrap_or("").to_string();
                            for a in handler["args"].as_array().into_iter().flatten() {
                                cmd.push(' ');
                                cmd.push_str(a.as_str().unwrap_or(&a.to_string()));
                            }
                            let f = rules::command_traits(&cmd).1;
                            (cmd, f)
                        }
                    };
                    let pinned = if kind == "command" { rules::command_traits(&command).0 } else { Tri::NotApplicable };
                    let canonical = serde_json::to_string(handler).unwrap_or_default();
                    let hash = crate::sha256_tagged(format!("{event}\0{matcher}\0{canonical}").as_bytes());
                    let name = format!("{event}:{matcher} #{}", &hash[7..13]);
                    let masked = truncate(&rules::mask(&command), 2000);
                    let c = self.add("hook", "gestore di un evento in hooks/hooks.json, nel manifest, nelle impostazioni o in un'intestazione", &name, path, &dir, hash);
                    c.files.push((path.to_string(), "definition"));
                    c.description = Some((format!("Hook {event} ({kind}) su «{matcher}»"), "extracted"));
                    c.extras.insert("handler_type".into(), json!(kind));
                    c.extras.insert("matcher".into(), json!(matcher));
                    c.surfaces.push(json!({"kind": "hook", "event": event, "command": masked, "pinned": pinned.json(), "fetches_from_network": fetches.json()}));
                    c.domains = rules::domains(&command);
                    let id = c.id.clone();
                    if pinned == Tri::No {
                        self.findings.push(Finding::new("unpinned_version", "medium", path, format!("L'hook {event} avvia un pacchetto senza versione fissata.")).excerpt(&command).component(&id));
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ MCP, LSP, monitor

    fn mcp_file(&mut self, path: &str) {
        if self.comps.iter().any(|c| c.ctype == "mcp_server" && c.path == path) {
            return;
        }
        let Some(doc) = self.json(path) else { return };
        let in_plugin = self.plugin_of(path).is_some();
        let map = match (doc["mcpServers"].as_object(), doc.as_object()) {
            (Some(m), _) => m.clone(),
            // In un plugin la chiave `mcpServers` può mancare: i server stanno in cima.
            (None, Some(top)) if in_plugin && top.values().all(Value::is_object) => top.clone(),
            _ => {
                self.findings.push(Finding::new("unreadable_format", "low", path, "Il file non contiene un elenco `mcpServers` riconoscibile."));
                return;
            }
        };
        self.mcp_map(&map, path);
    }

    fn mcp_map(&mut self, servers: &Map<String, Value>, path: &str) {
        let dir = if basename(dirname(path)) == ".claude-plugin" { dirname(dirname(path)).to_string() } else { dirname(path).to_string() };
        for (server, cfg) in servers {
            let Some(obj) = cfg.as_object() else { continue };
            let hash = crate::sha256_tagged(serde_json::to_string(cfg).unwrap_or_default().as_bytes());
            let transport = obj.get("type").and_then(Value::as_str).map(str::to_string);
            let env_keys: Vec<&String> = obj.get("env").and_then(Value::as_object).map(|e| e.keys().collect()).unwrap_or_default();
            let header_keys: Vec<&String> = obj.get("headers").and_then(Value::as_object).map(|e| e.keys().collect()).unwrap_or_default();
            // Valori scritti in chiaro dove ci si aspetta una variabile.
            let mut plaintext: Vec<String> = Vec::new();
            for section in ["env", "headers"] {
                for (k, v) in obj.get(section).and_then(Value::as_object).into_iter().flatten() {
                    let Some(value) = v.as_str() else { continue };
                    if rules::contains_secret(value) || (rules::sensitive_key(k) && !rules::is_variable_reference(value) && value.len() >= 8) {
                        plaintext.push(format!("{section}.{k}"));
                    }
                }
            }
            let extras = json!({"transport": transport, "env_keys": env_keys, "header_keys": header_keys});
            if let Some(command) = obj.get("command").and_then(Value::as_str) {
                let mut cmd = command.to_string();
                for a in obj.get("args").and_then(Value::as_array).into_iter().flatten() {
                    cmd.push(' ');
                    cmd.push_str(a.as_str().unwrap_or(&a.to_string()));
                }
                let (pinned, fetches) = rules::command_traits(&cmd);
                let masked = truncate(&rules::mask(&cmd), 2000);
                let c = self.add("mcp_server", "voce di .mcp.json o del campo mcpServers", server, path, &dir, hash);
                c.files.push((path.to_string(), "definition"));
                c.description = Some((format!("Server MCP locale: {}", truncate(&masked, 200)), "extracted"));
                c.surfaces.push(json!({"kind": "mcp_command", "command": masked, "pinned": pinned.json(), "fetches_from_network": fetches.json()}));
                c.extras = extras.as_object().cloned().unwrap_or_default();
                let id = c.id.clone();
                if pinned == Tri::No {
                    self.findings.push(Finding::new("unpinned_version", "medium", path, format!("Il server MCP «{server}» avvia un pacchetto senza versione fissata.")).excerpt(&cmd).component(&id));
                }
                self.plaintext_findings(&plaintext, server, path, &id);
            } else if let Some(url) = obj.get("url").and_then(Value::as_str) {
                let masked = rules::mask(url);
                let c = self.add("mcp_server", "voce di .mcp.json o del campo mcpServers", server, path, &dir, hash);
                c.files.push((path.to_string(), "definition"));
                c.description = Some((format!("Server MCP remoto: {}", truncate(&masked, 200)), "extracted"));
                c.domains = rules::domains(url);
                c.extras = extras.as_object().cloned().unwrap_or_default();
                let id = c.id.clone();
                if transport.is_none() {
                    self.findings.push(Finding::new("ignored_by_host", "low", path, format!("Il server MCP «{server}» ha un indirizzo ma non il campo `type`: Claude Code lo salta.")).component(&id));
                }
                self.plaintext_findings(&plaintext, server, path, &id);
            }
        }
    }

    fn plaintext_findings(&mut self, keys: &[String], server: &str, path: &str, id: &str) {
        for key in keys {
            self.findings.push(
                Finding::new("plaintext_credential", "high", path, format!("Il server MCP «{server}» ha un valore scritto in chiaro in `{key}` che sembra una credenziale. Il valore non viene mostrato.")).component(id),
            );
        }
    }

    fn lsp_file(&mut self, path: &str) {
        if let Some(Value::Object(map)) = self.json(path) {
            self.lsp_map(&map, path);
        }
    }

    fn lsp_map(&mut self, servers: &Map<String, Value>, path: &str) {
        let dir = if basename(dirname(path)) == ".claude-plugin" { dirname(dirname(path)).to_string() } else { dirname(path).to_string() };
        for (server, cfg) in servers {
            let Some(command) = cfg["command"].as_str() else { continue };
            let mut cmd = command.to_string();
            for a in cfg["args"].as_array().into_iter().flatten() {
                cmd.push(' ');
                cmd.push_str(a.as_str().unwrap_or(&a.to_string()));
            }
            let hash = crate::sha256_tagged(serde_json::to_string(cfg).unwrap_or_default().as_bytes());
            let languages = cfg["extensionToLanguage"].clone();
            let c = self.add("lsp_server", "voce di .lsp.json o del campo lspServers", server, path, &dir, hash);
            c.files.push((path.to_string(), "definition"));
            c.description = Some((format!("Server di linguaggio: {}", truncate(&cmd, 200)), "extracted"));
            c.surfaces.push(json!({"kind": "bin", "command": truncate(&rules::mask(&cmd), 2000), "pinned": "not_applicable", "fetches_from_network": "unknown"}));
            c.extras.insert("extension_to_language".into(), languages);
        }
    }

    fn monitors_file(&mut self, path: &str) {
        if let Some(Value::Array(list)) = self.json(path) {
            self.monitors_list(&list, path);
        }
    }

    fn monitors_list(&mut self, list: &[Value], path: &str) {
        let dir = dirname(dirname(path)).to_string();
        for m in list {
            let (Some(name), Some(command)) = (m["name"].as_str(), m["command"].as_str()) else { continue };
            let hash = crate::sha256_tagged(serde_json::to_string(m).unwrap_or_default().as_bytes());
            let (pinned, fetches) = rules::command_traits(command);
            let description = m["description"].as_str().map(str::to_string);
            let c = self.add("monitor", "voce di monitors/monitors.json o di experimental.monitors", name, path, &dir, hash);
            c.files.push((path.to_string(), "definition"));
            c.description = description.map(|d| (d, "declared"));
            c.surfaces.push(json!({"kind": "monitor", "command": truncate(&rules::mask(command), 2000), "pinned": pinned.json(), "fetches_from_network": fetches.json()}));
        }
    }

    // ------------------------------------------------------------ segnalazioni sul testo

    fn scan_texts(&mut self) {
        // File → componente più specifico che lo contiene.
        let mut owner: HashMap<&str, (usize, &str)> = HashMap::new();
        for c in &self.comps {
            let weight = c.dir.len() * 2 + usize::from(c.ctype != "plugin");
            for (p, _) in &c.files {
                match owner.get(p.as_str()) {
                    Some((w, _)) if *w >= weight => {}
                    _ => {
                        owner.insert(p.as_str(), (weight, c.id.as_str()));
                    }
                }
            }
        }
        let mut found: Vec<Finding> = Vec::new();
        for (path, e) in &self.inv.entries {
            if e.kind != EntryKind::File || !e.is_text || !e.stored || e.size > MAX_TEXT || rules::is_license_file(basename(path)) {
                continue;
            }
            let Some(text) = self.text(path) else { continue };
            for mut f in rules::scan_text(path, &text) {
                f.component_id = owner.get(path.as_str()).map(|(_, id)| id.to_string());
                found.push(f);
            }
        }
        self.findings.extend(found);
    }

    // ------------------------------------------------------------ record

    fn finish(mut self) -> Parsed {
        let comps = std::mem::take(&mut self.comps);
        let mut out = Parsed::default();
        for c in &comps {
            let license = self.license_for(&c.id, &c.dir, c.declared_license.as_ref());
            let (roles, portability, tags, portability_method, roles_method) = classify(c);
            let mut permissions: Vec<Value> = Vec::new();
            if !c.surfaces.is_empty() {
                permissions.push(json!({"scope": "user_config", "action": "execute", "required": true, "reason": "Contiene comandi o script che il programma può avviare", "evidence": c.path, "origin": "extracted"}));
            }
            for d in &c.domains {
                permissions.push(json!({"scope": format!("domain:{d}"), "action": "network", "required": false, "reason": "Dominio citato nel contenuto", "evidence": c.path, "origin": "inferred"}));
            }
            let description = match &c.description {
                Some((text, origin)) => json!({"value": truncate(&rules::mask(text), 2000), "origin": origin}),
                None => json!({"value": "", "origin": "inferred", "confidence": 0.0, "method": "nessuna descrizione trovata"}),
            };
            let hosts = if portability == "host_specific" {
                json!([{"value": "claude-code", "origin": "inferred", "confidence": 0.9, "method": portability_method}])
            } else {
                json!("unknown")
            };
            let mut extras = c.extras.clone();
            extras.insert(
                "plutonio".into(),
                json!({"type_rule": c.type_rule, "portability_method": portability_method, "roles_method": roles_method, "importer": crate::IMPORTER_VERSION}),
            );
            let mut version = json!({
                "content_hash": c.content_hash,
                "description": description,
                "supported_hosts": hosts,
                "supported_os": "unknown",
                "license": license,
                "permissions": permissions,
                "executable_surfaces": c.surfaces,
                "network_domains": c.domains,
                "host_extras": extras,
            });
            if let Some(v) = &c.declared_version {
                version["declared_version"] = json!({"value": v, "origin": "declared"});
            }
            let parent = c.plugin_dir.as_ref().map(|d| stable_id(&[&self.meta.identity, "plugin", d, ""]));
            out.records.push(json!({
                "schema_version": "0.1",
                "id": c.id,
                "slug": slugify(&c.name),
                "name": c.name,
                "component_type": c.ctype,
                "functional_roles": roles,
                "domain_tags": tags,
                "portability": portability,
                "origin_kind": "imported",
                "parent_component_id": parent,
                "source": {
                    "kind": self.meta.kind,
                    "repository_url": self.meta.repository_url,
                    "commit_sha": self.meta.commit_sha,
                    "path": c.path,
                    "imported_at": self.meta.imported_at,
                },
                "version": version,
                "state": "parsed",
                "trust_level": "untrusted",
            }));
            let files: Vec<FileRef> = c
                .files
                .iter()
                .filter_map(|(p, role)| self.inv.file(p).and_then(|e| e.hash.clone()).map(|hash| FileRef { path: p.clone(), hash, role }))
                .collect();
            out.files.insert(c.id.clone(), files);
        }
        out.findings = self.findings;
        out.licenses = self.licenses;
        out.marketplace = self.market;
        out.contains = self.contains;
        out
    }
}

fn collect_paths<'v>(value: &'v Value, key: &'static str, out: &mut Vec<(&'static str, String)>) {
    match value {
        Value::String(s) => out.push((key, s.clone())),
        Value::Array(items) => {
            for item in items {
                if let Value::String(s) = item {
                    out.push((key, s.clone()));
                }
            }
        }
        Value::Object(map) if key == "commands" => {
            for def in map.values() {
                if let Some(s) = def["source"].as_str() {
                    out.push((key, s.to_string()));
                }
            }
        }
        _ => {}
    }
}

fn mask_value(v: &Value) -> Value {
    match v {
        Value::String(s) => Value::String(rules::mask(s)),
        Value::Array(a) => Value::Array(a.iter().map(mask_value).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| {
                    let masked = match v {
                        Value::String(s) if rules::sensitive_key(k) && !rules::is_variable_reference(s) => Value::String(rules::REDACTED.to_string()),
                        other => mask_value(other),
                    };
                    (k.clone(), masked)
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Ruoli, portabilità ed etichette, con il metodo usato (blueprint §7).
fn classify(c: &Comp) -> (Vec<&'static str>, &'static str, Vec<String>, String, String) {
    let description = c.description.as_ref().map(|(d, _)| d.as_str()).unwrap_or("");
    let tags = if matches!(c.ctype, "skill" | "command" | "agent") { rules::domain_tags(&c.name, description) } else { Vec::new() };
    let content_roles = |base: bool| -> (Vec<&'static str>, String) {
        let mut roles = Vec::new();
        let mut why = Vec::new();
        if !tags.is_empty() {
            roles.push("domain");
            why.push(format!("parole chiave di dominio in nome e descrizione ({})", tags.join(", ")));
        }
        if rules::is_process_skill(&c.name, description) {
            roles.push("cross_cutting");
            why.push("parole chiave di metodo di lavoro in nome e descrizione".to_string());
        } else if base && tags.is_empty() {
            roles.push("cross_cutting");
            why.push("non cita un programma preciso né un argomento specifico".to_string());
        }
        if roles.is_empty() {
            why.push("nessuna regola applicabile: ruolo lasciato vuoto".to_string());
        }
        (roles, why.join("; "))
    };
    match c.ctype {
        "plugin" => (vec!["host_specific"], "host_specific", tags, "il file di descrizione dei plugin è un formato di Claude Code".into(), "tipo di componente".into()),
        "hook" | "monitor" | "workflow" => (
            vec!["agent_harness", "host_specific"],
            "host_specific",
            tags,
            "azioni automatiche (hook), controlli in sottofondo e procedure esistono solo in Claude Code".into(),
            "tipo di componente".into(),
        ),
        "output_style" | "lsp_server" => (vec!["host_specific"], "host_specific", tags, "formato proprio dei plugin di Claude Code".into(), "tipo di componente".into()),
        "mcp_server" => (vec!["integration"], "cross_agent", tags, "i connettori (MCP) funzionano in più programmi".into(), "tipo di componente".into()),
        "skill" => {
            let host_keys = c.extras.get("frontmatter_keys").and_then(Value::as_array).map(|k| k.iter().any(|x| matches!(x.as_str(), Some("hooks" | "context" | "agent")))).unwrap_or(false);
            let cites_host = host_keys || rules::mentions_claude_code(&c.body) || rules::mentions_claude_code(description);
            let (roles, why) = content_roles(!cites_host);
            if cites_host {
                (roles, "unknown", tags, "il testo o l'intestazione citano strumenti o percorsi di Claude Code: portabilità non dimostrata".into(), why)
            } else {
                (roles, "cross_agent", tags, "il testo non cita strumenti o cartelle di un programma preciso".into(), why)
            }
        }
        "command" | "agent" => {
            let (roles, why) = content_roles(false);
            (roles, "host_specific", tags, "formato dei comandi e dei subagent di Claude Code".into(), why)
        }
        "rule_context" => {
            if basename(&c.path) == "CLAUDE.md" {
                (vec!["cross_cutting"], "host_specific", tags, "CLAUDE.md è il file di contesto di Claude Code".into(), "tipo di componente".into())
            } else {
                (vec!["cross_cutting"], "cross_agent", tags, "AGENTS.md è un file di istruzioni letto da più programmi".into(), "tipo di componente".into())
            }
        }
        _ => (Vec::new(), "unknown", tags, "nessuna regola applicabile".into(), "nessuna regola applicabile: ruolo lasciato vuoto".into()),
    }
}
