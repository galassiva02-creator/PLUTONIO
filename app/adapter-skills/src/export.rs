//! Esportazione di una skill approvata del catalogo (blueprint Fase 8 §3): cartella nel formato aperto,
//! oppure la stessa cartella dentro un'estensione di Gemini CLI o un plugin di Codex. Plutonio scrive solo
//! nella propria cartella dati (`exports/`); non installa nulla.
use crate::portable::{self, Checked};
use plutonio_builder::package as builder_pkg;
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    AgentSkill,
    GeminiExtension,
    CodexPlugin,
}

impl Format {
    pub fn parse(s: &str) -> Option<Format> {
        match s {
            "agent_skill" => Some(Format::AgentSkill),
            "gemini_extension" => Some(Format::GeminiExtension),
            "codex_plugin" => Some(Format::CodexPlugin),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Format::AgentSkill => "agent_skill",
            Format::GeminiExtension => "gemini_extension",
            Format::CodexPlugin => "codex_plugin",
        }
    }
}

/// Una skill letta dal catalogo, pronta per le regole P.
pub struct Loaded {
    pub version_id: String,
    pub folder: String,
    pub license: String,
    pub description: String,
    pub files: Vec<(String, Vec<u8>)>,
    pub license_files: Vec<(String, Vec<u8>)>,
}

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

