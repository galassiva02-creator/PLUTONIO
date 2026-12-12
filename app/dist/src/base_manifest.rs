//! Manifesto firmato della base dell'ecosistema (blueprint 1.2.0 §5 «Firma», FR-047, T-67).
//!
//! Nella 1.2.0 c'è solo il **formato** e il suo controllo: `base-manifest.json` elenca i file della base con impronta
//! SHA-256 e dimensione, e porta la firma Ed25519 della chiave delle raccolte (Fase 8, parte privata protetta da
//! Windows con DPAPI). Il canale che scarica una base nuova e la controlla con questo modulo arriva con la 1.7.0.
//! La firma copre la forma canonica del manifesto senza `signature`, preceduta da un dominio diverso da quello delle
//! raccolte: una firma di raccolta non vale come firma di base, e viceversa.
use crate::key::{b64, fingerprint};
use crate::manifest::canonical;
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use plutonio_core::store::sha256_hex;
use serde_json::{json, Value};

pub const FILE: &str = "base-manifest.json";
const DOMAIN: &[u8] = b"PLUTONIO-BASE-v1\n";

fn signed_bytes(manifest: &Value) -> Vec<u8> {
    let mut m = manifest.clone();
    if let Some(o) = m.as_object_mut() {
        o.remove("signature");
    }
    let mut out = DOMAIN.to_vec();
    out.extend(canonical(&m).into_bytes());
    out
}

fn hex(h: &str) -> String {
    h.trim_start_matches("sha256:").to_string()
}

/// Crea e firma il manifesto per i file dati (percorso relativo, contenuto).
pub fn create(files: &[(&str, &[u8])], key: &SigningKey, plutonio_version: &str, created_at: &str) -> Value {
    let public = key.verifying_key();
    let mut m = json!({
        "schema_version": "1.0",
        "kind": "ecosystem-base",
        "plutonio_version": plutonio_version,
        "created_at": created_at,
        "files": files.iter().map(|(p, b)| json!({"path": p, "sha256": hex(&sha256_hex(b)), "bytes": b.len()})).collect::<Vec<_>>(),
        "key": {"algorithm": "ed25519", "public_key": b64().encode(public.as_bytes()), "fingerprint": fingerprint(&public)},
    });
    let sig = key.sign(&signed_bytes(&m));
    m["signature"] = json!(b64().encode(sig.to_bytes()));
    m
}

/// Controlla manifesto e file: firma prima di tutto, poi impronta dichiarata della chiave, chiave attesa (se data),
/// elenco esatto dei file e loro impronte. `Ok` solo se tutto torna; altrimenti l'elenco dei problemi.
pub fn verify(manifest: &Value, files: &[(&str, &[u8])], trusted_fingerprint: Option<&str>) -> Result<(), Vec<String>> {
    let mut problems = vec![];
    if manifest["schema_version"] != "1.0" || manifest["kind"] != "ecosystem-base" {
        problems.push("non è un manifesto della base (schema_version 1.0, kind ecosystem-base)".to_string());
    }
    let pk = manifest["key"]["public_key"].as_str().unwrap_or("");
    let key = b64().decode(pk).ok().and_then(|b| <[u8; 32]>::try_from(b.as_slice()).ok()).and_then(|b| VerifyingKey::from_bytes(&b).ok());
    let Some(key) = key else {
        problems.push("chiave pubblica mancante o non valida".into());
        return Err(problems);
    };
    if manifest["key"]["algorithm"] != "ed25519" {
        problems.push("algoritmo di firma non ammesso".into());
    }
    let sig = manifest["signature"].as_str().and_then(|s| b64().decode(s).ok()).and_then(|b| <[u8; 64]>::try_from(b.as_slice()).ok()).map(|b| Signature::from_bytes(&b));
    if !sig.is_some_and(|s| key.verify_strict(&signed_bytes(manifest), &s).is_ok()) {
        problems.push("firma non valida".into());
        return Err(problems);
    }
    let fp = fingerprint(&key);
    if manifest["key"]["fingerprint"].as_str() != Some(fp.as_str()) {
        problems.push("l'impronta dichiarata non è quella della chiave".into());
    }
    if let Some(t) = trusted_fingerprint {
        if t != fp {
            problems.push("firmato da una chiave diversa da quella attesa".into());
        }
    }
    let declared: Vec<(String, String, u64)> = manifest["files"]
        .as_array()
        .map(|a| a.iter().map(|f| (f["path"].as_str().unwrap_or("").to_string(), f["sha256"].as_str().unwrap_or("").to_string(), f["bytes"].as_u64().unwrap_or(u64::MAX))).collect())
        .unwrap_or_default();
    if declared.is_empty() {
        problems.push("il manifesto non elenca file".into());
    }
    for (path, hash, bytes) in &declared {
        match files.iter().find(|(p, _)| p == path) {
            None => problems.push(format!("manca il file {path}")),
            Some((_, b)) => {
                if hex(&sha256_hex(b)) != *hash || b.len() as u64 != *bytes {
                    problems.push(format!("il file {path} è cambiato dopo la firma"));
                }
            }
        }
    }
    for (p, _) in files {
        if !declared.iter().any(|(d, _, _)| d == p) {
            problems.push(format!("file non elencato nel manifesto: {p}"));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems) }
}
