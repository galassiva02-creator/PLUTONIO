//! Funzione «Pulizia» (blueprint 1.1.0 §8, FR-042, U-18, T-58).
//!
//! Toglie dai dati di Plutonio e dal suo elenco locale `plutonio-local` ciò che non è più nella base o
//! non doveva esserci, in modo che un altro giro di «Prepara tutto» non lo rimetta.
//!
//! Regole:
//! - l'anteprima (`setup_cleanup_preview`) è in sola lettura;
//! - prima di cambiare qualcosa: copia verificata del database (`backup::create_labeled`) e rapporto JSON in
//!   `data/cleanup/<ora>.json` con ogni riga toccata, il valore prima e il percorso di quarantena;
//! - gruppi A–D (dati di Plutonio): un solo sì per l'elenco mostrato; si annullano con la copia;
//! - gruppi E–F (file letti da Claude Code): un sì **per voce** (D-39, D-40 caso B); mai cancellare, solo
//!   spostare in `<dati>/quarantena-<data>/`; mai elenchi che non sono di Plutonio, né ambiti managed o project;
//! - mai `claude plugin uninstall`: un plugin ancora installato è affare della rimozione D-39.
use crate::prepare::Ops;
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::consent;
use plutonio_core::{AppError, ErrorCode, Store};
use plutonio_multipc::align;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type Result<T> = std::result::Result<T, AppError>;

const LOCAL: &str = "plutonio-local";

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn log(store: &Store, action: &str, subject: &str, outcome: Outcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor: Actor::User, action, subject_type: Some("cleanup"), subject_id: Some(subject), outcome, details })?;
    Ok(())
}

/// Nomi dei plugin installati da Plutonio e ancora vivi (installati o disattivati, non sostituiti).
fn live_plugins(store: &Store) -> Result<Vec<(String, String, String)>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT i.id, p.plugin_name, i.state FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE i.state IN ('installed','disabled')
               AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
             ORDER BY p.plugin_name",
        )
        .map_err(st)?;
    let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(st)?.collect::<std::result::Result<Vec<_>, _>>().map_err(st)?;
    Ok(rows)
}

/// Plugin di `plutonio-local` che Claude Code elenca davvero (`claude plugin list --json`), se si può leggere.
fn listed_by_claude(ops: &mut dyn Ops) -> Option<BTreeSet<String>> {
    let v = ops.call("install_list", json!({})).ok()?;
    let inv = &v["inventory"];
    if inv["status"] != "ok" && inv["data"]["plugins"].is_null() && inv["plugins"].is_null() {
        return None;
    }
    let plugins = inv["data"]["plugins"].as_array().or(inv["plugins"].as_array())?;
    let suffix = format!("@{LOCAL}");
    Some(plugins.iter().filter_map(|p| p["id"].as_str()).filter_map(|id| id.strip_suffix(&suffix)).map(str::to_string).collect())
}

/// Plugin che Plutonio genera e installa da sé (ponte, hook, moduli): la Pulizia non li tocca mai.
pub fn generated_by_plutonio(name: &str) -> bool {
    name == crate::bridge::PLUGIN || name == crate::hooks::PLUGIN || name.starts_with("plutonio-mod-")
}

