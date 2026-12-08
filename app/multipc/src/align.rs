//! Componenti previsti e piano di allineamento (blueprint §3.5, §5.2, §5.3). Solo letture e
//! calcoli: il piano dice che cosa fare, non installa nulla. Lo stato «pronto» non si salva mai:
//! si calcola qui dalle installazioni vere e dal controllo di salute (T-35).
use crate::ecosystem;
use plutonio_core::audit_log::now_utc;
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

pub const BASE_JSON: &str = include_str!("../../core/seed/ecosystem-base.json");

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

/// `https://github.com/Owner/Repo(.git)(/)` oppure `owner/repo` → `owner/repo` in minuscolo.
pub fn repo_key(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/');
    let u = u.strip_prefix("https://github.com/").or_else(|| u.strip_prefix("http://github.com/")).unwrap_or(u);
    let u = u.strip_suffix(".git").unwrap_or(u);
    let mut parts = u.split('/');
    let (o, r) = (parts.next()?, parts.next()?);
    if o.is_empty() || r.is_empty() || o.contains(':') {
        return None;
    }
    Some(format!("{}/{}", o.to_ascii_lowercase(), r.to_ascii_lowercase()))
}

/// Carica (o aggiorna) le schede della base tra i componenti previsti. Non tocca le esclusioni.
pub fn seed_base(store: &Store) -> Result<usize> {
    let base: Value = serde_json::from_str(BASE_JSON).map_err(|e| AppError::new(ErrorCode::Internal, format!("Base dell'ecosistema illeggibile: {e}")))?;
    let now = now_utc(store.conn())?;
    let mut n = 0;
    for e in base["entries"].as_array().into_iter().flatten() {
        let id = e["id"].as_str().unwrap_or_default();
        store
            .conn()
            .execute(
                "INSERT INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'base', ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET entry_json = excluded.entry_json, updated_at = excluded.updated_at WHERE expected_component.origin = 'base' AND expected_component.entry_json <> excluded.entry_json",
                params![id, e.to_string(), now],
            )
            .map_err(st)?;
        n += 1;
    }
    Ok(n)
}

/// Toglie (o rimette) una voce dai componenti previsti. Se il PC è in un ecosistema, la scelta
/// diventa un cambio firmato che gli altri PC leggeranno.
pub fn set_excluded(store: &Store, id: &str, excluded: bool) -> Result<Value> {
    let n = store.conn().execute("UPDATE expected_component SET excluded = ?1, updated_at = ?2 WHERE id = ?3", params![excluded as i64, now_utc(store.conn())?, id]).map_err(st)?;
    if n == 0 {
        return Err(AppError::new(ErrorCode::NotFound, "Voce non trovata tra i componenti previsti."));
    }
    if ecosystem::current(store)?.is_some() {
        ecosystem::record_change(store, if excluded { "component.excluded" } else { "component.included" }, json!({"id": id}))?;
    }
    Ok(json!({"id": id, "excluded": excluded}))
}

/// Approvazione portata da un altro PC: la fonte, il percorso e l'impronta del contenuto approvato.
#[derive(Debug, Clone)]
struct EcoApproval {
    repo: Option<String>,
    path: String,
    content_hash: String,
    copy: bool,
    name: String,
}

/// Applica i cambi dell'ecosistema (in ordine) ai componenti previsti; restituisce le approvazioni.
fn fold_changes(store: &Store) -> Result<Vec<EcoApproval>> {
    let now = now_utc(store.conn())?;
    let mut approvals: BTreeMap<(Option<String>, String), EcoApproval> = BTreeMap::new();
    for c in ecosystem::applied_changes(store)? {
        let p = &c["payload"];
        match c["kind"].as_str().unwrap_or_default() {
            k @ ("component.excluded" | "component.included") => {
                if let Some(id) = p["id"].as_str() {
                    store.conn().execute("UPDATE expected_component SET excluded = ?1, updated_at = ?2 WHERE id = ?3", params![(k == "component.excluded") as i64, now, id]).map_err(st)?;
                }
            }
            "component.wanted" => {
                // Voce nuova voluta da un altro PC: con la stessa forma delle schede della base.
                let entry = &p["entry"];
                if let Some(id) = entry["id"].as_str().filter(|s| !s.is_empty() && s.len() <= 120) {
                    let mut e = entry.clone();
                    if e["readiness"] == "pronto" || e["readiness"] == "da_configurare" {
                        e["readiness"] = json!("da_verificare"); // la base e l'ecosistema non dicono mai «pronto»
                    }
                    store
                        .conn()
                        .execute("INSERT OR IGNORE INTO expected_component (id, origin, entry_json, updated_at) VALUES (?1, 'ecosystem', ?2, ?3)", params![id, e.to_string(), now])
                        .map_err(st)?;
                }
            }
            "component.approved" => {
                let (Some(path), Some(hash)) = (p["path_in_source"].as_str(), p["content_hash"].as_str()) else { continue };
                if !hash.starts_with("sha256:") {
                    continue;
                }
                let repo = p["source_url"].as_str().and_then(repo_key);
                let a = EcoApproval { repo: repo.clone(), path: path.to_string(), content_hash: hash.to_string(), copy: p["copy"] == true, name: p["name"].as_str().unwrap_or(path).to_string() };
                approvals.insert((repo, path.to_string()), a); // vince l'ultimo per orario (§3.2)
            }
            _ => {}
        }
    }
    Ok(approvals.into_values().collect())
}

