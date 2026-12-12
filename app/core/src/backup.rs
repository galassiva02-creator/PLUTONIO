//! Backup e ripristino dei dati dell'app (blueprint §8).
//!
//! Il ripristino sostituisce i dati ma **non cancella mai il registro delle attività**: gli eventi
//! successivi al backup vengono riportati dopo il ripristino, e il ripristino stesso viene registrato.
use crate::audit_log::{self, Actor, AuditEvent, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::policy;
use crate::store::{sha256_hex, verify_database_file, Snapshot, Store};
use rusqlite::params;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Quanti backup automatici si conservano.
pub const KEEP_AUTOMATIC: usize = 10;

fn backups_dir(store: &Store) -> PathBuf {
    store.data_dir().join("backups")
}

/// Backup chiesto dall'utente.
pub fn create(store: &mut Store) -> Result<Snapshot> {
    create_kind(store, "manual", "manual")
}

fn create_kind(store: &mut Store, kind: &str, label: &str) -> Result<Snapshot> {
    let snap = match store.snapshot(kind, label) {
        Ok(s) => s,
        Err(e) => {
            let _ = audit_log::append(store.conn(), store.masker(), NewEvent {
                actor: Actor::Plutonio,
                action: "backup.created",
                subject_type: Some("backup"),
                subject_id: None,
                outcome: Outcome::Failed,
                details: json!({ "code": e.code }),
            });
            return Err(e);
        }
    };
    audit_log::append(store.conn(), store.masker(), NewEvent {
        actor: if kind == "manual" { Actor::User } else { Actor::Plutonio },
        action: "backup.created",
        subject_type: Some("backup"),
        subject_id: Some(&snap.id),
        outcome: Outcome::Ok,
        details: json!({ "kind": kind, "file_sha256": snap.file_sha256, "size": snap.size, "verified": true }),
    })?;
    prune_automatic(store)?;
    Ok(snap)
}

/// Elenco dei backup, dal più recente. Si basa sulle schede accanto ai file.
pub fn list(store: &Store) -> Result<Vec<Snapshot>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(backups_dir(store)).map_err(AppError::io)? {
        let path = entry.map_err(AppError::io)?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let Ok(mut snap) = serde_json::from_slice::<Snapshot>(&bytes) else { continue };
        snap.path = path.with_extension("db");
        // Una scheda senza il suo file, o con un altro nome, non è un backup utilizzabile.
        if snap.path.exists() && snap.path.file_name().map(|n| n.to_string_lossy() == snap.file_name).unwrap_or(false) {
            out.push(snap);
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then(b.id.cmp(&a.id)));
    Ok(out)
}

fn find(store: &Store, id: &str) -> Result<Snapshot> {
    list(store)?
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Copia di sicurezza non trovata."))
}

fn prune_automatic(store: &Store) -> Result<()> {
    let auto: Vec<Snapshot> = list(store)?.into_iter().filter(|s| s.kind == "auto").collect();
    for old in auto.iter().skip(KEEP_AUTOMATIC) {
        let _ = std::fs::remove_file(&old.path);
        let _ = std::fs::remove_file(old.path.with_extension("json"));
    }
    Ok(())
}

/// Che cosa farebbe il ripristino: è il piano che l'utente vede e approva.
pub fn restore_plan(store: &Store, backup_id: &str) -> Result<Value> {
    let snap = find(store, backup_id)?;
    let bytes = std::fs::read(&snap.path).map_err(AppError::io)?;
    Ok(json!({
        "action": "backup.restore",
        "backup_id": snap.id,
        "backup_created_at": snap.created_at,
        "backup_schema_version": snap.schema_version,
        // Hash del file com'è adesso: se qualcuno lo cambia dopo l'approvazione, il piano non coincide più.
        "backup_file_sha256": sha256_hex(&bytes),
        "replaces": ["catalogo", "progetti", "impostazioni", "conoscenza"],
        "keeps": ["registro delle attività", "altri backup"],
        "safety_backup_first": true
    }))
}

/// Ripristina un backup. Richiede un'approvazione valida per questo preciso piano.
pub fn restore(store: &mut Store, backup_id: &str, approval_id: Option<&str>) -> Result<Snapshot> {
    let plan = restore_plan(store, backup_id)?;
    let approval = policy::require(store, "backup.restore", "backup", backup_id, approval_id, &plan)?;
    restore_checked(store, backup_id, Some(approval))
}

/// Copia di sicurezza fatta prima della Pulizia (blueprint 1.1.0 §8), con la sua etichetta.
pub fn create_labeled(store: &mut Store, label: &str) -> Result<Snapshot> {
    create_kind(store, "pre-cleanup", label)
}

/// «Rimetti com'era» della Pulizia (blueprint 1.1.0 §8): ripristina la copia di sicurezza fatta dalla
/// Pulizia stessa. Il sì della persona è il gesto nell'app (`confirmed: true` del comando); valgono tutti
/// i controlli del ripristino (impronta, integrità, stesso archivio, registro conservato).
pub fn restore_cleanup(store: &mut Store, backup_id: &str) -> Result<Snapshot> {
    let snap = find(store, backup_id)?;
    if snap.kind != "pre-cleanup" {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questa non è una copia fatta dalla Pulizia."));
    }
    restore_checked(store, backup_id, None)
}

fn restore_checked(store: &mut Store, backup_id: &str, approval: Option<policy::Approval>) -> Result<Snapshot> {
    let snap = find(store, backup_id)?;
    let approval_id = approval.as_ref().map(|a| a.id.clone());
    let plan_hash = approval.as_ref().map(|a| a.plan_hash.clone());

    let fail = |store: &Store, e: AppError| -> AppError {
        let _ = audit_log::append(store.conn(), store.masker(), NewEvent {
            actor: Actor::User,
            action: "backup.restore",
            subject_type: Some("backup"),
            subject_id: Some(backup_id),
            outcome: Outcome::Failed,
            details: json!({ "code": e.code, "approval_id": approval_id }),
        });
        e
    };

    // Il file deve essere quello della scheda, integro, e non di una versione futura.
    let bytes = std::fs::read(&snap.path).map_err(AppError::io)?;
    if sha256_hex(&bytes) != snap.file_sha256 {
        return Err(fail(store, AppError::new(ErrorCode::BackupUnverified, "Il file della copia di sicurezza non corrisponde a quello registrato: Plutonio non lo usa.")));
    }
    match verify_database_file(&snap.path) {
        Ok(f) if f == snap.content_fingerprint => {}
        _ => return Err(fail(store, AppError::new(ErrorCode::BackupUnverified, "La copia di sicurezza è rovinata: Plutonio non la usa."))),
    }
    if snap.schema_version > store.schema_version()? {
        return Err(fail(store, AppError::new(ErrorCode::SchemaTooNew, "Questa copia di sicurezza è stata fatta con una versione più recente di Plutonio: aggiorna Plutonio prima di usarla.")));
    }

    // Il backup deve venire da questi stessi dati: il suo registro è l'inizio del registro attuale.
    let backup_conn = rusqlite::Connection::open_with_flags(&snap.path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let (b_seq, b_hash): (i64, String) = backup_conn.query_row(
        "SELECT seq, event_hash FROM audit_event ORDER BY seq DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    drop(backup_conn);
    let same_lineage: bool = store.conn().query_row(
        "SELECT count(*) = 1 FROM audit_event WHERE seq = ?1 AND event_hash = ?2", params![b_seq, b_hash], |r| r.get(0))?;
    if !same_lineage {
        return Err(fail(store, AppError::new(ErrorCode::Conflict, "Questa copia di sicurezza appartiene a un altro archivio di Plutonio: non viene usata.")));
    }

    // Prima di sostituire qualcosa: copia verificata dello stato attuale.
    if let Some(a) = &approval {
        policy::consume(store.conn(), &a.id)?;
    }
    let safety = match store.snapshot("auto", "pre-restore") {
        Ok(s) => s,
        Err(e) => return Err(fail(store, e)),
    };

    // Eventi successivi al backup: vanno conservati.
    let tail: Vec<AuditEvent> = {
        let mut stmt = store.conn().prepare(
            "SELECT seq,id,at,actor,action,subject_type,subject_id,outcome,details,prev_event_hash,event_hash
             FROM audit_event WHERE seq > ?1 ORDER BY seq ASC")?;
        let rows = stmt.query_map([b_seq], |r| {
            let details: String = r.get(8)?;
            Ok(AuditEvent {
                seq: r.get(0)?, id: r.get(1)?, at: r.get(2)?, actor: r.get(3)?, action: r.get(4)?,
                subject_type: r.get(5)?, subject_id: r.get(6)?, outcome: r.get(7)?,
                details: Value::String(details), prev_event_hash: r.get(9)?, event_hash: r.get(10)?,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()?
    };

    store.restore_from_file(&snap.path)?;

    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    for e in &tail {
        // I dettagli sono riportati tali e quali (testo già mascherato), con gli stessi hash.
        let details = e.details.as_str().unwrap_or("{}");
        tx.execute(
            "INSERT INTO audit_event (seq, id, at, actor, action, subject_type, subject_id, outcome, details, prev_event_hash, event_hash)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![e.seq, e.id, e.at, e.actor, e.action, e.subject_type, e.subject_id, e.outcome, details, e.prev_event_hash, e.event_hash],
        )?;
    }
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "backup.restore",
        subject_type: Some("backup"),
        subject_id: Some(backup_id),
        outcome: Outcome::Ok,
        details: json!({
            "approval_id": approval_id, "plan_hash": plan_hash, "cleanup": approval.is_none(),
            "safety_backup": safety.id, "restored_fingerprint": snap.content_fingerprint,
            "audit_events_kept": tail.len()
        }),
    })?;
    tx.commit()?;
    // Un backup più vecchio dello schema attuale viene portato alla versione corrente.
    store.migrate()?;
    prune_automatic(store)?;
    Ok(snap)
}
