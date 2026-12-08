//! Installazione di una skill approvata nella cartella delle skill di Gemini CLI o Codex (blueprint Fase 8 §3–§5),
//! con le stesse garanzie della Fase 5: piano immutabile con impronta, conferma secondo il profilo, copia di
//! sicurezza di ciò che c'era, scrittura, controllo delle impronte, annullamento se qualcosa va storto.
//! Plutonio tocca solo la cartella della skill: niente file di impostazioni degli altri programmi.
use crate::export;
use crate::runtime::{Env, Runtime, Target};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::policy;
use plutonio_core::store::{sha256_hex, Store};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const PLAN_VALIDITY_MINUTES: i64 = 10;

#[derive(Debug, Clone)]
pub enum Request {
    Install { version_id: String, runtime: Runtime, target: Target, project_id: Option<String> },
    Disable { installation_id: String },
    Enable { installation_id: String },
    Remove { installation_id: String },
}

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

fn audit(store: &Store, actor: Actor, action: &str, id: &str, outcome: Outcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor, action, subject_type: Some("skill_installation"), subject_id: Some(id), outcome, details })?;
    Ok(())
}

fn hash_dir(dir: &Path) -> Vec<(String, String)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                walk(base, &p, out);
            } else if ft.is_file() {
                let rel = p.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/");
                out.push((rel, std::fs::read(&p).map(|b| sha256_hex(&b)).unwrap_or_default()));
            }
        }
    }
    let mut out = vec![];
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn files_json(list: &[(String, String)]) -> Value {
    Value::from(list.iter().map(|(p, h)| json!({"path": p, "sha256": h})).collect::<Vec<_>>())
}

fn parse_files(v: &Value) -> Vec<(String, String)> {
    v.as_array().into_iter().flatten().map(|f| (f["path"].as_str().unwrap_or("").to_string(), f["sha256"].as_str().unwrap_or("").to_string())).collect()
}

/// Installazione attiva che possiede una cartella, se c'è.
fn owner_of(store: &Store, dest: &str) -> Result<Option<(String, String, Vec<(String, String)>)>> {
    store
        .conn()
        .query_row(
            "SELECT i.id, i.state, COALESCE(i.files_json, '[]') FROM skill_installation i JOIN skill_install_plan p ON p.id = i.plan_id
             WHERE p.dest_dir = ?1 AND i.state IN ('installed','disabled') ORDER BY i.started_at DESC LIMIT 1",
            [dest],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?)),
        )
        .optional()
        .map_err(st)
        .map(|o| o.map(|(a, b, c)| (a, b, parse_files(&serde_json::from_str(&c).unwrap_or_default()))))
}

struct Live {
    version_id: String,
    runtime: String,
    target: String,
    scope: String,
    project_id: Option<String>,
    skill_name: String,
    dest_dir: String,
    readers: Value,
    state: String,
    files: Vec<(String, String)>,
}

fn live(store: &Store, installation_id: &str) -> Result<Live> {
    store
        .conn()
        .query_row(
            "SELECT p.version_id, p.runtime_id, p.target, p.scope, p.project_id, p.skill_name, p.dest_dir, p.readers_json, i.state, COALESCE(i.files_json,'[]')
             FROM skill_installation i JOIN skill_install_plan p ON p.id = i.plan_id WHERE i.id = ?1",
            [installation_id],
            |r| {
                Ok(Live {
                    version_id: r.get(0)?,
                    runtime: r.get(1)?,
                    target: r.get(2)?,
                    scope: r.get(3)?,
                    project_id: r.get(4)?,
                    skill_name: r.get(5)?,
                    dest_dir: r.get(6)?,
                    readers: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
                    state: r.get(8)?,
                    files: parse_files(&serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default()),
                })
            },
        )
        .optional()
        .map_err(st)?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Installazione non trovata."))
}

