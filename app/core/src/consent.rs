//! Regola generale delle autorizzazioni (D-40, blueprint della Fase 9 §5-quinquies).
//!
//! La persona dà **una volta** il consenso permanente («Prepara tutto»): da lì i componenti previsti
//! (base ed ecosistema, non esclusi) si approvano e si installano senza altre conferme, ma solo se la
//! verifica della Fase 3 non li blocca. Il consenso è un'approvazione dell'utente (`decided_by = 'user'`),
//! si può ritirare, e non copre mai componenti nuovi (caso A) né rimozioni (caso B).
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::store::Store;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

/// `https://github.com/Owner/Repo(.git)(/…)` oppure `owner/repo` → `owner/repo` in minuscolo.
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

/// Per le schede che indicano una sottocartella (`…/tree/<ramo>/<percorso>`), il percorso.
fn subpath(url: &str) -> Option<String> {
    let i = url.find("/tree/")?;
    let rest = &url[i + "/tree/".len()..];
    let (_, path) = rest.split_once('/')?;
    let p = path.trim_matches('/');
    (!p.is_empty()).then(|| p.to_string())
}

/// Il consenso permanente attivo, se c'è.
pub fn active(conn: &Connection) -> Result<Option<Value>> {
    Ok(conn
        .query_row(
            "SELECT id, approval_id, granted_at FROM standing_consent WHERE revoked_at IS NULL ORDER BY granted_at DESC LIMIT 1",
            [],
            |r| Ok(json!({"id": r.get::<_, String>(0)?, "approval_id": r.get::<_, String>(1)?, "granted_at": r.get::<_, String>(2)?})),
        )
        .optional()?)
}

/// La persona avvia la configurazione standard: registra il consenso permanente (una sola volta).
pub fn grant(store: &mut Store) -> Result<Value> {
    if let Some(c) = active(store.conn())? {
        return Ok(c);
    }
    let approval_id = ulid::Ulid::generate().to_string();
    let id = ulid::Ulid::generate().to_string();
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let now: String = tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0))?;
    // L'impronta descrive che cosa si approva: la regola D-40, non un contenuto preciso.
    let hash = crate::store::sha256_hex(b"plutonio:D-40:standing-consent:v1");
    tx.execute(
        "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, conditions, decided_by, decided_at)
         VALUES (?1, 'standing_consent', ?2, ?3, 'approved', 'D-40: configurazione standard in automatico', 'user', ?4)",
        params![approval_id, id, hash, now],
    )?;
    tx.execute("INSERT INTO standing_consent (id, approval_id, granted_at) VALUES (?1, ?2, ?3)", params![id, approval_id, now])?;
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::User,
        action: "consent.standing_granted",
        subject_type: Some("standing_consent"),
        subject_id: Some(&id),
        outcome: Outcome::Ok,
        details: json!({"rule": "D-40", "approval_id": approval_id}),
    })?;
    tx.commit()?;
    Ok(json!({"id": id, "approval_id": approval_id, "granted_at": now}))
}

/// Ritira il consenso: da qui in poi ogni installazione torna a chiedere conferma.
pub fn revoke(store: &mut Store) -> Result<bool> {
    let Some(c) = active(store.conn())? else { return Ok(false) };
    let id = c["id"].as_str().unwrap_or_default().to_string();
    store.conn().execute("UPDATE standing_consent SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1", [&id])?;
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent {
        actor: Actor::User,
        action: "consent.standing_revoked",
        subject_type: Some("standing_consent"),
        subject_id: Some(&id),
        outcome: Outcome::Ok,
        details: json!({"rule": "D-40"}),
    })?;
    Ok(true)
}

/// Voce prevista del ponte con Claude Code (D-38): il plugin `plutonio` che Plutonio genera da sé.
pub const BRIDGE_ID: &str = "plutonio/ponte";

/// Voce prevista del connettore locale `plutonio-brain` verso il Second Brain (D-38).
pub const BRAIN_ID: &str = "plutonio/second-brain";

/// Cartella in cui Plutonio genera il plugin del ponte, dentro i propri dati.
pub fn bridge_dir(data_dir: &std::path::Path) -> std::path::PathBuf {
    data_dir.join("bridge").join("plutonio")
}

pub use plutonio_audit::security::{component_root, declares_fixture, is_fixture_root};

