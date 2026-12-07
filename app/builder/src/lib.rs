//! Builder conversazionale (blueprint della Fase 4, §4).
//!
//! Regole che valgono in tutto il crate:
//! - il modello riceve solo testo già mascherato, delimitato fra `<dati>` e `</dati>`;
//! - ogni risposta del modello è controllata con lo schema completo prima di essere usata;
//! - le scelte tecniche non diventano domande per l'utente: diventano assunzioni dichiarate.
pub mod host;
pub mod package;
pub mod plan;
pub mod prompts;
pub mod schemas;
pub mod session;

pub use session::{Answer, Builder, Limits, View};
