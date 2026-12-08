//! Ricerca nel Second Brain (blueprint Fase 7 §2, §3, §4): sempre dentro **un** progetto.
//!
//! Il filtro per progetto avviene prima della ricerca (NFR-09, T-15): si cercano solo i pezzi del
//! progetto e quelli delle voci condivise esplicitamente con lui; sempre l'ultima versione di
//! ogni voce, mai le voci archiviate.
use plutonio_core::error::{AppError, ErrorCode, Result};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    pub chunk_id: String,
    pub item_id: String,
    pub version_id: String,
    pub title: String,
    pub kind: String,
    pub version: i64,
    pub section: Option<String>,
    pub line_start: i64,
    pub line_end: i64,
    pub snippet: String,
    pub epistemic_status: String,
    pub matched_by: Vec<&'static str>,
    pub shared: bool,
    #[serde(skip)]
    pub score: f64,
}

/// Pezzi visibili da un progetto: suoi o di voci condivise con lui; ultima versione; non archiviati.
/// Usata come sottoquery con il parametro ?1 = progetto.
pub const VISIBLE_CHUNKS: &str = "
    SELECT c.id FROM chunk c
    JOIN knowledge_version kv ON kv.id = c.version_id
    JOIN knowledge_item ki ON ki.id = kv.item_id
    WHERE ki.state <> 'archived'
      AND kv.version = (SELECT max(v2.version) FROM knowledge_version v2 WHERE v2.item_id = ki.id)
      AND ((c.project_id = ?1 AND ki.project_id = ?1)
           OR EXISTS (SELECT 1 FROM knowledge_share s WHERE s.item_id = ki.id AND s.to_project_id = ?1 AND s.revoked_at IS NULL))";

fn check_project(conn: &Connection, project_id: &str) -> Result<()> {
    let ok: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM project WHERE id = ?1)", [project_id], |r| r.get(0))?;
    if !ok {
        return Err(AppError::new(ErrorCode::NotFound, "Progetto non trovato: ogni ricerca richiede un progetto."));
    }
    Ok(())
}

/// Trasforma la domanda in una query FTS5 sicura: parole fra virgolette (nessun operatore passa),
/// frasi fra virgolette conservate. `any`: OR invece di AND.
pub fn fts_query(q: &str, any: bool) -> Option<String> {
    let mut terms: Vec<String> = Vec::new();
    let mut rest = q;
    while let Some(start) = rest.find('"') {
        let (before, after) = rest.split_at(start);
        terms.extend(words(before));
        let after = &after[1..];
        match after.find('"') {
            Some(end) => {
                let phrase: Vec<String> = words(&after[..end]);
                if !phrase.is_empty() {
                    terms.push(phrase.join(" "));
                }
                rest = &after[end + 1..];
            }
            None => {
                rest = after;
            }
        }
    }
    terms.extend(words(rest));
    terms.retain(|t| !t.is_empty());
    terms.truncate(32);
    if terms.is_empty() {
        return None;
    }
    let quoted: Vec<String> = terms.iter().map(|t| format!("\"{}\"", t.replace('"', ""))).collect();
    Some(quoted.join(if any { " OR " } else { " " }))
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.chars().take(64).collect()).collect()
}

fn snippet(text: &str) -> String {
    let t: String = text.chars().take(300).collect();
    if text.chars().count() > 300 {
        format!("{t}…")
    } else {
        t
    }
}

