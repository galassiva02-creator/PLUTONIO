//! P2-10 e P2-09 — Il modulo di rete contro un server finto su 127.0.0.1.
//! Nessuna chiamata a internet: il server risponde come risponderebbe GitHub.
use plutonio_core::import::RemoteSource;
use plutonio_core::ipc::App;
use plutonio_core::ErrorCode;
use plutonio_fetch::GithubFetcher;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const SKILL: &str = "---\nname: review\ndescription: Reviews code\n---\nReview.\n";

struct Server {
    base: String,
    log: Arc<Mutex<Vec<String>>>,
}

fn zip_bytes() -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (p, c) in [("owner-repo-0123456/skills/review/SKILL.md", SKILL), ("owner-repo-0123456/LICENSE", "MIT License\n")] {
        w.start_file(p, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(c.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn start() -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let base = format!("http://127.0.0.1:{port}");
    let log = Arc::new(Mutex::new(Vec::new()));
    let (log2, base2) = (log.clone(), base.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut headers = Vec::new();
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                headers.push(h.trim().to_string());
            }
            let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
            log2.lock().unwrap().push(format!("{} {}", line.split_whitespace().next().unwrap_or(""), path));
            let ua = headers.iter().any(|h| h.to_ascii_lowercase().starts_with("user-agent: plutonio/"));
            let auth = headers.iter().any(|h| h.to_ascii_lowercase().starts_with("authorization"));
            assert!(ua, "intestazioni inattese: {headers:?}");
            if auth {
                log2.lock().unwrap().push(format!("AUTH {path}"));
            }
            let (status, extra, body): (&str, String, Vec<u8>) = match path.as_str() {
                "/repos/owner/repo" | "/repos/owner/evil" | "/repos/owner/big" => (
                    "200 OK",
                    String::new(),
                    json!({"full_name": path.trim_start_matches("/repos/"), "default_branch": "main", "license": {"spdx_id": "MIT"}, "stargazers_count": 42, "forks_count": 3, "pushed_at": "2026-12-01T10:00:00Z", "archived": false}).to_string().into_bytes(),
                ),
                "/repos/owner/limited" => ("403 Forbidden", "x-ratelimit-remaining: 0\r\nx-ratelimit-reset: 1796648700\r\n".into(), b"{\"message\":\"rate limit\"}".to_vec()),
                "/repos/owner/missing" => ("404 Not Found", String::new(), b"{}".to_vec()),
                "/repos/owner/repo/commits/heads/main" | "/repos/owner/repo/commits/tags/v1" | "/repos/owner/evil/commits/heads/main" | "/repos/owner/evil2/commits/heads/main" | "/repos/owner/big/commits/heads/main" => ("200 OK", String::new(), SHA.as_bytes().to_vec()),
                p if p == format!("/repos/owner/repo/commits/{}", &SHA[..7]) => ("200 OK", String::new(), SHA.as_bytes().to_vec()),
                "/repos/owner/repo/commits/abcdef0" => ("200 OK", String::new(), SHA.as_bytes().to_vec()),
                p if p.starts_with("/repos/owner/repo/commits/") => ("404 Not Found", String::new(), b"{}".to_vec()),
                p if p == format!("/repos/owner/repo/zipball/{SHA}") => ("302 Found", format!("Location: {base2}/download/archive.zip\r\n"), Vec::new()),
                "/download/archive.zip" => ("200 OK", String::new(), zip_bytes()),
                p if p == format!("/owner/repo/legacy.zip/{SHA}") => ("200 OK", String::new(), zip_bytes()),
                p if p == format!("/repos/owner/evil/zipball/{SHA}") => ("302 Found", "Location: http://evil.example.net/steal.zip\r\n".into(), Vec::new()),
                p if p == format!("/repos/owner/evil2/zipball/{SHA}") => ("302 Found", "Location: https://evil.example.net/steal.zip\r\n".into(), Vec::new()),
                p if p == format!("/repos/owner/big/zipball/{SHA}") => ("200 OK", String::new(), vec![b'x'; 3 * 1024 * 1024]),
                _ => ("404 Not Found", String::new(), Vec::new()),
            };
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n", body.len());
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    Server { base, log }
}

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn p2_10_redirects_outside_the_allowed_hosts_are_refused() {
    let server = start();
    let f = GithubFetcher::for_local_tests(&server.base, &[]);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a.zip");
    let err = f.download_archive("owner/evil", SHA, &dest, 10 << 20, &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, ErrorCode::NetworkUnavailable);
    assert_eq!(err.details["url"], "http://evil.example.net/steal.zip");
    assert!(!dest.exists());
    // Il server ha ricevuto solo la prima richiesta; nessun'altra destinazione è stata contattata.
    assert_eq!(server.log.lock().unwrap().iter().filter(|l| l.contains("zipball")).count(), 1);
    // Anche in HTTPS un host estraneo è rifiutato, senza contattarlo.
    let err = f.download_archive("owner/evil2", SHA, &dest, 10 << 20, &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, ErrorCode::NetworkUnavailable);
    assert!(err.message.contains("host evil.example.net"), "{}", err.message);
    assert!(!dest.exists());
    // Il modulo vero non accetta nemmeno 127.0.0.1.
    assert!(GithubFetcher::new().check_url(&format!("{}/repos/owner/repo", server.base)).is_err());
}

#[test]
fn repository_commit_and_archive_through_allowed_redirect() {
    let server = start();
    let f = GithubFetcher::for_local_tests(&server.base, &[]);
    let info = f.repo_info("owner/repo").unwrap();
    assert_eq!((info.full_name.as_str(), info.default_branch.as_str(), info.license_spdx.as_deref(), info.stars), ("owner/repo", "main", Some("MIT"), Some(42)));
    assert_eq!(f.resolve_commit("owner/repo", "main").unwrap(), SHA);
    // Un tag: prima si prova il ramo (404), poi il tag.
    assert_eq!(f.resolve_commit("owner/repo", "v1").unwrap(), SHA);
    assert_eq!(f.resolve_commit("owner/repo", "nope").unwrap_err().code, ErrorCode::SourceNotFound);
    // Commit abbreviato, come nella base dell'ecosistema (difetto trovato sul PC il 2026-12-08).
    assert_eq!(f.resolve_commit("owner/repo", &SHA[..7]).unwrap(), SHA);
    // Se GitHub rispondesse con un commit che non inizia con quelle cifre, si rifiuta.
    assert!(f.resolve_commit("owner/repo", "abcdef0").is_err());
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a.zip");
    let n = f.download_archive("owner/repo", SHA, &dest, 10 << 20, &no_cancel(), &|_| {}).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), zip_bytes());
    assert!(n > 0);
    // Solo richieste GET.
    assert!(server.log.lock().unwrap().iter().all(|l| l.starts_with("GET ")));
}

