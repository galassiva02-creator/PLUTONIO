//! 1.8.0 (FR-084, T-134): un solo cambiamento a Claude Code alla volta.
//!
//! L'app desktop tiene due istanze del core sugli stessi dati (`ui` per le schermate, `work` per «Ripara» e
//! «Prepara tutto»). Ognuna mette in fila le proprie richieste, ma le due istanze lavorano in parallelo: senza
//! questo blocco, mentre «Ripara» installa, dalla Panoramica si poteva avviare una pulizia in blocco o accendere
//! un modulo, cioè due modifiche a Claude Code nello stesso momento.
//!
//! Il blocco vale per cartella dei dati (le due istanze dell'app ne condividono una; le prove ne usano una per
//! prova, così non si disturbano). I comandi che leggono non lo prendono mai.
use plutonio_core::{AppError, ErrorCode};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Comandi che cambiano Claude Code (plugin, skill, connettori, hook, permessi, moduli, base) e che partono
/// dall'istanza delle schermate. Durano al massimo il tempo della richiesta.
pub const CC_MUTATING: &[&str] = &[
    "install_run",
    "install_existing_remove",
    "install_existing_restore",
    "install_connector_add",
    "install_connector_remove",
    "install_program_install",
    "install_program_uninstall",
    "install_hooks_deploy",
    "install_hooks_remove",
    "install_plugin_toggle",
    "install_module_deploy",
    "install_module_update_local",
    "install_reset_apply",
    "install_reset_restore",
    "install_module_toggle",
    "install_module_connector",
    "install_module_foreign_toggle",
    "setup_bulk_remove",
    "setup_bulk_restore",
    "setup_cleanup_apply",
    "setup_cleanup_restore",
    "setup_space_disable",
    "setup_space_enable",
    "setup_hooks_accept",
    "setup_hooks_toggle",
    "setup_permissions_apply",
    "setup_modules_set",
    "setup_modules_extra",
    "setup_base_apply",
    "setup_base_apply_ecosystem",
    "setup_base_restore",
    "setup_align_modules_apply",
];

/// Nome leggibile di chi tiene il blocco, per il messaggio a Valerio.
fn label(holder: &str) -> &str {
    match holder {
        "setup_repair" => "«Ripara»",
        "setup_prepare_all" => "«Prepara tutto»",
        "install_run" => "un'installazione",
        "install_reset_apply" | "install_reset_restore" => "il ripristino di Claude Code",
        "setup_bulk_remove" | "setup_bulk_restore" => "la pulizia in blocco",
        "setup_cleanup_apply" | "setup_cleanup_restore" => "la Pulizia",
        "setup_modules_set" | "setup_modules_extra" | "install_module_deploy" | "install_module_update_local" | "install_module_toggle" => "un modulo",
        "setup_hooks_accept" | "setup_hooks_toggle" | "install_hooks_deploy" | "install_hooks_remove" => "la scheda Hook",
        "setup_space_disable" | "setup_space_enable" => "la scheda Spazio",
        "setup_base_apply" | "setup_base_apply_ecosystem" | "setup_base_restore" => "l'aggiornamento della base",
        "setup_align_modules_apply" => "l'allineamento con gli altri computer",
        _ => "un'altra operazione",
    }
}

static HELD: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut HashMap<PathBuf, String>) -> R) -> R {
    let mut g = HELD.lock().unwrap_or_else(|p| p.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// Tiene il blocco finché vive; lo lascia quando esce di scena (anche dopo un errore).
#[derive(Debug)]
pub struct Guard {
    dir: PathBuf,
}

impl Drop for Guard {
    fn drop(&mut self) {
        with(|m| {
            m.remove(&self.dir);
        });
    }
}

/// Prende il blocco per `holder`, oppure risponde `Conflict` dicendo chi lo tiene.
pub fn acquire(dir: &Path, holder: &str) -> Result<Guard, AppError> {
    with(|m| {
        if let Some(current) = m.get(dir) {
            return Err(AppError::new(
                ErrorCode::Conflict,
                &format!("Plutonio sta già cambiando Claude Code con {}: aspetta che finisca e riprova.", label(current)),
            ));
        }
        m.insert(dir.to_path_buf(), holder.to_string());
        Ok(Guard { dir: dir.to_path_buf() })
    })
}

/// Chi tiene il blocco ora, se qualcuno (per la panoramica e per le prove).
pub fn holder(dir: &Path) -> Option<String> {
    with(|m| m.get(dir).cloned())
}

pub fn is_mutating(command: &str) -> bool {
    CC_MUTATING.contains(&command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_change_at_a_time_per_data_dir() {
        let a = Path::new("/tmp/plutonio-cc-lock-a");
        let b = Path::new("/tmp/plutonio-cc-lock-b");
        let g = acquire(a, "setup_repair").expect("libero");
        let e = acquire(a, "setup_bulk_remove").expect_err("occupato");
        assert_eq!(e.code, ErrorCode::Conflict);
        assert!(e.message.contains("«Ripara»"), "{}", e.message);
        // Un'altra cartella dei dati non è toccata.
        let other = acquire(b, "setup_bulk_remove").expect("altra cartella");
        drop(g);
        assert!(holder(a).is_none());
        acquire(a, "setup_bulk_remove").expect("di nuovo libero");
        drop(other);
    }

    #[test]
    fn reads_are_never_blocked() {
        for cmd in ["setup_health_tick", "setup_bulk_list", "install_list", "setup_prepare_tick", "setup_modules_status"] {
            assert!(!is_mutating(cmd), "{cmd}");
        }
    }
}
