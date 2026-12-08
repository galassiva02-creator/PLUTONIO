//! Errore unico e tipizzato, come da blueprint della Fase 1, §7.
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    ValidationFailed,
    NotFound,
    Conflict,
    InvalidTransition,
    ApprovalRequired,
    ApprovalMismatch,
    SchemaTooNew,
    MigrationFailed,
    BackupFailed,
    BackupUnverified,
    StorageError,
    IoDenied,
    Internal,
    NetworkUnavailable,
    RateLimited,
    SourceNotFound,
    ArchiveInvalid,
    LimitExceeded,
    SourceUnreadable,
    Cancelled,
    DecisionBlocked,
    AuditMissing,
    AuditStale,
    ModelUnavailable,
    ModelFailed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppError {
    pub code: ErrorCode,
    /// Messaggio in italiano, comprensibile a chi non programma.
    pub message: String,
    /// Dettagli tecnici, sempre mascherati.
    pub details: Value,
    pub retryable: bool,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        AppError { code, message: message.into(), details: json!({}), retryable: false }
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.details = crate::mask::Masker::default().mask_value(&details);
        self
    }

    pub fn storage(e: impl std::fmt::Display) -> Self {
        AppError::new(ErrorCode::StorageError, "C'è un problema nell'archivio dei dati di Plutonio.")
            .with_details(json!({ "cause": e.to_string() }))
    }

    pub fn io(e: impl std::fmt::Display) -> Self {
        AppError::new(ErrorCode::IoDenied, "Plutonio non riesce a leggere o scrivere nella sua cartella dei dati.")
            .with_details(json!({ "cause": e.to_string() }))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        // I trigger del database segnalano le regole violate con un messaggio preciso.
        let text = e.to_string();
        if text.contains("invalid_transition") || text.contains("invalid initial state") {
            AppError::new(ErrorCode::InvalidTransition, "Questa azione non si può fare adesso.")
        } else if text.contains("approval_required") {
            AppError::new(ErrorCode::ApprovalRequired, "Serve la tua conferma.")
        } else if text.contains("decision_blocked") {
            AppError::new(ErrorCode::DecisionBlocked, "La verifica ha bloccato questo componente: non si può approvare.")
        } else if text.contains("append-only") || text.contains("is immutable") {
            AppError::new(ErrorCode::Conflict, "Questo dato non si può modificare né cancellare.")
        } else {
            AppError::storage(text)
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
