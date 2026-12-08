//! Core di PLUTONIO (Fasi 1 e 2). Nessuna dipendenza dalla shell desktop:
//! tutto qui dentro si prova da solo, senza finestra.
pub mod audit_log;
pub mod backup;
pub mod catalog;
pub mod consent;
pub mod error;
pub mod generated;
pub mod import;
pub mod ipc;
pub mod knowledge;
pub mod logs;
pub mod mask;
pub mod policy;
pub mod projects;
pub mod settings;
pub mod store;
pub mod verify;

pub use error::{AppError, ErrorCode};
pub use store::Store;
