//! Repository GitHub privato dell'ecosistema (Fase 9, blueprint §3.3, decisione D-34).
//!
//! È l'**unica** eccezione alla regola "rete solo in lettura e senza credenziali" di questo modulo:
//! - un solo repository, fissato alla creazione del client: ogni indirizzo è costruito da qui e
//!   nessun percorso può uscirne (niente `..`, solo caratteri ammessi);
//! - il token è quello a grana fine di Valerio, limitato a quel repository (Contents: read and write).
//!   Arriva già in chiaro solo in memoria (la parte protetta con DPAPI è altrove), non compare mai in
//!   errori, rapporti o registri, e va solo verso `api.github.com`;
//! - solo leggere file e cartelle (`GET`) e creare o aggiornare un file (`PUT` con il suo `sha`).
//!   Niente cancellazioni, niente altro.
//!
//! API usata (documentazione letta il 2026-12-08, copia del 2026-11-02):
//! https://docs.github.com/en/rest/repos/contents — `GET /repos/{owner}/{repo}/contents/{path}`
//! (file: `content` in base64 e `sha`; cartella: elenco) e `PUT` dello stesso indirizzo con
//! `message`, `content` in base64 e `sha` se il file esiste già. Le scritture vanno fatte una alla volta.
use base64::Engine;
use plutonio_core::{AppError, ErrorCode};
use serde_json::{json, Value};
use std::time::Duration;
use ureq::Agent;

const API: &str = "https://api.github.com";
const USER_AGENT: &str = concat!("Plutonio/", env!("CARGO_PKG_VERSION"));
/// Il blueprint prevede file JSON piccoli: oltre 1 MB l'API dei contenuti non dà il contenuto.
pub const MAX_FILE: usize = 1024 * 1024;
const MAX_RESPONSE: u64 = 3 * 1024 * 1024;

/// Un file letto dal repository, con il suo identificativo di versione (`sha` di GitHub).
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteFile {
    pub bytes: Vec<u8>,
    pub sha: String,
}

/// Una voce di cartella.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteEntry {
    pub name: String,
    pub is_dir: bool,
}

pub struct EcosystemRepo {
    agent: Agent,
    api_base: String,
    repo: String,
    token: String,
}

fn valid_repo(repo: &str) -> bool {
    let Some((owner, name)) = repo.split_once('/') else { return false };
    let ok = |s: &str, max: usize| !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) && s != "." && s != "..";
    ok(owner, 39) && ok(name, 100) && !owner.contains(['_', '.'])
}

/// Percorsi ammessi dentro il repository: parti non vuote di lettere, cifre, `-`, `_`, `.`, mai `.` o `..`.
pub fn valid_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 300
        && path.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
}

fn network(e: impl std::fmt::Display) -> AppError {
    // La causa viene da ureq e non contiene il token (va solo nell'intestazione).
    AppError::new(ErrorCode::NetworkUnavailable, "GitHub non è raggiungibile. Plutonio usa l'ultima copia letta dell'ecosistema e invierà le modifiche più tardi.")
        .with_details(json!({"cause": e.to_string()}))
}

impl EcosystemRepo {
    pub fn new(repo: &str, token: &str) -> Result<Self, AppError> {
        Self::build(API, repo, token, true)
    }

    /// Solo per le prove: un server locale su 127.0.0.1 al posto di GitHub, in chiaro.
    #[doc(hidden)]
    pub fn for_local_tests(api_base: &str, repo: &str, token: &str) -> Result<Self, AppError> {
        if !api_base.starts_with("http://127.0.0.1:") {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Solo un server locale di prova."));
        }
        Self::build(api_base, repo, token, false)
    }

