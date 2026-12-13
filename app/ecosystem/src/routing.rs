//! `routing.json` (blueprint 1.2.0 §5, `nuova-architettura/06-architettura-orchestratore.md` §6): la tabella «quando
//! usare cosa» come dato, unica fonte per l'orchestratore, l'indizio H5 (1.5.0) e le prove.
//!
//! Nella 1.2.0 la tabella è quella decisa con Valerio il 2026-12-11 (D-52, D-53), tradotta una volta da `routes.rs`
//! nel modello `seed/routing-template.json`: stessi settori, stesse righe, stesso ordine. Il generatore la controlla
//! contro la base, toglie ciò che su questo computer non è pronto e scrive `routing.json` nella cartella dei dati di
//! Plutonio. Claude Code non cambia: il testo del ponte resta identico (T-66). I settori nuovi del catalogo entrano
//! con la 1.4.0.
//!
//! Campi in più rispetto a §6.3, usati per rendere la tabella com'è oggi: `sectors[].skills[].with` (componenti «se
//! serve, anche») e `always[]` (componenti sempre attivi, D-53: `scope`, `source`, `how`).
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use serde_json::{json, Value};

pub const TEMPLATE: &str = include_str!("../seed/routing-template.json");
pub const FILE: &str = "routing.json";
const BASE: &str = include_str!("../../core/seed/ecosystem-base.json");
/// La base inclusa nell'app (per le prove del ponte).
pub const BASE_TEXT: &str = BASE;
const LANES: [&str; 2] = ["quick", "full"];
const PLANNER_IF: [&str; 4] = ["specialisti>=2", "settori>=2", "passi>5", "dipendenze"];
const STOPS: [&str; 3] = ["distruttiva", "sicurezza", "esterna"];
/// Agenti del plugin `plutonio` generato (bridge.rs).
pub const AGENTS: [&str; 6] = ["plutonio:pianificatore", "plutonio:revisore", "plutonio:sviluppatore", "plutonio:frontend", "plutonio:ricercatore", "plutonio:debugger"];

pub fn template() -> Value {
    serde_json::from_str(TEMPLATE).expect("routing-template.json valido")
}

fn kebab(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !s.starts_with('-') && !s.ends_with('-')
}

fn iso_utc(s: &str) -> bool {
    // AAAA-MM-GGThh:mm:ss[.frazione]Z
    let b = s.as_bytes();
    s.len() >= 20 && s.ends_with('Z') && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && b[13] == b':' && b[16] == b':'
        && [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18].iter().all(|&i| b[i].is_ascii_digit())
}

