//! PLUTONIO — Fase 9, più computer (blueprint §3). Identità del PC, ecosistema condiviso
//! (repository GitHub privato o cartella), file firmati, membri accettati da Valerio.
//! Niente processi esterni; la rete passa solo da `plutonio-fetch::ecosystem_repo`.
pub mod align;
pub mod ecosystem;
pub mod ecosystem_sync;
pub mod remote;
pub mod setup;
pub mod signed;
pub mod token;

pub use ecosystem::{applied_changes, create, current, decide_member, device, file_id, ensure_device, inspect, join, members, outbox_count, problems, record_change, short_fp, sync};
pub use remote::{EcoRemote, FolderRemote};