fn subdirs(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// Anteprima a gruppi, in sola lettura sui dati. Con `record` si annota `cleanup.previewed` nel registro
/// (il pannello «Pulizia»); la Panoramica chiede solo il numero e non scrive nulla.
pub fn preview(ops: &mut dyn Ops, record: bool) -> Result<Value> {
    let base: Value = serde_json::from_str(&align::base_json()).map_err(|e| AppError::new(ErrorCode::Internal, format!("Base dell'ecosistema illeggibile: {e}")))?;
    let ids: BTreeSet<String> = base["entries"].as_array().into_iter().flatten().filter_map(|e| e["id"].as_str().map(str::to_string)).collect();
    let store = ops.store();
    let conn = store.conn();
    let mut items: Vec<Value> = vec![];

    // A. Voci ritirate: origine base, non più nel file.
    {
        let mut q = conn.prepare("SELECT id FROM expected_component WHERE origin = 'base' ORDER BY id").map_err(st)?;
        let rows: Vec<String> = q.query_map([], |r| r.get(0)).map_err(st)?.collect::<std::result::Result<_, _>>().map_err(st)?;
        for id in rows.into_iter().filter(|i| !ids.contains(i) && i != consent::BRIDGE_ID && i != consent::BRAIN_ID) {
            items.push(json!({"group": "A", "id": format!("A:{id}"), "what": id, "action": "Tolta dai componenti previsti (non è più nella base).", "per_item": false}));
        }
    }
    // B. Consensi orfani: approvazioni da consenso su versioni che la base non attribuisce più a quella voce.
    {
        let mut q = conn.prepare("SELECT g.version_id, g.expected_id, c.name FROM standing_grant g JOIN component_version v ON v.id = g.version_id JOIN component c ON c.id = v.component_id ORDER BY c.name").map_err(st)?;
        let rows: Vec<(String, String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(st)?.collect::<std::result::Result<_, _>>().map_err(st)?;
        for (vid, exp, name) in rows {
            let still = matches!(consent::expected_match(conn, &vid)?, Some(consent::Match::Named(e)) if e == exp);
            if !still {
                items.push(json!({"group": "B", "id": format!("B:{vid}"), "what": format!("{name} (voce {exp})"), "action": "Consenso automatico ritirato: da qui chiede il tuo sì.", "per_item": false}));
            }
        }
    }
    let live = live_plugins(store)?;
    let mk = plutonio_installer::marketplace_dir(store);
    // D. Fonti GitHub senza una voce della base e senza installazioni vive.
    {
        let entries: Vec<String> = {
            let mut q = conn.prepare("SELECT entry_json FROM expected_component").map_err(st)?;
            let r = q.query_map([], |r| r.get::<_, String>(0)).map_err(st)?.collect::<std::result::Result<Vec<_>, _>>().map_err(st)?;
            r
        };
        let keys: BTreeSet<String> = entries.iter().filter_map(|e| serde_json::from_str::<Value>(e).ok()).filter_map(|e| e["source"]["url"].as_str().and_then(consent::repo_key)).collect();
        let mut q = conn
            .prepare(
                "SELECT s.id, s.url, (SELECT count(*) FROM component c WHERE c.source_repository_id = s.id AND c.archived_at IS NULL)
                 FROM source_repository s WHERE s.kind = 'github' ORDER BY s.url",
            )
            .map_err(st)?;
        let rows: Vec<(String, Option<String>, i64)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(st)?.collect::<std::result::Result<_, _>>().map_err(st)?;
        for (sid, url, n) in rows {
            let Some(url) = url else { continue };
            if n == 0 || consent::repo_key(&url).is_some_and(|k| keys.contains(&k)) {
                continue;
            }
            let installed: i64 = conn
                .query_row(
                    "SELECT count(*) FROM installation i JOIN install_plan p ON p.id = i.plan_id JOIN component_version v ON v.id = p.version_id
                     JOIN component c ON c.id = v.component_id WHERE c.source_repository_id = ?1 AND i.state IN ('installed','disabled')",
                    [&sid],
                    |r| r.get(0),
                )
                .map_err(st)?;
            if installed > 0 {
                continue;
            }
            items.push(json!({"group": "D", "id": format!("D:{sid}"), "what": url, "action": format!("{n} componenti archiviati: restano nell'archivio, non si propongono più."), "per_item": false}));
        }
    }
    // C, E, F hanno bisogno di Claude Code (elenco dei plugin) o della sua cartella.
    let listed = listed_by_claude(ops);
    let cfg_dir = crate::bridge::claude_config_dir(ops);
    let store = ops.store();
    let mut note: Vec<String> = vec![];
    // C. Installazioni fantasma: Plutonio le crede installate, Claude Code non le elenca più.
    match &listed {
        Some(names) => {
            for (iid, plugin, state) in &live {
                if !names.contains(plugin) {
                    items.push(json!({"group": "C", "id": format!("C:{iid}"), "what": plugin, "before": state, "action": "Segnata come tolta: era stata tolta fuori da Plutonio.", "per_item": false}));
                }
            }
        }
        None => note.push("Claude Code non ha dato l'elenco dei plugin: le installazioni fantasma non si controllano.".into()),
    }
    let ghost: BTreeSet<String> = items.iter().filter(|i| i["group"] == "C").filter_map(|i| i["what"].as_str().map(str::to_string)).collect();
    let alive: BTreeSet<String> = live.iter().map(|l| l.1.clone()).filter(|p| !ghost.contains(p)).collect();
    // E. Cartelle dell'elenco locale senza un'installazione viva di Plutonio. Mai i plugin che Plutonio genera
    // da sé (orchestratore, hook, moduli: si installano senza un piano dell'installatore) né quelli che Claude
    // Code elenca ancora (incidente del 2026-12-13: la Pulizia aveva tolto `plutonio-hooks` e i moduli).
    let listed_name = |n: &str| listed.as_ref().is_some_and(|l| l.contains(n));
    for name in subdirs(&mk.join("plugins")) {
        if !alive.contains(&name) && !generated_by_plutonio(&name) && !listed_name(&name) {
            items.push(json!({"group": "E", "id": format!("E:{name}"), "what": name, "path": mk.join("plugins").join(&name).display().to_string(),
                "action": "Cartella spostata in quarantena; l'elenco «plutonio-local» si rifà senza questa voce.",
                "consequence": "Claude Code non vedrà più questo plugin nell'elenco «plutonio-local»; non era installato.", "per_item": true}));
        }
    }
    // F. Copie nella cache di Claude Code di plugin di `plutonio-local` non più installati.
    match cfg_dir {
        Some(cfg) => {
            let cache = cfg.join("plugins").join("cache").join(LOCAL);
            for name in subdirs(&cache) {
                if !alive.contains(&name) && !listed_name(&name) && !generated_by_plutonio(&name) {
                    items.push(json!({"group": "F", "id": format!("F:{name}"), "what": name, "path": cache.join(&name).display().to_string(),
                        "action": "Copia nella cache di Claude Code spostata in quarantena.",
                        "consequence": "Claude Code non ha più la copia vecchia di questo plugin; non era installato.", "per_item": true}));
                }
            }
        }
        None => note.push("Claude Code non trovato: la sua cache non si controlla.".into()),
    }
    let count = |g: &str| items.iter().filter(|i| i["group"] == g).count();
    let summary = json!({"A": count("A"), "B": count("B"), "C": count("C"), "D": count("D"), "E": count("E"), "F": count("F")});
    if record {
        log(store, "cleanup.previewed", "preview", Outcome::Ok, json!({"summary": summary}))?;
    }
    Ok(json!({"items": items, "total": items.len(), "summary": summary, "notes": note}))
}

/// Sposta una cartella (rinomina; se il disco è diverso: copia e poi toglie l'originale).
fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p)?;
    }
    if to.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "la destinazione esiste già"));
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to)?;
    std::fs::remove_dir_all(from)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = e.file_type()?;
        let dst = to.join(e.file_name());
        if t.is_dir() {
            copy_dir(&e.path(), &dst)?;
        } else if t.is_file() {
            std::fs::copy(e.path(), &dst)?;
        }
    }
    Ok(())
}

