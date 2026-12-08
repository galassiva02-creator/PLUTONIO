//! Passi 4–6 del blueprint della Fase 4, §4: candidati dal catalogo (senza modello), piano
//! (con il modello, poi controllato da Plutonio), conferma della persona.
use crate::session::{fence, model_error, Builder, View};
use crate::{prompts, schemas};
use plutonio_core::audit_log::now_utc;
use plutonio_core::{AppError, ErrorCode};
use plutonio_model::{ModelError, Outcome, Step};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};

type Result<T> = std::result::Result<T, AppError>;

/// Tipi che il Builder può riusare: solo istruzioni, come quelli che genera (G-03).
pub const REUSABLE_KINDS: [&str; 3] = ["skill", "agent", "command"];
const MAX_HITS: usize = 40;
const MAX_ELIGIBLE: usize = 12;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Candidate {
    pub version_id: String,
    pub name: String,
    pub kind: String,
    pub description: String,
    pub decision: String,
    pub limits: Vec<String>,
    pub license: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Excluded {
    pub version_id: String,
    pub reason: &'static str,
    pub detail: String,
}

/// Parole di ricerca: quelle proposte nella specifica più quelle del titolo e dell'obiettivo.
fn terms(spec: &Value) -> Vec<String> {
    let mut words: BTreeSet<String> = BTreeSet::new();
    let mut add = |text: &str| {
        for w in text.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
            let w = w.to_lowercase();
            if w.chars().count() >= 4 {
                words.insert(w);
            }
        }
    };
    for t in spec["search_terms"].as_array().into_iter().flatten() {
        add(t.as_str().unwrap_or(""));
    }
    add(spec["title"].as_str().unwrap_or(""));
    add(spec["goal"].as_str().unwrap_or(""));
    words.into_iter().take(24).collect()
}

/// Ricerca dei candidati senza modello (blueprint §3): testo, decisione di Valerio, esito della
/// verifica, tipo, codice eseguibile, licenza, conflitti.
pub fn find_candidates(conn: &rusqlite::Connection, spec: &Value) -> Result<(Vec<Candidate>, Vec<Excluded>)> {
    let words = terms(spec);
    if words.is_empty() {
        return Ok((vec![], vec![]));
    }
    // Ogni parola tra virgolette: nessuna sintassi FTS arriva dal testo; «OR» allarga la ricerca.
    let query = words.iter().map(|w| format!("\"{}\"", w.replace('"', ""))).collect::<Vec<_>>().join(" OR ");
    let mut st = conn
        .prepare(
            "SELECT v.id, c.name, c.component_type, v.description, v.state, v.license_value, v.has_executable_surface,
                    (SELECT a.outcome FROM audit_result a WHERE a.version_id = v.id AND a.stale = 0 ORDER BY a.created_at DESC, a.id DESC LIMIT 1),
                    (SELECT a.redistribution FROM audit_result a WHERE a.version_id = v.id AND a.stale = 0 ORDER BY a.created_at DESC, a.id DESC LIMIT 1),
                    (SELECT p.conditions FROM approval p WHERE p.subject_type = 'component_version' AND p.subject_id = v.id ORDER BY p.decided_at DESC, p.id DESC LIMIT 1)
             FROM component_fts f
             JOIN component_version v ON v.id = f.version_id
             JOIN component c ON c.id = v.component_id
             WHERE component_fts MATCH ?1 AND c.archived_at IS NULL
               AND v.id = (SELECT id FROM component_version WHERE component_id = c.id ORDER BY created_at DESC, id DESC LIMIT 1)
             ORDER BY bm25(component_fts) LIMIT ?2",
        )
        .map_err(AppError::storage)?;
    let rows = st
        .query_map(params![query, MAX_HITS as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })
        .map_err(AppError::storage)?;
    let mut eligible: Vec<Candidate> = Vec::new();
    let mut excluded: Vec<Excluded> = Vec::new();
    for row in rows {
        let (id, name, kind, description, state, license, exec, outcome, redistribution, conditions) = row.map_err(AppError::storage)?;
        let out = |reason: &'static str, detail: String| Excluded { version_id: id.clone(), reason, detail };
        let ex = if outcome.as_deref() == Some("blocked") {
            Some(out("blocked", format!("«{name}» è bloccato dalla verifica.")))
        } else if !matches!(state.as_str(), "approved" | "restricted") {
            Some(out("not_approved", format!("«{name}» non è approvato da te.")))
        } else if !REUSABLE_KINDS.contains(&kind.as_str()) {
            Some(out("unsupported_kind", format!("«{name}» è di tipo {kind}: «Crea» riusa solo skill, agenti e comandi.")))
        } else if exec != 0 {
            Some(out("executes_code", format!("«{name}» contiene parti che eseguono codice.")))
        } else if license == "unknown" || redistribution.as_deref() == Some("blocked") || redistribution.is_none() {
            Some(out("license", format!("«{name}»: licenza {license}, non si può copiare nel pacchetto.")))
        } else {
            None
        };
        match ex {
            Some(e) => excluded.push(e),
            None => eligible.push(Candidate {
                version_id: id.clone(),
                name,
                kind,
                description: description.chars().take(400).collect(),
                decision: state,
                limits: conditions.into_iter().filter(|c| !c.trim().is_empty()).collect(),
                license,
            }),
        }
    }
    // Conflitti: si tiene il candidato più pertinente, l'altro esce con il motivo (T-05).
    let mut kept: Vec<Candidate> = Vec::new();
    for c in eligible {
        let clash = kept.iter().find(|k| conflicts(conn, &k.version_id, &c.version_id).unwrap_or(true)).map(|k| k.name.clone());
        match clash {
            Some(other) => excluded.push(Excluded { version_id: c.version_id.clone(), reason: "conflict", detail: format!("«{}» è in conflitto con «{other}».", c.name) }),
            None if kept.len() < MAX_ELIGIBLE => kept.push(c),
            None => {}
        }
    }
    excluded.truncate(50);
    Ok((kept, excluded))
}

