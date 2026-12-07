//! P2-11 — Il modulo di importazione non avvia processi e non usa la rete.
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
fn import_never_spawns_processes_or_opens_network_connections() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() >= 6);
    let forbidden = [
        "std::process", "process::Command", "Command::new", "std::net", "TcpStream", "TcpListener", "UdpSocket",
        "reqwest", "ureq", "hyper::", "tokio::net", "libloading", "dlopen", "set_permissions", "PermissionsExt",
    ];
    for (name, text) in &files {
        for word in forbidden {
            assert!(!text.contains(word), "{name} contiene `{word}`");
        }
    }
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    for dep in ["reqwest", "ureq", "hyper", "tokio", "curl", "git2", "plutonio-fetch"] {
        assert!(!manifest.contains(&format!("\n{dep} ")), "dipendenza di rete o di processo: {dep}");
    }
}
