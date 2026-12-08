//! Dove sta il cuore condiviso dell'ecosistema: il repository GitHub privato (D-34) oppure una
//! cartella (riserva: file portato a mano, e prove). Stessa interfaccia per entrambi.
use plutonio_core::store::sha256_hex;
use plutonio_core::{AppError, ErrorCode};
use plutonio_fetch::ecosystem_repo::{valid_path, EcosystemRepo};
use serde_json::json;
use std::path::PathBuf;

/// Una voce di cartella: nome e se è una cartella.
pub type Entry = (String, bool);

pub trait EcoRemote {
    /// Legge un file: contenuto e identificativo di versione. `None` se non esiste.
    fn get(&self, path: &str) -> Result<Option<(Vec<u8>, String)>, AppError>;
    /// Elenca una cartella; vuota se non esiste.
    fn list(&self, dir: &str) -> Result<Vec<Entry>, AppError>;
    /// Crea (`version` = `None`) o aggiorna un file solo se la versione è quella letta. Restituisce la nuova.
    fn put(&self, path: &str, bytes: &[u8], version: Option<&str>, message: &str) -> Result<String, AppError>;
    /// Dove sta, in parole (senza credenziali).
    fn describe(&self) -> String;
}

impl EcoRemote for EcosystemRepo {
    fn get(&self, path: &str) -> Result<Option<(Vec<u8>, String)>, AppError> {
        Ok(self.get_file(path)?.map(|f| (f.bytes, f.sha)))
    }
    fn list(&self, dir: &str) -> Result<Vec<Entry>, AppError> {
        Ok(self.list_dir(dir)?.into_iter().map(|e| (e.name, e.is_dir)).collect())
    }
    fn put(&self, path: &str, bytes: &[u8], version: Option<&str>, message: &str) -> Result<String, AppError> {
        self.put_file(path, bytes, version, message)
    }
    fn describe(&self) -> String {
        format!("repository GitHub {}", self.repo())
    }
}

/// Cartella sul disco con la stessa struttura del repository. La versione è l'impronta SHA-256 del file.
pub struct FolderRemote {
    root: PathBuf,
}

impl FolderRemote {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        FolderRemote { root: root.into() }
    }

    fn path(&self, rel: &str) -> Result<PathBuf, AppError> {
        if !(rel.is_empty() || valid_path(rel)) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Questo percorso non è ammesso nella cartella dell'ecosistema.").with_details(json!({"path": rel})));
        }
        Ok(rel.split('/').filter(|p| !p.is_empty()).fold(self.root.clone(), |p, part| p.join(part)))
    }
}

fn io(e: std::io::Error) -> AppError {
    AppError::new(ErrorCode::IoDenied, format!("Non riesco ad aprire la cartella dell'ecosistema: {e}"))
}

impl EcoRemote for FolderRemote {
    fn get(&self, path: &str) -> Result<Option<(Vec<u8>, String)>, AppError> {
        let p = self.path(path)?;
        if !p.is_file() {
            return Ok(None);
        }
        let meta = std::fs::symlink_metadata(&p).map_err(io)?;
        if meta.file_type().is_symlink() {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Nella cartella dell'ecosistema non sono ammessi collegamenti ad altri file."));
        }
        if meta.len() > plutonio_fetch::ecosystem_repo::MAX_FILE as u64 {
            return Err(AppError::new(ErrorCode::LimitExceeded, "File dell'ecosistema troppo grande (oltre 1 MB)."));
        }
        let bytes = std::fs::read(&p).map_err(io)?;
        let v = sha256_hex(&bytes);
        Ok(Some((bytes, v)))
    }

    fn list(&self, dir: &str) -> Result<Vec<Entry>, AppError> {
        let p = self.path(dir)?;
        let Ok(rd) = std::fs::read_dir(&p) else { return Ok(vec![]) };
        let mut out = vec![];
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            out.push((e.file_name().to_string_lossy().to_string(), ft.is_dir()));
        }
        out.sort();
        Ok(out)
    }

    fn put(&self, path: &str, bytes: &[u8], version: Option<&str>, _message: &str) -> Result<String, AppError> {
        let p = self.path(path)?;
        let current = self.get(path)?.map(|(_, v)| v);
        if current.as_deref() != version {
            return Err(AppError::new(ErrorCode::Conflict, "Un altro computer ha cambiato lo stesso file: Plutonio rilegge e riprova."));
        }
        std::fs::create_dir_all(p.parent().unwrap()).map_err(io)?;
        let tmp = p.with_extension("tmp-plutonio");
        std::fs::write(&tmp, bytes).map_err(io)?;
        std::fs::rename(&tmp, &p).map_err(io)?;
        Ok(sha256_hex(bytes))
    }

    fn describe(&self) -> String {
        format!("cartella {}", self.root.display())
    }
}
