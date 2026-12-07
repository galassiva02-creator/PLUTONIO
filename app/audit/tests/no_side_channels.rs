//! P3-08 — La verifica non usa la rete, non avvia processi, non legge l'ambiente e non scrive file.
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
fn audit_has_no_network_processes_or_writes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() >= 4);
    let forbidden = [
        "std::process", "Command::new", "std::net", "TcpStream", "TcpListener", "UdpSocket", "ureq", "reqwest", "hyper::",
        "env::var", "std::fs", "File::create", "OpenOptions", "rusqlite", "set_permissions", "unsafe ",
    ];
    for (name, text) in &files {
        for word in forbidden {
            assert!(!text.contains(word), "{name} contiene `{word}`");
        }
    }
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let deps = manifest.split("[dependencies]").nth(1).unwrap().split("[dev-dependencies]").next().unwrap();
    let names: Vec<&str> = deps.lines().filter_map(|l| l.split([' ', '=']).next()).filter(|n| !n.is_empty()).collect();
    assert_eq!(names, ["plutonio-import", "regex", "serde", "serde_json", "sha2"], "dipendenze inattese");
}
