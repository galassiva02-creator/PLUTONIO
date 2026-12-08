//! Token GitHub di sola lettura della persona (D-41, 2026-12-08): alza il limite dell'API da 60 a 5.000 richieste
//! l'ora per prendere i componenti della base. Token a grana fine con accesso «Public repositories (read-only)»,
//! senza permessi; protetto con DPAPI in un file sotto la cartella dei dati, mai nel database, nei log o nei documenti.
//! Il modulo di rete lo manda solo all'API di GitHub, solo in lettura.
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use serde_json::json;
use std::path::{Path, PathBuf};

const FILE: &str = "keys/github-read-token";

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

fn audit(store: &Store, action: &str) -> Result<()> {
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent { actor: Actor::User, action, subject_type: Some("github_token"), subject_id: None, outcome: Outcome::Ok, details: json!({"rule": "D-41"}) })?;
    Ok(())
}

pub fn save(store: &mut Store, token: &str) -> Result<()> {
    let token = token.trim();
    if !plutonio_multipc::token::looks_like_token(token) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questo non sembra un token a grana fine di GitHub (inizia con «github_pat_»)."));
    }
    store.masker_mut().register(token);
    let container = plutonio_keyprotect::protect(token.as_bytes()).map_err(|e| AppError::new(ErrorCode::Internal, format!("Protezione del token non riuscita: {e}")))?;
    let p = path(store.data_dir());
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a scrivere nella cartella delle chiavi: {e}")))?;
    std::fs::write(&p, container).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non sono riuscito a salvare il token: {e}")))?;
    audit(store, "github_token.saved")
}

pub fn remove(store: &Store) -> Result<bool> {
    let p = path(store.data_dir());
    let had = p.is_file();
    if had {
        std::fs::remove_file(&p).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a togliere il token: {e}")))?;
        audit(store, "github_token.removed")?;
    }
    Ok(had)
}

pub fn saved(store: &Store) -> bool {
    path(store.data_dir()).is_file()
}

/// Per il modulo di rete: legge e sblocca il token quando serve (se è stato tolto, non lo usa più).
pub fn source(data_dir: &Path) -> plutonio_fetch::TokenSource {
    let p = path(data_dir);
    std::sync::Arc::new(move || {
        let bytes = std::fs::read(&p).ok()?;
        let plain = plutonio_keyprotect::unprotect(&bytes).ok()?;
        String::from_utf8(plain).ok()
    })
}
