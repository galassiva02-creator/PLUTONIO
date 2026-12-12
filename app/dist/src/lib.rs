//! Raccolte firmate (blueprint della Fase 8 §3, FR-025, prova P8-09).
//!
//! - `key`: la chiave di firma Ed25519, creata sul PC con conferma e protetta da Windows (DPAPI).
//! - `manifest`: forma canonica, firma e controllo di una cartella (firma e impronte prima di tutto il resto).
//! - `collection`: creare una raccolta dai componenti approvati; importarne una (solo dopo il controllo).
//!
//! Nessuna rete, nessuna pubblicazione: Plutonio scrive solo nella propria cartella dati.
pub mod base_manifest;
pub mod collection;
pub mod key;
pub mod manifest;

pub use collection::{create, import, list, CreateRequest};
pub use key::{ensure_key, key_status};
pub use manifest::{verify_folder, Verified};
