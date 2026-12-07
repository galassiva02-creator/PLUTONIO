//! Manifesto della raccolta (schema `collection-manifest`) e controllo di una cartella.
//! La firma copre la forma canonica del manifesto senza il campo `signature`: chiavi in ordine, nessuno spazio.
use crate::key::{b64, fingerprint};
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use plutonio_core::store::sha256_hex;
use serde_json::{json, Value};
use std::path::Path;

pub const MANIFEST_FILE: &str = "plutonio-collection.json";
const DOMAIN: &[u8] = b"PLUTONIO-COLLECTION-v1\n";
pub const MAX_FILES: usize = 5000;
pub const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// JSON canonico: oggetti con chiavi in ordine, senza spazi (indipendente da come è stato scritto il file).
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&m[*k]))).collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

fn signed_bytes(manifest: &Value) -> Vec<u8> {
    let mut m = manifest.clone();
    if let Some(o) = m.as_object_mut() {
        o.remove("signature");
    }
    let mut out = DOMAIN.to_vec();
    out.extend(canonical(&m).into_bytes());
    out
}

pub fn sign(manifest: &mut Value, key: &SigningKey) {
    let sig = key.sign(&signed_bytes(manifest));
    manifest["signature"] = json!(b64().encode(sig.to_bytes()));
}

/// Esito del controllo di una cartella. `valid` è vero solo se firma, impronte ed elenco dei file tornano tutti.
#[derive(Debug, Clone)]
pub struct Verified {
    pub valid: bool,
    pub problems: Vec<String>,
    pub manifest: Value,
    pub fingerprint: Option<String>,
    pub public_key: Option<String>,
    pub manifest_sha256: String,
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>, problems: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        problems.push(format!("cartella illeggibile: {}", dir.display()));
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        match e.file_type() {
            Ok(ft) if ft.is_symlink() => problems.push(format!("collegamento non ammesso: {rel}")),
            Ok(ft) if ft.is_dir() => walk(base, &p, out, problems),
            Ok(ft) if ft.is_file() => out.push(rel),
            _ => problems.push(format!("elemento non ammesso: {rel}")),
        }
    }
}

/// Controlla una cartella di raccolta prima di qualunque altra cosa: firma del manifesto, poi elenco esatto
/// dei file e loro impronte. Non scrive nulla e non esegue nulla.
pub fn verify_folder(dir: &Path) -> Verified {
    let mut problems = vec![];
    let raw = std::fs::read(dir.join(MANIFEST_FILE)).unwrap_or_default();
    let manifest_sha256 = sha256_hex(&raw);
    let manifest: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
    let mut out = Verified { valid: false, problems: vec![], manifest: manifest.clone(), fingerprint: None, public_key: None, manifest_sha256 };
    if !manifest.is_object() {
        out.problems.push("manca il manifesto della raccolta o non è leggibile".into());
        return out;
    }
    // 1. Firma.
    let pk = manifest["key"]["public_key"].as_str().unwrap_or("");
    let key = b64().decode(pk).ok().and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).and_then(|b| VerifyingKey::from_bytes(&b).ok());
    let Some(key) = key else {
        out.problems.push("chiave pubblica mancante o non valida".into());
        return out;
    };
    let fp = fingerprint(&key);
    out.fingerprint = Some(fp.clone());
    out.public_key = Some(pk.to_string());
    if manifest["key"]["fingerprint"].as_str() != Some(fp.as_str()) {
        problems.push("l'impronta dichiarata non è quella della chiave".into());
    }
    if manifest["key"]["algorithm"] != "ed25519" {
        problems.push("algoritmo di firma non ammesso".into());
    }
    let sig = manifest["signature"].as_str().and_then(|s| b64().decode(s).ok()).and_then(|b| <[u8; 64]>::try_from(b.as_slice()).ok()).map(|b| Signature::from_bytes(&b));
    match sig {
        Some(sig) if key.verify_strict(&signed_bytes(&manifest), &sig).is_ok() => {}
        _ => {
            out.problems.push("firma non valida".into());
            return out;
        }
    }
    // 2. Elenco esatto dei file e impronte.
    let declared: Vec<(String, String)> = manifest["files"]
        .as_array()
        .map(|a| a.iter().map(|f| (f["path"].as_str().unwrap_or("").to_string(), f["sha256"].as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default();
    let mut actual = vec![];
    walk(dir, dir, &mut actual, &mut problems);
    actual.retain(|p| p != MANIFEST_FILE);
    if actual.len() > MAX_FILES {
        problems.push(format!("troppi file ({})", actual.len()));
    }
    let mut total = 0u64;
    for (path, hash) in &declared {
        if path.is_empty() || path.starts_with('/') || path.contains("..") || path.contains('\\') || path.contains(':') {
            problems.push(format!("percorso non ammesso nel manifesto: {path}"));
            continue;
        }
        match std::fs::read(dir.join(path)) {
            Ok(b) => {
                total += b.len() as u64;
                if &sha256_hex(&b) != hash {
                    problems.push(format!("file cambiato dopo la firma: {path}"));
                }
            }
            Err(_) => problems.push(format!("file mancante: {path}")),
        }
    }
    if total > MAX_BYTES {
        problems.push("raccolta troppo grande".into());
    }
    for p in &actual {
        if !declared.iter().any(|(d, _)| d == p) {
            problems.push(format!("file non firmato: {p}"));
        }
    }
    for item in manifest["items"].as_array().into_iter().flatten() {
        if item["license"].as_str().unwrap_or("unknown") == "unknown" {
            problems.push(format!("licenza sconosciuta: {}", item["name"].as_str().unwrap_or("?")));
        }
    }
    out.problems = problems;
    out.valid = out.problems.is_empty();
    out
}