    fn build(api_base: &str, repo: &str, token: &str, https: bool) -> Result<Self, AppError> {
        if !valid_repo(repo) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Nome del repository non valido: scrivilo come proprietario/nome."));
        }
        if token.trim().is_empty() || token.len() > 400 || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Il token di GitHub non sembra valido: copialo di nuovo da GitHub."));
        }
        let mut cfg = Agent::config_builder()
            .https_only(https)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(60)))
            .timeout_connect(Some(Duration::from_secs(20)))
            .user_agent(USER_AGENT);
        if !https {
            cfg = cfg.proxy(None);
        }
        let agent: Agent = cfg.build().into();
        Ok(EcosystemRepo { agent, api_base: api_base.trim_end_matches('/').into(), repo: repo.into(), token: token.trim().into() })
    }

    pub fn repo(&self) -> &str {
        &self.repo
    }

    fn url(&self, path: &str) -> Result<String, AppError> {
        if !(path.is_empty() || valid_path(path)) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Questo percorso non è ammesso nel repository dell'ecosistema.").with_details(json!({"path": path.chars().take(120).collect::<String>()})));
        }
        Ok(format!("{}/repos/{}/contents/{}", self.api_base, self.repo, path))
    }

    fn status_error(&self, status: u16, what: &str) -> AppError {
        match status {
            401 => AppError::new(ErrorCode::ApprovalRequired, "GitHub non accetta il token dell'ecosistema: forse è scaduto o è stato revocato. Creane uno nuovo e incollalo nel primo avvio.").with_details(json!({"status": status, "action": "renew_ecosystem_token"})),
            403 => AppError::new(ErrorCode::ApprovalRequired, "Il token non ha il permesso per questo repository: deve essere limitato al repository dell'ecosistema con «Contents: read and write».").with_details(json!({"status": status, "action": "renew_ecosystem_token"})),
            404 => AppError::new(ErrorCode::SourceNotFound, format!("{what}: GitHub non lo trova. Controlla che il repository dell'ecosistema esista e che la chiave lo veda: in GitHub la chiave deve avere quel repository in «Only select repositories» e il permesso «Contents: Read and write». Poi usa «Cambia la chiave».")).with_details(json!({"status": status})),
            409 | 422 => AppError::new(ErrorCode::Conflict, "Un altro computer ha cambiato lo stesso file nello stesso momento: Plutonio rilegge e riprova.").with_details(json!({"status": status})),
            429 => {
                let mut e = AppError::new(ErrorCode::RateLimited, "GitHub chiede di rallentare: Plutonio riproverà più tardi.").with_details(json!({"status": status}));
                e.retryable = true;
                e
            }
            s => {
                let mut e = AppError::new(ErrorCode::NetworkUnavailable, format!("GitHub ha risposto con un errore ({s}). Riprova tra poco.")).with_details(json!({"status": s}));
                e.retryable = s >= 500;
                e
            }
        }
    }

    fn get_json(&self, path: &str) -> Result<Option<Value>, AppError> {
        let url = self.url(path)?;
        let mut resp = self
            .agent
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", &format!("Bearer {}", self.token))
            .call()
            .map_err(network)?;
        let status = resp.status().as_u16();
        if status == 404 {
            return Ok(None);
        }
        if !(200..300).contains(&status) {
            return Err(self.status_error(status, path));
        }
        let text = resp.body_mut().with_config().limit(MAX_RESPONSE).read_to_string().map_err(network)?;
        serde_json::from_str(&text).map(Some).map_err(|e| network(format!("risposta non valida: {e}")))
    }

    /// Legge un file. `None` se non esiste.
    pub fn get_file(&self, path: &str) -> Result<Option<RemoteFile>, AppError> {
        let Some(v) = self.get_json(path)? else { return Ok(None) };
        if v["type"] != "file" {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Nel repository dell'ecosistema al posto di un file c'è una cartella.").with_details(json!({"path": path})));
        }
        let sha = v["sha"].as_str().unwrap_or_default().to_string();
        let content: String = v["content"].as_str().unwrap_or_default().chars().filter(|c| !c.is_whitespace()).collect();
        if v["encoding"] != "base64" {
            return Err(AppError::new(ErrorCode::LimitExceeded, "File dell'ecosistema troppo grande (oltre 1 MB).").with_details(json!({"path": path})));
        }
        let bytes = base64::engine::general_purpose::STANDARD.decode(content).map_err(|e| network(format!("contenuto non valido: {e}")))?;
        if bytes.len() > MAX_FILE {
            return Err(AppError::new(ErrorCode::LimitExceeded, "File dell'ecosistema troppo grande (oltre 1 MB).").with_details(json!({"path": path})));
        }
        Ok(Some(RemoteFile { bytes, sha }))
    }

    /// Elenca una cartella. Vuota se non esiste.
    pub fn list_dir(&self, path: &str) -> Result<Vec<RemoteEntry>, AppError> {
        let Some(v) = self.get_json(path)? else { return Ok(vec![]) };
        let Some(items) = v.as_array() else {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Nel repository dell'ecosistema al posto di una cartella c'è un file.").with_details(json!({"path": path})));
        };
        Ok(items
            .iter()
            .filter_map(|i| Some(RemoteEntry { name: i["name"].as_str()?.to_string(), is_dir: i["type"] == "dir" }))
            .collect())
    }

    /// Crea un file (`sha` = `None`) o lo aggiorna (`sha` = versione letta prima). Restituisce il nuovo `sha`.
    pub fn put_file(&self, path: &str, bytes: &[u8], sha: Option<&str>, message: &str) -> Result<String, AppError> {
        if path.is_empty() || bytes.len() > MAX_FILE {
            return Err(AppError::new(ErrorCode::LimitExceeded, "Un file dell'ecosistema ha un nome vuoto o è troppo grande.").with_details(json!({"path": path})));
        }
        let url = self.url(path)?;
        let mut body = json!({"message": message.chars().take(200).collect::<String>(), "content": base64::engine::general_purpose::STANDARD.encode(bytes)});
        if let Some(s) = sha {
            body["sha"] = json!(s);
        }
        let mut resp = self
            .agent
            .put(&url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Authorization", &format!("Bearer {}", self.token))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(network)?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(self.status_error(status, path));
        }
        let text = resp.body_mut().with_config().limit(MAX_RESPONSE).read_to_string().map_err(network)?;
        let v: Value = serde_json::from_str(&text).map_err(|e| network(format!("risposta non valida: {e}")))?;
        Ok(v["content"]["sha"].as_str().unwrap_or_default().to_string())
    }
}

impl std::fmt::Debug for EcosystemRepo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EcosystemRepo").field("repo", &self.repo).field("token", &"***").finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_cannot_leave_the_repository() {
        for bad in ["..", "a/../b", "/a", "a//b", "a/./b", "a b", "a\\b", "a?b", "%2e%2e"] {
            assert!(!valid_path(bad), "{bad}");
        }
        for good in ["ecosystem.json", "members/abc.json", "changes/abc/000001.json"] {
            assert!(valid_path(good), "{good}");
        }
        let r = EcosystemRepo::new("valerio/plutonio-ecosistema", "github_pat_x").unwrap();
        assert!(r.url("../other").is_err());
        assert_eq!(r.url("ecosystem.json").unwrap(), "https://api.github.com/repos/valerio/plutonio-ecosistema/contents/ecosystem.json");
        assert!(EcosystemRepo::new("not a repo", "t").is_err());
        assert!(EcosystemRepo::new("a/b", " ").is_err());
        assert!(!format!("{r:?}").contains("github_pat_x"), "il token non compare nel Debug");
    }
}