/// Calcola il piano senza modificare nulla. Restituisce `{plan_id, plan, plan_hash, needs_confirmation, preview}`.
pub fn plan(store: &Store, env: &Env, req: &Request) -> Result<Value> {
    let conn = store.conn();
    let (action, version_id, rt, target, project_id, skill_name, dest, files, existing): (&str, String, Runtime, Target, Option<String>, String, PathBuf, Vec<(String, String)>, &str);
    let mut changes: Vec<String> = vec![];
    let mut warnings: Vec<String> = vec![];
    match req {
        Request::Install { version_id: v, runtime, target: t, project_id: pid } => {
            if !t.fits(*runtime) {
                return Err(AppError::new(ErrorCode::ValidationFailed, format!("{} non legge questa cartella.", runtime.label())));
            }
            let project_root = match pid {
                Some(id) => {
                    let p = plutonio_core::projects::get(conn, id)?;
                    Some(PathBuf::from(p.root_path.ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, "Il progetto non ha una cartella sul PC."))?))
                }
                None => None,
            };
            let dir = env
                .skills_dir(*runtime, *t, project_root.as_deref())
                .ok_or_else(|| AppError::new(ErrorCode::ValidationFailed, format!("{} non legge skill di progetto in questa cartella.", runtime.label())))?;
            let (loaded, checked, report) = export::check_version(store, v)?;
            if checked.errors() > 0 {
                return Err(AppError::new(ErrorCode::DecisionBlocked, "La skill non rispetta il formato aperto: non si può installare negli altri programmi.").with_details(json!({"report": report})));
            }
            let skill = export::skill_files(&loaded, &checked);
            let list: Vec<(String, String)> = skill.iter().map(|(p, b)| (p.clone(), sha256_hex(b))).collect();
            let d = dir.join(&checked.skill_name);
            let ex = match owner_of(store, &d.display().to_string())? {
                Some((_, _, owned)) if owned == list => "owned_same",
                Some(_) => "owned_other_version",
                None if d.exists() => "foreign",
                None => "none",
            };
            if ex == "foreign" {
                warnings.push(format!("Nella cartella c'è già una skill «{}» che non è di Plutonio: verrà messa da parte (copia di sicurezza) e rimessa al suo posto se togli quella di Plutonio.", checked.skill_name));
            }
            changes.extend(checked.changes.clone());
            for f in checked.findings.iter().filter(|f| f.severity == "warning") {
                warnings.push(f.message.clone());
            }
            (action, version_id, rt, target, project_id, skill_name, dest, files, existing) =
                ("install", v.clone(), *runtime, *t, pid.clone(), checked.skill_name.clone(), d, list, ex);
        }
        Request::Disable { installation_id } | Request::Enable { installation_id } | Request::Remove { installation_id } => {
            let l = live(store, installation_id)?;
            let a = match req {
                Request::Disable { .. } => "disable",
                Request::Enable { .. } => "enable",
                _ => "remove",
            };
            let ok = match a {
                "disable" => l.state == "installed",
                "enable" => l.state == "disabled",
                _ => matches!(l.state.as_str(), "installed" | "disabled"),
            };
            if !ok {
                return Err(AppError::new(ErrorCode::InvalidTransition, "La skill non è nello stato giusto per questa operazione."));
            }
            if a == "remove" && l.state == "installed" {
                let now = hash_dir(Path::new(&l.dest_dir));
                for (p, h) in &l.files {
                    if now.iter().find(|(q, _)| q == p).map(|(_, x)| x) != Some(h) {
                        warnings.push(format!("Il file «{p}» è stato cambiato a mano o manca: non verrà tolto."));
                    }
                }
                for (p, _) in now.iter().filter(|(p, _)| !l.files.iter().any(|(q, _)| q == p)) {
                    warnings.push(format!("Il file «{p}» non l'ha messo Plutonio: resta dov'è."));
                }
            }
            (action, version_id, rt, target, project_id, skill_name, dest, files, existing) = (
                a,
                l.version_id,
                Runtime::parse(&l.runtime).unwrap_or(Runtime::Gemini),
                Target::parse(&l.target).unwrap_or(Target::GeminiOwn),
                l.project_id,
                l.skill_name,
                PathBuf::from(l.dest_dir),
                l.files,
                "owned_same",
            );
        }
    }
    let scope = if project_id.is_some() { "project" } else { "user" };
    let readers = target.readers();
    let profile = policy::effective_profile(conn, project_id.as_deref())?;
    // Blueprint §5: con «Autonomo controllato» Plutonio procede dopo il gesto; la rimozione chiede sempre (come in Fase 5);
    // la cartella comune tocca due programmi e i file non di Plutonio si toccano solo con conferma.
    let needs = profile != policy::Profile::ControlledAutonomy || action == "remove" || target == Target::SharedAgents || existing == "foreign";
    let plan = json!({
        "schema_version": "0.1",
        "action": action,
        "runtime": rt.id(),
        "version_id": version_id,
        "skill_name": skill_name,
        "target": target.as_str(),
        "scope": scope,
        "project_id": project_id,
        "dest_dir": dest.display().to_string(),
        "readers": readers,
        "files": files_json(&files),
        "existing": existing,
        "needs_confirmation": needs,
    });
    let hash = policy::plan_hash(&plan);
    let id = ulid::Ulid::generate().to_string();
    let now = now_utc(conn)?;
    let expires: String = conn
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, ?2)", params![now, format!("+{PLAN_VALIDITY_MINUTES} minutes")], |r| r.get(0))
        .map_err(st)?;
    conn.execute(
        "INSERT INTO skill_install_plan (id, action, runtime_id, version_id, skill_name, target, scope, project_id, dest_dir, readers_json, plan_json, plan_hash, needs_confirmation, created_at, expires_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
        params![id, action, rt.id(), version_id, skill_name, target.as_str(), scope, project_id, dest.display().to_string(), json!(readers).to_string(), plan.to_string(), hash, needs as i64, now, expires],
    )
    .map_err(st)?;
    let found: Vec<String> = readers
        .iter()
        .filter(|r| conn.query_row("SELECT found FROM runtime WHERE id = ?1", [r], |x| x.get::<_, i64>(0)).optional().ok().flatten() == Some(1))
        .map(|r| r.to_string())
        .collect();
    Ok(json!({
        "plan_id": id,
        "plan": plan,
        "plan_hash": hash,
        "needs_confirmation": needs,
        "preview": {
            "what": match action {
                "install" => format!("Copia la skill «{skill_name}» in {}", dest.display()),
                "disable" => format!("Mette da parte la skill «{skill_name}»: {} non la vedrà finché non la riattivi", readers.join(" e ")),
                "enable" => format!("Rimette la skill «{skill_name}» in {}", dest.display()),
                _ => format!("Toglie la skill «{skill_name}» da {}", dest.display()),
            },
            "readers": readers,
            "readers_found": found,
            "files": files.len(),
            "changes": changes,
            "warnings": warnings,
            "profile": profile.as_str(),
        },
    }))
}