#[test]
fn p2_09_rate_limit_missing_and_limits() {
    let server = start();
    let f = GithubFetcher::for_local_tests(&server.base, &[]);
    let err = f.repo_info("owner/limited").unwrap_err();
    assert_eq!((err.code, err.retryable), (ErrorCode::RateLimited, true));
    assert_eq!(err.details["reset_at"], "2026-12-07T13:05:00Z");
    assert_eq!(f.repo_info("owner/missing").unwrap_err().code, ErrorCode::SourceNotFound);
    assert_eq!(f.repo_info("not-a-repo").unwrap_err().code, ErrorCode::ValidationFailed);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("big.zip");
    let err = f.download_archive("owner/big", SHA, &dest, 1 << 20, &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, ErrorCode::LimitExceeded);
    assert!(!dest.exists());
    // Server spento: rete non disponibile, con messaggio chiaro.
    let closed = GithubFetcher::for_local_tests("http://127.0.0.1:9", &[]);
    assert_eq!(closed.repo_info("owner/repo").unwrap_err().code, ErrorCode::NetworkUnavailable);
}

/// Importazione completa da «GitHub» (server finto) attraverso l'app.
#[test]
fn full_github_import_through_the_app() {
    let server = start();
    let data = tempfile::tempdir().unwrap();
    let mut app = App::open(data.path()).unwrap();
    let fetcher = Arc::new(GithubFetcher::for_local_tests(&server.base, &[]));
    app.set_remote(fetcher.clone());
    let preview = app.handle(&json!({"command": "import_preview", "args": {"source": {"kind": "github", "repo": "owner/repo"}}})).unwrap();
    assert_eq!((preview["commit_sha"].as_str(), preview["network_requests"].as_u64()), (Some(SHA), Some(2)));
    let job = preview["job_id"].as_str().unwrap().to_string();
    app.handle(&json!({"command": "import_start", "args": {"job_id": job}})).unwrap();
    let start = Instant::now();
    let done = loop {
        let s = app.handle(&json!({"command": "import_status", "args": {"job_id": job}})).unwrap();
        if s["status"] != "running" {
            break s;
        }
        assert!(start.elapsed() < Duration::from_secs(30));
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(done["result"]["components"], json!({"skill": 1}));
    // Tre richieste a «GitHub» più quella alla destinazione del reindirizzamento.
    assert_eq!(fetcher.requests_made(), 4);
    assert!(!data.path().join("staging").join(format!("{job}.zip")).exists());
}

#[test]
fn d41_token_only_to_the_api_and_archive_straight_from_codeload() {
    let server = start();
    let token: plutonio_fetch::TokenSource = Arc::new(|| Some("github_pat_11PROVA0000000000000000000000000000000000".to_string()));
    let f = GithubFetcher::for_local_tests(&server.base, &[]).with_codeload(&server.base).with_token(token);
    f.repo_info("owner/repo").unwrap();
    // Commit intero: nessuna richiesta.
    let before = server.log.lock().unwrap().len();
    assert_eq!(f.resolve_commit("owner/repo", SHA).unwrap(), SHA);
    assert_eq!(server.log.lock().unwrap().len(), before);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("a.zip");
    f.download_archive("owner/repo", SHA, &dest, 10 << 20, &no_cancel(), &|_| {}).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), zip_bytes());
    let log = server.log.lock().unwrap().clone();
    assert!(log.iter().any(|l| l == &format!("GET /owner/repo/legacy.zip/{SHA}")), "{log:?}");
    assert!(!log.iter().any(|l| l.contains("zipball")), "{log:?}");
    // Il token è andato solo all'API.
    let auth: Vec<&String> = log.iter().filter(|l| l.starts_with("AUTH ")).collect();
    assert_eq!(auth, [&"AUTH /repos/owner/repo".to_string()], "{log:?}");
    // Senza token, nessuna intestazione di accesso.
    let g = GithubFetcher::for_local_tests(&server.base, &[]);
    g.repo_info("owner/repo").unwrap();
    assert_eq!(server.log.lock().unwrap().iter().filter(|l| l.starts_with("AUTH ")).count(), 1);
}
