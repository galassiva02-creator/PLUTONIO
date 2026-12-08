//! Chiave di firma di Plutonio. La parte privata vive solo in un file protetto da Windows nella cartella dati
//! (`keys/<id>.key`); nel database e nel registro c'è solo la parte pubblica con la sua impronta.
use base64::Engine;
use ed25519_dalek::{SigningKey, VerifyingKey};
use plutonio_core::audit_log::{self, now_utc, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::{sha256_hex, Store};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

pub(crate) fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

pub(crate) fn st(e: rusqlite::Error) -> AppError {
    AppError::storage(e)
}

/// Impronta di una chiave pubblica: SHA-256 dei suoi 32 byte.
pub fn fingerprint(public: &VerifyingKey) -> String {
    sha256_hex(public.as_bytes())
}

pub(crate) fn audit(store: &Store, action: &str, subject_type: &str, id: &str, outcome: Outcome, details: Value) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor: Actor::User, action, subject_type: Some(subject_type), subject_id: Some(id), outcome, details })?;
    Ok(())
}

/// Stato della chiave, senza mai toccare la parte privata.
pub fn key_status(store: &Store) -> Result<Value> {
    let row: Option<(String, String, String)> = store
        .conn()
        .query_row("SELECT id, public_key, fingerprint FROM signing_key WHERE state = 'active'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(st)?;
    Ok(match row {
        Some((id, public_key, fp)) => json!({"exists": true, "key_id": id, "public_key": public_key, "fingerprint": fp, "protected": plutonio_keyprotect::is_protected()}),
        None => json!({"exists": false, "protected": plutonio_keyprotect::is_protected()}),
    })
}

/// Restituisce la chiave attiva; se non c'è la crea, ma solo con la conferma di Valerio.
pub fn ensure_key(store: &Store, confirmed: bool) -> Result<Value> {
    let status = key_status(store)?;
    if status["exists"] == true {
        return Ok(status);
    }
    if !confirmed {
        return Err(AppError::new(ErrorCode::ApprovalRequired, "Per firmare le raccolte, Plutonio deve creare una chiave sul tuo computer: serve la tua conferma.")
            .with_details(json!({"action": "create_signing_key"})));
    }
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).map_err(|e| AppError::new(ErrorCode::Internal, format!("Windows non ha fornito i numeri casuali necessari per creare la chiave: {e}")))?;
    let signing = SigningKey::from_bytes(&secret);
    secret.fill(0);
    let public = signing.verifying_key();
    let id = ulid::Ulid::generate().to_string();
    let rel = format!("keys/{id}.key");
    let path = store.data_dir().join(&rel);
    let container = plutonio_keyprotect::protect(signing.as_bytes()).map_err(|e| AppError::new(ErrorCode::Internal, format!("Protezione della chiave non riuscita: {e}")))?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a scrivere nella cartella delle chiavi: {e}")))?;
    std::fs::write(&path, container).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non sono riuscito a salvare la chiave: {e}")))?;
    let fp = fingerprint(&public);
    let public_b64 = b64().encode(public.as_bytes());
    let conn = store.conn();
    let now = now_utc(conn)?;
    let res = conn
        .execute(
            "INSERT INTO signing_key (id, algorithm, public_key, fingerprint, protected_path, state, created_at) VALUES (?1, 'ed25519', ?2, ?3, ?4, 'active', ?5)",
            params![id, public_b64, fp, rel, now],
        )
        .and_then(|_| {
            conn.execute(
                "INSERT INTO trusted_key (fingerprint, public_key, label, origin, approval_id, trusted_at) VALUES (?1, ?2, 'La tua chiave', 'own', NULL, ?3)",
                params![fp, public_b64, now],
            )
        });
    if let Err(e) = res {
        let _ = std::fs::remove_file(&path);
        return Err(st(e));
    }
    audit(store, "signing_key.created", "signing_key", &id, Outcome::Ok, json!({"fingerprint": fp, "protected": plutonio_keyprotect::is_protected()}))?;
    key_status(store)
}

/// Rilegge la chiave privata per firmare; resta in memoria solo per la firma.
pub fn load_signing(store: &Store) -> Result<(SigningKey, String, String)> {
    let (rel, public_b64, fp): (String, String, String) = store
        .conn()
        .query_row("SELECT protected_path, public_key, fingerprint FROM signing_key WHERE state = 'active'", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()
        .map_err(st)?
        .ok_or_else(|| AppError::new(ErrorCode::ApprovalRequired, "Manca la chiave di firma: creala prima di continuare.").with_details(json!({"action": "create_signing_key"})))?;
    let container = std::fs::read(store.data_dir().join(&rel)).map_err(|_| AppError::new(ErrorCode::NotFound, "Il file della chiave di firma non c'è più: creane una nuova."))?;
    let mut secret = plutonio_keyprotect::unprotect(&container).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a leggere la chiave di firma: {e}")))?;
    let bytes: [u8; 32] = secret.as_slice().try_into().map_err(|_| AppError::new(ErrorCode::IoDenied, "Chiave di firma rovinata."))?;
    secret.fill(0);
    let signing = SigningKey::from_bytes(&bytes);
    if b64().encode(signing.verifying_key().as_bytes()) != public_b64 {
        return Err(AppError::new(ErrorCode::IoDenied, "La chiave di firma non corrisponde a quella registrata."));
    }
    Ok((signing, public_b64, fp))
}
