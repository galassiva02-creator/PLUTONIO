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

/// Base in uso (1.7.0, D-67): quella aggiornata e firmata nei dati di Plutonio, se c'è; altrimenti quella interna.
static ACTIVE_BASE: std::sync::RwLock<Option<std::sync::Arc<str>>> = std::sync::RwLock::new(None);

/// Il testo della base in uso.
pub fn base_json() -> std::sync::Arc<str> {
    ACTIVE_BASE.read().ok().and_then(|g| g.clone()).unwrap_or_else(|| std::sync::Arc::from(BASE_JSON))
}

/// Mette in uso una base aggiornata (già controllata e firmata) o, con `None`, torna a quella interna.
pub fn set_active_base(text: Option<String>) {
    if let Ok(mut g) = ACTIVE_BASE.write() {
        *g = text.map(std::sync::Arc::from);
    }
}

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

pub use plutonio_core::consent::repo_key;

/// Carica (o aggiorna) le schede della base tra i componenti previsti. Non tocca le esclusioni.
pub fn seed_base(store: &Store) -> Result<usize> {
    let base: Value = serde_json::from_str(&base_json()).map_err(|e| AppError::new(ErrorCode::Internal, format!("Base dell'ecosistema illeggibile: {e}")))?;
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
    retire_removed(store, &base)?;
    Ok(n)
}

/// Ritiro delle voci tolte dal file della base (blueprint 1.1.0 §3, difetto 5): una riga di origine
/// `base` che non è più nel file si toglie dai componenti previsti, dopo aver salvato la scheda intera nel
/// registro (`expected.retired`); le approvazioni per consenso legate a quella voce si ritirano.
/// Le scelte della persona sulle voci rimaste (`excluded`) non cambiano. Restituisce le voci ritirate.
pub fn retire_removed(store: &Store, base: &Value) -> Result<Vec<Value>> {
    let ids: std::collections::BTreeSet<&str> = base["entries"].as_array().into_iter().flatten().filter_map(|e| e["id"].as_str()).collect();
    let rows: Vec<(String, String, i64)> = {
        let mut q = store.conn().prepare("SELECT id, entry_json, excluded FROM expected_component WHERE origin = 'base' ORDER BY id").map_err(st)?;
        let r = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(st)?.collect::<std::result::Result<Vec<_>, _>>().map_err(st)?;
        r
    };
    // Le voci che Plutonio aggiunge da sé (ponte, connettore del Second Brain) non stanno nel file.
    let own = [plutonio_core::consent::BRIDGE_ID, plutonio_core::consent::BRAIN_ID];
    let mut retired = vec![];
    for (id, entry, excluded) in rows.into_iter().filter(|(id, _, _)| !ids.contains(id.as_str()) && !own.contains(&id.as_str())) {
        let masker = store.masker().clone();
        let grants = plutonio_core::consent::retire_grants(store.conn(), &masker, &id)?;
        for t in ["connector_url", "program_installation"] {
            store.conn().execute(&format!("DELETE FROM {t} WHERE expected_id = ?1"), [&id]).map_err(st)?;
        }
        store.conn().execute("UPDATE connector_installation SET expected_id = NULL WHERE expected_id = ?1", [&id]).map_err(st)?;
        store.conn().execute("DELETE FROM expected_component WHERE id = ?1", [&id]).map_err(st)?;
        let entry: Value = serde_json::from_str(&entry).unwrap_or(Value::Null);
        plutonio_core::audit_log::append(store.conn(), &masker, plutonio_core::audit_log::NewEvent {
            actor: plutonio_core::audit_log::Actor::Plutonio,
            action: "expected.retired",
            subject_type: Some("expected_component"),
            subject_id: Some(&id),
            outcome: plutonio_core::audit_log::Outcome::Ok,
            details: json!({"rule": "D-54", "reason": "tolta dal file della base", "grants_retired": grants, "was_excluded": excluded == 1, "entry": entry}),
        })?;
        retired.push(json!({"id": id, "grants_retired": grants, "entry": entry}));
    }
    Ok(retired)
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
    name: String,
    blocked: bool, // l'ultima verifica l'ha bloccato
    kind: String,  // tipo del componente (skill, agent, command, plugin, documentation, …)
}

