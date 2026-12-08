//! Blueprint della Fase 6 §8 — L'orchestratore non avvia processi da sé (passa da plutonio-model) e non apre connessioni di rete.
//! Controllo automatico sul codice sorgente e sulle dipendenze dirette.
use std::path::Path;

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push((path.display().to_string(), std::fs::read_to_string(&path).unwrap()));
        }
    }
}

#[test]
fn orchestrator_never_spawns_processes_or_opens_network_connections() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() >= 3);
    let forbidden = [
        "std::process", "process::Command", "Command::new", "std::net", "TcpStream", "TcpListener", "UdpSocket",
        "reqwest", "ureq", "hyper::", "tokio::net", "libloading", "dlopen",
    ];
    for (name, text) in &files {
        for word in forbidden {
            assert!(!text.contains(word), "{name} contiene `{word}`");
        }
    }
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    for dep in ["reqwest", "ureq", "hyper", "tokio", "curl", "git2"] {
        assert!(!manifest.contains(&format!("\n{dep} ")), "dipendenza di rete o di processo: {dep}");
    }
    assert!(manifest.contains("jsonschema = { version = \"0.64.1\", default-features = false }"), "jsonschema senza funzioni di rete");
}