/// Dettagli dei pezzi trovati, nell'ordine dato, con il controllo di visibilità ripetuto.
pub(crate) fn hydrate(conn: &Connection, project_id: &str, ids: &[(String, f64)], by: &'static str) -> Result<Vec<Hit>> {
    let mut out = Vec::new();
    let mut stmt = conn.prepare(&format!(
        "SELECT c.id, ki.id, kv.id, ki.title, ki.kind, kv.version, c.section, c.line_start, c.line_end, c.text, ki.epistemic_status, ki.project_id <> ?1
         FROM chunk c JOIN knowledge_version kv ON kv.id = c.version_id JOIN knowledge_item ki ON ki.id = kv.item_id
         WHERE c.id = ?2 AND c.id IN ({VISIBLE_CHUNKS})"
    ))?;
    for (id, score) in ids {
        let row = stmt.query_row(params![project_id, id], |r| {
            Ok(Hit {
                chunk_id: r.get(0)?,
                item_id: r.get(1)?,
                version_id: r.get(2)?,
                title: r.get(3)?,
                kind: r.get(4)?,
                version: r.get(5)?,
                section: r.get(6)?,
                line_start: r.get::<_, Option<i64>>(7)?.unwrap_or(1),
                line_end: r.get::<_, Option<i64>>(8)?.unwrap_or(1),
                snippet: snippet(&r.get::<_, String>(9)?),
                epistemic_status: r.get(10)?,
                matched_by: vec![by],
                shared: r.get(11)?,
                score: *score,
            })
        });
        match row {
            Ok(h) => out.push(h),
            Err(rusqlite::Error::QueryReturnedNoRows) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(out)
}

/// Ricerca per parole (FTS5, bm25). Prima tutte le parole; se non trova nulla, almeno una.
pub fn search_words(conn: &Connection, project_id: &str, query: &str, limit: usize) -> Result<Vec<Hit>> {
    check_project(conn, project_id)?;
    let limit = limit.clamp(1, 100) as i64;
    for any in [false, true] {
        let Some(q) = fts_query(query, any) else { return Ok(Vec::new()) };
        let mut stmt = conn.prepare(&format!(
            "SELECT f.chunk_id, bm25(chunk_fts) FROM chunk_fts f
             WHERE chunk_fts MATCH ?2 AND f.chunk_id IN ({VISIBLE_CHUNKS})
             ORDER BY bm25(chunk_fts) LIMIT ?3"
        ))?;
        let ids: Vec<(String, f64)> = stmt
            .query_map(params![project_id, q, limit], |r| Ok((r.get(0)?, -r.get::<_, f64>(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        if !ids.is_empty() {
            return hydrate(conn, project_id, &ids, "words");
        }
    }
    Ok(Vec::new())
}

/// Fusione per posizione (reciprocal rank fusion, k = 60) di più elenchi già ordinati.
pub fn fuse(lists: Vec<Vec<Hit>>, limit: usize) -> Vec<Hit> {
    let mut by_id: HashMap<String, Hit> = HashMap::new();
    let mut score: HashMap<String, f64> = HashMap::new();
    for list in lists {
        for (rank, h) in list.into_iter().enumerate() {
            *score.entry(h.chunk_id.clone()).or_default() += 1.0 / (60.0 + rank as f64 + 1.0);
            by_id
                .entry(h.chunk_id.clone())
                .and_modify(|e| {
                    for m in &h.matched_by {
                        if !e.matched_by.contains(m) {
                            e.matched_by.push(m);
                        }
                    }
                })
                .or_insert(h);
        }
    }
    let mut out: Vec<Hit> = by_id
        .into_values()
        .map(|mut h| {
            h.score = score[&h.chunk_id];
            h.matched_by.sort_by_key(|m| if *m == "words" { 0 } else { 1 });
            h
        })
        .collect();
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.chunk_id.cmp(&b.chunk_id)));
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_query_is_quoted() {
        assert_eq!(fts_query("rimozione plugin", false).unwrap(), "\"rimozione\" \"plugin\"");
        assert_eq!(fts_query("a OR b", true).unwrap(), "\"a\" OR \"OR\" OR \"b\"");
        assert_eq!(fts_query("cerca \"copia di sicurezza\" ora", false).unwrap(), "\"cerca\" \"copia di sicurezza\" \"ora\"");
        assert_eq!(fts_query("NEAR(x y) * ^col:", false).unwrap(), "\"NEAR\" \"x\" \"y\" \"col\"");
        assert!(fts_query(" ;:* ", false).is_none());
    }
}