/// Esegue un piano. `confirmed` = l'utente ha premuto «Conferma» dopo aver visto l'anteprima con questa impronta.
pub fn apply(store: &mut Store, plan_id: &str, seen_hash: &str, confirmed: bool) -> Result<Value> {
    let (plan_s, hash, needs, expires, action): (String, String, i64, String, String) = store
        .conn()
        .query_row("SELECT plan_json, plan_hash, needs_confirmation, expires_at, action FROM skill_install_plan WHERE id = ?1", [plan_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()
        .map_err(st)?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound, "Piano non trovato."))?;
    if hash != seen_hash {
        return Err(AppError::new(ErrorCode::ApprovalMismatch, "Il piano è cambiato da quando l'hai visto: rivedi l'anteprima."));
    }
    let now = now_utc(store.conn())?;
    if now > expires {
        return Err(AppError::new(ErrorCode::ApprovalMismatch, "L'anteprima è scaduta: preparane una nuova."));
    }
    let used: i64 = store.conn().query_row("SELECT count(*) FROM skill_installation WHERE plan_id = ?1", [plan_id], |r| r.get(0)).map_err(st)?;
    if used > 0 {
        return Err(AppError::new(ErrorCode::Conflict, "Questo piano è già stato eseguito: preparane uno nuovo."));
    }
    if needs == 1 && !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Serve la tua conferma dopo aver visto l'anteprima.").with_details(json!({"plan_hash": hash})));
    }
    let plan: Value = serde_json::from_str(&plan_s).unwrap_or_default();
    let approval_id = if needs == 1 {
        let id = ulid::Ulid::generate().to_string();
        store
            .conn()
            .execute(
                "INSERT INTO approval (id, subject_type, subject_id, plan_hash, decision, decided_by, decided_at, expires_at, consumed_at) VALUES (?1, 'skill_install_plan', ?2, ?3, 'approved', 'user', ?4, ?5, ?4)",
                params![id, plan_id, hash, now, expires],
            )
            .map_err(st)?;
        Some(id)
    } else {
        None
    };
    let inst_id = ulid::Ulid::generate().to_string();
    store
        .conn()
        .execute("INSERT INTO skill_installation (id, plan_id, state, approval_id, started_at) VALUES (?1, ?2, 'applying', ?3, ?4)", params![inst_id, plan_id, approval_id, now])
        .map_err(st)?;
    let result = match action.as_str() {
        "install" => do_install(store, &inst_id, &plan),
        "disable" => do_move(store, &inst_id, &plan, true),
        "enable" => do_move(store, &inst_id, &plan, false),
        _ => do_remove(store, &inst_id, &plan),
    };
    let fin = now_utc(store.conn())?;
    match result {
        Ok(out) => {
            store
                .conn()
                .execute(
                    "UPDATE skill_installation SET state = ?1, files_json = ?2, backup_path = ?3, health_status = ?4, health_json = ?5, finished_at = ?6 WHERE id = ?7",
                    params![out.state, out.files.to_string(), out.backup, out.health["status"].as_str(), out.health.to_string(), fin, inst_id],
                )
                .map_err(st)?;
            audit(store, if needs == 1 { Actor::User } else { Actor::Adapter }, &format!("skill.{action}"), &inst_id, Outcome::Ok, json!({"plan_hash": hash, "runtime": plan["runtime"], "target": plan["target"], "skill": plan["skill_name"], "warnings": out.warnings}))?;
            Ok(json!({"installation_id": inst_id, "state": out.state, "health": out.health, "warnings": out.warnings}))
        }
        Err((state, e)) => {
            store
                .conn()
                .execute("UPDATE skill_installation SET state = ?1, error_json = ?2, finished_at = ?3 WHERE id = ?4", params![state, json!({"message": e.message}).to_string(), fin, inst_id])
                .map_err(st)?;
            audit(store, Actor::Adapter, &format!("skill.{action}"), &inst_id, Outcome::Failed, json!({"state": state, "error": e.message}))?;
            Err(e)
        }
    }
}

