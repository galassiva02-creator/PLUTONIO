//! 1.8.7 «Ripristina» (blueprint `specs/release-1.8.7-blueprint.md`, D-69, FR-088…FR-090, NFR-28, T-149…T-153).
//!
//! Riporta Claude Code pulito togliendo **tutti i componenti**, anche quelli che non ha installato Plutonio
//! (scelta V-1 di Valerio, 2026-12-16: «Solo i componenti»): plugin per tutti e nei progetti, elenchi di plugin,
//! connettori dell'utente e dei progetti, skill, agenti, comandi, stili, regole, `CLAUDE.md` personale e hook scritti
//! in `settings.json`. Restano accesso, cronologia, preferenze e permessi, i plugin `@synced` (claude.ai) e
//! `@builtin`, le impostazioni managed e i file dentro le cartelle dei progetti.
//!
//! Regole:
//! - l'anteprima (`preview`) legge soltanto;
//! - si parte solo con la parola `RIPRISTINA` scritta e con l'impronta dell'elenco visto;
//! - prima di cambiare qualcosa: copia di ogni file che cambierà, controllata con SHA-256, e copia del database di
//!   Plutonio; se la copia non riesce non si tocca nulla;
//! - si toglie con i comandi ufficiali (`claude plugin uninstall`, `claude plugin marketplace remove`,
//!   `claude mcp remove`); ciò che nessun comando toglie si **sposta** nella copia, mai si cancella;
//! - «Rimetti com'era» riporta i file della copia al loro posto (eccezione al limite «solo comandi ufficiali»
//!   approvata con il blueprint) e il database com'era, dopo aver copiato a sua volta lo stato del momento.
use crate::modules_plugin::claude_json_path;
use crate::Env;
use plutonio_adapter_claude::environment::{parse_list, read_json, FileState};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome as AuditOutcome};
use plutonio_core::backup;
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_model::{CliOutput, CliTarget, PluginCli, PluginCommand, Scope};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// La parola da scrivere per partire.
pub const CONFIRM_WORD: &str = "RIPRISTINA";
/// Cartelle personali di Claude Code che si spostano nella copia.
pub const PERSONAL: [&str; 5] = ["skills", "agents", "commands", "output-styles", "rules"];
/// Resti dei plugin che nessun comando toglie.
const PLUGIN_LEFTOVERS: [&str; 3] = ["cache", "marketplaces", "data"];
/// Elenchi che non si possono togliere dal PC.
const KEEP_MARKETS: [&str; 2] = ["synced", "builtin"];
/// Elenco ufficiale di Anthropic: Claude Code lo registra da solo a ogni avvio, quindi resta (i suoi plugin no).
const OFFICIAL_MARKET: &str = "claude-plugins-official";
const DIR: &str = "ripristino";
const TIMEOUT: Duration = Duration::from_secs(120);

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn io(e: std::io::Error) -> AppError {
    AppError::new(ErrorCode::IoDenied, format!("Operazione sui file non riuscita: {e}"))
}

fn audit(store: &Store, action: &str, id: &str, outcome: AuditOutcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor: Actor::User, action, subject_type: Some("claude_reset"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

fn cli<'a>(env: &Env<'a>) -> Result<&'a dyn PluginCli> {
    env.cli.ok_or_else(|| AppError::new(ErrorCode::ModelUnavailable, "Claude Code non è installato su questo computer."))
}

fn config(env: &Env) -> Result<PathBuf> {
    env.config.as_ref().map(|c| c.path.clone()).ok_or_else(|| AppError::new(ErrorCode::ModelUnavailable, "Non trovo la cartella delle impostazioni di Claude Code."))
}

fn base(env: &Env) -> CliTarget {
    CliTarget { config_dir: env.target.config_dir.clone(), cwd: None }
}

fn at(env: &Env, dir: &Path) -> CliTarget {
    CliTarget { config_dir: env.target.config_dir.clone(), cwd: Some(dir.to_path_buf()) }
}

fn run(env: &Env, cmd: &PluginCommand, target: &CliTarget) -> std::result::Result<CliOutput, String> {
    let c = env.cli.ok_or("Claude Code non è installato su questo computer.")?;
    c.plugin_at(cmd, target, TIMEOUT).map_err(|e| e.message)
}

fn outcome(r: std::result::Result<CliOutput, String>) -> std::result::Result<(), String> {
    match r {
        Ok(o) if o.code == Some(0) => Ok(()),
        Ok(o) => {
            let t = format!("{} {}", o.stdout.trim(), o.stderr.trim());
            let c: Vec<char> = t.trim().chars().collect();
            Err(c[c.len().saturating_sub(300)..].iter().collect())
        }
        Err(e) => Err(e),
    }
}

