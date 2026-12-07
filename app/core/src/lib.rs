//! Core di PLUTONIO (Fase 1). Nessuna dipendenza dalla shell desktop:
//! tutto qui dentro si prova da solo, senza finestra.
pub mod audit_log;
pub mod backup;
pub mod catalog;
pub mod error;
pub mod ipc;
pub mod knowledge;
pub mod logs;
pub mod mask;
pub mod policy;
pub mod projects;
pub mod settings;
pub mod store;

pub use error::{AppError, ErrorCode};
pub use store::Store;
