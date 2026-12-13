//! Inventario di Claude Code (1.7.0, D-67, FR-078, T-126): plugin, hook, connettori e regole di permesso in un'unica
//! pagina, con un'impronta corta da confrontare fra i computer. Solo letture: dei file di Claude Code si leggono i
//! nomi delle chiavi e le regole di permesso, mai i valori di configurazione dei connettori (possono avere chiavi).
//!
//! Le parti che cambiano da un PC all'altro per natura restano fuori dall'impronta: plugin e connettori dei singoli
//! progetti, e il contenuto degli hook generati da Plutonio (contengono il percorso del programma su quel PC).
use plutonio_core::store::sha256_hex;
use serde_json::{json, Value};
use std::path::Path;

fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

/// Costruisce l'inventario da: elenco dei plugin di Claude Code (come lo dà l'installatore), cartella delle
/// impostazioni di Claude Code, cartella dei dati di Plutonio.
pub fn build(plugins: &[Value], config_dir: Option<&Path>, data: &Path, now: &str) -> Value {
    let mut plugin_rows: Vec<Value> = plugins
        .iter()
        .filter(|p| p["scope"].as_str().unwrap_or("user") == "user")
        .filter_map(|p| p["id"].as_str().map(|id| json!({"id": id, "enabled": p["enabled"] == true, "version": p["version"]})))
        .collect();
    plugin_rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));

    let hooks = crate::hooks::inventory(plugins, config_dir, data);
    let mut hook_rows: Vec<Value> = hooks["plugins"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| {
            // Gli hook di Plutonio si confrontano per numero, non per impronta (percorso diverso su ogni PC).
            let fp = if h["status"] == "plutonio" { json!(format!("plutonio:{}", h["count"])) } else { h["fingerprint"].clone() };
            json!({"source": h["id"], "status": h["status"], "count": h["count"], "enabled": h["enabled"], "fingerprint": fp})
        })
        .collect();
    hook_rows.sort_by(|a, b| a["source"].as_str().cmp(&b["source"].as_str()));

    let (mut connectors, mut allow, mut ask, mut deny) = (vec![], vec![], vec![], vec![]);
    if let Some(c) = config_dir {
        // `.claude.json` sta accanto alla cartella del profilo o dentro, a seconda di come è configurato Claude Code.
        let cj = [c.join(".claude.json"), c.parent().map(|p| p.join(".claude.json")).unwrap_or_default()].into_iter().find(|p| p.is_file());
        if let Some(cj) = cj {
            let v = read_json(&cj);
            connectors = v["mcpServers"].as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
        }
        let s = read_json(&c.join("settings.json"));
        let list = |k: &str| -> Vec<String> { s["permissions"][k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect() };
        (allow, ask, deny) = (list("allow"), list("ask"), list("deny"));
    }
    connectors.sort();
    for v in [&mut allow, &mut ask, &mut deny] {
        v.sort();
    }
    let core = json!({
        "plugins": plugin_rows.iter().map(|p| json!({"id": p["id"], "enabled": p["enabled"]})).collect::<Vec<_>>(),
        "hooks": hook_rows.iter().map(|h| json!({"source": h["source"], "fingerprint": h["fingerprint"]})).collect::<Vec<_>>(),
        "connectors": connectors, "permissions": {"allow": allow, "ask": ask, "deny": deny},
    });
    let fp = sha256_hex(core.to_string().as_bytes()).trim_start_matches("sha256:").to_string();
    json!({
        "generated_at": now,
        "fingerprint": fp, "short": &fp[..12],
        "counts": {"plugins": plugin_rows.len(), "plugins_on": plugin_rows.iter().filter(|p| p["enabled"] == true).count(),
            "hooks": hooks["at_start"], "hooks_to_decide": hooks["to_decide"], "connectors": core["connectors"].as_array().map_or(0, |a| a.len()),
            "permission_rules": allow.len() + ask.len() + deny.len()},
        "plugins": plugin_rows, "hooks": hook_rows, "connectors": core["connectors"], "permissions": core["permissions"],
    })
}

/// Riassunto da condividere nell'ecosistema: solo nomi, stati e impronte (niente percorsi né configurazioni).
pub fn summary(inv: &Value, device_name: &str) -> Value {
    json!({
        "device_name": device_name, "generated_at": inv["generated_at"], "fingerprint": inv["fingerprint"], "counts": inv["counts"],
        "plugins": inv["plugins"].as_array().into_iter().flatten().map(|p| json!({"id": p["id"], "enabled": p["enabled"]})).collect::<Vec<_>>(),
        "hooks": inv["hooks"].as_array().into_iter().flatten().map(|h| json!({"source": h["source"], "fingerprint": h["fingerprint"]})).collect::<Vec<_>>(),
        "connectors": inv["connectors"], "permissions": inv["permissions"],
    })
}

/// Differenze fra l'inventario di questo PC e il riassunto di un altro: che cosa c'è solo qui, solo là, o diverso.
pub fn compare(mine: &Value, other: &Value) -> Value {
    let set = |v: &Value, k: &str, f: &dyn Fn(&Value) -> String| -> std::collections::BTreeSet<String> { v[k].as_array().into_iter().flatten().map(f).collect() };
    let plug = |p: &Value| format!("{}{}", p["id"].as_str().unwrap_or(""), if p["enabled"] == true { "" } else { " (spento)" });
    let hook = |h: &Value| format!("{} [{}]", h["source"].as_str().unwrap_or(""), h["fingerprint"].as_str().map(|f| &f[..f.len().min(12)]).unwrap_or(""));
    let name = |c: &Value| c.as_str().unwrap_or("").to_string();
    let mut out = serde_json::Map::new();
    for (k, f) in [("plugins", &plug as &dyn Fn(&Value) -> String), ("hooks", &hook), ("connectors", &name)] {
        let (a, b) = (set(mine, k, f), set(other, k, f));
        out.insert(k.into(), json!({"only_here": a.difference(&b).collect::<Vec<_>>(), "only_there": b.difference(&a).collect::<Vec<_>>()}));
    }
    let perm_same = mine["permissions"] == other["permissions"];
    out.insert("permissions_same".into(), json!(perm_same));
    out.insert("same".into(), json!(mine["fingerprint"] == other["fingerprint"]));
    Value::Object(out)
}