fn json_file(p: &Path) -> Option<Value> {
    match read_json(p) {
        FileState::Json { value, .. } => Some(value),
        _ => None,
    }
}

fn keys_of(v: &Value) -> Vec<String> {
    v.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default()
}

/// `nome@elenco` diviso all'ultima chiocciola.
fn split_id(id: &str) -> (String, String) {
    match id.rsplit_once('@') {
        Some((n, m)) => (n.to_string(), m.to_string()),
        None => (id.to_string(), String::new()),
    }
}

#[derive(Debug, Clone)]
struct Plugin {
    id: String,
    name: String,
    market: String,
    scope: String,
    project: Option<String>,
}

#[derive(Debug, Clone)]
struct Market {
    name: String,
    registered: bool,
    in_settings: bool,
}

#[derive(Debug, Default)]
struct Inventory {
    plugins: Vec<Plugin>,
    markets: Vec<Market>,
    mcp_user: Vec<String>,
    mcp_local: Vec<(String, String)>,
    personal: Vec<(String, Vec<String>)>,
    claude_md: bool,
    hooks: Vec<String>,
    enabled_leftover: Vec<String>,
    kept: Vec<Value>,
}

impl Inventory {
    fn keys(&self) -> Vec<String> {
        let mut k: Vec<String> = vec![];
        for p in &self.plugins {
            k.push(match &p.project {
                Some(d) => format!("plugin:local:{d}:{}", p.id),
                None => format!("plugin:{}:{}", p.scope, p.id),
            });
        }
        k.extend(self.markets.iter().map(|m| format!("market:{}", m.name)));
        k.extend(self.mcp_user.iter().map(|n| format!("mcp:user:{n}")));
        k.extend(self.mcp_local.iter().map(|(d, n)| format!("mcp:local:{d}:{n}")));
        for (d, entries) in &self.personal {
            k.extend(entries.iter().map(|e| format!("dir:{d}/{e}")));
        }
        if self.claude_md {
            k.push("file:CLAUDE.md".into());
        }
        k.extend(self.hooks.iter().map(|h| format!("hooks:{h}")));
        k.extend(self.enabled_leftover.iter().map(|e| format!("enabled:{e}")));
        k.sort();
        k.dedup();
        k
    }

    fn json(&self) -> Value {
        let personal: Vec<Value> = self.personal.iter().map(|(d, e)| json!({"dir": d, "entries": e})).collect();
        json!({
            "plugins": self.plugins.iter().map(|p| json!({"id": p.id, "scope": p.scope, "project": p.project, "origin": if p.market == "plutonio-local" { "plutonio" } else { "other" }})).collect::<Vec<_>>(),
            "marketplaces": self.markets.iter().map(|m| json!({"name": m.name, "registered": m.registered, "only_in_settings": !m.registered && m.in_settings})).collect::<Vec<_>>(),
            "connectors": self.mcp_user.iter().map(|n| json!({"name": n, "scope": "user"})).chain(self.mcp_local.iter().map(|(d, n)| json!({"name": n, "scope": "local", "project": d}))).collect::<Vec<_>>(),
            "personal": personal,
            "claude_md": self.claude_md,
            "hooks": self.hooks,
            "enabled_leftover": self.enabled_leftover,
        })
    }

    fn counts(&self) -> Value {
        json!({
            "plugins": self.plugins.len(),
            "marketplaces": self.markets.len(),
            "connectors": self.mcp_user.len() + self.mcp_local.len(),
            "skills": self.personal.iter().filter(|(d, _)| d == "skills").map(|(_, e)| e.len()).sum::<usize>(),
            "other_files": self.personal.iter().filter(|(d, _)| d != "skills").map(|(_, e)| e.len()).sum::<usize>() + usize::from(self.claude_md),
            "hooks": self.hooks.len(),
        })
    }
}