pub fn conflicts(conn: &rusqlite::Connection, a: &str, b: &str) -> Result<bool> {
    let n: i64 = conn
        .query_row(
            "SELECT count(*) FROM edge WHERE type = 'conflicts_with' AND ((from_ref = ?1 AND to_ref = ?2) OR (from_ref = ?2 AND to_ref = ?1))",
            params![a, b],
            |r| r.get(0),
        )
        .map_err(AppError::storage)?;
    Ok(n > 0)
}

/// Schema per il modello: solo le scelte, con gli identificativi ammessi elencati.
fn plan_schema_for_model(ids: &[String]) -> Value {
    let full = schemas::parse(schemas::BUILD_PLAN);
    let p = &full["properties"];
    let reuse_item = if ids.is_empty() {
        json!({"type":"object","additionalProperties":false,"required":["version_id","role"],"properties":{"version_id":{"type":"string"},"role":{"type":"string"}}})
    } else {
        json!({"type":"object","additionalProperties":false,"required":["version_id","role"],
               "properties":{"version_id":{"enum": ids},"role":{"type":"string","minLength":1,"maxLength":300}}})
    };
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["mode", "rationale", "reuse", "generate", "limits"],
        "properties": {
            "mode": p["mode"],
            "rationale": p["rationale"],
            "reuse": {"type": "array", "maxItems": if ids.is_empty() { 0 } else { 20 }, "items": reuse_item},
            "generate": p["generate"],
            "limits": p["limits"],
        }
    })
}