#[derive(Debug, Default, Clone)]
struct Local {
    path: String,
    hash: String,
    state: String,
    executable: bool,
    installed: Option<(String, Option<String>)>, // stato dell'installazione e salute
}

fn locals_for_repo(store: &Store, repo: &str) -> Result<Vec<Local>> {
    let mut stmt = store
        .conn()
        .prepare(
            "SELECT c.id, c.name, COALESCE(c.path_in_source, ''), s.url,
                    v.content_hash, v.state, v.has_executable_surface
             FROM component c JOIN source_repository s ON s.id = c.source_repository_id
             JOIN component_version v ON v.component_id = c.id
             WHERE s.kind = 'github' AND c.archived_at IS NULL
               AND v.created_at = (SELECT MAX(created_at) FROM component_version w WHERE w.component_id = c.id)
             ORDER BY c.name",
        )
        .map_err(st)?;
    let rows: Vec<(String, String, String, String, String, String, bool)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
        .map_err(st)?
        .collect::<std::result::Result<_, _>>()
        .map_err(st)?;
    let mut out = vec![];
    for (id, name, path, url, hash, state, exe) in rows {
        if repo_key(&url).as_deref() != Some(repo) {
            continue;
        }
        let installed = latest_installation(store, &id)?;
        let _ = name;
        out.push(Local { path, hash, state, executable: exe, installed });
    }
    Ok(out)
}

