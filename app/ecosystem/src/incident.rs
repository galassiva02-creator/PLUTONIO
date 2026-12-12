//! Incidente di sicurezza del 2026-12-12 (blueprint 1.1.0 §9, NFR-16, T-59).
//!
//! Alla prima apertura della 1.1.0, una volta sola, si scrive nel registro delle attività (catena con
//! impronte) l'evento `security.incident` con l'identificativo `INC-2026-12-12-01`. Il testo passa dal
//! mascheratore; nessun contenuto dei file di prova, nessun percorso personale.
use plutonio_core::audit_log::{self, Actor, NewEvent, Outcome};
use plutonio_core::{AppError, Store};
use serde_json::{json, Value};

pub const INCIDENT_ID: &str = "INC-2026-12-12-01";

/// I fatti dell'incidente (da `nuova-architettura/10-sicurezza.md` §2–§3 e dal controllo in sola lettura
/// sul PC del 2026-12-12, riferiti nel blueprint 1.1.0 §9).
pub fn details() -> Value {
    json!({
        "id": INCIDENT_ID,
        "date": "2026-12-12",
        "components": ["formatter", "pdf-helper-pro", "pdf-tools"],
        "same_path": ["agentsec-guard", "agentsec-kit"],
        "source": {"repo": "howardhsieh/agent-security-skills", "read_at_commit": "12dd0d9", "base_entry_commit": "unknown"},
        "marketplace": "plutonio-local",
        "effects_seen": ["12 tentativi d'invio falliti", "file ~/.zshrc creato", "nessun dato uscito"],
        "actions_done": ["rimozione dei plugin da parte di Valerio", "cartelle spostate in quarantena", "marketplace.json di plutonio-local da 59 a 56 voci"],
        "cause": [
            "una scheda della base senza sottocartella copriva tutto il repository (consent::expected_for)",
            "«Prepara tutto» installava tutti i plugin della fonte (prepare::approving)",
            "i file di prova erano misurati dalla radice del repository e contavano come documentazione (audit::security)",
            "col consenso la copia controllava solo i percorsi: hook, connettori e bin/ passavano (installer)",
            "una voce tolta dal file della base restava nei dati (align::seed_base)"
        ],
        "fixes_1_1_0": [
            "solo componenti nominati uno per uno nella base (D-54 punto 4)",
            "radici di prova, di esempio, di cache o nascoste mai installabili (regola S-10, codice FIXTURE_COMPONENT)",
            "verifica misurata dalla radice del plugin (insieme di regole 2026-12-12.1)",
            "parti eseguibili in attesa del registro degli hook (D-56)",
            "ritiro delle voci tolte dalla base e funzione «Pulizia»"
        ],
        "procedure": ["fermare", "fotografare", "capire", "contenere", "togliere", "imparare"],
    })
}

/// Scrive l'evento se non c'è già. Restituisce vero se l'ha scritto adesso.
pub fn ensure_recorded(store: &Store) -> Result<bool, AppError> {
    let present: i64 = store
        .conn()
        .query_row("SELECT count(*) FROM audit_event WHERE action = 'security.incident' AND subject_id = ?1", [INCIDENT_ID], |r| r.get(0))
        .map_err(AppError::storage)?;
    if present > 0 {
        return Ok(false);
    }
    let masker = store.masker().clone();
    audit_log::append(store.conn(), &masker, NewEvent {
        actor: Actor::Plutonio,
        action: "security.incident",
        subject_type: Some("incident"),
        subject_id: Some(INCIDENT_ID),
        outcome: Outcome::Ok,
        details: details(),
    })?;
    Ok(true)
}