/// Controlli di forma (RT-01, §6.6): restituisce un errore per ogni regola violata, in italiano.
pub fn validate(doc: &Value) -> Vec<String> {
    let mut e = vec![];
    if doc["schema_version"] != "1.0" {
        e.push("schema_version deve essere \"1.0\"".to_string());
    }
    let gf = &doc["generated_from"];
    if !gf.is_object() || !gf["base_file"].is_string() || !gf["base_sha256"].as_str().is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
        e.push("manca generated_from (base_file e base_sha256 di 64 cifre esadecimali)".into());
    }
    if !doc["generated_at"].as_str().is_some_and(iso_utc) {
        e.push("generated_at non è una data-ora ISO in UTC".into());
    }
    let modules: Vec<&str> = doc["modules_on"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if !modules.contains(&"standard") {
        e.push("modules_on non contiene \"standard\"".into());
    }
    let q = &doc["lanes"]["quick"];
    if q["planner"] != false || !q["max_agents"].as_u64().is_some_and(|n| n <= 1) || !q["max_questions"].as_u64().is_some_and(|n| n <= 1) {
        e.push("lanes.quick: planner deve essere false, max_agents e max_questions al massimo 1".into());
    }
    let f = &doc["lanes"]["full"];
    let planner_if_ok = f["planner_if"].as_array().is_some_and(|a| !a.is_empty() && a.iter().all(|c| c.as_str().is_some_and(|c| PLANNER_IF.contains(&c))));
    if !f["max_questions"].as_u64().is_some_and(|n| n <= 3)
        || !f["max_parallel_readers"].as_u64().is_some_and(|n| n <= 3)
        || !f["max_review_rounds"].as_u64().is_some_and(|n| n <= 2)
        || !planner_if_ok
    {
        e.push("lanes.full: max_questions ≤ 3, max_parallel_readers ≤ 3, max_review_rounds ≤ 2 e planner_if con condizioni ammesse".into());
    }
    let g = &f["grilling"];
    if !g.is_null() && (!g["skill"].as_str().is_some_and(|s| s.contains(':')) || !g["max_questions"].as_u64().is_some_and(|n| (1..=5).contains(&n))) {
        e.push("lanes.full.grilling: skill «plugin:skill» e max_questions da 1 a 5".into());
    }
    let risks = doc["risk_rules"].as_array().cloned().unwrap_or_default();
    if risks.is_empty() {
        e.push("risk_rules è vuoto".into());
    }
    for r in &risks {
        let ok = r["id"].as_str().is_some_and(kebab)
            && r["hint_terms"].as_array().is_some_and(|a| !a.is_empty())
            && r["stop_condition"].as_str().is_some_and(|s| STOPS.contains(&s))
            && r["effect"] == "full+conferma";
        if !ok {
            e.push(format!("regola di rischio non valida: {}", r["id"]));
        }
    }
    let sectors = doc["sectors"].as_array().cloned().unwrap_or_default();
    if sectors.is_empty() {
        e.push("sectors è vuoto".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for s in &sectors {
        let id = s["id"].as_str().unwrap_or("");
        if !kebab(id) {
            e.push(format!("settore «{id}»: id solo minuscole, cifre e trattini"));
        }
        if !ids.insert(id.to_string()) {
            e.push(format!("settore «{id}» ripetuto"));
        }
        if !s["label"].as_str().is_some_and(|l| !l.is_empty()) {
            e.push(format!("settore «{id}»: manca label"));
        }
        if !s["module"].as_str().is_some_and(|m| modules.contains(&m)) {
            e.push(format!("settore «{id}»: il modulo {} non è in modules_on", s["module"]));
        }
        if !s["reference"].as_str().is_some_and(|r| !r.is_empty() && !r.contains("..") && !r.starts_with('/')) {
            e.push(format!("settore «{id}»: reference non valido"));
        }
        if !s["hint_terms"].as_array().is_some_and(|a| a.len() >= 3) {
            e.push(format!("settore «{id}»: hint_terms deve avere almeno 3 parole"));
        }
        if !s["default_lane"].as_str().is_some_and(|l| LANES.contains(&l)) {
            e.push(format!("settore «{id}»: default_lane deve essere quick o full"));
        }
        for a in s["specialists"].as_array().cloned().unwrap_or_default() {
            if !a.as_str().is_some_and(|a| AGENTS.contains(&a)) {
                e.push(format!("settore «{id}»: l'agente {a} non esiste nel plugin plutonio"));
            }
        }
        if !s["specialists"].is_array() || !s["mcp"].is_array() {
            e.push(format!("settore «{id}»: specialists e mcp devono essere elenchi (anche vuoti)"));
        }
        for k in s["skills"].as_array().cloned().unwrap_or_default() {
            if !k["name"].is_string() || !k["source"].is_string() || !k["when"].is_string() || !k["not_when"].is_string() {
                e.push(format!("settore «{id}»: la voce {} deve avere name, source, when e not_when", k["name"]));
            }
        }
        if !s["checks"].as_array().is_some_and(|a| !a.is_empty()) {
            e.push(format!("settore «{id}»: checks vuoto"));
        }
        if !s["never"].is_array() {
            e.push(format!("settore «{id}»: manca never"));
        }
    }
    e
}

/// Le schede della base per identificativo.
fn base_entries(base: &Value) -> std::collections::BTreeMap<String, Value> {
    base["entries"].as_array().into_iter().flatten().filter_map(|e| e["id"].as_str().map(|id| (id.to_string(), e.clone()))).collect()
}

/// Ogni nome citato, nell'ordine: (dove, identificativo della base).
fn cited(doc: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    for s in doc["sectors"].as_array().into_iter().flatten() {
        let sid = s["id"].as_str().unwrap_or("");
        for k in s["skills"].as_array().into_iter().flatten() {
            let when = k["when"].as_str().unwrap_or("");
            if let Some(src) = k["source"].as_str() {
                out.push((format!("{sid} / {when}"), src.to_string()));
            }
            for w in k["with"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                out.push((format!("{sid} / {when} (anche)"), w.to_string()));
            }
        }
    }
    for a in doc["always"].as_array().into_iter().flatten() {
        if let Some(src) = a["source"].as_str() {
            out.push((format!("sempre attivi / {}", a["scope"].as_str().unwrap_or("")), src.to_string()));
        }
    }
    out
}

/// Controlli sui nomi (RT-02): ogni voce citata esiste nella base, non è solo riferimento, è pronta su questo
/// computer (`available`) e non è una skill solo a comando (`manual_only`, `disable-model-invocation: true`).
pub fn check_names(doc: &Value, base: &Value, available: &dyn Fn(&str) -> bool, manual_only: &dyn Fn(&str) -> bool) -> Vec<String> {
    let entries = base_entries(base);
    let mut e = vec![];
    for (place, id) in cited(doc) {
        match entries.get(&id) {
            None => e.push(format!("{place}: «{id}» non esiste nella base")),
            Some(x) if x["install_mode"] == "reference_only" => e.push(format!("{place}: «{id}» è solo un riferimento")),
            Some(_) if !available(&id) => e.push(format!("{place}: «{id}» non è installato o non è pronto su questo computer")),
            Some(_) if manual_only(&id) => e.push(format!("{place}: «{id}» è una skill solo a comando (disable-model-invocation)")),
            Some(_) => {}
        }
    }
    e
}

/// Genera `routing.json` per questo computer: dal modello tiene solo ciò che è pronto (una riga senza il componente
/// principale pronto sparisce, come nella tabella di oggi), poi controlla forma e nomi. Restituisce il documento e
/// l'elenco di ciò che ha tolto, con il motivo.
pub fn build(base_text: &str, available: &dyn Fn(&str) -> bool, manual_only: &dyn Fn(&str) -> bool, now: &str) -> Result<(Value, Vec<Value>)> {
    let base: Value = serde_json::from_str(base_text).map_err(|e| AppError::new(ErrorCode::ValidationFailed, format!("Base dell'ecosistema non leggibile: {e}")))?;
    let entries = base_entries(&base);
    let mut doc = template();
    doc["generated_at"] = json!(now);
    doc["generated_from"] = json!({"base_file": "app/core/seed/ecosystem-base.json", "base_sha256": sha256_hex(base_text.as_bytes()).trim_start_matches("sha256:")});
    // Prima i nomi del modello contro la base (errori del modello, non del PC).
    let template_errors: Vec<String> = check_names(&doc, &base, &|_| true, manual_only);
    if !template_errors.is_empty() {
        return Err(AppError::new(ErrorCode::ValidationFailed, format!("La tabella «quando usare cosa» cita voci non valide: {}", template_errors.join("; "))).with_details(json!({"errors": template_errors})));
    }
    let _ = entries;
    let mut omitted = vec![];
    for s in doc["sectors"].as_array_mut().into_iter().flatten() {
        let sid = s["id"].as_str().unwrap_or("").to_string();
        let skills = s["skills"].as_array().cloned().unwrap_or_default();
        let mut kept = vec![];
        for mut k in skills {
            let src = k["source"].as_str().unwrap_or("").to_string();
            let when = k["when"].as_str().unwrap_or("").to_string();
            if !available(&src) {
                omitted.push(json!({"sector": sid, "when": when, "source": src, "why": "non pronto su questo computer"}));
                continue;
            }
            let with: Vec<Value> = k["with"].as_array().cloned().unwrap_or_default();
            let (ok, ko): (Vec<Value>, Vec<Value>) = with.into_iter().partition(|w| w.as_str().is_some_and(|w| available(w)));
            for w in ko {
                omitted.push(json!({"sector": sid, "when": when, "source": w, "why": "non pronto su questo computer (componente in aggiunta)"}));
            }
            k["with"] = json!(ok);
            kept.push(k);
        }
        s["skills"] = json!(kept);
    }
    if let Some(a) = doc["always"].as_array_mut() {
        a.retain(|x| {
            let src = x["source"].as_str().unwrap_or("");
            let keep = available(src);
            if !keep {
                omitted.push(json!({"sector": "sempre attivi", "when": x["scope"], "source": src, "why": "non pronto su questo computer"}));
            }
            keep
        });
    }
    let mut errors = validate(&doc);
    errors.extend(check_names(&doc, &base, available, manual_only));
    if !errors.is_empty() {
        return Err(AppError::new(ErrorCode::ValidationFailed, format!("routing.json non valido: {}", errors.join("; "))).with_details(json!({"errors": errors})));
    }
    Ok((doc, omitted))
}

/// Skill solo a comando fra quelle pronte di una voce: vero se **tutte** le skill pronte della voce hanno
/// `disable-model-invocation: true` nell'intestazione (una voce con più skill resta utile per le altre).
fn manual_only_ids(store: &Store) -> Result<std::collections::BTreeSet<String>> {
    let ready = crate::bridge::ready(store)?;
    let mut per: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for r in ready.iter().filter(|r| r.kind == "skill" && !r.base_id.is_empty()) {
        let text: Option<String> = store
            .conn()
            .query_row(
                "SELECT f.blob_hash FROM component c JOIN component_version v ON v.component_id = c.id JOIN component_file f ON f.version_id = v.id
                 WHERE c.name = ?1 AND c.component_type = 'skill' AND f.role = 'definition' ORDER BY v.created_at DESC LIMIT 1",
                [&r.name],
                |row| row.get::<_, String>(0),
            )
            .ok()
            .and_then(|h| plutonio_core::import::file_text(store, &h, Some(64 * 1024)).ok())
            .and_then(|v| v["text"].as_str().map(str::to_string));
        let manual = text.is_some_and(|t| {
            let fm = t.trim_start_matches('\u{feff}');
            fm.starts_with("---") && fm.split("\n---").next().is_some_and(|h| h.lines().any(|l| l.trim().replace(' ', "") == "disable-model-invocation:true"))
        });
        let e = per.entry(r.base_id.clone()).or_default();
        e.0 += 1;
        e.1 += manual as usize;
    }
    Ok(per.into_iter().filter(|(_, (n, m))| *n > 0 && n == m).map(|(id, _)| id).collect())
}

/// La tabella con ciò che è pronto su questo computer, senza scriverla (la usano `write` e il ponte, 1.4.0).
pub fn current(store: &Store) -> Result<(Value, Vec<Value>)> {
    let label = crate::bridge::route_labeler(store)?;
    let manual = manual_only_ids(store)?;
    let now = plutonio_core::audit_log::now_utc(store.conn())?;
    let now = if now.ends_with('Z') { now } else { format!("{now}Z") };
    build(&plutonio_multipc::align::base_json(), &|id| label(id).is_some(), &|id| manual.contains(id), &now)
}

/// Rigenera `routing.json` nella cartella dei dati di Plutonio con ciò che è pronto su questo computer.
/// Non tocca Claude Code. Restituisce un riassunto (settori, righe, voci tolte).
pub fn write(store: &Store) -> Result<Value> {
    let (doc, omitted) = current(store)?;
    let path = store.data_dir().join(FILE);
    let text = serde_json::to_string_pretty(&doc).map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
    std::fs::write(&path, format!("{text}\n")).map_err(AppError::io)?;
    let rows: usize = doc["sectors"].as_array().into_iter().flatten().map(|s| s["skills"].as_array().map_or(0, |a| a.len())).sum();
    Ok(json!({"path": path.to_string_lossy(), "sectors": doc["sectors"].as_array().map_or(0, |a| a.len()), "rows": rows,
        "always": doc["always"].as_array().map_or(0, |a| a.len()), "omitted": omitted.len(), "base_sha256": doc["generated_from"]["base_sha256"]}))
}

/// Stato di `routing.json` nella cartella dei dati: "ok" se c'è, è valido e viene dalla base di questa
/// versione; "missing" se manca; "stale" se è illeggibile, non valido o fatto da un'altra base.
/// Serve al controllo della Panoramica: in quei casi «Ripara» lo rifà (Claude Code non cambia).
pub fn state(store: &Store) -> &'static str {
    let Ok(text) = std::fs::read_to_string(store.data_dir().join(FILE)) else { return "missing" };
    let Ok(doc) = serde_json::from_str::<Value>(&text) else { return "stale" };
    let current = sha256_hex(plutonio_multipc::align::base_json().as_bytes());
    let current = current.trim_start_matches("sha256:");
    if validate(&doc).is_empty() && doc["generated_from"]["base_sha256"].as_str() == Some(current) { "ok" } else { "stale" }
}

/// Righe della tabella come le usa `routes::render`: (sezione, situazione, principale, in aggiunta).
pub fn rows(doc: &Value) -> Vec<(String, String, String, Vec<String>)> {
    let mut out = vec![];
    for s in doc["sectors"].as_array().into_iter().flatten() {
        let label = s["label"].as_str().unwrap_or("").to_string();
        for k in s["skills"].as_array().into_iter().flatten() {
            let with = k["with"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
            out.push((label.clone(), k["when"].as_str().unwrap_or("").to_string(), k["source"].as_str().unwrap_or("").to_string(), with));
        }
    }
    out
}

/// Componenti sempre attivi: (ambito, voce, come).
pub fn always(doc: &Value) -> Vec<(String, String, String)> {
    doc["always"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| (a["scope"].as_str().unwrap_or("").to_string(), a["source"].as_str().unwrap_or("").to_string(), a["how"].as_str().unwrap_or("").to_string()))
        .collect()
}