fn cleanup_dir(store: &Store) -> PathBuf {
    store.data_dir().join("cleanup")
}

/// Applica la Pulizia: `data` = sì per i gruppi A–D; `files` = le voci E–F confermate una per una.
pub fn apply(ops: &mut dyn Ops, confirmed: bool, data: bool, files: &[String]) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "La Pulizia cambia dati e cartelle: serve il tuo sì."));
    }
    let pv = preview(ops, false)?;
    let items: Vec<Value> = pv["items"].as_array().cloned().unwrap_or_default();
    let chosen_files: Vec<&Value> = items.iter().filter(|i| i["per_item"] == true && files.iter().any(|f| Some(f.as_str()) == i["id"].as_str())).collect();
    let chosen_data: Vec<&Value> = if data { items.iter().filter(|i| i["per_item"] == false).collect() } else { vec![] };
    if chosen_files.is_empty() && chosen_data.is_empty() {
        return Ok(json!({"applied": false, "reason": "Niente da pulire tra le voci scelte.", "preview": pv}));
    }
    // Prima di tutto: copia verificata del database.
    let snap = plutonio_core::backup::create_labeled(ops.store_mut(), "pre-cleanup")?;
    let store = ops.store();
    let now = now_utc(store.conn())?;
    let stamp: String = now.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let quarantine = store.data_dir().join(format!("quarantena-{}", &now[..10])).join(&stamp);
    let mut done: Vec<Value> = vec![];
    let masker = store.masker().clone();
    for it in &chosen_data {
        let id = it["id"].as_str().unwrap_or_default();
        let (group, key) = id.split_once(':').unwrap_or(("", ""));
        match group {
            "A" => {
                let base: Value = serde_json::from_str(&align::base_json()).unwrap_or(Value::Null);
                let r = align::retire_removed(store, &base)?;
                done.push(json!({"group": "A", "id": id, "retired": r}));
            }
            "B" => {
                let before: Option<(String, String, String)> = store
                    .conn()
                    .query_row("SELECT consent_id, expected_id, approval_id FROM standing_grant WHERE version_id = ?1", [key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .ok();
                store.conn().execute("DELETE FROM standing_grant WHERE version_id = ?1", [key]).map_err(st)?;
                audit_log::append(store.conn(), &masker, NewEvent {
                    actor: Actor::User, action: "consent.grant_retired", subject_type: Some("component_version"), subject_id: Some(key), outcome: Outcome::Ok,
                    details: json!({"rule": "D-54", "by": "cleanup"}),
                })?;
                done.push(json!({"group": "B", "id": id, "before": before.map(|(c, e, a)| json!({"consent_id": c, "expected_id": e, "approval_id": a}))}));
            }
            "C" => {
                let before: Option<String> = store.conn().query_row("SELECT state FROM installation WHERE id = ?1", [key], |r| r.get(0)).ok();
                store.conn().execute("UPDATE installation SET state = 'removing' WHERE id = ?1 AND state IN ('installed','disabled')", [key]).map_err(st)?;
                store
                    .conn()
                    .execute(
                        "UPDATE installation SET state = 'removed', finished_at = ?2, remaining_json = ?3 WHERE id = ?1 AND state = 'removing'",
                        params![key, now, json!({"reason": "tolto fuori da Plutonio", "by": "cleanup"}).to_string()],
                    )
                    .map_err(st)?;
                done.push(json!({"group": "C", "id": id, "plugin": it["what"], "before": before}));
            }
            "D" => {
                let mut q = store.conn().prepare("SELECT id FROM component WHERE source_repository_id = ?1 AND archived_at IS NULL").map_err(st)?;
                let comps: Vec<String> = q.query_map([key], |r| r.get(0)).map_err(st)?.collect::<std::result::Result<_, _>>().map_err(st)?;
                store.conn().execute("UPDATE component SET archived_at = ?2 WHERE source_repository_id = ?1 AND archived_at IS NULL", params![key, now]).map_err(st)?;
                done.push(json!({"group": "D", "id": id, "source": it["what"], "archived_components": comps}));
            }
            _ => {}
        }
    }
    let mut rebuild = false;
    for it in &chosen_files {
        let id = it["id"].as_str().unwrap_or_default();
        let from = PathBuf::from(it["path"].as_str().unwrap_or_default());
        let group = &id[..1];
        let to = quarantine.join(group).join(it["what"].as_str().unwrap_or("voce"));
        match move_dir(&from, &to) {
            Ok(()) => {
                rebuild |= group == "E";
                done.push(json!({"group": group, "id": id, "from": from.display().to_string(), "to": to.display().to_string()}));
            }
            Err(e) => done.push(json!({"group": group, "id": id, "from": from.display().to_string(), "error": e.to_string()})),
        }
    }
    if rebuild {
        plutonio_installer::write_marketplace_index(&plutonio_installer::marketplace_dir(store)).map_err(AppError::io)?;
    }
    let report = json!({"id": stamp, "created_at": now, "snapshot": snap.id, "quarantine": quarantine.display().to_string(), "done": done});
    std::fs::create_dir_all(cleanup_dir(store)).map_err(AppError::io)?;
    std::fs::write(cleanup_dir(store).join(format!("{stamp}.json")), serde_json::to_vec_pretty(&report).unwrap_or_default()).map_err(AppError::io)?;
    log(store, "cleanup.applied", &stamp, Outcome::Ok, json!({"snapshot": snap.id, "data": data, "files": files, "items": done.len()}))?;
    Ok(json!({"applied": true, "report": report}))
}

/// «Rimetti com'era»: ripristina la copia fatta dalla Pulizia e riporta le cartelle dalla quarantena.
pub fn restore(ops: &mut dyn Ops, report_id: &str, confirmed: bool) -> Result<Value> {
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "«Rimetti com'era» cambia dati e cartelle: serve il tuo sì."));
    }
    if report_id.is_empty() || !report_id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Rapporto della Pulizia non valido."));
    }
    let path = cleanup_dir(ops.store()).join(format!("{report_id}.json"));
    let report: Value = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(|| AppError::new(ErrorCode::NotFound, "Rapporto della Pulizia non trovato."))?;
    let snap = report["snapshot"].as_str().unwrap_or_default().to_string();
    plutonio_core::backup::restore_cleanup(ops.store_mut(), &snap)?;
    let store = ops.store();
    let mut back = vec![];
    let mut rebuild = false;
    for d in report["done"].as_array().into_iter().flatten() {
        let (Some(from), Some(to)) = (d["from"].as_str(), d["to"].as_str()) else { continue };
        let (from, to) = (PathBuf::from(from), PathBuf::from(to));
        let ok = to.exists() && !from.exists() && move_dir(&to, &from).is_ok();
        rebuild |= ok && d["group"] == "E";
        back.push(json!({"path": from.display().to_string(), "restored": ok}));
    }
    if rebuild {
        plutonio_installer::write_marketplace_index(&plutonio_installer::marketplace_dir(store)).map_err(AppError::io)?;
    }
    log(store, "cleanup.restored", report_id, Outcome::Ok, json!({"snapshot": snap, "folders": back}))?;
    Ok(json!({"restored": true, "snapshot": snap, "folders": back}))
}

/// Rapporti della Pulizia fatti finora (dal più recente).
pub fn reports(store: &Store) -> Vec<Value> {
    let mut out: Vec<Value> = std::fs::read_dir(cleanup_dir(store))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read(e.path()).ok())
        .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|r| json!({"id": r["id"], "created_at": r["created_at"], "items": r["done"].as_array().map(|d| d.len()).unwrap_or(0)}))
        .collect();
    out.sort_by(|a, b| b["created_at"].as_str().cmp(&a["created_at"].as_str()));
    out
}
