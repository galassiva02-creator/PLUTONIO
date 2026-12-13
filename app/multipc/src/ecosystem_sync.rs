//! Parti nuove dell'ecosistema nella 1.7.0 (D-67, FR-079): inventario condiviso e scelte dei moduli per tutto
//! Claude Code. Viaggiano come cambi firmati (`record_change`), come le esclusioni dello Standard; la base firmata
//! viaggia allo stesso modo (`base.published`, vedi `plutonio-ecosystem::base_update`).
use crate::ecosystem::{current, device, record_change};
use plutonio_core::error::{AppError, Result};
use plutonio_core::store::Store;
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

/// Pubblica il riassunto dell'inventario se questo PC è in un ecosistema e l'impronta è cambiata dall'ultima volta.
pub fn publish_inventory(store: &Store, inv: &Value) -> Result<bool> {
    if current(store)?.is_none() {
        return Ok(false);
    }
    let fp = inv["fingerprint"].as_str().unwrap_or("");
    let last: Option<String> = store
        .conn()
        .query_row(
            "SELECT json_extract(payload_json, '$.fingerprint') FROM ecosystem_change c JOIN ecosystem_member m ON m.fingerprint = c.device_fingerprint
             WHERE c.kind = 'inventory.published' AND m.is_self = 1 ORDER BY c.seq DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();
    if last.as_deref() == Some(fp) {
        return Ok(false);
    }
    let name = device(store)?.and_then(|d| d["name"].as_str().map(str::to_string)).unwrap_or_else(|| "questo PC".into());
    let summary = json!({
        "device_name": name, "generated_at": inv["generated_at"], "fingerprint": fp, "counts": inv["counts"],
        "plugins": inv["plugins"].as_array().into_iter().flatten().map(|p| json!({"id": p["id"], "enabled": p["enabled"]})).collect::<Vec<_>>(),
        "hooks": inv["hooks"].as_array().into_iter().flatten().map(|h| json!({"source": h["source"], "fingerprint": h["fingerprint"]})).collect::<Vec<_>>(),
        "connectors": inv["connectors"], "permissions": inv["permissions"],
    });
    record_change(store, "inventory.published", summary)?;
    Ok(true)
}

/// L'ultimo inventario pubblicato da ogni altro PC accettato.
pub fn other_inventories(store: &Store) -> Result<Vec<Value>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT c.device_fingerprint, c.payload_json FROM ecosystem_change c JOIN ecosystem_member m ON m.fingerprint = c.device_fingerprint
             WHERE c.kind = 'inventory.published' AND c.state = 'applied' AND m.state = 'accepted' AND m.is_self = 0 ORDER BY c.seq",
        )
        .map_err(st)?;
    let mut last: BTreeMap<String, Value> = BTreeMap::new();
    for r in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(st)? {
        let (fp, payload) = r.map_err(st)?;
        last.insert(fp, serde_json::from_str(&payload).unwrap_or(Value::Null));
    }
    Ok(last.into_values().collect())
}

/// L'ultima scelta (acceso o spento per tutto Claude Code) di ogni modulo, fatta da un altro PC accettato.
pub fn module_choices(store: &Store) -> Result<BTreeMap<String, bool>> {
    let mut q = store
        .conn()
        .prepare(
            "SELECT c.payload_json FROM ecosystem_change c JOIN ecosystem_member m ON m.fingerprint = c.device_fingerprint
             WHERE c.kind = 'module.user' AND c.state = 'applied' AND m.state = 'accepted' AND m.is_self = 0 ORDER BY c.created_at, c.seq",
        )
        .map_err(st)?;
    let mut out = BTreeMap::new();
    for r in q.query_map([], |r| r.get::<_, String>(0)).map_err(st)? {
        let v: Value = serde_json::from_str(&r.map_err(st)?).unwrap_or(Value::Null);
        if let (Some(m), Some(on)) = (v["module"].as_str(), v["enabled"].as_bool()) {
            out.insert(m.to_string(), on);
        }
    }
    Ok(out)
}
