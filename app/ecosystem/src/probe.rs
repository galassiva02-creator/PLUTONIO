//! Fatti veri del PC per il primo avvio (blueprint della Fase 9 §4). Solo letture: nessun programma
//! avviato oltre a `claude` (versione e accesso, come il controllo preliminare dell'ADR-011, e
//! `claude plugin list --json`, comando della Fase 5). Ciò che non si misura resta `None` («non verificato»).
use plutonio_core::store::Store;
use plutonio_model::{ClaudeCodeProvider, ModelProvider, Outcome, PluginCli, PluginCommand};
use plutonio_multipc::setup::{BrainFacts, ClaudeFacts, ClaudeState, ComputerFacts, OrchestratorFacts, SetupProbe};
use rusqlite::OptionalExtension;
use std::path::PathBuf;
use std::time::Duration;

pub struct SystemProbe {
    /// Claude Code trovato sul PC (percorso), se c'è.
    pub claude: Option<PathBuf>,
    /// Cartella dei dati di Plutonio (per le cartelle temporanee del lanciatore).
    pub data_dir: PathBuf,
    /// Il motore locale del Second Brain (onnxruntime) è stato trovato all'avvio.
    pub runtime_ok: bool,
    /// L'interfaccia gira dentro WebView2 (app desktop): se Plutonio è aperto, WebView2 c'è.
    pub webview2: Option<String>,
}

impl SystemProbe {
    fn provider(&self) -> Option<ClaudeCodeProvider> {
        self.claude.as_ref().map(|p| ClaudeCodeProvider::new(p.clone(), self.data_dir.clone()))
    }
}

/// WinGet è presente se `winget.exe` è in uno dei percorsi dei programmi (nessun programma avviato).
fn winget_available() -> bool {
    let name = if cfg!(windows) { "winget.exe" } else { "winget" };
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}

impl SetupProbe for SystemProbe {
    fn computer(&self) -> ComputerFacts {
        ComputerFacts {
            windows_supported: Some(cfg!(windows)),
            x64: Some(std::env::consts::ARCH == "x86_64"),
            free_gb: None,
            webview2: self.webview2.clone(),
            git: None,
            online: None,
        }
    }

    fn claude(&self) -> ClaudeFacts {
        let winget = winget_available();
        let Some(p) = self.provider() else {
            return ClaudeFacts { state: ClaudeState::Missing, version: None, detail: String::new(), winget_available: winget };
        };
        match p.preflight() {
            Ok(info) => ClaudeFacts { state: ClaudeState::Ok, version: info.version, detail: String::new(), winget_available: winget },
            Err(e) => {
                let state = match e.outcome {
                    Outcome::NotInstalled => ClaudeState::Missing,
                    Outcome::TooOld => ClaudeState::TooOld,
                    Outcome::NotLoggedIn => ClaudeState::NotLoggedIn,
                    Outcome::ApiKeyAuth => ClaudeState::OtherAuth,
                    _ => ClaudeState::Error,
                };
                ClaudeFacts { state, version: None, detail: e.message, winget_available: winget }
            }
        }
    }

    fn brain(&self, store: &Store) -> BrainFacts {
        let model_ready = plutonio_brain::semantic::status(store.conn()).map(|s| s.state == "ready").unwrap_or(false);
        BrainFacts { database_ok: true, model_ready, runtime_ok: self.runtime_ok }
    }

    fn orchestrator(&self, store: &Store) -> OrchestratorFacts {
        // Il profilo di autonomia ha sempre un valore (D-07: «Autonomo controllato»); la prova breve è
        // superata se almeno un compito è finito bene.
        let ok: Option<i64> = store.conn().query_row("SELECT count(*) FROM task_run WHERE state = 'succeeded'", [], |r| r.get(0)).optional().ok().flatten();
        OrchestratorFacts { profile_set: true, short_test_ok: ok.filter(|n| *n > 0).map(|_| true) }
    }

    fn claude_plugins(&self) -> Option<Vec<String>> {
        let p = self.provider()?;
        let out = p.plugin_at(&PluginCommand::List, &plutonio_model::CliTarget::default(), Duration::from_secs(60)).ok()?;
        let list: serde_json::Value = serde_json::from_str(out.stdout.trim()).ok()?;
        Some(
            list.as_array()?
                .iter()
                .filter_map(|x| x["id"].as_str())
                .map(|id| id.split('@').next().unwrap_or(id).to_string())
                .collect(),
        )
    }

    fn start_action(&self, action: &str) -> std::result::Result<String, String> {
        match action {
            // Accesso a Claude Code con l'abbonamento (claude.ai): lo fa la persona nel browser; Plutonio non vede la password.
            "claude_login" => {
                let exe = self.claude.as_ref().ok_or("Claude Code non è installato: prima installalo, poi riavvia Plutonio.")?;
                visible(exe.as_os_str(), &["auth", "login", "--claudeai"])?;
                Ok("Si è aperta una finestra di Claude Code e, nel browser, la pagina d'accesso: entra con il tuo account Claude. Quando hai finito, premi «Controlla il computer».".into())
            }
            // Installazione di Claude Code con l'installatore ufficiale (blueprint della Fase 9, D-33; D-40 la rende automatica).
            "install_claude_winget" => {
                if !winget_available() {
                    return Err("WinGet non c'è su questo computer: installa Claude Code dal sito ufficiale.".into());
                }
                visible("winget".as_ref(), &["install", "--exact", "--id", "Anthropic.ClaudeCode"])?;
                Ok("Si è aperta la finestra dell'installatore ufficiale: segui le domande (Windows potrebbe chiederti un permesso). Quando ha finito, chiudi e riapri Plutonio.".into())
            }
            _ => Err("Azione sconosciuta.".into()),
        }
    }
}

/// Avvia un programma in una finestra nuova, visibile, senza aspettarlo.
fn visible(exe: &std::ffi::OsStr, args: &[&str]) -> std::result::Result<(), String> {
    let mut c = std::process::Command::new(exe);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        c.creation_flags(CREATE_NEW_CONSOLE);
    }
    c.spawn().map(|_| ()).map_err(|e| format!("Non sono riuscito ad avviarlo: {e}"))
}