/// Legge tutto ciò che «Ripristina» toglierebbe, senza cambiare nulla.
fn inventory(env: &Env) -> Result<Inventory> {
    cli(env)?;
    let cfg = config(env)?;
    let mut inv = Inventory::default();
    let list = run(env, &PluginCommand::List, &base(env)).map_err(|e| AppError::new(ErrorCode::ModelFailed, e))?;
    let listed = parse_list(&list.stdout).ok_or_else(|| AppError::new(ErrorCode::ModelFailed, "Claude Code non ha restituito l'elenco dei plugin."))?;
    let mut user_ids = BTreeSet::new();
    for p in listed {
        let (name, market) = split_id(&p.id);
        if KEEP_MARKETS.contains(&market.as_str()) {
            inv.kept.push(json!({"name": p.id, "why": if market == "synced" { "viene dal tuo account claude.ai: si spegne solo da claude.ai" } else { "fa parte di Claude Code" }}));
            continue;
        }
        match p.scope.as_str() {
            "user" => {
                user_ids.insert(p.id.clone());
                inv.plugins.push(Plugin { id: p.id, name, market, scope: "user".into(), project: None });
            }
            "local" => match p.project_path {
                Some(d) => inv.plugins.push(Plugin { id: p.id, name, market, scope: "local".into(), project: Some(d) }),
                None => inv.kept.push(json!({"name": p.id, "why": "acceso in un progetto che Claude Code non indica"})),
            },
            "managed" => inv.kept.push(json!({"name": p.id, "why": "messo dall'organizzazione (managed)"})),
            _ => inv.kept.push(json!({"name": p.id, "why": "scritto nei file condivisi di un progetto"})),
        }
    }
    let settings = json_file(&cfg.join("settings.json")).unwrap_or(json!({}));
    let mut markets: BTreeMap<String, Market> = BTreeMap::new();
    if let Ok(o) = run(env, &PluginCommand::MarketplaceList, &base(env)) {
        if let Ok(Value::Array(a)) = serde_json::from_str::<Value>(o.stdout.trim()) {
            for m in a.iter().filter_map(|m| m["name"].as_str()) {
                markets.entry(m.to_string()).or_insert(Market { name: m.to_string(), registered: true, in_settings: false });
            }
        }
    }
    for m in keys_of(&json_file(&cfg.join("plugins").join("known_marketplaces.json")).unwrap_or(json!({}))) {
        markets.entry(m.clone()).or_insert(Market { name: m, registered: true, in_settings: false });
    }
    for m in keys_of(&settings["extraKnownMarketplaces"]) {
        markets.entry(m.clone()).or_insert(Market { name: m, registered: false, in_settings: true }).in_settings = true;
    }
    if markets.remove(OFFICIAL_MARKET).is_some() {
        inv.kept.push(json!({"name": OFFICIAL_MARKET, "why": "elenco ufficiale di Anthropic: Claude Code lo rimette da solo a ogni avvio"}));
    }
    inv.markets = markets.into_values().filter(|m| !KEEP_MARKETS.contains(&m.name.as_str())).collect();
    inv.hooks = keys_of(&settings["hooks"]);
    inv.enabled_leftover = keys_of(&settings["enabledPlugins"]).into_iter().filter(|k| !KEEP_MARKETS.contains(&split_id(k).1.as_str()) && !user_ids.contains(k)).collect();
    if let Some(cj) = claude_json_path(env).and_then(|p| json_file(&p)) {
        inv.mcp_user = keys_of(&cj["mcpServers"]);
        if let Some(projects) = cj["projects"].as_object() {
            for (dir, p) in projects {
                for n in keys_of(&p["mcpServers"]) {
                    inv.mcp_local.push((dir.clone(), n));
                }
            }
        }
    }
    for d in PERSONAL {
        let p = cfg.join(d);
        if let Ok(rd) = std::fs::read_dir(&p) {
            let mut entries: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            entries.sort();
            if !entries.is_empty() {
                inv.personal.push((d.to_string(), entries));
            }
        }
    }
    inv.claude_md = cfg.join("CLAUDE.md").is_file();
    inv.kept.push(json!({"name": "Accesso, cronologia delle chat, preferenze e permessi", "why": "restano come sono (scelta «Solo i componenti»)"}));
    inv.kept.push(json!({"name": "File dentro le cartelle dei progetti (.claude condivisa, .mcp.json)", "why": "appartengono ai progetti, non a Claude Code"}));
    Ok(inv)
}

/// Impronta dell'elenco: il sì vale solo per quello che si è visto.
fn list_hash(keys: &[String]) -> String {
    plutonio_core::store::sha256_hex(keys.join("\n").as_bytes()).trim_start_matches("sha256:").to_string()
}

fn root_dir(store: &Store) -> PathBuf {
    store.data_dir().join(DIR)
}

/// Anteprima in sola lettura (FR-088, T-149).
pub fn preview(store: &Store, env: &Env) -> Result<Value> {
    let inv = inventory(env)?;
    let keys = inv.keys();
    Ok(json!({
        "items": inv.json(),
        "counts": inv.counts(),
        "total": keys.len(),
        "kept": inv.kept,
        "hash": list_hash(&keys),
        "confirm_word": CONFIRM_WORD,
        "config_dir": config(env)?.display().to_string(),
        "backups": list(store),
    }))
}

// ---- copie controllate ----

fn hash_file(p: &Path) -> std::io::Result<(String, u64)> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        h.update(&buf[..n]);
    }
    let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((format!("sha256:{hex}"), size))
}

