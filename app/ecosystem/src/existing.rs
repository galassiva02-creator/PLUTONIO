//! Controllo di ciò che c'era già in Claude Code (D-39, blueprint Fase 9 §5-quater, tappa 9.10).
//!
//! `setup_existing_check` legge Claude Code (`install_existing_scan`), poi importa **in sola lettura** nel
//! catalogo le cartelle dei plugin e delle skill trovate e le fa passare dalla stessa verifica della Fase 3.
//! L'interfaccia chiama `setup_existing_tick` finché non ha finito. Nulla si approva e nulla si installa:
//! l'esito serve solo a proporre «tenere», «tenere con avviso» o «togliere».
use crate::prepare::Ops;
use plutonio_core::{AppError, ErrorCode, Store};
use rusqlite::params;
use serde_json::{json, Value};

type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Clone, Default)]
pub struct Check {
    phase: Phase,
    /// (voce, cartella, lavoro d'importazione)
    imports: Vec<(String, String, Option<String>)>,
    run: Option<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
enum Phase {
    #[default]
    Start,
    Importing,
    Auditing,
    Done,
}

impl Check {
    pub fn done(&self) -> bool {
        self.phase == Phase::Done
    }

    pub fn status(&self, ops: &mut dyn Ops) -> Result<Value> {
        let items = ops.call("install_existing_list", json!({}))?;
        Ok(json!({
            "phase": match self.phase { Phase::Start => "start", Phase::Importing => "importing", Phase::Auditing => "auditing", Phase::Done => "done" },
            "done": self.done(),
            "items": items["items"],
            "notes": self.notes,
        }))
    }

    pub fn tick(&mut self, ops: &mut dyn Ops) -> Result<Value> {
        match self.phase {
            Phase::Start => {
                let scan = ops.call("install_existing_scan", json!({}))?;
                for it in scan["items"].as_array().cloned().unwrap_or_default() {
                    let fits = matches!(it["kind"].as_str(), Some("plugin" | "skill")) && it["present"] == true && it["verdict"] == "unknown";
                    let Some(loc) = it["location"].as_str().filter(|_| fits) else { continue };
                    let id = it["id"].as_str().unwrap_or_default().to_string();
                    let started = ops.call("import_preview", json!({"source": {"kind": "local_dir", "path": loc}})).and_then(|p| {
                        let job = p["job_id"].as_str().unwrap_or_default().to_string();
                        ops.call("import_start", json!({"job_id": job})).map(|_| job)
                    });
                    match started {
                        Ok(job) => self.imports.push((id, loc.to_string(), Some(job))),
                        Err(e) => {
                            set_verdict(ops.store(), &id, None, "not_verifiable", &format!("Non si è potuto leggere: {}", e.message))?;
                        }
                    }
                }
                self.phase = if self.imports.is_empty() { Phase::Done } else { Phase::Importing };
            }
            Phase::Importing => {
                for (id, _, job) in self.imports.iter_mut() {
                    let Some(j) = job.clone() else { continue };
                    let s = ops.call("import_status", json!({"job_id": j}))?;
                    match s["status"].as_str() {
                        Some("running" | "pending" | "queued") => {}
                        Some("completed") => *job = None,
                        _ => {
                            *job = None;
                            let why = s["error"]["message"].as_str().unwrap_or("importazione non riuscita").to_string();
                            set_verdict(ops.store(), id, None, "not_verifiable", &format!("Non si è potuto leggere: {why}"))?;
                        }
                    }
                }
                if self.imports.iter().all(|(_, _, j)| j.is_none()) {
                    let r = ops.call("audit_start", json!({"scope": {"kind": "unverified"}}))?;
                    self.run = r["id"].as_str().map(str::to_string);
                    self.phase = Phase::Auditing;
                }
            }
            Phase::Auditing => {
                if let Some(run) = &self.run {
                    let s = ops.call("audit_status", json!({"run_id": run}))?;
                    if s["status"] == "running" {
                        return self.status(ops);
                    }
                }
                for (id, loc, _) in self.imports.clone() {
                    let Some(vid) = version_for(ops.store(), &loc)? else {
                        set_verdict(ops.store(), &id, None, "not_verifiable", "Nessun componente riconosciuto nella cartella.")?;
                        continue;
                    };
                    let p = plutonio_core::verify::decide_preview(ops.store(), &vid)?;
                    let (verdict, note) = match p["outcome"].as_str() {
                        Some("blocked") => ("blocked", "La verifica l'ha bloccato: conviene toglierlo.".to_string()),
                        Some("compatible") => ("ok", "Verifica superata.".to_string()),
                        Some("redundant") => ("warning", "Fa le stesse cose di un altro componente.".to_string()),
                        Some("conflicting") => ("warning", "È in contrasto con un altro componente.".to_string()),
                        Some("compatible_with_conditions") => ("warning", "Va bene, con alcune condizioni da leggere nella scheda.".to_string()),
                        _ => ("not_verifiable", "Non si è potuto verificare del tutto.".to_string()),
                    };
                    set_verdict(ops.store(), &id, Some(&vid), verdict, &note)?;
                }
                self.phase = Phase::Done;
            }
            Phase::Done => {}
        }
        self.status(ops)
    }
}

/// Versione più recente importata da quella cartella: il plugin se c'è, altrimenti la prima skill.
fn version_for(store: &Store, location: &str) -> Result<Option<String>> {
    let mut q = store.conn().prepare(
        "SELECT v.id, c.component_type, s.url FROM component_version v JOIN component c ON c.id = v.component_id
         JOIN source_repository s ON s.id = c.source_repository_id
         WHERE c.archived_at IS NULL ORDER BY (c.component_type = 'plugin') DESC, v.created_at DESC, v.rowid DESC",
    )?;
    let want = std::path::Path::new(location).canonicalize().ok();
    let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    for row in rows {
        let (vid, _, url) = row?;
        let same = url == location || (want.is_some() && std::path::Path::new(&url).canonicalize().ok() == want);
        if same {
            return Ok(Some(vid));
        }
    }
    Ok(None)
}

/// Scrive l'esito e aggiorna la proposta (stesse regole di `plutonio_installer::existing::refresh_proposals`).
fn set_verdict(store: &Store, id: &str, version_id: Option<&str>, verdict: &str, note: &str) -> Result<()> {
    store
        .conn()
        .execute("UPDATE existing_component SET version_id = ?2, verdict = ?3, verdict_note = ?4 WHERE id = ?1", params![id, version_id, verdict, note])
        .map_err(AppError::storage)?;
    store
        .conn()
        .execute(
            "UPDATE existing_component SET proposal = CASE
               WHEN scope <> 'user' THEN 'view_only'
               WHEN verdict = 'blocked' THEN 'remove'
               WHEN verdict = 'warning' THEN 'keep_warn'
               WHEN kind = 'connector' AND json_extract(detail_json, '$.status') = 'failed' THEN 'keep_warn'
               ELSE 'keep' END WHERE id = ?1",
            [id],
        )
        .map_err(AppError::storage)?;
    Ok(())
}

pub fn not_started() -> AppError {
    AppError::new(ErrorCode::NotFound, "Non c'è un controllo in corso: premi «Controlla Claude Code».")
}
