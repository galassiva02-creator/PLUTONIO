//! Fase 5, tappa 5.1: piano e anteprima di un'operazione sul Claude Code vero (blueprint §4–§6, §8).
//!
//! Funzioni pure: calcolano che cosa succederà senza toccare nulla. Il piano segue lo schema
//! `install-plan`, l'anteprima lo schema `install-preview`. L'impronta (`plan_hash`) copre tutto
//! ciò che cambia il risultato, non l'identificativo né gli orari: a parità di dati è la stessa.
use crate::environment::{setting_entry, sha256_hex};
use crate::MARKETPLACE;
use plutonio_model::Scope;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Install,
    Update,
    Enable,
    Disable,
    Remove,
    RollbackVersion,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Install => "install",
            Action::Update => "update",
            Action::Enable => "enable",
            Action::Disable => "disable",
            Action::Remove => "remove",
            Action::RollbackVersion => "rollback_version",
        }
    }
    fn writes_files(self) -> bool {
        matches!(self, Action::Install | Action::Update | Action::RollbackVersion)
    }
}

/// Un permesso dichiarato o dedotto per il componente (schema install-plan, `permissions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    pub action: String,
    pub scope: String,
    pub reason: String,
}

/// Un componente del plugin, per l'anteprima.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct PlanInput {
    pub id: String,
    pub action: Action,
    pub target_kind: &'static str,
    pub version_id: String,
    pub package_id: Option<String>,
    pub plugin_name: String,
    pub plugin_version: String,
    pub previous_version: Option<String>,
    pub what_it_does: String,
    pub scope: Scope,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub runtime_version: String,
    pub config_dir_source: &'static str,
    /// Cartella del marketplace di Plutonio (per la riga che Claude Code aggiunge alle impostazioni).
    pub marketplace_path: String,
    /// Impostazioni dell'utente come sono ora (solo lettura).
    pub user_settings: Option<Value>,
    /// `.claude/settings.local.json` del progetto come è ora (ambito `local`).
    pub local_settings: Option<Value>,
    /// Il marketplace di Plutonio è già noto a Claude Code (in `marketplace list`).
    pub marketplace_known: bool,
    /// Rimozione dell'ultimo plugin di Plutonio, con il marketplace aggiunto da Plutonio: si toglie anche
    /// il marketplace dalle impostazioni di Claude Code (blueprint §12).
    pub remove_marketplace: bool,
    /// Ultima voce `enabledPlugins` del plugin nell'ambito, se installato.
    pub installed_enabled: Option<bool>,
    /// File da scrivere nel marketplace (percorso relativo alla cartella del marketplace, sha256).
    pub files: Vec<(String, String)>,
    pub parts: Vec<Part>,
    pub permissions: Vec<Permission>,
    /// Permessi della versione installata, per riconoscere quelli nuovi (aggiornamenti).
    pub previous_permissions: Option<Vec<Permission>>,
    pub license_unknown: bool,
    pub user_limits: Vec<String>,
    /// File del marketplace cambiati a mano rispetto alle impronte registrate (T-11).
    pub manually_changed: Vec<String>,
    /// Il profilo di autonomia in vigore chiede una conferma anche per questa azione (blueprint §6).
    pub profile_confirm: bool,
    /// D-40: versione prevista coperta dal consenso permanente. Toglie le conferme di installazione,
    /// prima installazione e permessi nuovi; non toglie quelle di rimozione, ritorno indietro e file
    /// modificati a mano.
    pub standing_consent: bool,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanError {
    pub code: &'static str,
    pub message: String,
}

/// Messaggio di un'installazione chiesta per un plugin che c'è già con lo stesso nome e nello stesso posto.
pub const ALREADY_INSTALLED: &str = "Il plugin è già installato in questo posto.";

fn err(code: &'static str, message: impl Into<String>) -> PlanError {
    PlanError { code, message: message.into() }
}