/// Come una versione si lega a una scheda prevista (blueprint 1.1.0 §3, D-54 punto 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    /// Componente coperto dalla scheda: nominato uno per uno in `components`, oppure sotto la
    /// sottocartella della scheda (`…/tree/<ramo>/<percorso>`), oppure il plugin del ponte.
    Named(String),
    /// Parte di un plugin nominato (skill, agent, hook… dentro la sua cartella): viaggia con il plugin.
    Part(String),
    /// Stessa fonte di una scheda sull'intero repository, ma non nominato: resta nel catalogo, non si installa.
    Unnamed(String),
}

impl Match {
    pub fn id(&self) -> &str {
        match self {
            Match::Named(i) | Match::Part(i) | Match::Unnamed(i) => i,
        }
    }
}

/// Un componente nominato in una scheda: tipo, nome, cartella radice nella fonte.
fn named_in(entry: &Value, kind: &str, name: &str, root: &str) -> bool {
    entry["components"].as_array().into_iter().flatten().any(|c| {
        c["kind"].as_str() == Some(kind)
            && c["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name))
            && c["path"].as_str().is_some_and(|p| !p.split('/').any(|s| s == "..") && component_root(p) == root)
    })
}

/// La scheda prevista (non esclusa) a cui appartiene questa versione, se c'è: `Named` o `Part`.
/// Una scheda sull'intero repository copre **solo** i componenti nominati in `components` (D-54 punto 4).
pub fn expected_for(conn: &Connection, version_id: &str) -> Result<Option<String>> {
    Ok(match expected_match(conn, version_id)? {
        Some(Match::Named(id)) | Some(Match::Part(id)) => Some(id),
        _ => None,
    })
}

/// Il legame completo fra una versione e le schede previste (blueprint 1.1.0 §3).
pub fn expected_match(conn: &Connection, version_id: &str) -> Result<Option<Match>> {
    type Row = (Option<String>, String, String, String, Option<String>, Option<String>, Option<String>);
    let row: Option<Row> = conn
        .query_row(
            "SELECT s.url, COALESCE(c.path_in_source, ''), c.component_type, c.name, p.component_type, p.name, p.path_in_source
             FROM component_version v JOIN component c ON c.id = v.component_id
             LEFT JOIN source_repository s ON s.id = c.source_repository_id
             LEFT JOIN component p ON p.id = c.parent_component_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .optional()?;
    let Some((Some(url), path, kind, name, pkind, pname, ppath)) = row else { return Ok(None) };
    // Il plugin del ponte: viene solo dalla cartella dei dati di Plutonio (scritta da Plutonio stesso).
    if let Some(db) = conn.path().filter(|p| !p.is_empty()) {
        if let Some(data) = std::path::Path::new(db).parent() {
            let same = |a: &std::path::Path, b: &std::path::Path| match (a.canonicalize(), b.canonicalize()) {
                (Ok(x), Ok(y)) => x == y,
                _ => false,
            };
            if same(std::path::Path::new(&url), &bridge_dir(data)) {
                let ok: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM expected_component WHERE id = ?1 AND excluded = 0)", [BRIDGE_ID], |r| r.get(0))?;
                return Ok(ok.then(|| Match::Named(BRIDGE_ID.to_string())));
            }
        }
    }
    let Some(key) = repo_key(&url) else { return Ok(None) };
    let root = component_root(&path);
    let mut stmt = conn.prepare("SELECT id, entry_json FROM expected_component WHERE excluded = 0 ORDER BY id")?;
    let rows: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
    // La scheda più precisa vince: una scheda su una sottocartella (`…/plugins/plugin-dev`) prima di quella
    // sull'intero repository. Una scheda di tipo «marketplace» non copre i suoi plugin: sono un elenco da
    // cui si sceglie uno per uno (caso A), non componenti previsti.
    let mut best: Option<(usize, Match, bool)> = None;
    for (id, entry) in rows {
        let entry: Value = serde_json::from_str(&entry).unwrap_or(Value::Null);
        let Some(u) = entry["source"]["url"].as_str() else { continue };
        if repo_key(u).as_deref() != Some(key.as_str()) {
            continue;
        }
        // Una scheda solo di riferimento (anche tolta dal pacchetto standard, D-48) non copre nulla.
        let catalog_only = entry["technical_type"] == "marketplace" || entry["install_mode"] == "reference_only";
        let (depth, m) = match subpath(u) {
            Some(sp) if !(path == sp || path.starts_with(&format!("{sp}/"))) => continue,
            Some(sp) => (sp.len() + 2, Match::Named(id.clone())),
            None => {
                // Scheda sull'intero repository: solo i componenti nominati e le parti dei plugin nominati.
                if named_in(&entry, &kind, &name, &root) {
                    (1, Match::Named(id.clone()))
                } else if let (Some(pk), Some(pn), Some(pp)) = (&pkind, &pname, &ppath) {
                    if pk == "plugin" && named_in(&entry, pk, pn, &component_root(pp)) {
                        (1, Match::Part(id.clone()))
                    } else {
                        (0, Match::Unnamed(id.clone()))
                    }
                } else {
                    (0, Match::Unnamed(id.clone()))
                }
            }
        };
        if best.as_ref().is_none_or(|(d, _, _)| depth > *d) {
            best = Some((depth, m, catalog_only));
        }
    }
    Ok(match best {
        Some((_, _, true)) => None,
        Some((_, m, false)) => Some(m),
        None => None,
    })
}

/// Versione di Plutonio in esecuzione (tutti i crate hanno la stessa versione).
pub const PLUTONIO_VERSION: &str = env!("CARGO_PKG_VERSION");

/// `a < b` fra versioni `x.y.z` (parti mancanti o non numeriche valgono 0).
pub fn version_lt(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> { v.trim().split('.').map(|p| p.parse::<u64>().unwrap_or(0)).chain(std::iter::repeat(0)).take(3).collect() };
    parse(a) < parse(b)
}

fn full_commit(c: &str) -> bool {
    c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Perché una scheda della base **non** si installa né si aggiorna adesso (blueprint 1.2.0 §4, D-58), o `None`.
/// - `rollout`: la voce arriva con una versione di Plutonio successiva; fino ad allora resta una scheda.
/// - `s08`: plugin o skill presi da GitHub senza commit intero o con licenza sconosciuta (prova S-08).
/// - `level`: livello «SPECIALISTICO» (su richiesta) o «ESCLUSO»: fuori dalla configurazione standard.
/// Le voci già installate non si toccano: chi chiama decide che cosa fare di quelle (nessuna rimozione).
pub fn entry_gate(entry: &Value, app_version: &str) -> Option<(&'static str, String)> {
    if entry["install_mode"] == "reference_only" {
        return None;
    }
    // Livelli del catalogo (approvazioni 7, 8, 14): «su richiesta» ed «escluso» non entrano con la configurazione
    // standard; una voce già installata resta dov'è (la proposta di toglierla arriva con la 1.3.0, caso B).
    match entry["level"].as_str() {
        Some("ESCLUSO") => return Some(("level", "Escluso dalla nuova base: non si installa. Se è già installato resta com'è; la proposta di toglierlo arriva con Plutonio 1.3.0.".into())),
        Some("SPECIALISTICO") => return Some(("level", "Su richiesta: non fa parte della configurazione standard, si installa solo se lo chiedi.".into())),
        _ => {}
    }
    // 1.6.0 (D-62): le voci Avanzate dei passi 1.6 e successivi arrivano con i moduli (scheda «Moduli», per tutto
    // Claude Code o per un progetto), mai con la configurazione standard né con «Ripara».
    if entry["level"] == "AVANZATO" && entry["rollout"].as_str().is_some_and(|r| !version_lt(r, "1.6.0")) {
        return Some(("module", "Fa parte dei moduli Avanzati: si accende dalla scheda «Moduli», solo dove serve.".into()));
    }
    if let Some(r) = entry["rollout"].as_str().filter(|r| version_lt(app_version, r)) {
        return Some(("rollout", format!("Arriva con Plutonio {r}: fino ad allora resta una scheda, non si installa.")));
    }
    if matches!(entry["install_mode"].as_str(), Some("claude_plugin") | Some("skill_folder")) {
        let commit = entry["source"]["commit"].as_str().unwrap_or("unknown");
        let license = entry["license"].as_str().unwrap_or("unknown").trim();
        if !full_commit(commit) {
            return Some(("s08", "Manca il commit intero della versione da installare (regola S-08): non si installa né si aggiorna finché non è fissato.".into()));
        }
        if license.is_empty() || license.eq_ignore_ascii_case("unknown") {
            return Some(("s08", "Licenza sconosciuta (regola S-08): non si installa né si aggiorna finché non è verificata.".into()));
        }
    }
    None
}

/// La scheda prevista di una versione e il suo blocco (`entry_gate`), se ce n'è uno.
pub fn gate_for_version(conn: &Connection, version_id: &str, app_version: &str) -> Result<Option<(String, &'static str, String)>> {
    let Some(exp) = expected_for(conn, version_id)? else { return Ok(None) };
    if exp == BRIDGE_ID || exp == BRAIN_ID {
        return Ok(None);
    }
    let entry: Option<String> = conn.query_row("SELECT entry_json FROM expected_component WHERE id = ?1", [&exp], |r| r.get(0)).optional()?;
    let entry: Value = entry.and_then(|e| serde_json::from_str(&e).ok()).unwrap_or(Value::Null);
    Ok(entry_gate(&entry, app_version).map(|(code, why)| (exp, code, why)))
}

/// Commit fissato della scheda (`None` se `unknown` o assente).
pub fn pinned_commit(conn: &Connection, expected_id: &str) -> Result<Option<String>> {
    let entry: Option<String> = conn.query_row("SELECT entry_json FROM expected_component WHERE id = ?1", [expected_id], |r| r.get(0)).optional()?;
    let entry: Value = entry.and_then(|e| serde_json::from_str(&e).ok()).unwrap_or(Value::Null);
    Ok(entry["source"]["commit"].as_str().filter(|c| *c != "unknown" && !c.is_empty()).map(str::to_string))
}

/// Vero se la versione è un file di prova: radice sotto una cartella di prova, di esempio, di cache o
/// nascosta, oppure plugin che si dichiara di prova (blueprint 1.1.0 §5.1). Mai installabile.
pub fn is_fixture_version(conn: &Connection, version_id: &str) -> Result<bool> {
    let row: Option<(String, String, String, String, Option<String>)> = conn
        .query_row(
            "SELECT COALESCE(c.path_in_source, ''), c.component_type, c.name, COALESCE(v.description, ''), p.path_in_source
             FROM component_version v JOIN component c ON c.id = v.component_id
             LEFT JOIN component p ON p.id = c.parent_component_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?;
    let Some((path, kind, name, description, parent)) = row else { return Ok(false) };
    Ok(is_fixture_root(&component_root(&path))
        || parent.is_some_and(|p| is_fixture_root(&component_root(&p)))
        || (kind == "plugin" && declares_fixture(&name, &description)))
}

/// Ritira le approvazioni da consenso legate a una scheda (voce tolta dalla base): da qui il componente
/// torna a chiedere il sì. Restituisce quante.
pub fn retire_grants(conn: &Connection, masker: &crate::mask::Masker, expected_id: &str) -> Result<usize> {
    let versions: Vec<String> = {
        let mut q = conn.prepare("SELECT version_id FROM standing_grant WHERE expected_id = ?1")?;
        let r = q.query_map([expected_id], |r| r.get(0))?.collect::<std::result::Result<Vec<String>, _>>()?;
        r
    };
    for v in &versions {
        conn.execute("DELETE FROM standing_grant WHERE version_id = ?1", [v])?;
        audit_log::append(conn, masker, NewEvent {
            actor: Actor::Plutonio,
            action: "consent.grant_retired",
            subject_type: Some("component_version"),
            subject_id: Some(v),
            outcome: Outcome::Ok,
            details: json!({"rule": "D-54", "expected_id": expected_id}),
        })?;
    }
    Ok(versions.len())
}

/// Vero se la versione ha un'approvazione da consenso permanente ancora attivo.
pub fn granted(conn: &Connection, version_id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM standing_grant g JOIN standing_consent c ON c.id = g.consent_id WHERE g.version_id = ?1 AND c.revoked_at IS NULL",
            [version_id],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Approva senza altre conferme una versione prevista, se il consenso permanente è attivo e la verifica
/// non la blocca. Restituisce l'esito: `approved`, oppure il motivo per cui non lo è (nulla cambia).
pub fn auto_approve(store: &mut Store, version_id: &str) -> Result<Value> {
    let Some(consent) = active(store.conn())? else {
        return Ok(json!({"approved": false, "reason": "no_consent"}));
    };
    // Un file di prova non si approva mai, nemmeno se la scheda lo nominasse (blueprint 1.1.0 §5.1).
    if is_fixture_version(store.conn(), version_id)? {
        let masker = store.masker().clone();
        audit_log::append(store.conn(), &masker, NewEvent {
            actor: Actor::Plutonio,
            action: "component.auto_decided",
            subject_type: Some("component_version"),
            subject_id: Some(version_id),
            outcome: Outcome::Denied,
            details: json!({"rule": "D-40", "reason": "fixture_root"}),
        })?;
        return Ok(json!({"approved": false, "reason": "fixture_root",
            "message": "È un file di prova del suo repository (cartella di prova, di esempio, di cache o nascosta): Plutonio non lo installa mai."}));
    }
    // Solo i componenti nominati uno per uno nella base (D-54 punto 4); le parti viaggiano col loro plugin.
    let expected = match expected_match(store.conn(), version_id)? {
        Some(Match::Named(id)) => id,
        Some(Match::Part(id)) | Some(Match::Unnamed(id)) => {
            return Ok(json!({"approved": false, "reason": "not_named", "expected_id": id,
                "message": "Non nominato nella base: resta nel catalogo, non si installa."}));
        }
        // Caso A: un componente nuovo, fuori dalla base, chiede sempre il sì.
        None => return Ok(json!({"approved": false, "reason": "not_expected"})),
    };
    let preview = crate::verify::decide_preview(store, version_id)?;
    let state = preview["state"].as_str().unwrap_or("").to_string();
    // Regole S-08 e `rollout` (blueprint 1.2.0 §4): nessuna approvazione automatica nuova.
    if let Some((_, code, why)) = gate_for_version(store.conn(), version_id, PLUTONIO_VERSION)? {
        return Ok(json!({"approved": false, "reason": match code { "rollout" => "rollout", "level" | "module" => "not_standard", _ => "no_pinned_commit" }, "rule": code, "expected_id": expected, "message": why}));
    }
    // Voce senza commit fissato: nessuna approvazione automatica nuova (blueprint 1.1.0 §3).
    if expected != BRIDGE_ID && pinned_commit(store.conn(), &expected)?.is_none() {
        return Ok(json!({"approved": false, "reason": "no_pinned_commit", "expected_id": expected,
            "message": "La voce della base non ha un commit fissato: nessuna approvazione automatica, serve il tuo sì."}));
    }
    if matches!(state.as_str(), "approved" | "restricted") {
        record_grant(store, version_id, &consent, &expected, None)?;
        return Ok(json!({"approved": true, "already": true, "expected_id": expected}));
    }
    if state == "rejected" {
        return Ok(json!({"approved": false, "reason": "rejected_by_user", "expected_id": expected}));
    }
    if let Some(code) = preview["blocked_reason"]["code"].as_str() {
        let masker = store.masker().clone();
        audit_log::append(store.conn(), &masker, NewEvent {
            actor: Actor::Plutonio,
            action: "component.auto_decided",
            subject_type: Some("component_version"),
            subject_id: Some(version_id),
            outcome: Outcome::Denied,
            details: json!({"rule": "D-40", "reason": code, "expected_id": expected}),
        })?;
        return Ok(json!({"approved": false, "reason": code, "expected_id": expected,
            "message": preview["blocked_reason"]["message"].clone()}));
    }
    let hash = preview["plan_hash"].as_str().unwrap_or_default().to_string();
    let r = crate::verify::decide(store, version_id, &hash, "approved", None)?;
    let approval_id = r["approval_id"].as_str().map(str::to_string);
    record_grant(store, version_id, &consent, &expected, approval_id)?;
    Ok(json!({"approved": true, "expected_id": expected, "approval_id": r["approval_id"]}))
}

fn record_grant(store: &mut Store, version_id: &str, consent: &Value, expected: &str, approval_id: Option<String>) -> Result<()> {
    let approval_id = match approval_id {
        Some(a) => a,
        None => store
            .conn()
            .query_row(
                "SELECT id FROM approval WHERE subject_type = 'component_version' AND subject_id = ?1 AND decision IN ('approved','restricted') ORDER BY decided_at DESC LIMIT 1",
                [version_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::new(ErrorCode::ApprovalRequired, "Approvazione non trovata."))?,
    };
    let masker = store.masker().clone();
    let tx = store.conn_mut().transaction()?;
    let n = tx.execute(
        "INSERT OR IGNORE INTO standing_grant (version_id, consent_id, expected_id, approval_id, granted_at)
         VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![version_id, consent["id"].as_str(), expected, approval_id],
    )?;
    if n == 0 {
        tx.execute(
            "UPDATE standing_grant SET consent_id = ?2, expected_id = ?3, approval_id = ?4 WHERE version_id = ?1",
            params![version_id, consent["id"].as_str(), expected, approval_id],
        )?;
    }
    audit_log::append(&tx, &masker, NewEvent {
        actor: Actor::Plutonio,
        action: "component.auto_decided",
        subject_type: Some("component_version"),
        subject_id: Some(version_id),
        outcome: Outcome::Ok,
        details: json!({"rule": "D-40", "consent_id": consent["id"], "expected_id": expected, "approval_id": approval_id}),
    })?;
    tx.commit()?;
    Ok(())
}