impl Builder<'_> {
    fn spec_of(&self, session_id: &str) -> Result<(String, Value)> {
        let row: Option<(String, String)> = self
            .conn
            .query_row(
                "SELECT id, spec_json FROM build_spec WHERE session_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 1",
                [session_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(AppError::storage)?;
        let (id, text) = row.ok_or_else(|| AppError::new(ErrorCode::InvalidTransition, "La richiesta non è ancora chiara: rispondi alle domande."))?;
        Ok((id, serde_json::from_str(&text).unwrap_or_default()))
    }

    /// Passi 4–5: candidati e piano. La persona lo legge e lo conferma con [`Builder::confirm_plan`].
    pub fn plan(&self, session_id: &str) -> Result<View> {
        if self.status(session_id)? != "spec_ready" {
            return Err(AppError::new(ErrorCode::InvalidTransition, "Prima di preparare il piano, la richiesta deve essere chiara: rispondi alle domande."));
        }
        let (spec_id, spec) = self.spec_of(session_id)?;
        let (candidates, excluded) = find_candidates(self.conn, &spec)?;
        self.set_status(session_id, "planning")?;
        let listing: Vec<Value> = candidates
            .iter()
            .map(|c| json!({"id": c.version_id, "tipo": c.kind, "nome": fence(&c.name), "descrizione": fence(&c.description), "limiti_scritti_dalla_persona": c.limits.iter().map(|l| fence(l)).collect::<Vec<_>>()}))
            .collect();
        let prompt = format!(
            "Specifica:\n<dati>{}</dati>\n\nComponenti approvati nel catalogo ({}):\n<dati>{}</dati>\n\nScegli la modalità e prepara il piano.",
            fence(&spec.to_string()),
            candidates.len(),
            fence(&Value::Array(listing).to_string())
        );
        let ids: Vec<String> = candidates.iter().map(|c| c.version_id.clone()).collect();
        let reply = self.call_checked(session_id, Step::Plan, prompts::PLAN, &prompt, plan_schema_for_model(&ids), &plan_schema_for_model(&ids).to_string())?;

        // Plutonio completa e controlla: solo candidati ammessi, nessun doppione, nessun conflitto.
        let mut reuse = Vec::new();
        let mut seen = HashSet::new();
        for r in reply["reuse"].as_array().into_iter().flatten() {
            let id = r["version_id"].as_str().unwrap_or("");
            let Some(c) = candidates.iter().find(|c| c.version_id == id) else {
                return Err(self.fail(session_id, model_error(&ModelError::new(Outcome::SchemaError, "Il piano proposto usa un componente che non è fra quelli ammessi.", id.to_string()))));
            };
            if !seen.insert(id.to_string()) {
                continue;
            }
            reuse.push(json!({"version_id": c.version_id, "name": c.name.chars().take(120).collect::<String>(), "role": r["role"], "decision": c.decision, "limits": c.limits, "license": c.license}));
        }
        let chosen: Vec<&str> = reuse.iter().filter_map(|r| r["version_id"].as_str()).collect();
        for (i, a) in chosen.iter().enumerate() {
            for b in &chosen[i + 1..] {
                if conflicts(self.conn, a, b)? {
                    return Err(self.fail(session_id, AppError::new(ErrorCode::DecisionBlocked, "Il piano unirebbe due componenti in conflitto: non si può comporre.")));
                }
            }
        }
        let mut limits: Vec<Value> = reply["limits"].as_array().cloned().unwrap_or_default();
        for c in candidates.iter().filter(|c| chosen.contains(&c.version_id.as_str())) {
            for l in &c.limits {
                limits.push(json!(format!("Limite scritto da te per «{}»: {}", c.name, l).chars().take(300).collect::<String>()));
            }
        }
        limits.push(json!("La prova del pacchetto è strutturale: non verifica che Claude usi bene le istruzioni in una conversazione."));
        limits.truncate(10);
        let id = ulid::Ulid::generate().to_string();
        let now = now_utc(self.conn)?;
        let plan = json!({
            "schema_version": "0.1",
            "id": id,
            "spec_id": spec_id,
            "mode": reply["mode"],
            "rationale": reply["rationale"],
            "reuse": reuse,
            "generate": reply["generate"],
            "excluded": excluded.iter().map(|e| json!({"version_id": e.version_id, "reason": e.reason, "detail": e.detail.chars().take(300).collect::<String>()})).collect::<Vec<_>>(),
            "limits": limits,
            "created_at": now,
        });
        if let Err(why) = schemas::check(schemas::BUILD_PLAN, &plan) {
            // Per esempio «ibrido» senza parti da generare: il piano non è coerente.
            return Err(self.fail(session_id, model_error(&ModelError::new(Outcome::SchemaError, "Il piano proposto non è coerente.", why))));
        }
        self.conn
            .execute(
                "INSERT INTO build_plan (id, spec_id, mode, plan_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, spec_id, plan["mode"].as_str().unwrap_or(""), plan.to_string(), now],
            )
            .map_err(AppError::storage)?;
        self.set_status(session_id, "plan_ready")?;
        Ok(View::PlanReady { session_id: session_id.to_string(), plan_id: id, plan, candidates: candidates.len() })
    }

    /// Passo 6: la persona preme «Costruisci».
    pub fn confirm_plan(&self, session_id: &str, plan_id: &str) -> Result<()> {
        if self.status(session_id)? != "plan_ready" {
            return Err(AppError::new(ErrorCode::InvalidTransition, "Non c'è un piano da confermare."));
        }
        let now = now_utc(self.conn)?;
        let n = self
            .conn
            .execute(
                "UPDATE build_plan SET confirmed_at = ?1 WHERE id = ?2 AND confirmed_at IS NULL
                   AND spec_id IN (SELECT id FROM build_spec WHERE session_id = ?3)",
                params![now, plan_id, session_id],
            )
            .map_err(AppError::storage)?;
        if n != 1 {
            return Err(AppError::new(ErrorCode::NotFound, "Piano non trovato o già confermato."));
        }
        Ok(())
    }
}