/// Legge i file originali di una skill approvata (stesse regole del riuso nel Builder: niente script).
pub fn load_skill(store: &Store, version_id: &str) -> Result<Loaded> {
    let conn = store.conn();
    let row: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT c.component_type, COALESCE(v.license_value, 'unknown'), COALESCE(v.description, ''), v.record_json
             FROM component_version v JOIN component c ON c.id = v.component_id WHERE v.id = ?1",
            [version_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(st)?;
    let Some((kind, license, description, record)) = row else {
        return Err(AppError::new(ErrorCode::NotFound, "Il componente non è più nel catalogo."));
    };
    if kind != "skill" {
        return Err(AppError::new(ErrorCode::DecisionBlocked, "Negli altri programmi si possono portare solo le skill: agenti, comandi, azioni automatiche (hook) e connettori (MCP) funzionano solo in Claude Code.")
            .with_details(json!({"adapter_code": "UNSUPPORTED_COMPONENT_TYPE"})));
    }
    let plan = json!({"reuse": [{"version_id": version_id, "role": "", "license": license}], "generate": []});
    let mut reused = builder_pkg::load_reused(conn, store.data_dir(), &plan)?;
    let r = reused.pop().ok_or_else(|| AppError::new(ErrorCode::NotFound, "Il componente non è più nel catalogo."))?;
    let record: Value = serde_json::from_str(&record).unwrap_or_default();
    let def = record["source"]["path"].as_str().unwrap_or(&r.source_path).to_string();
    let folder = def.rsplit('/').nth(1).filter(|s| !s.is_empty()).unwrap_or(&r.name).to_string();
    Ok(Loaded { version_id: version_id.to_string(), folder, license, description, files: r.files, license_files: r.license_files })
}

/// Regole P su una skill del catalogo; l'esito si conserva in `portability_finding`.
pub fn check_version(store: &Store, version_id: &str) -> Result<(Loaded, Checked, Value)> {
    let loaded = load_skill(store, version_id)?;
    let checked = portable::check(&loaded.folder, &loaded.license, &loaded.files);
    let report = checked.report(version_id);
    let conn = store.conn();
    conn.execute(
        "INSERT INTO portability_finding (id, version_id, rules_version, verdict, report_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![ulid::Ulid::generate().to_string(), version_id, portable::RULES_VERSION, checked.verdict, report.to_string(), now_utc(conn)?],
    )
    .map_err(st)?;
    Ok((loaded, checked, report))
}

/// File della skill pronti per l'esportazione: `SKILL.md` con le sole aggiunte dichiarate, gli altri file
/// com'erano, più il testo della licenza e il `NOTICE` dalla sorgente (regola L-03).
pub fn skill_files(loaded: &Loaded, checked: &Checked) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = vec![];
    for (p, b) in &loaded.files {
        if p == "SKILL.md" {
            out.push((p.clone(), checked.skill_md.clone().unwrap_or_else(|| b.clone())));
        } else {
            out.push((p.clone(), b.clone()));
        }
    }
    for (p, b) in &loaded.license_files {
        let name = p.rsplit('/').next().unwrap_or(p).to_string();
        if !out.iter().any(|(q, _)| q.eq_ignore_ascii_case(&name)) {
            out.push((name, b.clone()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Esporta una skill approvata nel formato scelto, in `exports/<id>/` dentro i dati di Plutonio.
pub fn export(store: &Store, version_id: &str, format: Format) -> Result<Value> {
    let (loaded, checked, report) = check_version(store, version_id)?;
    if checked.errors() > 0 {
        return Err(AppError::new(ErrorCode::DecisionBlocked, "La skill non rispetta il formato aperto: correggi i punti segnalati prima di esportarla.")
            .with_details(json!({"report": report})));
    }
    let name = checked.skill_name.clone();
    let skill = skill_files(&loaded, &checked);
    let version = "0.1.0";
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut not_ported: Vec<Value> = checked
        .findings
        .iter()
        .filter(|f| f.severity == "warning")
        .map(|f| json!({"what": f.path.clone().unwrap_or_default(), "why": f.message}))
        .collect();
    match format {
        Format::AgentSkill => files.extend(skill.into_iter().map(|(p, b)| (format!("{name}/{p}"), b))),
        Format::GeminiExtension => {
            // https://geminicli.com/docs/extensions/reference.md (7 dicembre 2026): `gemini-extension.json` con
            // name (uguale alla cartella), version, description; le skill in `skills/<nome>/SKILL.md`.
            let manifest = json!({"name": name, "version": version, "description": loaded.description.chars().take(1024).collect::<String>()});
            files.push((format!("{name}/gemini-extension.json"), pretty(&manifest)));
            files.extend(skill.into_iter().map(|(p, b)| (format!("{name}/skills/{name}/{p}"), b)));
            not_ported.push(json!({"what": "installazione", "why": "Plutonio prepara l'estensione ma non la installa in Gemini CLI (blueprint della Fase 8 §2)."}));
        }
        Format::CodexPlugin => {
            // https://developers.openai.com/plugins/build/plugins e sorgente di Codex rust-v0.174.0
            // (`core-plugins/src/manifest.rs`, 7 dicembre 2026): `.codex-plugin/plugin.json` con name, version,
            // description e percorso delle skill che comincia con `./`.
            let manifest = json!({"name": name, "version": version, "description": loaded.description.chars().take(1024).collect::<String>(), "skills": "./skills/"});
            files.push((format!("{name}/.codex-plugin/plugin.json"), pretty(&manifest)));
            files.extend(skill.into_iter().map(|(p, b)| (format!("{name}/skills/{name}/{p}"), b)));
            not_ported.push(json!({"what": "installazione", "why": "Plutonio prepara il plugin ma non lo installa in Codex (blueprint della Fase 8 §2); struttura da provare dal vero."}));
        }
    }
    let id = ulid::Ulid::generate().to_string();
    let rel = format!("exports/{id}");
    let root = store.data_dir().join(&rel);
    let mut listing = vec![];
    for (p, b) in &files {
        let dst = root.join(p);
        std::fs::create_dir_all(dst.parent().expect("percorso con cartella")).map_err(AppError::io)?;
        std::fs::write(&dst, b).map_err(AppError::io)?;
        listing.push(json!({"path": p, "sha256": sha256_hex(b)}));
    }
    let content_hash = sha256_hex(Value::from(listing.clone()).to_string().as_bytes());
    let conn = store.conn();
    conn.execute(
        "INSERT INTO export_bundle (id, version_id, format, path, files_json, content_hash, not_ported_json, created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id, version_id, format.as_str(), rel, Value::from(listing.clone()).to_string(), content_hash, Value::from(not_ported.clone()).to_string(), now_utc(conn)?],
    )
    .map_err(st)?;
    let masker = store.masker().clone();
    audit_log::append(conn, &masker, NewEvent {
        actor: Actor::User,
        action: "export.created",
        subject_type: Some("component_version"),
        subject_id: Some(version_id),
        outcome: Outcome::Ok,
        details: json!({"export_id": id, "format": format.as_str(), "skill": name, "files": listing.len()}),
    })?;
    Ok(json!({
        "export_id": id,
        "format": format.as_str(),
        "skill_name": name,
        "path": root.join(&name).display().to_string(),
        "files": listing,
        "content_hash": content_hash,
        "changes": checked.changes,
        "not_ported": not_ported,
        "report": report,
    }))
}

fn pretty(v: &Value) -> Vec<u8> {
    let mut b = serde_json::to_vec_pretty(v).expect("json");
    b.push(b'\n');
    b
}
