//! Orchestratore di PLUTONIO (blueprint della Fase 6, `specs/phase-6-blueprint.md`).
//!
//! - [`profile`]: profili di capacità dei componenti (tappa 6.1);
//! - [`route`]: scelta dei candidati per un bisogno (tappa 6.1).
//!
//! Questo crate non apre connessioni di rete e non avvia processi da sé: il modello passa da
//! `plutonio-model` (ADR-011).
pub mod automation;
pub mod changes;
pub mod exec;
pub mod guard;
pub mod host;
pub mod plan;
pub mod profile;
pub mod route;
pub mod verify;
pub mod workdir;