fn copy_checked(from: &Path, to: &Path) -> Result<(String, u64)> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p).map_err(io)?;
    }
    std::fs::copy(from, to).map_err(io)?;
    let a = hash_file(from).map_err(io)?;
    let b = hash_file(to).map_err(io)?;
    if a != b {
        return Err(AppError::new(ErrorCode::BackupFailed, format!("La copia di {} non corrisponde all'originale.", from.display())));
    }
    Ok(a)
}

fn rel_join(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').filter(|s| !s.is_empty()).fold(base.to_path_buf(), |p, s| p.join(s))
}

/// Copia una cartella intera, file per file con l'impronta. I collegamenti simbolici si annotano e non si seguono.
fn copy_tree(from: &Path, to: &Path, rel: &str, files: &mut Vec<Value>, dirs: &mut Vec<String>, links: &mut Vec<String>) -> Result<()> {
    std::fs::create_dir_all(rel_join(to, rel)).map_err(io)?;
    let mut entries: Vec<_> = std::fs::read_dir(rel_join(from, rel)).map_err(io)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() { name } else { format!("{rel}/{name}") };
        let meta = std::fs::symlink_metadata(e.path()).map_err(io)?;
        if meta.file_type().is_symlink() {
            links.push(r);
        } else if meta.is_dir() {
            dirs.push(r.clone());
            copy_tree(from, to, &r, files, dirs, links)?;
        } else {
            let (sha, size) = copy_checked(&e.path(), &rel_join(to, &r))?;
            files.push(json!({"rel": r, "sha256": sha, "size": size}));
        }
    }
    Ok(())
}

/// Copia le radici indicate (file o cartelle) in `dest`, con un elenco di impronte.
fn snapshot(dest: &Path, roots: &[(String, PathBuf)]) -> Result<Vec<Value>> {
    let mut out = vec![];
    for (i, (label, path)) in roots.iter().enumerate() {
        let key = format!("{i:02}-{}", label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '_' }).collect::<String>());
        let to = dest.join(&key);
        let Ok(meta) = std::fs::metadata(path) else { continue };
        if meta.is_dir() {
            let (mut files, mut dirs, mut links) = (vec![], vec![], vec![]);
            copy_tree(path, &to, "", &mut files, &mut dirs, &mut links)?;
            out.push(json!({"key": key, "label": label, "original": path.display().to_string(), "dir": true, "files": files, "dirs": dirs, "links": links}));
        } else {
            let (sha, size) = copy_checked(path, &to)?;
            out.push(json!({"key": key, "label": label, "original": path.display().to_string(), "dir": false, "files": [{"rel": "", "sha256": sha, "size": size}]}));
        }
    }
    Ok(out)
}

/// Controlla che i file della copia siano ancora quelli registrati.
fn verify(dest: &Path, roots: &[Value]) -> std::result::Result<(), String> {
    for r in roots {
        let base = dest.join(r["key"].as_str().unwrap_or_default());
        for f in r["files"].as_array().into_iter().flatten() {
            let p = if r["dir"] == true { rel_join(&base, f["rel"].as_str().unwrap_or_default()) } else { base.clone() };
            match hash_file(&p) {
                Ok((sha, _)) if sha == f["sha256"].as_str().unwrap_or_default() => {}
                _ => return Err(format!("Il file {} della copia manca o è cambiato.", p.display())),
            }
        }
    }
    Ok(())
}

fn remove_path(p: &Path) -> std::io::Result<()> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Sposta un file o una cartella; se lo spostamento diretto non riesce (unità diverse), copia e poi toglie
/// l'originale (la copia controllata nella cartella del ripristino esiste già).
fn move_path(from: &Path, to: &Path) -> Result<()> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p).map_err(io)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if from.is_dir() {
        let (mut f, mut d, mut l) = (vec![], vec![], vec![]);
        copy_tree(from, to, "", &mut f, &mut d, &mut l)?;
    } else {
        copy_checked(from, to)?;
    }
    remove_path(from).map_err(io)
}

fn total_bytes(roots: &[Value]) -> u64 {
    roots.iter().flat_map(|r| r["files"].as_array().cloned().unwrap_or_default()).map(|f| f["size"].as_u64().unwrap_or(0)).sum()
}

fn stamp(store: &Store) -> Result<String> {
    let now = now_utc(store.conn())?;
    let base: String = now.chars().filter(char::is_ascii_digit).take(17).collect();
    // Due ripristini nello stesso millisecondo: si aggiunge un numero.
    let mut s = base.clone();
    let mut n = 1;
    while root_dir(store).join(&s).exists() {
        s = format!("{base}{n}");
        n += 1;
    }
    Ok(s)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_digit())
}

fn write_json(p: &Path, v: &Value) -> Result<()> {
    std::fs::write(p, serde_json::to_vec_pretty(v).unwrap_or_default()).map_err(io)
}

