//! Tappa 9.2 — Client del repository dell'ecosistema contro un GitHub finto su 127.0.0.1.
//! Il server imita l'API dei contenuti: file in base64 con `sha`, cartelle come elenco, `PUT` che
//! crea (senza `sha`) o aggiorna (con lo `sha` giusto, altrimenti 409), 401 con un token sbagliato.
use base64::Engine;
use plutonio_core::ErrorCode;
use plutonio_fetch::ecosystem_repo::EcosystemRepo;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const TOKEN: &str = "github_pat_PROVA_0123456789";
type Files = Arc<Mutex<BTreeMap<String, (Vec<u8>, String)>>>;

fn start(files: Files, log: Arc<Mutex<Vec<String>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    std::thread::spawn(move || {
        let mut counter = 0u64;
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let (mut auth, mut len) = (String::new(), 0usize);
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                let t = h.trim().to_string();
                if t.is_empty() {
                    break;
                }
                let lower = t.to_ascii_lowercase();
                if lower.starts_with("authorization:") {
                    auth = t[14..].trim().to_string();
                }
                if lower.starts_with("content-length:") {
                    len = t[15..].trim().parse().unwrap();
                }
            }
            let mut body = vec![0u8; len];
            reader.read_exact(&mut body).unwrap();
            let method = line.split_whitespace().next().unwrap_or("").to_string();
            let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
            log.lock().unwrap().push(format!("{method} {path}"));
            let prefix = "/repos/valerio/eco/contents/";
            let (status, out): (&str, Value) = if auth != format!("Bearer {TOKEN}") {
                ("401 Unauthorized", json!({"message": "Bad credentials"}))
            } else if !path.starts_with(prefix) && path != "/repos/valerio/eco/contents/" {
                ("404 Not Found", json!({"message": "Not Found"}))
            } else {
                let rel = path.trim_start_matches(prefix).to_string();
                let mut f = files.lock().unwrap();
                match method.as_str() {
                    "GET" => {
                        if let Some((bytes, sha)) = f.get(&rel) {
                            ("200 OK", json!({"type": "file", "encoding": "base64", "sha": sha, "content": base64::engine::general_purpose::STANDARD.encode(bytes)}))
                        } else {
                            let dir = format!("{rel}/");
                            let mut names: Vec<Value> = vec![];
                            for k in f.keys().filter(|k| k.starts_with(&dir)) {
                                let rest = &k[dir.len()..];
                                let (name, is_dir) = match rest.split_once('/') {
                                    Some((d, _)) => (d, true),
                                    None => (rest, false),
                                };
                                let e = json!({"name": name, "type": if is_dir { "dir" } else { "file" }});
                                if !names.contains(&e) {
                                    names.push(e);
                                }
                            }
                            if names.is_empty() {
                                ("404 Not Found", json!({"message": "Not Found"}))
                            } else {
                                ("200 OK", Value::Array(names))
                            }
                        }
                    }
                    "PUT" => {
                        let v: Value = serde_json::from_slice(&body).unwrap();
                        let content = base64::engine::general_purpose::STANDARD.decode(v["content"].as_str().unwrap()).unwrap();
                        let current = f.get(&rel).map(|x| x.1.clone());
                        let given = v["sha"].as_str().map(str::to_string);
                        if current != given {
                            ("409 Conflict", json!({"message": "sha mismatch"}))
                        } else {
                            counter += 1;
                            let sha = format!("{counter:040x}");
                            let created = current.is_none();
                            f.insert(rel, (content, sha.clone()));
                            (if created { "201 Created" } else { "200 OK" }, json!({"content": {"sha": sha}}))
                        }
                    }
                    _ => ("405 Method Not Allowed", json!({})),
                }
            };
            let body = out.to_string();
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    base
}

#[test]
fn p9_02_ecosystem_repo_reads_and_writes_only_its_repository() {
    let files: Files = Default::default();
    let log = Arc::new(Mutex::new(vec![]));
    let base = start(files.clone(), log.clone());
    let repo = EcosystemRepo::for_local_tests(&base, "valerio/eco", TOKEN).unwrap();

    assert_eq!(repo.get_file("ecosystem.json").unwrap(), None, "file assente = None");
    assert!(repo.list_dir("members").unwrap().is_empty());

    let sha1 = repo.put_file("ecosystem.json", b"{\"a\":1}", None, "Plutonio: crea l'ecosistema").unwrap();
    let got = repo.get_file("ecosystem.json").unwrap().unwrap();
    assert_eq!(got.bytes, b"{\"a\":1}");
    assert_eq!(got.sha, sha1);

    // Aggiornare senza lo sha giusto è un conflitto, mai una sovrascrittura.
    let e = repo.put_file("ecosystem.json", b"{\"a\":2}", None, "x").unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict);
    let e = repo.put_file("ecosystem.json", b"{\"a\":2}", Some("0000"), "x").unwrap_err();
    assert_eq!(e.code, ErrorCode::Conflict);
    repo.put_file("ecosystem.json", b"{\"a\":2}", Some(&sha1), "x").unwrap();

    repo.put_file("members/pc1.json", b"{}", None, "x").unwrap();
    repo.put_file("changes/pc1/000001.json", b"{}", None, "x").unwrap();
    let mut members = repo.list_dir("members").unwrap();
    members.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].name, "pc1.json");
    let changes = repo.list_dir("changes").unwrap();
    assert!(changes[0].is_dir && changes[0].name == "pc1");

    // Nessun percorso esce dal repository.
    assert!(repo.get_file("../other/ecosystem.json").is_err());
    assert!(repo.put_file("a/../../b", b"x", None, "x").is_err());

    // Token sbagliato: messaggio chiaro, e il token non compare da nessuna parte nell'errore.
    let bad = EcosystemRepo::for_local_tests(&base, "valerio/eco", "github_pat_SBAGLIATO").unwrap();
    let e = bad.get_file("ecosystem.json").unwrap_err();
    assert_eq!(e.code, ErrorCode::ApprovalRequired);
    let text = format!("{e:?} {}", serde_json::to_string(&e.details).unwrap());
    assert!(!text.contains("SBAGLIATO") && !text.contains(TOKEN));

    // Tutte le richieste sono andate al solo repository, solo con GET e PUT.
    for l in log.lock().unwrap().iter() {
        assert!(l.starts_with("GET /repos/valerio/eco/contents/") || l.starts_with("PUT /repos/valerio/eco/contents/"), "{l}");
    }
}

#[test]
fn p9_02_real_client_only_talks_https_to_api_github() {
    assert!(EcosystemRepo::for_local_tests("https://evil.example", "valerio/eco", TOKEN).is_err());
    let r = EcosystemRepo::new("valerio/eco", TOKEN).unwrap();
    assert_eq!(r.repo(), "valerio/eco");
    // Non si scrive mai un file oltre 1 MB.
    let big = vec![b'x'; plutonio_fetch::ecosystem_repo::MAX_FILE + 1];
    assert_eq!(r.put_file("x.json", &big, None, "x").unwrap_err().code, ErrorCode::LimitExceeded);
}