fn locals_for_repo(store: &Store, repo: &str) -> Result<Vec<Local>> {
    let mut stmt = store
        .conn()
        .prepare(
            "SELECT c.id, c.name, COALESCE(c.path_in_source, ''), s.url,
                    v.content_hash, v.state, v.has_executable_surface, v.id, c.component_type
             FROM component c JOIN source_repository s ON s.id = c.source_repository_id
             JOIN component_version v ON v.component_id = c.id
             WHERE s.kind = 'github' AND c.archived_at IS NULL
               AND v.created_at = (SELECT MAX(created_at) FROM component_version w WHERE w.component_id = c.id)
             ORDER BY c.name",
        )
        .map_err(st)?;
    type Row = (String, String, String, String, String, String, bool, String, String);
    let rows: Vec<Row> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))
        .map_err(st)?
        .collect::<std::result::Result<_, _>>()
        .map_err(st)?;
    let mut out = vec![];
    for (id, name, path, url, hash, state, exe, vid, kind) in rows {
        if repo_key(&url).as_deref() != Some(repo) {
            continue;
        }
        let installed = latest_installation(store, &id)?;
        let blocked: bool = store
            .conn()
            .query_row(
                "SELECT COALESCE((SELECT outcome = 'blocked' FROM audit_result WHERE version_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1), 0)",
                [&vid],
                |r| r.get(0),
            )
            .map_err(st)?;
        // D-40: con il consenso permanente anche i componenti previsti con programmi si installano.
        let exe = exe && !plutonio_core::consent::granted(store.conn(), &vid)?;
        out.push(Local { path, hash, state, executable: exe, installed, name, blocked, kind });
    }
    Ok(out)
}

/// Nome del plugin come lo installa Plutonio (minuscole e trattini; i nomi riservati prendono `plutonio-`).
fn plugin_names(name: &str) -> Vec<String> {
    let mut k = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            k.push(c.to_ascii_lowercase());
        } else if !k.ends_with('-') && !k.is_empty() {
            k.push('-');
        }
    }
    let k = k.trim_end_matches('-').to_string();
    vec![format!("plutonio-{k}"), k]
}

/// L'elenco (marketplace) da cui Claude Code ha già un plugin con lo stesso nome di una parte prevista,
/// installato fuori da Plutonio (ultimo controllo di «Altro in Claude Code»).
fn present_elsewhere(store: &Store, locals: &[Local]) -> Result<Option<String>> {
    for l in locals {
        for n in plugin_names(&l.name) {
            let m: Option<String> = store
                .conn()
                .query_row(
                    "SELECT json_extract(detail_json, '$.marketplace') FROM existing_component
                     WHERE kind = 'plugin' AND present = 1 AND state IN ('present','restored') AND json_extract(detail_json, '$.plugin') = ?1 LIMIT 1",
                    [&n],
                    |r| r.get(0),
                )
                .optional()
                .map_err(st)?;
            if m.is_some() {
                return Ok(m);
            }
            // Lo stesso nome già installato da Plutonio da un'altra fonte (Hallmark: `nutlope/hallmark` e il plugin
            // con lo stesso nome dentro un'altra raccolta): Claude Code ne tiene uno solo.
            let mine: Option<String> = store
                .conn()
                .query_row(
                    "SELECT 'plutonio-local' FROM installation i JOIN install_plan p ON p.id = i.plan_id
                     WHERE p.plugin_name = ?1 AND i.state = 'installed' AND i.health_status = 'ok'
                       AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed'))
                     LIMIT 1",
                    [&n],
                    |r| r.get(0),
                )
                .optional()
                .map_err(st)?;
            if mine.is_some() {
                return Ok(mine);
            }
        }
    }
    Ok(None)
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
    plan_at(store, plutonio_core::consent::PLUTONIO_VERSION)
}