/// Le radici da copiare prima di cambiare Claude Code.
fn roots_for(store: &Store, env: &Env, inv: &Inventory) -> Result<Vec<(String, PathBuf)>> {
    let cfg = config(env)?;
    let mut roots: Vec<(String, PathBuf)> = vec![("settings.json".into(), cfg.join("settings.json"))];
    if let Some(p) = claude_json_path(env) {
        roots.push((".claude.json".into(), p));
    }
    roots.push(("plugins".into(), cfg.join("plugins")));
    for d in PERSONAL {
        roots.push((d.to_string(), cfg.join(d)));
    }
    roots.push(("CLAUDE.md".into(), cfg.join("CLAUDE.md")));
    // Elenco di Plutonio nei suoi dati: le cartelle dei plugin tolti si spostano, «Rimetti com'era» le riporta.
    roots.push(("plutonio-local".into(), crate::marketplace_dir(store)));
    let projects: BTreeSet<&String> = inv.plugins.iter().filter_map(|p| p.project.as_ref()).collect();
    for (i, d) in projects.into_iter().enumerate() {
        roots.push((format!("progetto-{i}-settings.local.json"), Path::new(d).join(".claude").join("settings.local.json")));
    }
    Ok(roots.into_iter().filter(|(_, p)| p.exists()).collect())
}

/// Toglie da `settings.json` solo gli hook, gli elenchi rimasti e i plugin accesi che non ci sono più.
fn clean_settings(path: &Path) -> std::result::Result<bool, String> {
    let Some(mut v) = json_file(path) else { return Ok(false) };
    let o = v.as_object_mut().ok_or("settings.json non è un oggetto")?;
    let mut changed = o.remove("hooks").is_some();
    if let Some(Value::Object(m)) = o.get_mut("extraKnownMarketplaces") {
        let before = m.len();
        m.retain(|k, _| KEEP_MARKETS.contains(&k.as_str()) || k == OFFICIAL_MARKET);
        changed |= m.len() != before;
    }
    if let Some(Value::Object(m)) = o.get_mut("enabledPlugins") {
        let before = m.len();
        m.retain(|k, _| KEEP_MARKETS.contains(&split_id(k).1.as_str()));
        changed |= m.len() != before;
    }
    if changed {
        std::fs::write(path, serde_json::to_string_pretty(&v).unwrap_or_default() + "\n").map_err(|e| e.to_string())?;
    }
    Ok(changed)
}

/// Le installazioni vive di Plutonio diventano «tolte», così «Prepara tutto» le rimette. Restituisce i nomi dei
/// plugin, le cui cartelle nell'elenco `plutonio-local` vanno spostate (un'installazione nuova le riscrive).
fn mark_plutonio_removed(store: &Store) -> Result<Vec<String>> {
    let now = now_utc(store.conn())?;
    let rows: Vec<(String, String)> = {
        let mut q = store
            .conn()
            .prepare(
                "SELECT i.id, p.plugin_name FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE i.state IN ('installed','disabled')
                   AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))",
            )
            .map_err(st)?;
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(st)?.collect::<std::result::Result<Vec<_>, _>>().map_err(st)?;
        rows
    };
    for (id, _) in &rows {
        store.conn().execute("UPDATE installation SET state = 'removing' WHERE id = ?1", [id]).map_err(st)?;
        store.conn().execute("UPDATE installation SET state = 'removed', finished_at = ?2 WHERE id = ?1", rusqlite::params![id, now]).map_err(st)?;
    }
    let names: BTreeSet<String> = rows.into_iter().map(|(_, n)| n).collect();
    Ok(names.into_iter().collect())
}

fn step(log: &mut Vec<Value>, what: &str, name: &str, r: std::result::Result<(), String>) {
    log.push(match r {
        Ok(()) => json!({"what": what, "name": name, "ok": true}),
        Err(m) => json!({"what": what, "name": name, "ok": false, "message": m}),
    });
}

