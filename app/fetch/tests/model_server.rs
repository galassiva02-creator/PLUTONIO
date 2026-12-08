//! Scaricamento del modello contro un server finto su 127.0.0.1 (nessuna chiamata a internet).
use plutonio_core::ErrorCode;
use plutonio_fetch::model::ModelFetcher;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;

const REV: &str = "614241f622f53c4eeff9890bdc4f31cfecc418b3";
const BODY: &[u8] = b"contenuto del modello finto";

fn start() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
            }
            let path = line.split_whitespace().nth(1).unwrap_or("").to_string();
            let resp: Vec<u8> = if path.ends_with("/onnx/model.onnx") {
                b"HTTP/1.1 302 Found\r\nLocation: /cdn/blob\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            } else if path == "/cdn/blob" || path.ends_with("/config.json") {
                let mut v = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", BODY.len()).into_bytes();
                v.extend_from_slice(BODY);
                v
            } else if path.ends_with("/evil.json") {
                b"HTTP/1.1 302 Found\r\nLocation: https://evil.example/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            } else {
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
            };
            let _ = s.write_all(&resp);
        }
    });
    base
}

fn sha_of(b: &[u8]) -> String {
    use sha2::Digest;
    format!("{:x}", sha2::Sha256::digest(b))
}

#[test]
fn download_follows_checked_redirect_and_verifies_hash() {
    let base = start();
    let f = ModelFetcher::for_local_tests(&base);
    let d = tempfile::tempdir().unwrap();
    let no = AtomicBool::new(false);
    let want = sha_of(BODY);
    let ok = f.download_file("intfloat/multilingual-e5-small", REV, "onnx/model.onnx", &want, 1000, &d.path().join("m.onnx"), &no, &|_| {}).unwrap();
    assert_eq!((ok.bytes, ok.sha256.as_str()), (BODY.len() as u64, want.as_str()));
    assert_eq!(std::fs::read(d.path().join("m.onnx")).unwrap(), BODY);
    // impronta sbagliata: file scartato, niente .part
    let e = f.download_file("intfloat/multilingual-e5-small", REV, "onnx/config.json", &"0".repeat(64), 1000, &d.path().join("c.json"), &no, &|_| {}).unwrap_err();
    assert_eq!(e.code, ErrorCode::ValidationFailed);
    assert!(!d.path().join("c.json").exists() && !d.path().join("c.part").exists());
    // troppo grande
    let e = f.download_file("intfloat/multilingual-e5-small", REV, "onnx/config.json", &want, 5, &d.path().join("c.json"), &no, &|_| {}).unwrap_err();
    assert_eq!(e.code, ErrorCode::LimitExceeded);
    // reindirizzamento verso un host non ammesso
    let e = f.download_file("intfloat/multilingual-e5-small", REV, "evil.json", &want, 1000, &d.path().join("e.json"), &no, &|_| {}).unwrap_err();
    assert_eq!(e.code, ErrorCode::NetworkUnavailable);
    // argomenti non validi
    assert!(f.download_file("../x", REV, "a", &want, 10, &d.path().join("x"), &no, &|_| {}).is_err());
    assert!(f.download_file("a/b", "main", "a", &want, 10, &d.path().join("x"), &no, &|_| {}).is_err());
    assert!(f.download_file("a/b", REV, "../a", &want, 10, &d.path().join("x"), &no, &|_| {}).is_err());
    // annullato
    let yes = AtomicBool::new(true);
    assert_eq!(f.download_file("intfloat/multilingual-e5-small", REV, "onnx/config.json", &want, 1000, &d.path().join("c.json"), &yes, &|_| {}).unwrap_err().code, ErrorCode::Cancelled);
}
