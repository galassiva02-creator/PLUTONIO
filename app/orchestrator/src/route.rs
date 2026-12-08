//! Scelta dei componenti per un bisogno (master §3.4 punti 4–5, §7.1; blueprint Fase 6 §3, tappa 6.1).
//!
//! Senza modello: i candidati sono i componenti **ammessi** (profilo `eligible`) che offrono una capacità
//! richiesta oppure la cui descrizione o le cui parole chiave corrispondono al bisogno. Il **nome** da solo
//! non basta mai (master §3.4: «non presumere che una skill sia adatta solo perché il nome contiene una
//! parola della richiesta»). I componenti non ammessi che corrisponderebbero sono elencati come esclusi,
//! con il motivo. Fra due componenti in conflitto (Fase 3) resta il più pertinente.
use plutonio_core::error::Result;
use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Al massimo tanti candidati per un bisogno.
pub const MAX_CANDIDATES: usize = 12;
const MAX_TEXT_HITS: i64 = 60;

#[derive(Debug, Clone, Default)]
pub struct Need {
    /// Capacità richieste (chiavi del vocabolario), per esempio `review.project`.
    pub capabilities: Vec<String>,
    /// Testo libero del bisogno (già mascherato): solo parole di almeno 4 lettere entrano nella ricerca.
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Candidate {
    pub version_id: String,
    pub name: String,
    pub kind: String,
    pub description: String,
    pub score: f64,
    /// Capacità che corrispondono, con origine (`declared`, `inferred`, `user`).
    pub matched: Vec<(String, String)>,
    pub text_match: bool,
    pub approval: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Excluded {
    pub version_id: String,
    pub name: String,
    pub reasons: Vec<String>,
}

fn words(text: &str) -> Vec<String> {
    let mut set: BTreeSet<String> = BTreeSet::new();
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        let w = w.to_lowercase();
        if w.chars().count() >= 4 {
            set.insert(w);
        }
    }
    set.into_iter().take(24).collect()
}

/// Versioni (ultime, non archiviate) la cui descrizione o le cui parole chiave corrispondono: mai il nome.
fn text_hits(conn: &Connection, text: &str) -> Result<BTreeMap<String, f64>> {
    let ws = words(text);
    if ws.is_empty() {
        return Ok(BTreeMap::new());
    }
    // Ogni parola tra virgolette: nessuna sintassi FTS arriva dal testo; solo le colonne description e tags.
    let query = format!("{{description tags}} : ({})", ws.iter().map(|w| format!("\"{}\"", w.replace('"', ""))).collect::<Vec<_>>().join(" OR "));
    let mut st = conn.prepare(
        "SELECT f.version_id, bm25(component_fts) FROM component_fts f
         JOIN component_version v ON v.id = f.version_id JOIN component c ON c.id = v.component_id
         WHERE component_fts MATCH ?1 AND c.archived_at IS NULL
           AND v.id = (SELECT id FROM component_version WHERE component_id = c.id ORDER BY created_at DESC, id DESC LIMIT 1)
         ORDER BY bm25(component_fts) LIMIT ?2",
    )?;
    let rows = st.query_map(params![query, MAX_TEXT_HITS], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?;
    let mut out = BTreeMap::new();
    for r in rows {
        let (id, rank) = r?;
        // bm25 è negativo: più è basso, più è pertinente. Lo si porta fra 0 e 1.
        out.insert(id, (-rank).max(0.0) / (1.0 + (-rank).max(0.0)));
    }
    Ok(out)
}

fn conflicts(conn: &Connection, a: &str, b: &str) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM edge WHERE type = 'conflicts_with' AND ((from_ref = ?1 AND to_ref = ?2) OR (from_ref = ?2 AND to_ref = ?1))",
        params![a, b],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

/// Candidati per un bisogno, dai profili salvati (vanno calcolati prima con `profile::refresh_all`).
pub fn candidates(conn: &Connection, need: &Need) -> Result<(Vec<Candidate>, Vec<Excluded>)> {
    let wanted: BTreeSet<&str> = need.capabilities.iter().map(String::as_str).collect();
    let hits = text_hits(conn, &need.text)?;
    let mut st = conn.prepare(
        "SELECT p.version_id, p.profile_json, p.eligible, c.name, COALESCE(v.description, '')
         FROM capability_profile p JOIN component_version v ON v.id = p.version_id JOIN component c ON c.id = v.component_id
         WHERE c.archived_at IS NULL
           AND v.id = (SELECT id FROM component_version WHERE component_id = c.id ORDER BY created_at DESC, id DESC LIMIT 1)
         ORDER BY p.version_id",
    )?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? != 0, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let mut found: Vec<Candidate> = vec![];
    let mut excluded: Vec<Excluded> = vec![];
    for (id, json, eligible, name, description) in rows {
        let profile: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
        let mut matched = vec![];
        let mut score = 0.0;
        for e in profile["provides"].as_array().into_iter().flatten() {
            let key = e["key"].as_str().unwrap_or_default();
            if wanted.contains(key) {
                let origin = e["origin"].as_str().unwrap_or("inferred").to_string();
                // Un fatto dichiarato o una correzione di Valerio valgono 1; una deduzione vale la sua confidenza.
                score += if origin == "inferred" { e["confidence"].as_f64().unwrap_or(0.0) } else { 1.0 };
                matched.push((key.to_string(), origin));
            }
        }
        let text = hits.get(&id).copied();
        if matched.is_empty() && text.is_none() {
            continue;
        }
        score += text.unwrap_or(0.0) * 0.5;
        if !eligible {
            let reasons = profile["ineligible_reasons"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
            excluded.push(Excluded { version_id: id, name, reasons });
            continue;
        }
        found.push(Candidate {
            version_id: id,
            name,
            kind: profile["kind"].as_str().unwrap_or_default().into(),
            description: description.chars().take(400).collect(),
            score: (score * 1000.0).round() / 1000.0,
            matched,
            text_match: text.is_some(),
            approval: profile["approval"].as_str().unwrap_or_default().into(),
        });
    }
    found.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal).then(a.version_id.cmp(&b.version_id)));
    // Conflitti: resta il più pertinente, l'altro esce con il motivo (T-05).
    let mut kept: Vec<Candidate> = vec![];
    for c in found {
        if kept.iter().any(|k| conflicts(conn, &k.version_id, &c.version_id).unwrap_or(true)) {
            excluded.push(Excluded { version_id: c.version_id, name: c.name, reasons: vec!["conflict".into()] });
        } else if kept.len() < MAX_CANDIDATES {
            kept.push(c);
        }
    }
    Ok((kept, excluded))
}
