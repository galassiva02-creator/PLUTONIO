//! Ritrova nella sorgente la definizione originale di un componente: il gestore di
//! hook, la voce del server MCP o LSP, il monitor, l'intestazione di un file Markdown.
//! Le impronte sono calcolate come nell'importazione (`plutonio-import`, parse.rs).
use crate::Input;
use plutonio_import::text::{split_frontmatter, Frontmatter};
use serde_json::{Map, Value};

/// Definizione ritrovata.
#[derive(Debug, Clone, PartialEq)]
pub enum Raw {
    Hook { event: String, matcher: String, handler: Value, path: String },
    /// Modulo JavaScript della chiave `modules`: non analizzato.
    HookModule { path: String },
    Mcp { config: Map<String, Value>, path: String },
    Lsp { config: Map<String, Value>, path: String },
    Monitor { entry: Map<String, Value>, path: String },
    Markdown { frontmatter: Frontmatter, body: String, path: String },
    Manifest { doc: Option<Value>, text: Option<String>, path: String },
}

fn hash(text: &str) -> String {
    plutonio_import::sha256_tagged(text.as_bytes())
}

fn json_doc(text: &str) -> Option<Value> {
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).ok()
}

/// Tutti gli oggetti sotto una chiave data, a qualsiasi profondità (al massimo 6 livelli).
fn under_key<'v>(v: &'v Value, key: &str, depth: u32, out: &mut Vec<&'v Value>) {
    if depth > 6 {
        return;
    }
    match v {
        Value::Object(m) => {
            for (k, child) in m {
                if k == key {
                    out.push(child);
                }
                under_key(child, key, depth + 1, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|c| under_key(c, key, depth + 1, out)),
        _ => {}
    }
}

fn event_maps(v: &Value) -> Vec<&Map<String, Value>> {
    match v {
        Value::Object(m) => vec![m],
        Value::Array(a) => a.iter().filter_map(Value::as_object).collect(),
        _ => vec![],
    }
}

pub fn definition(input: &Input) -> Option<Raw> {
    let path = input.path().to_string();
    let ctype = input.component_type();
    if ctype == "plugin" {
        let manifest = if path.ends_with("plugin.json") { Some(path.clone()) } else { None };
        return Some(match manifest {
            Some(p) => {
                let text = input.source.text(&p);
                Raw::Manifest { doc: text.as_deref().and_then(json_doc), text, path: p }
            }
            None => Raw::Manifest { doc: None, text: None, path },
        });
    }
    let text = input.source.text(&path)?;
    if path.ends_with(".md") && matches!(ctype, "skill" | "agent" | "command" | "rule_context" | "output_style") {
        let (fm, body) = split_frontmatter(&text);
        return Some(Raw::Markdown { frontmatter: fm, body: body.to_string(), path });
    }
    // Componenti dentro un'intestazione Markdown (hook di skill e agent).
    let doc = if path.ends_with(".md") {
        match split_frontmatter(&text).0 {
            Frontmatter::Parsed(m) => Value::Object(m),
            _ => return None,
        }
    } else {
        json_doc(&text)?
    };
    let target = input.content_hash;
    match ctype {
        "hook" => {
            if input.name().starts_with("module:") {
                return Some(Raw::HookModule { path });
            }
            let mut candidates = Vec::new();
            under_key(&doc, "hooks", 0, &mut candidates);
            for c in candidates {
                for events in event_maps(c) {
                    for (event, groups) in events {
                        for group in groups.as_array().into_iter().flatten() {
                            let matcher = group["matcher"].as_str().filter(|m| !m.is_empty()).unwrap_or("*");
                            for handler in group["hooks"].as_array().into_iter().flatten() {
                                let canonical = serde_json::to_string(handler).unwrap_or_default();
                                if hash(&format!("{event}\0{matcher}\0{canonical}")) == target {
                                    return Some(Raw::Hook { event: event.clone(), matcher: matcher.to_string(), handler: handler.clone(), path });
                                }
                            }
                        }
                    }
                }
            }
            None
        }
        "mcp_server" | "lsp_server" => {
            let key = if ctype == "mcp_server" { "mcpServers" } else { "lspServers" };
            let mut maps = Vec::new();
            under_key(&doc, key, 0, &mut maps);
            maps.push(&doc);
            let name = input.name();
            for m in maps {
                for map in event_maps(m) {
                    if let Some(Value::Object(cfg)) = map.get(name) {
                        if hash(&serde_json::to_string(&map[name]).unwrap_or_default()) == target {
                            return Some(if ctype == "mcp_server" {
                                Raw::Mcp { config: cfg.clone(), path }
                            } else {
                                Raw::Lsp { config: cfg.clone(), path }
                            });
                        }
                    }
                }
            }
            None
        }
        "monitor" => {
            let mut lists = Vec::new();
            under_key(&doc, "monitors", 0, &mut lists);
            lists.push(&doc);
            for l in lists {
                for entry in l.as_array().into_iter().flatten() {
                    if hash(&serde_json::to_string(entry).unwrap_or_default()) == target {
                        return entry.as_object().map(|e| Raw::Monitor { entry: e.clone(), path });
                    }
                }
            }
            None
        }
        _ => None,
    }
}