/// Come [`plan`], come se l'app fosse alla versione `app_version` (prove di `rollout`, T-63).
pub fn plan_at(store: &Store, app_version: &str) -> Result<Value> {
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
        let audit_blocked: Vec<&str> = locals.iter().filter(|l| l.blocked && !approved(l)).map(|l| l.name.as_str()).collect();
        // Un plugin con lo stesso nome già in Claude Code da un altro elenco (installato a mano): non si fa un doppione.
        let elsewhere = if ready == 0 && matches!(mode.as_str(), "claude_plugin" | "skill_folder") { present_elsewhere(store, &locals)? } else { None };

        let mut gate: Option<&str> = None;
        let (readiness, reason, action): (&str, String, &str) = if excluded {
            ("escluso", "Tolto da Valerio dai componenti previsti.".into(), "none")
        } else if mode == "reference_only" || entry["readiness"] == "solo_riferimento" {
            ("solo_riferimento", entry["readiness_reason"].as_str().unwrap_or("Solo riferimento: Plutonio non lo installa.").into(), "none")
        } else if let Some((code, why)) = plutonio_core::consent::entry_gate(&entry, app_version).filter(|_| {
            // Le voci già installate o configurate non si toccano (blueprint 1.2.0 §4): niente blocco per loro.
            ready == 0 && unhealthy == 0 && elsewhere.is_none()
        }).filter(|_| !(mode == "claude_mcp" && connector_state(store, &id).ok().flatten().is_some()) && !(mode == "external_program" && program_state(store, &id).ok().flatten().is_some())) {
            gate = Some(code);
            let r = if code == "level" {
                "solo_riferimento"
            } else if code == "rollout" { entry["readiness"].as_str().filter(|r| matches!(*r, "da_importare" | "da_verificare" | "da_installare")).unwrap_or("da_importare") } else { "da_verificare" };
            // 1.6.1 (D-63): i testi dei moduli si prendono nel catalogo in sola lettura, così il kit del modulo li trova;
            // l'installazione resta bloccata (`auto_approve` rifiuta le voci dei moduli).
            if code == "module" && locals.is_empty() && repo.is_some() && matches!(mode.as_str(), "claude_plugin" | "skill_folder") {
                ("da_importare", why, "import")
            } else {
                (r, why, "none")
            }
        } else if !mismatches.is_empty() {
            ("da_verificare", format!("L'impronta su questo PC è diversa da quella approvata nell'ecosistema per {} parte/i: non si installa finché non si verifica di nuovo.", mismatches.len()), "verify")
        } else if mode == "claude_mcp" && connector_state(store, &id)?.is_some() {
            let (r, why) = connector_state(store, &id)?.unwrap_or_default();
            (r, why, if r == "pronto" { "none" } else { "configure_connector" })
        } else if mode == "claude_mcp" && entry["connector"]["url"] == "user_supplied" && !has_url(store, &id)? {
            ("da_configurare", format!("Serve l'indirizzo del tuo servizio ({}): poi il connettore si aggiunge in automatico.", entry["connector"]["url_hint"].as_str().unwrap_or("https://…")), "connector_url")
        } else if mode == "plutonio_brain_connector" {
            // Il connettore locale `plutonio-brain` (D-38): Claude Code non lo controlla fuori da una cartella fidata,
            // quindi «pronto» vuol dire registrato; il collegamento vero si vede in Claude con /mcp.
            let state: Option<String> = store
                .conn()
                .query_row("SELECT state FROM connector_installation WHERE expected_id = ?1 AND state IN ('added','present','conflict')", [&id], |r| r.get(0))
                .optional()
                .map_err(st)?;
            match state.as_deref() {
                Some("conflict") => ("da_verificare", "In Claude Code c'è già un connettore «plutonio-brain» che avvia un altro programma: Plutonio non lo sovrascrive.".into(), "none"),
                Some(_) => ("pronto", "Registrato in Claude Code: in Claude lo trovi con /mcp come «plutonio-brain».".into(), "none"),
                None => ("da_configurare", "Plutonio lo registra in Claude Code con «Prepara tutto».".into(), "brain_connector"),
            }
        } else if mode == "plutonio_bridge" {
            // Il plugin `plutonio` (D-38): pronto se installato con controllo superato; lo rigenera «Prepara tutto».
            let ok: bool = store
                .conn()
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM installation i JOIN install_plan p ON p.id = i.plan_id WHERE p.plugin_name = 'plutonio' AND i.state = 'installed' AND i.health_status = 'ok'
                       AND NOT EXISTS (SELECT 1 FROM installation j WHERE j.previous_installation_id = i.id AND j.state IN ('installed','disabled','removed')))",
                    [],
                    |r| r.get(0),
                )
                .map_err(st)?;
            if ok {
                ("pronto", "Installato in Claude Code: l'elenco dei componenti pronti si aggiorna con «Prepara tutto».".into(), "none")
            } else {
                ("da_installare", "Plutonio lo genera e lo installa in Claude Code con «Prepara tutto».".into(), "bridge")
            }
        } else if mode == "external_program" && entry["program"]["channel"] == "none" {
            ("da_verificare", entry["program"]["why_none"].as_str().unwrap_or("Nessun canale ufficiale: Plutonio non lo installa.").to_string(), "none")
        } else if mode == "external_program" && program_state(store, &id)?.is_some() {
            let (r, why, a) = program_state(store, &id)?.unwrap_or_default();
            (r, why, a)
        } else if mode == "claude_mcp" || mode == "external_program" {
            // Connettori e programmi (tappe 9.6 e 9.7): finché non c'è il controllo vero, mai «pronto».
            ("da_installare", if mode == "claude_mcp" { "Connettore: si aggiunge a Claude Code in automatico con la configurazione standard; l'accesso all'account lo fai tu in Claude." } else { "Programma esterno: si installa in automatico dal canale ufficiale, con la configurazione standard." }.into(), if mode == "claude_mcp" { "add_connector" } else { "install_program" })
        } else if entry["technical_type"] == "marketplace" && !locals.is_empty() {
            // Un marketplace intero (D-40 non lo copre): resta nel catalogo, i plugin si scelgono uno per uno.
            ("solo_riferimento", "Elenco di plugin preso nel catalogo di Plutonio: i singoli plugin si scelgono uno per uno, non si installano tutti.".into(), "none")
        } else if locals.is_empty() {
            if repo.is_none() {
                ("da_verificare", "Fonte non indicata su GitHub: da controllare a mano.".into(), "manual")
            } else {
                ("da_importare", format!("Da prendere da GitHub ({}) in sola lettura{}.", repo.as_deref().unwrap_or("?"), entry["source"]["commit"].as_str().filter(|c| *c != "unknown").map(|c| format!(" al commit {c}")).unwrap_or_default()), "import")
            }
        } else if let Some(m) = elsewhere {
            if m == "plutonio-local" {
                ("pronto", "In Claude Code c'è già un plugin con lo stesso nome, installato da Plutonio da un'altra fonte: Claude Code ne tiene uno solo.".to_string(), "none")
            } else {
                ("pronto", format!("Già in Claude Code dall'elenco «{m}», installato fuori da Plutonio: non si installa un doppione."), "none")
            }
        } else if ready > 0 {
            ("pronto", format!("{ready} parte/i installate in Claude Code con controllo di salute superato su questo PC."), "none")
        } else if unhealthy > 0 {
            ("da_configurare", "Installato, ma il controllo di salute non è superato o non è stato fatto: si controlla di nuovo prima di dirlo pronto.".into(), "health_check")
        } else if ok_approved > 0 {
            ("da_installare", format!("{ok_approved} parte/i approvate, non ancora installate in Claude Code."), "install")
        } else if matches!(mode.as_str(), "claude_plugin" | "skill_folder") && !locals.iter().any(|l| matches!(l.kind.as_str(), "plugin" | "skill" | "agent" | "command")) {
            // Per esempio Agency Agents: gli agenti stanno in cartelle per argomento, non in `agents/`, e Claude Code
            // non li legge da solo; Plutonio non trova parti da installare e «Ripara» non può fare nulla.
            ("da_verificare", format!("Importato ({} parte/i), ma Plutonio non trova parti che Claude Code sa usare (plugin, skill, agenti, comandi): per ora non si installa.", locals.len()), "none")
        } else if !audit_blocked.is_empty() && ok_approved == 0 {
            ("da_verificare", format!("Bloccato dai controlli di sicurezza ({}): Plutonio non lo installa. Puoi lasciarlo fuori dalla configurazione standard.", audit_blocked.join(", ")), "none")
        } else if blocked_exec > 0 {
            ("da_verificare", "Approvato a mano, ma contiene programmi: si installa in automatico solo dopo «Prepara tutto» (regola D-40).".into(), "none")
        } else {
            ("da_verificare", format!("Importato ({} parte/i), verifica o approvazione non ancora fatte.", locals.len()), "verify")
        };

        for k in ["level", "module", "rollout", "license", "license_use"] {
            if let Some(v) = entry.get(k).filter(|v| !v.is_null()) {
                item.insert(k.into(), v.clone());
            }
        }
        if let Some(c) = entry["source"]["commit"].as_str() {
            item.insert("commit".into(), json!(c));
        }
        if let Some(g) = gate {
            item.insert("gate".into(), json!(g));
        }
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

