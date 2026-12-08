//! P2-11 — La rete esiste solo in questo modulo, solo in lettura e senza credenziali; nessun processo.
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
fn fetch_only_reads_and_never_spawns_processes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(!files.is_empty());
    let forbidden = [
        "std::process", "Command::new", "TcpListener", "UdpSocket", ".post(", ".put(", ".patch(", ".delete(",
        "Authorization", "authorization", "GITHUB_TOKEN", "env::var", "set_permissions",
    ];
    // Fase 9 (D-34): il solo `ecosystem_repo.rs` può scrivere (`PUT`) con il token, e solo sul repository dell'ecosistema.
    let write_ok = ["ecosystem_repo.rs"];
    for (name, text) in &files {
        let exempt = write_ok.iter().any(|f| name.ends_with(f));
        for word in forbidden {
            if exempt && matches!(word, ".put(" | "Authorization") {
                continue;
            }
            // D-41: il token di sola lettura della persona, solo in `get` (lettura) e solo verso l'API.
            if name.ends_with("lib.rs") && word == "Authorization" {
                assert_eq!(text.matches("Authorization").count(), 1, "una sola intestazione di accesso, nel solo `get`");
                continue;
            }
            assert!(!text.contains(word), "{name} contiene `{word}`");
        }
    }
    let eco = files.iter().find(|(n, _)| n.ends_with("ecosystem_repo.rs")).expect("ecosystem_repo.rs");
    assert_eq!(eco.1.matches(".put(").count(), 1, "una sola scrittura, nel solo `put_file`");
    assert!(eco.1.contains("const API: &str = \"https://api.github.com\";"), "solo api.github.com");
}

#[test]
fn no_other_crate_talks_to_the_network() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    // Il ponte di sviluppo ascolta su 127.0.0.1 per le prove dell'interfaccia e non entra nell'app.
    for krate in ["core", "import", "audit", "desktop"] {
        let mut files = Vec::new();
        sources(&workspace.join(krate).join("src"), &mut files);
        for (name, text) in &files {
            for word in ["ureq", "reqwest", "hyper::", "std::net", "TcpStream"] {
                assert!(!text.contains(word), "{name} contiene `{word}`");
            }
        }
        let manifest = std::fs::read_to_string(workspace.join(krate).join("Cargo.toml")).unwrap();
        for dep in ["ureq", "reqwest", "hyper", "curl", "git2"] {
            assert!(!manifest.contains(&format!("\n{dep} ")), "{krate}: dipendenza di rete {dep}");
        }
    }
}