/// «Ripristina» (FR-089, T-150, T-151, T-153).
pub fn apply(store: &mut Store, env: &Env, confirmed_hash: &str, typed: &str) -> Result<Value> {
    if typed.trim() != CONFIRM_WORD {
        return Err(AppError::new(ErrorCode::ApprovalRequired, format!("Per svuotare Claude Code scrivi {CONFIRM_WORD} nella casella.")));
    }
    let inv = inventory(env)?;
    let keys = inv.keys();
    if list_hash(&keys) != confirmed_hash {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "In Claude Code è cambiato qualcosa da quando hai guardato l'elenco: guardalo di nuovo e conferma."));
    }
    let cfg = config(env)?;
    let id = stamp(store)?;
    let dir = root_dir(store).join(&id);
    std::fs::create_dir_all(&dir).map_err(io)?;
    // 1. Copia controllata di tutto ciò che cambierà, poi del database. Se non riesce, nulla si tocca.
    let roots = roots_for(store, env, &inv)?;
    let copied = snapshot(&dir.join("files"), &roots).and_then(|r| verify(&dir.join("files"), &r).map(|_| r).map_err(|m| AppError::new(ErrorCode::BackupFailed, m)));
    let copied = match copied {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            audit(store, "reset.applied", &id, AuditOutcome::Failed, json!({"rule": "D-69", "step": "backup", "code": e.code}))?;
            return Err(AppError::new(ErrorCode::BackupFailed, format!("La copia di sicurezza non è riuscita, quindi non ho toccato niente: {}", e.message)));
        }
    };
    let db = match backup::create_labeled(store, &format!("ripristino {id}")) {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(AppError::new(ErrorCode::BackupFailed, format!("La copia dei dati di Plutonio non è riuscita, quindi non ho toccato niente: {}", e.message)));
        }
    };
    let created_at = now_utc(store.conn())?;
    let manifest = json!({
        "version": 1, "kind": "reset", "id": id, "created_at": created_at, "config_dir": cfg.display().to_string(),
        "roots": copied, "db_backup_id": db.id, "inventory": inv.json(), "counts": inv.counts(), "total": keys.len(), "hash": confirmed_hash,
    });
    write_json(&dir.join("manifest.json"), &manifest)?;

    // 2. Togliere con i comandi ufficiali.
    let mut log: Vec<Value> = vec![];
    for p in inv.plugins.iter().filter(|p| p.scope == "local") {
        let d = PathBuf::from(p.project.clone().unwrap_or_default());
        let r = if d.is_dir() {
            outcome(run(env, &PluginCommand::Uninstall { plugin: p.name.clone(), marketplace: p.market.clone(), scope: Scope::Local }, &at(env, &d)))
        } else {
            Err("La cartella del progetto non c'è più: toglilo a mano.".into())
        };
        step(&mut log, "plugin_local", &format!("{} ({})", p.id, d.display()), r);
    }
    for p in inv.plugins.iter().filter(|p| p.scope == "user") {
        let r = outcome(run(env, &PluginCommand::Uninstall { plugin: p.name.clone(), marketplace: p.market.clone(), scope: Scope::User }, &base(env)));
        step(&mut log, "plugin", &p.id, r);
    }
    for m in &inv.markets {
        let r = if m.registered { outcome(run(env, &PluginCommand::MarketplaceRemove(m.name.clone()), &base(env))) } else { Ok(()) };
        // Un elenco rimasto solo in settings.json (Claude Code risponde «not found») si toglie dal file più avanti.
        let r = match r {
            Err(_) if m.in_settings => Ok(()),
            other => other,
        };
        step(&mut log, "marketplace", &m.name, r);
    }
    for (d, n) in &inv.mcp_local {
        let dp = PathBuf::from(d);
        let r = if dp.is_dir() {
            outcome(run(env, &PluginCommand::McpRemoveLocal { name: n.clone() }, &at(env, &dp)))
        } else {
            Err("La cartella del progetto non c'è più: toglilo a mano.".into())
        };
        step(&mut log, "connector_local", &format!("{n} ({d})"), r);
    }
    for n in &inv.mcp_user {
        let r = outcome(run(env, &PluginCommand::McpRemove { name: n.clone() }, &base(env)));
        step(&mut log, "connector", n, r);
    }
    // 3. Hook, elenchi rimasti e plugin accesi che non ci sono più: solo quelle chiavi di settings.json.
    let r = clean_settings(&cfg.join("settings.json")).map(|_| ());
    let settings_ok = r.is_ok();
    step(&mut log, "settings", "settings.json (hook ed elenchi)", r);
    // 4. Ciò che nessun comando toglie: spostato nella copia.
    let moved = dir.join("moved");
    let mut to_move: Vec<(String, PathBuf)> = PERSONAL.iter().map(|d| (d.to_string(), cfg.join(d))).collect();
    to_move.push(("CLAUDE.md".into(), cfg.join("CLAUDE.md")));
    to_move.extend(PLUGIN_LEFTOVERS.iter().map(|d| (format!("plugins-{d}"), cfg.join("plugins").join(d))));
    for (label, p) in to_move.into_iter().filter(|(_, p)| p.exists()) {
        let r = move_path(&p, &moved.join(&label)).map_err(|e| e.message);
        step(&mut log, "move", &label, r);
    }
    // 5. Dati di Plutonio: le sue installazioni risultano tolte e le loro cartelle escono dal suo elenco.
    let marked = mark_plutonio_removed(store)?;
    let mk = crate::marketplace_dir(store);
    for name in &marked {
        let d = mk.join("plugins").join(name);
        if d.exists() {
            let r = move_path(&d, &moved.join("plutonio-local").join(name)).map_err(|e| e.message);
            step(&mut log, "plutonio_local", name, r);
        }
    }
    if !marked.is_empty() && mk.join(".claude-plugin").exists() {
        let r = crate::write_marketplace_index(&mk).map_err(|e| e.to_string());
        step(&mut log, "plutonio_local", "indice dell'elenco di Plutonio", r);
    }
    // 6. Controllo.
    let after = inventory(env)?;
    let remaining = after.keys();
    let failed = log.iter().filter(|l| l["ok"] == false).count();
    let ok = remaining.is_empty() && failed == 0 && settings_ok;
    let report = json!({"id": id, "ok": ok, "steps": log, "remaining": remaining, "kept": after.kept, "plutonio_marked_removed": marked.len(), "finished_at": now_utc(store.conn())?});
    write_json(&dir.join("report.json"), &report)?;
    audit(store, "reset.applied", &id, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"rule": "D-69", "counts": inv.counts(), "failed": failed, "remaining": remaining.len()}))?;
    Ok(json!({"id": id, "ok": ok, "steps": report["steps"], "failed": failed, "remaining": remaining, "kept": after.kept, "backup_dir": dir.display().to_string(), "bytes": total_bytes(&copied)}))
}

