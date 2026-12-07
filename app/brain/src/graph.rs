//! Collegamenti del Second Brain (blueprint Fase 7 §3 «Grafo», P7-12): vicini di una voce a uno o
//! due passi, sempre dentro un progetto; conferma o rifiuto di Valerio sui collegamenti dedotti.
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub from: String,
    pub to: String,
    pub origin: String,
    pub confidence: Option<f64>,
    pub method: Option<String>,
    pub verification_state: String,
    pub depth: u8,
}

/// Collegamenti attorno a `node` («item:<id>», «component:<id>»…) fino a `depth` passi (1 o 2),
/// solo del progetto dato. I collegamenti rifiutati non compaiono.
pub fn neighbors(conn: &Connection, project_id: &str, node: &str, depth: u8) -> Result<Vec<Link>> {
    let depth = depth.clamp(1, 2);
    let mut seen_nodes: HashSet<String> = HashSet::from([node.to_string()]);
    let mut frontier = vec![node.to_string()];
    let mut out: Vec<Link> = Vec::new();
    let mut seen_links: HashSet<String> = HashSet::new();
    let mut st = conn.prepare(
        "SELECT id, type, from_ref, to_ref, origin, confidence, method, verification_state FROM knowledge_link
         WHERE project_id = ?1 AND verification_state <> 'rejected' AND (from_ref = ?2 OR to_ref = ?2) ORDER BY created_at, id",
    )?;
    for d in 1..=depth {
        let mut next = Vec::new();
        for n in &frontier {
            let rows = st.query_map(params![project_id, n], |r| {
                Ok(Link { id: r.get(0)?, ty: r.get(1)?, from: r.get(2)?, to: r.get(3)?, origin: r.get(4)?, confidence: r.get(5)?, method: r.get(6)?, verification_state: r.get(7)?, depth: d })
            })?;
            for l in rows {
                let l = l?;
                if !seen_links.insert(l.id.clone()) {
                    continue;
                }
                for x in [&l.from, &l.to] {
                    if seen_nodes.insert(x.clone()) {
                        next.push(x.clone());
                    }
                }
                out.push(l);
            }
        }
        frontier = next;
    }
    Ok(out)
}

/// Valerio conferma o rifiuta un collegamento del progetto.
pub fn set_verification(store: &Store, project_id: &str, link_id: &str, verified: bool) -> Result<()> {
    let found: Option<String> = store.conn().query_row("SELECT origin FROM knowledge_link WHERE id = ?1 AND project_id = ?2", params![link_id, project_id], |r| r.get(0)).optional()?;
    if found.is_none() {
        return Err(AppError::new(ErrorCode::NotFound, "Collegamento non trovato in questo progetto."));
    }
    let state = if verified { "verified" } else { "rejected" };
    store.conn().execute("UPDATE knowledge_link SET verification_state = ?2 WHERE id = ?1", params![link_id, state])?;
    audit_log::append(
        store.conn(),
        store.masker(),
        NewEvent { actor: Actor::User, action: "brain.link.verify", subject_type: Some("knowledge_link"), subject_id: Some(link_id), outcome: Outcome::Ok, details: json!({"state": state, "project_id": project_id}) },
    )?;
    Ok(())
}