/// Stato di un connettore previsto, dalle registrazioni di Plutonio (tappa 9.6).
/// pronto = collegato; da_configurare = aggiunto ma serve l'accesso o non si collega.
fn connector_state(store: &Store, expected_id: &str) -> Result<Option<(&'static str, String)>> {
    let row: Option<(String, String)> = store
        .conn()
        .query_row(
            "SELECT state, status FROM connector_installation WHERE expected_id = ?1 AND state IN ('added','present','conflict') ORDER BY checked_at DESC LIMIT 1",
            [expected_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(st)?;
    Ok(row.map(|(state, status)| match (state.as_str(), status.as_str()) {
        ("conflict", _) => ("da_verificare", "In Claude Code c'è già un connettore con lo stesso nome ma un altro indirizzo: Plutonio non lo sovrascrive.".to_string()),
        (_, "connected") => ("pronto", "Connettore aggiunto a Claude Code e collegato.".to_string()),
        (_, "needs_auth") => ("da_configurare", "Connettore aggiunto: manca il tuo accesso. In Claude Code scrivi /mcp e scegli il connettore.".to_string()),
        _ => ("da_configurare", "Connettore aggiunto, ma non si collega: in Claude Code scrivi /mcp per fare l'accesso o vedere l'errore.".to_string()),
    }))
}

/// Stato di un programma esterno previsto (tappa 9.7): pronto se installato o già presente.
fn program_state(store: &Store, expected_id: &str) -> Result<Option<(&'static str, String, &'static str)>> {
    let row: Option<(String, String, Option<String>)> = store
        .conn()
        .query_row("SELECT state, version, detail FROM program_installation WHERE expected_id = ?1", [expected_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(st)?;
    Ok(row.and_then(|(state, version, detail)| match state.as_str() {
        "installed" => Some(("pronto", format!("Installato da Plutonio (versione {version})."), "none")),
        "present" => Some(("pronto", format!("C'era già su questo computer (versione {version}): non si reinstalla."), "none")),
        "failed" => Some(("da_installare", format!("L'ultima installazione non è riuscita: {}. Si riprova con «Prepara tutto».", detail.unwrap_or_default()), "install_program")),
        _ => None,
    }))
}

fn has_url(store: &Store, expected_id: &str) -> Result<bool> {
    store.conn().query_row("SELECT EXISTS(SELECT 1 FROM connector_url WHERE expected_id = ?1)", [expected_id], |r| r.get(0)).map_err(st)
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
        n("manual") + n("health_check") + n("configure_connector") + n("connector_url")
    )
}
