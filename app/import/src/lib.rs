//! Importazione in sola lettura (Fase 2, `specs/phase-2-blueprint.md`).
//!
//! Questo crate non usa la rete e non avvia processi: legge file, ne calcola
//! l'impronta, li conserva come dati e ne riconosce i componenti.
//! Nulla di ciò che viene importato è mai eseguito.
pub mod blobs;
pub mod gitmeta;
pub mod inventory;
pub mod parse;
pub mod rules;
pub mod text;

use std::fmt;

pub const IMPORTER_VERSION: &str = concat!("plutonio-import ", env!("CARGO_PKG_VERSION"));

/// Errore dell'importazione; `code` è uno dei codici di `ipc-error.schema.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError {
    pub code: &'static str,
    pub message: String,
}

impl ImportError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        ImportError { code, message: message.into() }
    }
    pub fn unreadable(message: impl Into<String>) -> Self {
        Self::new("source_unreadable", message)
    }
    pub fn archive(message: impl Into<String>) -> Self {
        Self::new("archive_invalid", message)
    }
    pub fn limit(message: impl Into<String>) -> Self {
        Self::new("limit_exceeded", message)
    }
    pub fn cancelled() -> Self {
        Self::new("cancelled", "Importazione annullata.")
    }
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for ImportError {}

pub type Result<T> = std::result::Result<T, ImportError>;

/// Limiti di un'importazione (blueprint §10). I valori predefiniti sono quelli proposti.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Dimensione massima dell'archivio compresso.
    pub max_archive_bytes: u64,
    /// Dimensione massima complessiva dei file letti.
    pub max_total_bytes: u64,
    /// Numero massimo di file.
    pub max_files: u64,
    /// Oltre questa dimensione un file è inventariato con la sola impronta.
    pub max_stored_file_bytes: u64,
    /// Rapporto massimo fra dimensione estratta e compressa di una voce d'archivio.
    pub max_compression_ratio: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_archive_bytes: 200 * 1024 * 1024,
            max_total_bytes: 500 * 1024 * 1024,
            max_files: 50_000,
            max_stored_file_bytes: 20 * 1024 * 1024,
            max_compression_ratio: 200,
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_tagged(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("sha256:{}", hex(&Sha256::digest(bytes)))
}