struct Done {
    state: &'static str,
    files: Value,
    backup: Option<String>,
    health: Value,
    warnings: Vec<String>,
}

type Fail = (&'static str, AppError);

fn io(e: std::io::Error) -> AppError {
    AppError::io(e)
}

/// Previous owner (installazione della stessa cartella) da chiudere quando la si sostituisce.
fn previous_owner(store: &Store, dest: &str, not: &str) -> Option<String> {
    store
        .conn()
        .query_row(
            "SELECT i.id FROM skill_installation i JOIN skill_install_plan p ON p.id = i.plan_id WHERE p.dest_dir = ?1 AND i.state IN ('installed','disabled') AND i.id <> ?2",
            params![dest, not],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten()
}

fn do_install(store: &Store, inst_id: &str, plan: &Value) -> std::result::Result<Done, Fail> {
    let dest = PathBuf::from(plan["dest_dir"].as_str().unwrap_or(""));
    let version_id = plan["version_id"].as_str().unwrap_or("");
    let fail = |e: AppError| ("failed", e);
    // Si rileggono i file e si confrontano con le impronte del piano approvato.
    let loaded = export::load_skill(store, version_id).map_err(fail)?;
    let checked = crate::portable::check(&loaded.folder, &loaded.license, &loaded.files);
    let files = export::skill_files(&loaded, &checked);
    let want = parse_files(&plan["files"]);
    let have: Vec<(String, String)> = files.iter().map(|(p, b)| (p.clone(), sha256_hex(b))).collect();
    if have != want {
        return Err(fail(AppError::new(ErrorCode::ApprovalMismatch, "I file della skill non sono più quelli dell'anteprima: preparane una nuova.")));
    }
    let staging = dest.with_file_name(format!(".plutonio-{inst_id}"));
    let backup_rel = format!("skill-backups/{inst_id}");
    let backup = store.data_dir().join(&backup_rel);
    let write_all = || -> std::io::Result<()> {
        std::fs::create_dir_all(&staging)?;
        for (p, b) in &files {
            let d = staging.join(p);
            std::fs::create_dir_all(d.parent().unwrap())?;
            std::fs::write(d, b)?;
        }
        Ok(())
    };
    if let Err(e) = write_all() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(fail(io(e)));
    }
    // Ciò che c'era va nella copia di sicurezza (spostato, non cancellato).
    let had = dest.exists();
    if had {
        if let Err(e) = std::fs::create_dir_all(&backup).and_then(|_| move_dir(&dest, &backup.join("previous"))) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(fail(io(e)));
        }
    }
    let rollback = |why: AppError| -> Fail {
        let _ = std::fs::remove_dir_all(&dest);
        let _ = std::fs::remove_dir_all(&staging);
        if had {
            let _ = move_dir(&backup.join("previous"), &dest);
        }
        ("rolled_back", why)
    };
    if let Err(e) = std::fs::rename(&staging, &dest) {
        return Err(rollback(io(e)));
    }
    let health = health_of(&dest, &want);
    if health["status"] != "ok" {
        return Err(rollback(AppError::new(ErrorCode::Internal, "Dopo la copia i file non erano uguali a quelli attesi: ho rimesso tutto com'era.")));
    }
    // Si ricorda come «da rimettere» solo ciò che non era di Plutonio; se si sostituisce una versione di
    // Plutonio, si eredita la copia di ciò che c'era prima di lei.
    let foreign = plan["existing"] == "foreign";
    let mut keep = if foreign && had { Some(backup_rel) } else { None };
    if let Some(prev) = previous_owner(store, &dest.display().to_string(), inst_id) {
        if !foreign {
            keep = store.conn().query_row("SELECT backup_path FROM skill_installation WHERE id = ?1", [&prev], |r| r.get(0)).ok().flatten();
        }
        let _ = store.conn().execute("UPDATE skill_installation SET state = 'removed' WHERE id = ?1", [prev]);
    }
    Ok(Done { state: "installed", files: files_json(&want), backup: keep, health, warnings: vec![] })
}

