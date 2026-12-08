//! File firmati dell'ecosistema (blueprint §3.2): la firma copre la forma canonica del documento senza
//! `signature`, con un prefisso di dominio diverso da quello delle raccolte. Ogni documento porta la
//! chiave pubblica di chi firma e la sua impronta; il controllo verifica che coincidano.
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use plutonio_dist::key::fingerprint;
use plutonio_dist::manifest::canonical;
use serde_json::{json, Value};

const DOMAIN: &[u8] = b"PLUTONIO-ECOSYSTEM-v1\n";

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn signed_bytes(doc: &Value) -> Vec<u8> {
    let mut d = doc.clone();
    if let Some(o) = d.as_object_mut() {
        o.remove("signature");
    }
    let mut out = DOMAIN.to_vec();
    out.extend(canonical(&d).into_bytes());
    out
}

/// Aggiunge firmatario, chiave pubblica e firma; restituisce il file da scrivere.
pub fn sign(mut doc: Value, key: &SigningKey) -> Vec<u8> {
    let public = key.verifying_key();
    doc["signer"] = json!(fingerprint(&public));
    doc["public_key"] = json!(b64().encode(public.as_bytes()));
    let sig = key.sign(&signed_bytes(&doc));
    doc["signature"] = json!(b64().encode(sig.to_bytes()));
    let mut text = serde_json::to_string_pretty(&doc).unwrap();
    text.push('\n');
    text.into_bytes()
}

/// Documento controllato: firma valida e impronta coerente con la chiave.
#[derive(Debug, Clone)]
pub struct Checked {
    pub doc: Value,
    pub signer: String,
    pub public_key: String,
}

/// Controlla un file firmato. Errore in parole semplici se qualcosa non torna.
pub fn check(bytes: &[u8]) -> Result<Checked, String> {
    let doc: Value = serde_json::from_slice(bytes).map_err(|_| "non è JSON valido".to_string())?;
    let public_b64 = doc["public_key"].as_str().ok_or("manca la chiave pubblica")?.to_string();
    let signer = doc["signer"].as_str().ok_or("manca il firmatario")?.to_string();
    let sig_b64 = doc["signature"].as_str().ok_or("manca la firma")?;
    let pk: [u8; 32] = b64().decode(&public_b64).ok().and_then(|v| v.try_into().ok()).ok_or("chiave pubblica non valida")?;
    let public = VerifyingKey::from_bytes(&pk).map_err(|_| "chiave pubblica non valida".to_string())?;
    if fingerprint(&public) != signer {
        return Err("l'impronta del firmatario non corrisponde alla chiave".into());
    }
    let sig: [u8; 64] = b64().decode(sig_b64).ok().and_then(|v| v.try_into().ok()).ok_or("firma non valida")?;
    public.verify_strict(&signed_bytes(&doc), &Signature::from_bytes(&sig)).map_err(|_| "firma non valida: il file è stato cambiato o non viene da quel computer".to_string())?;
    Ok(Checked { doc, signer, public_key: public_b64 })
}
