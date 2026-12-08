//! Adapter «cartella di skill» di PLUTONIO (blueprint della Fase 8).
//!
//! - `portable`: regole P del formato aperto Agent Skills;
//! - `export`: esportazione di una skill approvata (cartella aperta, estensione Gemini, plugin Codex);
//! - `runtime`: rilevamento di Gemini CLI e Codex senza avviarli;
//! - `install`: installazione, disattivazione e rimozione di skill approvate nelle loro cartelle.
pub mod export;
pub mod install;
pub mod portable;
pub mod runtime;