/// «Rimetti com'era» (FR-090, T-152): rimette i file della copia e il database, dopo aver copiato lo stato attuale.
pub fn restore(store: &mut Store, env: &Env, id: &str, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Rimettere com'era chiede la tua conferma."));
    }
    if !valid_id(id) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Copia non riconosciuta."));
    }
    let dir = root_dir(store).join(id);
    let manifest = json_file(&dir.join("manifest.json")).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Non trovo questa copia."))?;
    let roots: Vec<Value> = manifest["roots"].as_array().cloned().unwrap_or_default();
    verify(&dir.join("files"), &roots).map_err(|m| AppError::new(ErrorCode::BackupFailed, format!("{m} Non rimetto niente.")))?;
    // Prima: copia dello stato di adesso, che si può a sua volta rimettere.
    let now_id = stamp(store)?;
    let pre = root_dir(store).join(&now_id);
    let current: Vec<(String, PathBuf)> = roots.iter().map(|r| (r["label"].as_str().unwrap_or("file").to_string(), PathBuf::from(r["original"].as_str().unwrap_or_default()))).filter(|(_, p)| p.exists()).collect();
    let pre_roots = match snapshot(&pre.join("files"), &current).and_then(|r| verify(&pre.join("files"), &r).map(|_| r).map_err(|m| AppError::new(ErrorCode::BackupFailed, m))) {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&pre);
            return Err(AppError::new(ErrorCode::BackupFailed, format!("La copia dello stato di adesso non è riuscita, quindi non ho rimesso niente: {}", e.message)));
        }
    };
    let pre_db = backup::create_labeled(store, &format!("prima di rimettere {id}"))?;
    write_json(&pre.join("manifest.json"), &json!({"version": 1, "kind": "pre-restore", "id": now_id, "of": id, "created_at": now_utc(store.conn())?, "roots": pre_roots, "db_backup_id": pre_db.id, "total": 0}))?;
    // Poi: ogni radice torna com'era.
    let mut log: Vec<Value> = vec![];
    for r in &roots {
        let original = PathBuf::from(r["original"].as_str().unwrap_or_default());
        let src = dir.join("files").join(r["key"].as_str().unwrap_or_default());
        let label = r["label"].as_str().unwrap_or_default().to_string();
        let res: Result<()> = (|| {
            if r["dir"] == true {
                remove_path(&original).map_err(io)?;
                std::fs::create_dir_all(&original).map_err(io)?;
                for d in r["dirs"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    std::fs::create_dir_all(rel_join(&original, d)).map_err(io)?;
                }
                for f in r["files"].as_array().into_iter().flatten() {
                    let rel = f["rel"].as_str().unwrap_or_default();
                    copy_checked(&rel_join(&src, rel), &rel_join(&original, rel))?;
                }
            } else {
                copy_checked(&src, &original)?;
            }
            Ok(())
        })();
        step(&mut log, "restore", &label, res.map_err(|e| e.message));
    }
    // Dati di Plutonio com'erano al momento del ripristino.
    let db_id = manifest["db_backup_id"].as_str().unwrap_or_default().to_string();
    let db = if db_id.is_empty() { Ok(()) } else { backup::restore_cleanup(store, &db_id).map(|_| ()).map_err(|e| e.message) };
    step(&mut log, "database", "dati di Plutonio", db);
    // Controllo: gli stessi plugin di prima.
    let want: BTreeSet<String> = manifest["inventory"]["plugins"].as_array().into_iter().flatten().filter_map(|p| p["id"].as_str().map(str::to_string)).collect();
    let have: BTreeSet<String> = inventory(env).map(|i| i.plugins.into_iter().map(|p| p.id).collect()).unwrap_or_default();
    let missing: Vec<&String> = want.difference(&have).collect();
    let failed = log.iter().filter(|l| l["ok"] == false).count();
    let ok = failed == 0 && missing.is_empty();
    let restored_at = now_utc(store.conn())?;
    write_json(&dir.join("restored.json"), &json!({"restored_at": restored_at, "ok": ok, "steps": log, "missing": missing, "pre_restore": now_id}))?;
    audit(store, "reset.restored", id, if ok { AuditOutcome::Ok } else { AuditOutcome::Failed }, json!({"rule": "D-69", "failed": failed, "missing": missing.len(), "pre_restore": now_id}))?;
    Ok(json!({"id": id, "ok": ok, "steps": log, "missing": missing, "pre_restore": now_id}))
}

