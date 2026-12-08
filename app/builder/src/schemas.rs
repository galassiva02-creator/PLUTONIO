//! Schemi delle risposte del modello. Lo schema completo controlla; quello «per il modello»
//! è la sua versione accettata da `--json-schema` (vedi `plutonio_model::model_schema`).
use serde_json::Value;

pub const BUILDER_QUESTION: &str = include_str!("../../../architecture/schemas/builder-question.schema.json");
pub const BUILD_SPEC: &str = include_str!("../../../architecture/schemas/build-spec.schema.json");
pub const BUILD_PLAN: &str = include_str!("../../../architecture/schemas/build-plan.schema.json");

/// Campi della specifica che compila Plutonio, non il modello.
pub const SPEC_FIELDS_BY_PLUTONIO: [&str; 6] = ["schema_version", "id", "session_id", "created_at", "target_runtime", "language"];

pub fn parse(src: &str) -> Value {
    serde_json::from_str(src).expect("schema JSON valido")
}

/// Controlla `value` con lo schema completo; ritorna il primo errore in forma leggibile.
pub fn check(src: &str, value: &Value) -> Result<(), String> {
    let schema = parse(src);
    let v = jsonschema::options().should_validate_formats(true).build(&schema).expect("schema valido");
    let first = v.iter_errors(value).next().map(|e| format!("{} ({})", e, e.instance_path()));
    match first {
        None => Ok(()),
        Some(e) => Err(e),
    }
}

pub fn question_for_model() -> Value {
    plutonio_model::model_schema(&parse(BUILDER_QUESTION))
}

/// Specifica senza i campi che compila Plutonio.
pub fn spec_for_model() -> Value {
    let mut s = plutonio_model::model_schema(&parse(BUILD_SPEC));
    let props = s["properties"].as_object_mut().expect("properties");
    for k in SPEC_FIELDS_BY_PLUTONIO {
        props.remove(k);
    }
    let req: Vec<Value> = s["required"].as_array().expect("required").iter()
        .filter(|r| !SPEC_FIELDS_BY_PLUTONIO.contains(&r.as_str().unwrap_or(""))).cloned().collect();
    s["required"] = Value::Array(req);
    s
}