fn is_kebab(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn rel_path_ok(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('/') && !p.contains('\\') && !p.contains('\0')
        && !(p.len() >= 2 && p.as_bytes()[1] == b':')
        && p.split('/').all(|seg| seg != ".." && !seg.is_empty())
}

fn op(seq: usize, kind: &str, args: Option<Vec<String>>, compensate: Option<&str>) -> Value {
    let mut o = json!({"seq": seq, "kind": kind, "compensate": compensate});
    if let Some(a) = args {
        o["args"] = json!(a);
    }
    o
}

fn plugin_args(verb: &str, id: &str, scope: Scope) -> Vec<String> {
    vec!["plugin".into(), verb.into(), id.into(), "--scope".into(), scope.as_str().into(), "--json".into()]
}

/// Calcola piano e anteprima. Errori tipizzati del contratto per ciò che non si può pianificare.
pub fn build(input: &PlanInput) -> Result<(Value, Value), PlanError> {
    if !is_kebab(&input.plugin_name) {
        return Err(err("VALIDATION_FAILED", "Nome del plugin non ammesso."));
    }
    if (input.scope == Scope::Local) != input.project_id.is_some() {
        return Err(err("PATH_NOT_AUTHORIZED", "L'installazione in un solo progetto richiede il progetto."));
    }
    if let Some(bad) = input.files.iter().find(|(p, _)| !rel_path_ok(p)) {
        return Err(err("PATH_NOT_AUTHORIZED", format!("Percorso non ammesso: {}", bad.0)));
    }
    if input.action.writes_files() && input.files.is_empty() {
        return Err(err("VALIDATION_FAILED", "Il pacchetto non contiene file."));
    }
    let id = format!("{}@{MARKETPLACE}", input.plugin_name);
    let installed = input.installed_enabled.is_some();
    match input.action {
        Action::Install if installed => return Err(err("VALIDATION_FAILED", ALREADY_INSTALLED)),
        Action::Update | Action::Enable | Action::Disable | Action::Remove | Action::RollbackVersion if !installed => {
            return Err(err("VALIDATION_FAILED", "Il plugin non risulta installato in questo posto."))
        }
        Action::Enable if input.installed_enabled == Some(true) => return Err(err("VALIDATION_FAILED", "Il plugin è già attivo.")),
        Action::Disable if input.installed_enabled == Some(false) => return Err(err("VALIDATION_FAILED", "Il plugin è già disattivato.")),
        _ => {}
    }

    // Operazioni, ciascuna con il suo contrario (piano compensabile, master §22.2).
    let mut ops = vec![];
    let mut n = 0;
    let mut next = || {
        n += 1;
        n
    };
    let mut approvals: Vec<&str> = vec![];
    if input.profile_confirm {
        approvals.push("install");
    }
    match input.action {
        Action::Install => {
            ops.push(op(next(), "write_marketplace_files", None, Some("remove_marketplace_files")));
            ops.push(op(next(), "update_marketplace_index", None, Some("update_marketplace_index")));
            if !input.marketplace_known {
                ops.push(op(next(), "marketplace_add", Some(vec!["plugin".into(), "marketplace".into(), "add".into(), "<marketplace>".into(), "--scope".into(), "user".into(), "--json".into()]), Some("marketplace_remove")));
                approvals.push("first_install");
            }
            ops.push(op(next(), "plugin_install", Some(plugin_args("install", &id, input.scope)), Some("plugin_uninstall")));
        }
        Action::Update | Action::RollbackVersion => {
            ops.push(op(next(), "write_marketplace_files", None, Some("remove_marketplace_files")));
            ops.push(op(next(), "update_marketplace_index", None, Some("update_marketplace_index")));
            ops.push(op(next(), "plugin_update", Some(plugin_args("update", &id, input.scope)), Some("plugin_update")));
            if input.action == Action::RollbackVersion {
                approvals.push("rollback_version");
            }
        }
        Action::Enable => ops.push(op(next(), "plugin_enable", Some(plugin_args("enable", &id, input.scope)), Some("plugin_disable"))),
        Action::Disable => ops.push(op(next(), "plugin_disable", Some(plugin_args("disable", &id, input.scope)), Some("plugin_enable"))),
        Action::Remove => {
            ops.push(op(next(), "plugin_uninstall", Some(plugin_args("uninstall", &id, input.scope)), Some("plugin_install")));
            if input.remove_marketplace {
                ops.push(op(next(), "marketplace_remove", Some(vec!["plugin".into(), "marketplace".into(), "remove".into(), MARKETPLACE.into(), "--scope".into(), "user".into(), "--json".into()]), Some("marketplace_add")));
            }
            ops.push(op(next(), "remove_marketplace_files", None, None));
            approvals.push("remove");
        }
    }
    if !input.manually_changed.is_empty() {
        approvals.push("manual_change");
    }

    // Permessi: quelli nuovi rispetto alla versione installata chiedono conferma (T-12).
    let perms: Vec<Value> = input
        .permissions
        .iter()
        .map(|p| {
            let new = input.previous_permissions.as_ref().is_some_and(|prev| !prev.contains(p));
            let mut v = json!({"action": p.action, "scope": p.scope, "reason": p.reason});
            if new {
                v["new"] = json!(true);
            }
            v
        })
        .collect();
    if perms.iter().any(|p| p["new"] == true) {
        approvals.push("new_permission");
    }

    // Cambi attesi nelle impostazioni: solo le chiavi che Plutonio fa cambiare a Claude Code.
    let mut changes = vec![];
    let (file, settings) = match input.scope {
        Scope::User => ("user_settings", input.user_settings.as_ref()),
        Scope::Local => ("project_local_settings", input.local_settings.as_ref()),
    };
    let before = setting_entry(settings, "enabledPlugins", &id).cloned().unwrap_or(Value::Null);
    let after = match input.action {
        Action::Install | Action::Enable => json!(true),
        Action::Disable => json!(false),
        Action::Remove => Value::Null,
        Action::Update | Action::RollbackVersion => before.clone(),
    };
    if !input.marketplace_known && input.action == Action::Install {
        changes.push(json!({"file": "user_settings", "key": format!("extraKnownMarketplaces.{MARKETPLACE}"),
            "before": setting_entry(input.user_settings.as_ref(), "extraKnownMarketplaces", MARKETPLACE).cloned().unwrap_or(Value::Null),
            "after": {"source": {"source": "directory", "path": input.marketplace_path}}}));
    }
    if input.remove_marketplace && input.action == Action::Remove {
        changes.push(json!({"file": "user_settings", "key": format!("extraKnownMarketplaces.{MARKETPLACE}"),
            "before": setting_entry(input.user_settings.as_ref(), "extraKnownMarketplaces", MARKETPLACE).cloned().unwrap_or(Value::Null),
            "after": Value::Null}));
    }
    if before != after {
        changes.push(json!({"file": file, "key": format!("enabledPlugins.{id}"), "before": before, "after": after}));
    }

    let files: Vec<Value> = input.files.iter().map(|(p, h)| json!({"path": p, "sha256": h})).collect();
    let mut warnings: Vec<String> = vec![];
    if input.license_unknown {
        warnings.push("Licenza sconosciuta: va bene per l'uso personale su questo computer, non per distribuirlo.".into());
    }
    for l in &input.user_limits {
        warnings.push(format!("Limite che hai scritto: {l}"));
    }
    for f in &input.manually_changed {
        warnings.push(format!("Il file {f} è stato modificato a mano dopo l'installazione."));
    }
    if approvals.contains(&"first_install") {
        warnings.push("È la prima installazione: Plutonio aggiunge il suo elenco di plugin alle impostazioni di Claude Code.".into());
    }
    if input.standing_consent {
        approvals.retain(|a| !matches!(*a, "install" | "first_install" | "new_permission"));
    }
    approvals.dedup();

    let mut plan = json!({
        "schema_version": "0.1",
        "id": input.id,
        "action": input.action.as_str(),
        "target": {"kind": input.target_kind, "version_id": input.version_id},
        "plugin": {"name": input.plugin_name, "version": input.plugin_version, "previous_version": input.previous_version, "marketplace": MARKETPLACE},
        "scope": input.scope.as_str(),
        "runtime": {"host": "claude-code", "version": input.runtime_version, "config_dir_source": input.config_dir_source},
        "operations": ops,
        "settings_changes": changes,
        "files": files,
        "permissions": perms,
        "required_approvals": approvals,
        "warnings": warnings,
        "created_at": input.created_at,
        "expires_at": input.expires_at,
    });
    if let Some(p) = &input.package_id {
        plan["target"]["package_id"] = json!(p);
    }
    if let Some(p) = &input.project_id {
        plan["project_id"] = json!(p);
    }
    let hash = plan_hash(&plan);
    plan["plan_hash"] = json!(hash);
    let preview = preview(input, &plan);
    Ok((plan, preview))
}

/// Impronta del piano: JSON canonico (chiavi ordinate) senza `id`, orari e impronta stessa.
pub fn plan_hash(plan: &Value) -> String {
    let mut p = plan.clone();
    if let Some(o) = p.as_object_mut() {
        for k in ["id", "created_at", "expires_at", "plan_hash"] {
            o.remove(k);
        }
    }
    sha256_hex(canonical(&p).as_bytes())
}

/// JSON con le chiavi ordinate a ogni livello: non dipende da come è stato costruito
/// (nell'area di lavoro `serde_json` può avere «preserve_order» attivo).
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let body: Vec<String> = keys.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&m[*k]))).collect();
            format!("{{{}}}", body.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

fn preview(input: &PlanInput, plan: &Value) -> Value {
    let name = &input.plugin_name;
    let where_ = match input.scope {
        Scope::User => "In tutto Claude Code, per tutti i tuoi progetti".to_string(),
        Scope::Local => format!("Solo nel progetto «{}», solo per te", input.project_name.as_deref().unwrap_or("senza nome")),
    };
    let title = match input.action {
        Action::Install => format!("Installa «{name}»"),
        Action::Update => format!("Aggiorna «{name}» alla versione {}", input.plugin_version),
        Action::Enable => format!("Riattiva «{name}»"),
        Action::Disable => format!("Disattiva «{name}»"),
        Action::Remove => format!("Rimuovi «{name}»"),
        Action::RollbackVersion => format!("Riporta «{name}» alla versione {}", input.plugin_version),
    };
    let settings_lines: Vec<Value> = plan["settings_changes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let file = if c["file"] == "user_settings" { "Impostazioni utente di Claude Code" } else { "Impostazioni personali del progetto (.claude/settings.local.json)" };
            let key = c["key"].as_str().unwrap_or("");
            let line = if c["after"].is_null() {
                format!("{key}: tolta")
            } else if key.starts_with("extraKnownMarketplaces.") {
                format!("{key}: cartella di Plutonio")
            } else {
                format!("{key} = {}", c["after"])
            };
            json!({"file": file, "line": line})
        })
        .collect();
    let permissions: Vec<String> = if input.permissions.is_empty() {
        vec!["Nessun permesso particolare: sono istruzioni per Claude, non programmi".into()]
    } else {
        input.permissions.iter().map(|p| {
            let new = plan["permissions"].as_array().into_iter().flatten().any(|q| q["scope"] == p.scope.as_str() && q["action"] == p.action.as_str() && q["new"] == true);
            format!("{}{} — {}", if new { "NUOVO: " } else { "" }, p.scope, p.reason)
        }).collect()
    };
    let reasons = plan["required_approvals"].clone();
    let needed = reasons.as_array().is_some_and(|a| !a.is_empty());
    json!({
        "plan_id": plan["id"], "plan_hash": plan["plan_hash"], "action": plan["action"],
        "title": title,
        "where": where_,
        "what_it_does": if input.what_it_does.trim().is_empty() { "Nessuna descrizione disponibile.".to_string() } else { input.what_it_does.clone() },
        "adds": input.parts.iter().filter(|_| input.action.writes_files()).map(|p| json!({"kind": p.kind, "name": p.name, "description": p.description})).collect::<Vec<_>>(),
        "settings_changes": settings_lines,
        "permissions": permissions,
        "how_to_remove": "Dalla schermata «Installati», pulsante «Rimuovi»: Plutonio lo disinstalla con il comando ufficiale di Claude Code e cancella solo i propri file.",
        "warnings": plan["warnings"],
        "confirmation": {"needed": needed, "reasons": reasons},
        "expires_at": plan["expires_at"],
    })
}