fn disabled_dir(store: &Store, plan: &Value) -> PathBuf {
    let key = sha256_hex(plan["dest_dir"].as_str().unwrap_or("").as_bytes());
    store.data_dir().join("skills-disabled").join(&key[7..23]).join(plan["skill_name"].as_str().unwrap_or("skill"))
}

/// Disattiva (sposta la cartella nell'area di Plutonio) o riattiva (la rimette). L'installazione nuova
/// prende il posto di quella di prima, con gli stessi file posseduti.
fn do_move(store: &Store, inst_id: &str, plan: &Value, disable: bool) -> std::result::Result<Done, Fail> {
    let dest = PathBuf::from(plan["dest_dir"].as_str().unwrap_or(""));
    let parked = disabled_dir(store, plan);
    let want = parse_files(&plan["files"]);
    let (from, to) = if disable { (&dest, &parked) } else { (&parked, &dest) };
    if !disable && dest.exists() {
        return Err(("failed", AppError::new(ErrorCode::Conflict, "Nel frattempo nella cartella è comparsa un'altra skill con lo stesso nome: non la tocco.")));
    }
    std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| ("failed", io(e)))?;
    move_dir(from, to).map_err(|e| ("failed", io(e)))?;
    let prev = previous_owner(store, &dest.display().to_string(), inst_id);
    let backup: Option<String> = prev.as_ref().and_then(|p| store.conn().query_row("SELECT backup_path FROM skill_installation WHERE id = ?1", [p], |r| r.get(0)).ok().flatten());
    if let Some(p) = prev {
        let _ = store.conn().execute("UPDATE skill_installation SET state = 'removed' WHERE id = ?1", [p]);
    }
    let health = if disable { json!({"status": "ok", "checked": "cartella spostata nell'area di Plutonio", "missing": [], "changed": []}) } else { health_of(&dest, &want) };
    Ok(Done { state: if disable { "disabled" } else { "installed" }, files: files_json(&want), backup, health, warnings: vec![] })
}

