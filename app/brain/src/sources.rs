//! Fonti automatiche del Second Brain (blueprint Fase 7 §3 «Fonti automatiche», tappa 7.3).
//!
//! Plutonio registra da solo, con provenienza, ciò che è già accaduto e che è già nel suo
//! database: decisioni (approvazioni di Valerio), incidenti (compiti non riusciti, passi fermati
//! dal guardiano, installazioni non riuscite o annullate), risultati dei compiti e le proposte di
//! nota dei compiti (solo come proposte, NFR-12). Ogni voce ha `origin_ref` univoco nel progetto:
//! ripetere la sincronizzazione non crea doppioni. Ciò che non ha un progetto va nell'area
//! «Generale», visibile solo da lì.
use crate::chunk;
use crate::docs::blob_store;
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::Result;
use plutonio_core::store::Store;
use plutonio_import::Limits;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

/// Progetto speciale «Generale» per la conoscenza senza progetto (approvazioni dei componenti,
/// installazioni). Id fisso, nel formato degli altri.
pub const GENERAL_PROJECT_ID: &str = "0000000000000000000GENERA0";

pub fn ensure_general_project(conn: &Connection) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO project (id, name, created_at) VALUES (?1, 'Generale', strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        [GENERAL_PROJECT_ID],
    )?;
    Ok(())
}

pub struct NewItem<'a> {
    pub project_id: &'a str,
    pub kind: &'a str,
    pub title: String,
    pub text: String,
    pub epistemic_status: &'a str,
    pub state: &'a str,
    pub origin: &'a str,
    pub origin_ref: String,
    pub author: &'a str,
}

/// Inserisce una voce con il suo testo (originale nell'archivio, una versione, i pezzi), se non
/// esiste già una voce con lo stesso `origin_ref` nel progetto. Restituisce l'id se creata.
pub fn insert_item(store: &Store, it: &NewItem<'_>) -> Result<Option<String>> {
    let conn = store.conn();
    let exists: Option<String> = conn
        .query_row("SELECT id FROM knowledge_item WHERE project_id = ?1 AND origin_ref = ?2", params![it.project_id, it.origin_ref], |r| r.get(0))
        .optional()?;
    if exists.is_some() {
        return Ok(None);
    }
    let masker = store.masker();
    let text = masker.mask_text(&it.text);
    let title: String = masker.mask_text(&it.title).chars().take(300).collect();
    let limits = Limits::default();
    let stored = blob_store(store)
        .put_stream(&mut text.as_bytes(), &limits, 16 * 1024 * 1024)
        .map_err(|e| plutonio_core::error::AppError::new(plutonio_core::error::ErrorCode::StorageError, e.message))?;
    let id = ulid::Ulid::generate().to_string();
    let vid = ulid::Ulid::generate().to_string();
    let at = audit_log::now_utc(conn)?;
    conn.execute(
        "INSERT INTO knowledge_item (id, project_id, kind, title, epistemic_status, source_ref, state, origin, origin_ref, media_type, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?6, 'text/markdown', ?9, ?9)",
        params![id, it.project_id, it.kind, title, it.epistemic_status, it.origin_ref, it.state, it.origin, at],
    )?;
    conn.execute(
        "INSERT INTO knowledge_version (id, item_id, version, content_ref, sha256, author, created_at) VALUES (?1, ?2, 1, ?3, ?3, ?4, ?5)",
        params![vid, id, stored.hash, it.author, at],
    )?;
    for (i, p) in chunk::split(&text, true).iter().enumerate() {
        conn.execute(
            "INSERT INTO chunk (id, version_id, project_id, ordinal, section, line_start, line_end, text) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![ulid::Ulid::generate().to_string(), vid, it.project_id, i as i64, p.section, p.line_start as i64, p.line_end as i64, p.text],
        )?;
    }
    Ok(Some(id))
}

/// Collegamento (idempotente).
pub fn link(conn: &Connection, project_id: &str, ty: &str, from: &str, to: &str, origin: &str, confidence: Option<f64>, method: Option<&str>) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO knowledge_link (id, project_id, type, from_ref, to_ref, origin, confidence, method, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![ulid::Ulid::generate().to_string(), project_id, ty, from, to, origin, confidence, method],
    )?;
    Ok(())
}

#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct SyncReport {
    pub decisions: usize,
    pub incidents: usize,
    pub task_results: usize,
    pub proposals: usize,
    pub links: usize,
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

