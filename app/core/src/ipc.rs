//! Punto d'ingresso unico per l'interfaccia: una richiesta JSON, una risposta JSON o un errore tipizzato.
//! Ogni richiesta è validata con `architecture/schemas/ipc-request.schema.json` prima di essere eseguita:
//! un comando non previsto dal contratto non arriva mai al codice.
use crate::error::{AppError, ErrorCode, Result};
use crate::logs::Logger;
use crate::store::Store;
use crate::{audit_log, backup, catalog, policy, projects, settings};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::OnceLock;

const REQUEST_SCHEMA: &str = include_str!("../../../architecture/schemas/ipc-request.schema.json");

fn validator() -> &'static jsonschema::Validator {
    static V: OnceLock<jsonschema::Validator> = OnceLock::new();
    V.get_or_init(|| {
        let schema: Value = serde_json::from_str(REQUEST_SCHEMA).expect("schema JSON valido");
        jsonschema::validator_for(&schema).expect("schema delle richieste valido")
    })
}

pub struct App {
    store: Store,
    logger: Logger,
}

fn out<T: Serialize>(value: T) -> Result<Value> {
    serde_json::to_value(value)
        .map_err(|e| AppError::new(ErrorCode::Internal, "Errore interno.").with_details(json!({ "cause": e.to_string() })))
}

fn parse<T: serde::de::DeserializeOwned>(args: &Value) -> Result<T> {
    serde_json::from_value(args.clone()).map_err(|e| {
        AppError::new(ErrorCode::ValidationFailed, "Richiesta non valida.").with_details(json!({ "cause": e.to_string() }))
    })
}

fn text<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

impl App {
    pub fn open(data_dir: &Path) -> Result<App> {
        let logger = Logger::new(&data_dir.join("logs"));
        match Store::open(data_dir) {
            Ok(store) => {
                logger.write(store.masker(), "INFO", "archivio aperto");
                Ok(App { store, logger })
            }
            Err(e) => {
                std::fs::create_dir_all(data_dir.join("logs")).ok();
                logger.write(&Default::default(), "ERROR", &format!("apertura fallita: {e} {}", e.details));
                Err(e)
            }
        }
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Esegue una richiesta. Gli errori finiscono anche nel log tecnico, mascherati.
    pub fn handle(&mut self, request: &Value) -> Result<Value> {
        let result = self.dispatch(request);
        if let Err(e) = &result {
            let command = request.get("command").and_then(Value::as_str).unwrap_or("?");
            self.logger.write(self.store.masker(), "WARN", &format!("{command}: {e} {}", e.details));
        }
        result
    }

    fn dispatch(&mut self, request: &Value) -> Result<Value> {
        if let Some(err) = validator().iter_errors(request).next() {
            let known = request.get("command").and_then(Value::as_str).unwrap_or("");
            return Err(AppError::new(ErrorCode::ValidationFailed, "Richiesta non prevista o non valida.")
                .with_details(json!({ "command": known, "cause": err.to_string().chars().take(300).collect::<String>() })));
        }
        let command = request["command"].as_str().unwrap_or_default();
        let args = &request["args"];
        let store = &mut self.store;
        match command {
            "app_status" => out(store.status()?),

            "catalog_search" => out(catalog::search(store, &parse(args)?)?),
            "component_get" => out(catalog::get(store, text(args, "id"))?),
            "component_archive" => {
                catalog::archive(store, text(args, "id"))?;
                out(json!({ "archived": true }))
            }
            "catalog_load_json" => out(catalog::load_text(store, text(args, "text"), text(args, "file_name"))?),
            "catalog_load_fixtures" => out(catalog::load_fixtures(store)?),

            "project_list" => {
                let include = args.get("include_archived").and_then(Value::as_bool).unwrap_or(false);
                out(projects::list(store.conn(), include)?)
            }
            "project_create" => out(projects::create(store, &parse(args)?)?),
            "project_update" => {
                let mut rest = args.clone();
                rest.as_object_mut().map(|o| o.remove("id"));
                out(projects::update(store, text(args, "id"), &parse(&rest)?)?)
            }
            "project_archive" => out(projects::archive(store, text(args, "id"))?),

            "settings_get" => out(settings::get(store.conn())?),
            "settings_set" => out(settings::set(store, text(args, "key"), &args["value"])?),

            "backup_create" => out(backup::create(store)?),
            "backup_list" => out(backup::list(store)?),
            "backup_restore" => out(backup::restore(store, text(args, "id"), args.get("approval_id").and_then(Value::as_str))?),

            "approval_request" => out(policy::request(store, text(args, "subject_type"), text(args, "subject_id"))?),
            "approval_decide" => out(policy::decide(
                store,
                text(args, "subject_type"),
                text(args, "subject_id"),
                text(args, "plan_hash"),
                text(args, "decision"),
            )?),

            "audit_list" => {
                let filter = audit_log::ListFilter {
                    action_prefix: args.get("action_prefix").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string),
                    outcome: args.get("outcome").and_then(Value::as_str).map(str::to_string),
                    limit: args.get("limit").and_then(Value::as_u64).unwrap_or(100) as u32,
                    offset: args.get("offset").and_then(Value::as_u64).unwrap_or(0) as u32,
                };
                let total: i64 = store.conn().query_row("SELECT count(*) FROM audit_event", [], |r| r.get(0))?;
                out(json!({ "total": total, "items": audit_log::list(store.conn(), &filter)? }))
            }
            "audit_verify" => out(audit_log::verify(store.conn())?),

            // Irraggiungibile: lo schema ammette solo i comandi elencati sopra.
            other => Err(AppError::new(ErrorCode::ValidationFailed, "Comando non previsto.")
                .with_details(json!({ "command": other }))),
        }
    }
}