/// Toglie solo i file posseduti e non cambiati; rimette ciò che c'era prima, se c'era.
fn do_remove(store: &Store, inst_id: &str, plan: &Value) -> std::result::Result<Done, Fail> {
    let dest = PathBuf::from(plan["dest_dir"].as_str().unwrap_or(""));
    let parked = disabled_dir(store, plan);
    let owned = parse_files(&plan["files"]);
    let prev = previous_owner(store, &dest.display().to_string(), inst_id);
    let backup: Option<String> = prev.as_ref().and_then(|p| store.conn().query_row("SELECT backup_path FROM skill_installation WHERE id = ?1", [p], |r| r.get(0)).ok().flatten());
    let root = if dest.exists() { dest.clone() } else { parked.clone() };
    let mut warnings = vec![];
    let now = hash_dir(&root);
    for (p, h) in &owned {
        match now.iter().find(|(q, _)| q == p) {
            Some((_, x)) if x == h => std::fs::remove_file(root.join(p)).map_err(|e| ("failed", io(e)))?,
            Some(_) => warnings.push(format!("«{p}» è stato cambiato a mano: lasciato dov'è.")),
            None => {}
        }
    }
    remove_empty_dirs(&root);
    if root.exists() {
        warnings.push(format!("Restano file non di Plutonio in {}.", root.display()));
    }
    let mut restored = false;
    if let Some(b) = &backup {
        let prev_dir = store.data_dir().join(b).join("previous");
        if prev_dir.exists() && !dest.exists() {
            move_dir(&prev_dir, &dest).map_err(|e| ("failed", io(e)))?;
            restored = true;
        }
    }
    if let Some(p) = prev {
        let _ = store.conn().execute("UPDATE skill_installation SET state = 'removed' WHERE id = ?1", [p]);
    }
    let health = json!({"status": "ok", "checked": if restored { "skill tolta, rimessa quella che c'era prima" } else { "skill tolta" }, "missing": [], "changed": []});
    Ok(Done { state: "removed", files: files_json(&owned), backup, health, warnings })
}

fn remove_empty_dirs(dir: &Path) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                remove_empty_dirs(&e.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Dischi diversi: copia e poi cancella l'originale.
    copy_dir(from, to)?;
    std::fs::remove_dir_all(from)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &t)?;
        } else {
            std::fs::copy(e.path(), t)?;
        }
    }
    Ok(())
}

/// Verifica: tutti i file attesi ci sono con la loro impronta.
pub fn health_of(dest: &Path, want: &[(String, String)]) -> Value {
    let now = hash_dir(dest);
    let missing: Vec<&String> = want.iter().filter(|(p, _)| !now.iter().any(|(q, _)| q == p)).map(|(p, _)| p).collect();
    let changed: Vec<&String> = want.iter().filter(|(p, h)| now.iter().any(|(q, x)| q == p && x != h)).map(|(p, _)| p).collect();
    let ok = missing.is_empty() && changed.is_empty();
    json!({"status": if ok { "ok" } else { "failed" }, "checked": "file e impronte", "missing": missing, "changed": changed})
}

/// Controllo su richiesta di un'installazione attiva.
pub fn check(store: &Store, installation_id: &str) -> Result<Value> {
    let l = live(store, installation_id)?;
    if l.state != "installed" {
        return Ok(json!({"status": "not_verified", "checked": format!("stato {}", l.state)}));
    }
    let mut h = health_of(Path::new(&l.dest_dir), &l.files);
    // Che il programma la veda davvero lo prova la P8-14: qui si dice onestamente che non è verificato.
    h["seen_by_runtime"] = json!("not_verified");
    h["readers"] = l.readers;
    h["skill"] = json!(l.skill_name);
    h["scope"] = json!(l.scope);
    Ok(h)
}

/// Installazioni attive (installate o disattivate).
pub fn list(store: &Store) -> Result<Vec<Value>> {
    let mut s = store
        .conn()
        .prepare(
            "SELECT i.id, i.state, p.runtime_id, p.target, p.scope, p.skill_name, p.dest_dir, p.version_id, p.readers_json, i.health_status, i.finished_at
             FROM skill_installation i JOIN skill_install_plan p ON p.id = i.plan_id WHERE i.state IN ('installed','disabled') ORDER BY i.started_at DESC",
        )
        .map_err(st)?;
    let rows = s
        .query_map([], |r| {
            Ok(json!({"installation_id": r.get::<_, String>(0)?, "state": r.get::<_, String>(1)?, "runtime": r.get::<_, String>(2)?, "target": r.get::<_, String>(3)?,
                "scope": r.get::<_, String>(4)?, "skill_name": r.get::<_, String>(5)?, "dest_dir": r.get::<_, String>(6)?, "version_id": r.get::<_, String>(7)?,
                "readers": serde_json::from_str::<Value>(&r.get::<_, String>(8)?).unwrap_or_default(), "health": r.get::<_, Option<String>>(9)?, "at": r.get::<_, Option<String>>(10)?}))
        })
        .map_err(st)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(st)?;
    Ok(rows)
}