/// Ultima installazione in Claude Code (Fase 5) di una qualsiasi versione del componente.
fn latest_installation(store: &Store, component_id: &str) -> Result<Option<(String, Option<String>)>> {
    store
        .conn()
        .query_row(
            "SELECT i.state, i.health_status FROM installation i JOIN install_plan p ON p.id = i.plan_id
             JOIN component_version v ON v.id = p.version_id
             WHERE v.component_id = ?1 ORDER BY i.started_at DESC, i.rowid DESC LIMIT 1",
            [component_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(st)
}

fn is_ready(l: &Local) -> bool {
    matches!(&l.installed, Some((s, Some(h))) if s == "installed" && h == "ok")
}

fn installed_not_healthy(l: &Local) -> bool {
    matches!(&l.installed, Some((s, h)) if (s == "installed" || s == "disabled") && h.as_deref() != Some("ok"))
}

fn approved(l: &Local) -> bool {
    l.state == "approved" || l.state == "restricted"
}

/// Il piano di allineamento: per ogni componente previsto, lo stato calcolato su questo PC,
/// il motivo in parole semplici e l'azione proposta. Nessuna scrittura fuori dai previsti.
pub fn plan(store: &Store) -> Result<Value> {
    let approvals = fold_changes(store)?;
    let mut stmt = store.conn().prepare("SELECT id, origin, entry_json, excluded FROM expected_component ORDER BY origin, id").map_err(st)?;
    let rows: Vec<(String, String, String, bool)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(st)?.collect::<std::result::Result<_, _>>().map_err(st)?;
    drop(stmt);

    let mut items = vec![];
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    let mut actions: BTreeMap<String, i64> = BTreeMap::new();
    for (id, origin, entry_json, excluded) in rows {
        let entry: Value = serde_json::from_str(&entry_json).unwrap_or(Value::Null);
        let mode = entry["install_mode"].as_str().unwrap_or("unknown").to_string();
        let repo = entry["source"]["url"].as_str().and_then(repo_key);
        let locals = match &repo {
            Some(r) => locals_for_repo(store, r)?,
            None => vec![],
        };
        let mut item = Map::new();
        item.insert("id".into(), json!(id));
        item.insert("name".into(), entry["name"].clone());
        item.insert("origin".into(), json!(origin));
        item.insert("install_mode".into(), json!(mode));
        if let Some(w) = entry.get("warning") {
            item.insert("warning".into(), w.clone());
        }

        // Approvazioni arrivate dall'ecosistema per questa fonte: impronte da confrontare.
        let eco_for_repo: Vec<&EcoApproval> = approvals.iter().filter(|a| a.repo.is_some() && a.repo == repo).collect();
        let mut mismatches = vec![];
        let mut to_fetch = vec![];
        for a in &eco_for_repo {
            match locals.iter().find(|l| l.path == a.path) {
                Some(l) if l.hash != a.content_hash => mismatches.push(json!({"name": a.name, "path": a.path})),
                Some(_) => {}
                None => to_fetch.push(json!({"name": a.name, "path": a.path, "content_hash": a.content_hash})),
            }
        }

        let ready = locals.iter().filter(|l| is_ready(l)).count();
        let unhealthy = locals.iter().filter(|l| installed_not_healthy(l)).count();
        let ok_approved = locals.iter().filter(|l| approved(l) && !l.executable).count();
        let blocked_exec = locals.iter().filter(|l| approved(l) && l.executable).count();

        let (readiness, reason, action): (&str, String, &str) = if excluded {
            ("escluso", "Tolto da Valerio dai componenti previsti.".into(), "none")
        } else if mode == "reference_only" || entry["readiness"] == "solo_riferimento" {
            ("solo_riferimento", entry["readiness_reason"].as_str().unwrap_or("Solo riferimento: Plutonio non lo installa.").into(), "none")
        } else if !mismatches.is_empty() {
            ("da_verificare", format!("L'impronta su questo PC è diversa da quella approvata nell'ecosistema per {} parte/i: non si installa finché non si verifica di nuovo.", mismatches.len()), "verify")
        } else if mode == "claude_mcp" || mode == "external_program" {
            // Connettori e programmi (tappe 9.6 e 9.7): finché non c'è il controllo vero, mai «pronto».
            ("da_installare", if mode == "claude_mcp" { "Connettore: si aggiunge a Claude Code con il tuo sì; l'accesso all'account lo fai tu in Claude." } else { "Programma esterno: si installa dal canale ufficiale con il tuo sì." }.into(), if mode == "claude_mcp" { "add_connector" } else { "install_program" })
        } else if locals.is_empty() {
            if repo.is_none() {
                ("da_verificare", "Fonte non indicata su GitHub: da controllare a mano.".into(), "manual")
            } else {
                ("da_importare", format!("Da prendere da GitHub ({}) in sola lettura{}.", repo.as_deref().unwrap_or("?"), entry["source"]["commit"].as_str().filter(|c| *c != "unknown").map(|c| format!(" al commit {c}")).unwrap_or_default()), "import")
            }
        } else if ready > 0 {
            ("pronto", format!("{ready} parte/i installate in Claude Code con controllo di salute superato su questo PC."), "none")
        } else if unhealthy > 0 {
            ("da_configurare", "Installato, ma il controllo di salute non è superato o non è stato fatto: si controlla di nuovo prima di dirlo pronto.".into(), "health_check")
        } else if ok_approved > 0 {
            ("da_installare", format!("{ok_approved} parte/i approvate, non ancora installate in Claude Code."), "install")
        } else if blocked_exec > 0 {
            ("da_verificare", "Approvato, ma contiene codice eseguibile: l'installatore della Fase 5 non lo installa.".into(), "none")
        } else {
            ("da_verificare", format!("Importato ({} parte/i), verifica o approvazione non ancora fatte.", locals.len()), "verify")
        };

        item.insert("readiness".into(), json!(readiness));
        item.insert("reason".into(), json!(reason));
        item.insert("action".into(), json!(action));
        item.insert("local".into(), json!({"components": locals.len(), "approved": ok_approved, "ready": ready}));
        if !mismatches.is_empty() {
            item.insert("fingerprint_mismatch".into(), json!(mismatches));
        }
        if !to_fetch.is_empty() && readiness != "escluso" {
            item.insert("from_ecosystem".into(), json!(to_fetch));
        }
        *counts.entry(readiness.into()).or_default() += 1;
        *actions.entry(action.into()).or_default() += 1;
        items.push(Value::Object(item));
    }

    // Componenti approvati altrove che non vengono da GitHub (Builder, raccolte da cartella): da copiare.
    for a in approvals.iter().filter(|a| a.copy) {
        let present: bool = store.conn().query_row("SELECT EXISTS(SELECT 1 FROM component_version WHERE content_hash = ?1)", [&a.content_hash], |r| r.get(0)).map_err(st)?;
        let (readiness, action, reason) = if present { ("da_verificare", "verify", "Copia già presente su questo PC: resta da verificare e approvare qui.") } else { ("da_importare", "copy", "Da copiare dalla cartella dell'ecosistema, controllando l'impronta.") };
        items.push(json!({"id": format!("copy:{}", &a.content_hash[7..19]), "name": a.name, "origin": "ecosystem", "install_mode": "claude_plugin", "readiness": readiness, "reason": reason, "action": action, "content_hash": a.content_hash}));
        *counts.entry(readiness.into()).or_default() += 1;
        *actions.entry(action.into()).or_default() += 1;
    }

    Ok(json!({"items": items, "summary": counts, "actions": actions, "total": items.len()}))
}

/// Frase semplice per il riepilogo (§3.5 punto 3).
pub fn summary_text(plan: &Value) -> String {
    let a = &plan["actions"];
    let n = |k: &str| a[k].as_i64().unwrap_or(0);
    let r = &plan["summary"];
    format!(
        "{} da prendere da GitHub, {} da copiare, {} da verificare, {} da installare, {} connettori, {} programmi, {} già a posto, {} da controllare a mano.",
        n("import"),
        n("copy"),
        n("verify"),
        n("install"),
        n("add_connector"),
        n("install_program"),
        r["pronto"].as_i64().unwrap_or(0),
        n("manual") + n("health_check")
    )
}
