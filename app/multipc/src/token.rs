//! Token del repository dell'ecosistema (D-34): a grana fine, solo quel repository, protetto con
//! DPAPI in un file sotto la cartella dei dati. Nel database c'è solo il percorso; mai nei log.
use crate::remote::{EcoRemote, FolderRemote};
use plutonio_core::error::{AppError, ErrorCode, Result};
use plutonio_core::store::Store;
use plutonio_fetch::ecosystem_repo::EcosystemRepo;
use serde_json::json;

const TOKEN_FILE: &str = "keys/ecosystem-token";

/// Controllo di forma, senza rete: i token a grana fine di GitHub iniziano con `github_pat_`.
pub fn looks_like_token(token: &str) -> bool {
    let t = token.trim();
    t.starts_with("github_pat_") && t.len() >= 40 && t.len() <= 255 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Salva il token protetto. Restituisce il percorso relativo (da mettere in `ecosystem.token_path`).
pub fn save(store: &mut Store, token: &str) -> Result<String> {
    let token = token.trim();
    if !looks_like_token(token) {
        return Err(AppError::new(ErrorCode::ValidationFailed, "Questo non sembra un token a grana fine di GitHub (inizia con «github_pat_»)."));
    }
    store.masker_mut().register(token);
    let container = plutonio_keyprotect::protect(token.as_bytes()).map_err(|e| AppError::new(ErrorCode::Internal, format!("Protezione del token non riuscita: {e}")))?;
    let path = store.data_dir().join(TOKEN_FILE);
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a scrivere nella cartella delle chiavi: {e}")))?;
    std::fs::write(&path, container).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non sono riuscito a salvare la chiave di accesso a GitHub: {e}")))?;
    Ok(TOKEN_FILE.to_string())
}

/// Collega il token salvato all'ecosistema di questo PC.
pub fn attach(store: &Store, rel: &str) -> Result<()> {
    store.conn().execute("UPDATE ecosystem SET token_path = ?1", [rel]).map_err(AppError::storage)?;
    Ok(())
}

pub fn load(store: &mut Store) -> Result<String> {
    let bytes = std::fs::read(store.data_dir().join(TOKEN_FILE))
        .map_err(|_| AppError::new(ErrorCode::ApprovalRequired, "Manca la chiave di accesso (token) al repository dell'ecosistema: incollala di nuovo.").with_details(json!({"action": "set_token"})))?;
    let plain = plutonio_keyprotect::unprotect(&bytes).map_err(|e| AppError::new(ErrorCode::IoDenied, format!("Non riesco a leggere la chiave di accesso a GitHub: {e}")))?;
    let token = String::from_utf8(plain).map_err(|_| AppError::new(ErrorCode::IoDenied, "La chiave di accesso a GitHub salvata è rovinata: incollala di nuovo."))?;
    store.masker_mut().register(&token);
    Ok(token)
}

/// Apre il collegamento all'ecosistema di questo PC (GitHub con token, oppure cartella).
pub fn open_remote(store: &mut Store) -> Result<Box<dyn EcoRemote>> {
    let eco = crate::ecosystem::current(store)?.ok_or_else(|| AppError::new(ErrorCode::NotFound, "Questo computer non fa parte di un ecosistema."))?;
    let location = eco["location"].as_str().unwrap_or_default().to_string();
    match eco["transport"].as_str() {
        Some("github") => {
            let token = load(store)?;
            Ok(Box::new(EcosystemRepo::new(&location, &token)?))
        }
        _ => Ok(Box::new(FolderRemote::new(location))),
    }
}