/// Le copie fatte da «Ripristina» e da «Rimetti com'era», dalla più recente.
pub fn list(store: &Store) -> Vec<Value> {
    let mut out = vec![];
    let Ok(rd) = std::fs::read_dir(root_dir(store)) else { return out };
    let mut ids: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| valid_id(n)).collect();
    ids.sort();
    ids.reverse();
    for id in ids {
        let dir = root_dir(store).join(&id);
        let Some(m) = json_file(&dir.join("manifest.json")) else { continue };
        let report = json_file(&dir.join("report.json"));
        let restored = json_file(&dir.join("restored.json"));
        out.push(json!({
            "id": id, "kind": m["kind"], "of": m["of"], "created_at": m["created_at"], "counts": m["counts"], "total": m["total"],
            "bytes": total_bytes(m["roots"].as_array().map(Vec::as_slice).unwrap_or_default()),
            "ok": report.as_ref().map(|r| r["ok"].clone()), "restored_at": restored.as_ref().map(|r| r["restored_at"].clone()),
        }));
    }
    out
}

/// «Elimina questa copia»: solo con la conferma, solo dentro la cartella del ripristino.
pub fn delete(store: &Store, id: &str, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Eliminare una copia chiede la tua conferma: dopo non si potrà più rimettere com'era."));
    }
    if !valid_id(id) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Copia non riconosciuta."));
    }
    let dir = root_dir(store).join(id);
    if !dir.join("manifest.json").is_file() {
        return Err(AppError::new(ErrorCode::NotFound, "Non trovo questa copia."));
    }
    std::fs::remove_dir_all(&dir).map_err(io)?;
    audit(store, "reset.backup_deleted", id, AuditOutcome::Ok, json!({"rule": "D-69"}))?;
    Ok(json!({"id": id, "deleted": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_keep_only_what_is_not_a_component() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("settings.json");
        std::fs::write(&p, r#"{"model":"opus","permissions":{"deny":["Read(~/.ssh/**)"]},"hooks":{"PreToolUse":[]},"extraKnownMarketplaces":{"x":{},"synced":{},"claude-plugins-official":{}},"enabledPlugins":{"a@x":true,"b@synced":true}}"#).unwrap();
        assert!(clean_settings(&p).unwrap());
        let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
        assert_eq!(v["model"], "opus");
        assert_eq!(v["permissions"]["deny"][0], "Read(~/.ssh/**)");
        assert!(v.get("hooks").is_none());
        assert_eq!(keys_of(&v["extraKnownMarketplaces"]), vec!["claude-plugins-official", "synced"]);
        assert_eq!(keys_of(&v["enabledPlugins"]), vec!["b@synced"]);
        assert!(!clean_settings(&p).unwrap(), "seconda volta: niente da cambiare");
    }

    #[test]
    fn copies_are_checked_and_ids_are_plain_numbers() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        std::fs::create_dir_all(src.join("a/b")).unwrap();
        std::fs::create_dir_all(src.join("vuota")).unwrap();
        std::fs::write(src.join("a/b/f.txt"), "ciao").unwrap();
        let roots = snapshot(&d.path().join("copia"), &[("src".into(), src.clone())]).unwrap();
        assert_eq!(roots[0]["files"][0]["rel"], "a/b/f.txt");
        assert!(roots[0]["dirs"].as_array().unwrap().iter().any(|x| x == "vuota"));
        verify(&d.path().join("copia"), &roots).unwrap();
        std::fs::write(d.path().join("copia/00-src/a/b/f.txt"), "cambiato").unwrap();
        assert!(verify(&d.path().join("copia"), &roots).is_err());
        assert!(valid_id("20261217081530123"));
        assert!(!valid_id("../x") && !valid_id("") && !valid_id("12a"));
    }
}
