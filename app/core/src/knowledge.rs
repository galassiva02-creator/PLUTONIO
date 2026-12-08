//! Second Brain: in Fase 1 solo lo schema e la regola del confine di progetto.
//! L'unica via di lettura richiede sempre un progetto: non esiste una ricerca «in tutti i progetti».
use crate::error::Result;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChunkHit {
    pub chunk_id: String,
    pub version_id: String,
    pub section: Option<String>,
    pub line_start: Option<i64>,
    pub line_end: Option<i64>,
    pub text: String,
}

/// Frammenti di conoscenza di **un** progetto che contengono il testo dato.
pub fn find_chunks(conn: &Connection, project_id: &str, text: &str, limit: u32) -> Result<Vec<ChunkHit>> {
    let mut stmt = conn.prepare(
        "SELECT ch.id, ch.version_id, ch.section, ch.line_start, ch.line_end, ch.text
         FROM chunk ch
         JOIN knowledge_version kv ON kv.id = ch.version_id
         JOIN knowledge_item ki ON ki.id = kv.item_id
         WHERE ch.project_id = ?1 AND ki.project_id = ?1 AND ki.state <> 'archived'
           AND instr(lower(ch.text), lower(?2)) > 0
         ORDER BY ch.version_id, ch.ordinal LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![project_id, text, limit.clamp(1, 200)], |r| {
        Ok(ChunkHit {
            chunk_id: r.get(0)?,
            version_id: r.get(1)?,
            section: r.get(2)?,
            line_start: r.get(3)?,
            line_end: r.get(4)?,
            text: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
}