/// Registra le fonti automatiche non ancora registrate. Idempotente.
pub fn sync_automatic(store: &mut Store) -> Result<SyncReport> {
    ensure_general_project(store.conn())?;
    let mut rep = SyncReport::default();
    let tx_store: &Store = store;

    // 1. Compiti conclusi: risultato, incidenti, proposte di nota.
    let runs: Vec<(String, String, String, Option<String>, Option<String>, String, Option<String>)> = {
        let mut st = tx_store.conn().prepare(
            "SELECT r.id, r.project_id, r.state, r.result_json, r.error_json, p.plan_json, r.finished_at
             FROM task_run r JOIN task_plan p ON p.id = r.plan_id WHERE r.state IN ('succeeded','failed','cancelled') ORDER BY r.created_at",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?;
        rows.collect::<std::result::Result<_, _>>()?
    };
    for (run_id, project, state, result, error, plan, finished) in runs {
        let plan: Value = serde_json::from_str(&plan).unwrap_or(Value::Null);
        let request = s(&plan, "request");
        let result: Value = result.as_deref().and_then(|r| serde_json::from_str(r).ok()).unwrap_or(Value::Null);
        let run_ref = format!("task_run:{run_id}");
        let outcome = result["outcome"].as_str().unwrap_or(&state).to_string();
        let mut text = format!("# Compito: {}\n\nRichiesta: {request}\n\nEsito: {outcome}\nConcluso: {}\n", short(&request), finished.unwrap_or_default());
        for (label, key) in [("Fatto", "done"), ("Componenti usati", "used_components"), ("Permessi", "permissions"), ("Non verificato", "not_verified"), ("Resta da fare", "remaining")] {
            if let Some(a) = result["summary"][key].as_array().filter(|a| !a.is_empty()) {
                text.push_str(&format!("\n## {label}\n"));
                for x in a {
                    text.push_str(&format!("- {}\n", x.as_str().unwrap_or("")));
                }
            }
        }
        if let Some(id) = insert_item(tx_store, &NewItem {
            project_id: &project,
            kind: "task_result",
            title: format!("Compito: {}", short(&request)),
            text,
            epistemic_status: "verified_fact",
            state: "published",
            origin: "plutonio",
            origin_ref: run_ref.clone(),
            author: "plutonio",
        })? {
            rep.task_results += 1;
            link(tx_store.conn(), &project, "records", &format!("item:{id}"), &run_ref, "extracted", None, None)?;
            rep.links += 1;
            for c in component_refs_of_run(tx_store.conn(), &run_id)? {
                link(tx_store.conn(), &project, "mentions", &format!("item:{id}"), &c, "extracted", None, None)?;
                rep.links += 1;
            }
        }
        if state == "failed" {
            let err: Value = error.as_deref().and_then(|e| serde_json::from_str(e).ok()).unwrap_or(Value::Null);
            let msg = err["message"].as_str().map(str::to_string).unwrap_or_else(|| err.to_string());
            if let Some(id) = insert_item(tx_store, &NewItem {
                project_id: &project,
                kind: "incident",
                title: format!("Compito non riuscito: {}", short(&request)),
                text: format!("# Compito non riuscito\n\nRichiesta: {request}\n\nErrore registrato: {msg}\n"),
                epistemic_status: "verified_fact",
                state: "published",
                origin: "plutonio",
                origin_ref: format!("incident:{run_ref}"),
                author: "plutonio",
            })? {
                rep.incidents += 1;
                link(tx_store.conn(), &project, "about", &format!("item:{id}"), &run_ref, "extracted", None, None)?;
                rep.links += 1;
            }
        }
        // passi fermati dal guardiano
        let blocked: Vec<(String, String)> = {
            let mut st = tx_store.conn().prepare("SELECT step_id, coalesce(error, '') FROM task_step WHERE run_id = ?1 AND state = 'blocked_by_guard'")?;
            let rows = st.query_map([&run_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        for (step, err) in blocked {
            if let Some(id) = insert_item(tx_store, &NewItem {
                project_id: &project,
                kind: "incident",
                title: format!("Passo {step} fermato dal guardiano"),
                text: format!("# Passo fermato dal guardiano\n\nCompito: {request}\nPasso: {step}\n\nMotivo: {err}\n"),
                epistemic_status: "verified_fact",
                state: "published",
                origin: "plutonio",
                origin_ref: format!("incident:task_step:{run_id}:{step}"),
                author: "plutonio",
            })? {
                rep.incidents += 1;
                link(tx_store.conn(), &project, "about", &format!("item:{id}"), &run_ref, "extracted", None, None)?;
                rep.links += 1;
            }
        }
        // proposte di nota: restano proposte, ipotesi del modello
        if let Some(props) = result["second_brain_proposals"].as_array() {
            for (i, p) in props.iter().enumerate() {
                let t = s(p, "text");
                if t.trim().is_empty() {
                    continue;
                }
                if let Some(id) = insert_item(tx_store, &NewItem {
                    project_id: &project,
                    kind: "note",
                    title: short(&t),
                    text: format!("# Proposta di nota\n\n{t}\n\nNata dal compito: {request}\n"),
                    epistemic_status: "hypothesis",
                    state: "proposed",
                    origin: "model",
                    origin_ref: format!("proposal:{run_id}:{i}"),
                    author: "model",
                })? {
                    rep.proposals += 1;
                    link(tx_store.conn(), &project, "derived_from", &format!("item:{id}"), &run_ref, "extracted", None, None)?;
                    rep.links += 1;
                }
            }
        }
    }

    // 2. Decisioni di Valerio (approvazioni).
    let approvals: Vec<(String, String, String, String, Option<String>, String)> = {
        let mut st = tx_store.conn().prepare("SELECT id, subject_type, subject_id, decision, conditions, decided_at FROM approval ORDER BY decided_at")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
        rows.collect::<std::result::Result<_, _>>()?
    };
    for (id, subject_type, subject_id, decision, conditions, at) in approvals {
        let (project, what, subject_ref) = describe_subject(tx_store.conn(), &subject_type, &subject_id)?;
        let verb = match decision.as_str() {
            "approved" => "Approvato",
            "restricted" => "Approvato con limiti",
            _ => "Rifiutato",
        };
        let text = format!(
            "# Decisione: {verb} — {what}\n\nDecisa da: Valerio\nData: {at}\nOggetto: {subject_type} {subject_id}\n{}",
            conditions.map(|c| format!("Condizioni: {c}\n")).unwrap_or_default()
        );
        if let Some(item) = insert_item(tx_store, &NewItem {
            project_id: &project,
            kind: "decision",
            title: format!("{verb}: {what}"),
            text,
            epistemic_status: "approved_decision",
            state: "published",
            origin: "plutonio",
            origin_ref: format!("approval:{id}"),
            author: "plutonio",
        })? {
            rep.decisions += 1;
            link(tx_store.conn(), &project, "records", &format!("item:{item}"), &format!("approval:{id}"), "extracted", None, None)?;
            link(tx_store.conn(), &project, "about", &format!("item:{item}"), &subject_ref, "extracted", None, None)?;
            rep.links += 2;
        }
    }

    // 3. Installazioni non riuscite o annullate.
    let inst: Vec<(String, String, Option<String>, Option<String>, String, Option<String>)> = {
        let mut st = tx_store.conn().prepare(
            "SELECT i.id, i.state, i.error_json, p.project_id, p.plugin_name, i.finished_at FROM installation i JOIN install_plan p ON p.id = i.plan_id
             WHERE i.state IN ('failed','rolled_back','recovery_required')",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?;
        rows.collect::<std::result::Result<_, _>>()?
    };
    for (id, state, error, project, plugin, finished) in inst {
        let project = project.unwrap_or_else(|| GENERAL_PROJECT_ID.into());
        let err: Value = error.as_deref().and_then(|e| serde_json::from_str(e).ok()).unwrap_or(Value::Null);
        let msg = err["message"].as_str().map(str::to_string).unwrap_or_else(|| err.to_string());
        if let Some(item) = insert_item(tx_store, &NewItem {
            project_id: &project,
            kind: "incident",
            title: format!("Installazione di {plugin}: {}", stato_it(&state)),
            text: format!("# Installazione non riuscita\n\nPlugin: {plugin}\nStato: {}\nData: {}\n\nErrore: {msg}\n", stato_it(&state), finished.unwrap_or_default()),
            epistemic_status: "verified_fact",
            state: "published",
            origin: "plutonio",
            origin_ref: format!("incident:installation:{id}"),
            author: "plutonio",
        })? {
            rep.incidents += 1;
            link(tx_store.conn(), &project, "about", &format!("item:{item}"), &format!("installation:{id}"), "extracted", None, None)?;
            rep.links += 1;
        }
    }

    let masker = store.masker().clone();
    if rep != SyncReport::default() {
        audit_log::append(
            store.conn(),
            &masker,
            NewEvent { actor: Actor::Plutonio, action: "brain.sources.sync", subject_type: None, subject_id: None, outcome: Outcome::Ok, details: json!(rep) },
        )?;
    }
    Ok(rep)
}

fn stato_it(s: &str) -> &'static str {
    match s {
        "failed" => "non riuscita",
        "rolled_back" => "annullata e riportata indietro",
        _ => "da sistemare a mano",
    }
}

fn short(s: &str) -> String {
    let t: String = s.chars().take(80).collect();
    if s.chars().count() > 80 {
        format!("{t}…")
    } else {
        t
    }
}

fn component_refs_of_run(conn: &Connection, run_id: &str) -> Result<Vec<String>> {
    let mut st = conn.prepare(
        "SELECT DISTINCT v.component_id FROM task_plan_component c JOIN task_run r ON r.plan_id = c.plan_id
         JOIN component_version v ON v.id = c.version_id WHERE r.id = ?1",
    )?;
    let rows = st.query_map([run_id], |r| r.get::<_, String>(0))?;
    Ok(rows.filter_map(|r| r.ok()).map(|c| format!("component:{c}")).collect())
}

/// Progetto, descrizione e riferimento dell'oggetto di un'approvazione.
fn describe_subject(conn: &Connection, ty: &str, id: &str) -> Result<(String, String, String)> {
    match ty {
        "component_version" => {
            let r: Option<(String, String)> = conn
                .query_row("SELECT c.id, c.name FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let (cid, name) = r.unwrap_or_else(|| (id.into(), id.into()));
            Ok((GENERAL_PROJECT_ID.into(), format!("componente {name}"), format!("component:{cid}")))
        }
        "task_plan" => {
            let r: Option<(String, String)> = conn.query_row("SELECT project_id, plan_json FROM task_plan WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            let (p, plan) = r.unwrap_or_else(|| (GENERAL_PROJECT_ID.into(), "{}".into()));
            let req = serde_json::from_str::<Value>(&plan).ok().map(|v| s(&v, "request")).unwrap_or_default();
            Ok((p, format!("piano del compito «{}»", short(&req)), format!("task_plan:{id}")))
        }
        "install_plan" => {
            let r: Option<(Option<String>, String, String)> =
                conn.query_row("SELECT project_id, plugin_name, action FROM install_plan WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
            let (p, name, action) = r.unwrap_or((None, id.into(), "install".into()));
            Ok((p.unwrap_or_else(|| GENERAL_PROJECT_ID.into()), format!("{action} di {name}"), format!("install_plan:{id}")))
        }
        _ => Ok((GENERAL_PROJECT_ID.into(), format!("{ty} {id}"), format!("{ty}:{id}"))),
    }
}

/// Collegamenti certi «il documento nomina esattamente questo componente»: nome del componente
/// (almeno 4 caratteri) come parola intera nel testo dell'ultima versione.
pub fn link_mentions(store: &Store, item_id: &str) -> Result<usize> {
    let conn = store.conn();
    let row: Option<(String, String)> = conn.query_row(
        "SELECT ki.project_id, group_concat(c.text, char(10)) FROM knowledge_item ki
         JOIN knowledge_version kv ON kv.item_id = ki.id AND kv.version = (SELECT max(version) FROM knowledge_version WHERE item_id = ki.id)
         JOIN chunk c ON c.version_id = kv.id WHERE ki.id = ?1 GROUP BY ki.project_id",
        [item_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ).optional()?;
    let Some((project, text)) = row else { return Ok(0) };
    let lower = text.to_lowercase();
    let mut st = conn.prepare("SELECT id, name FROM component WHERE length(name) >= 4")?;
    let comps: Vec<(String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(|r| r.ok()).collect();
    let mut n = 0;
    for (cid, name) in comps {
        let needle = name.to_lowercase();
        let found = lower.match_indices(&needle).any(|(i, _)| {
            let before = lower[..i].chars().next_back();
            let after = lower[i + needle.len()..].chars().next();
            let edge = |c: Option<char>| c.map(|c| !(c.is_alphanumeric() || c == '-' || c == '_')).unwrap_or(true);
            edge(before) && edge(after)
        });
        if found {
            link(conn, &project, "mentions", &format!("item:{item_id}"), &format!("component:{cid}"), "extracted", None, Some("exact_name"))?;
            n += 1;
        }
    }
    Ok(n)
}
