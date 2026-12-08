//! L'unico modulo di PLUTONIO con accesso di rete (blueprint Fase 2, §3 e §5).
//!
//! Regole, tutte verificate dalle prove:
//! - solo richieste `GET`, solo HTTPS, nessuna credenziale;
//! - solo verso gli host di GitHub elencati in [`ALLOWED_HOSTS`] (e, nel solo sottomodulo
//!   [`model`], verso Hugging Face per il modello locale del Second Brain, Fase 7);
//! - i reindirizzamenti non sono seguiti in automatico: ognuno è controllato
//!   contro la stessa lista prima di essere seguito;
//! - limiti di dimensione e di tempo su ogni risposta.
//!
//! Unica eccezione (Fase 9, D-34): il sottomodulo [`ecosystem_repo`] legge e scrive, con il token di
//! Valerio, il solo repository privato dell'ecosistema.
//!
//! Endpoint usati (documentazione di GitHub letta il 7 dicembre 2026):
//! - `GET /repos/{owner}/{repo}` — https://docs.github.com/en/rest/repos/repos#get-a-repository
//! - `GET /repos/{owner}/{repo}/commits/{ref}` con `Accept: application/vnd.github.sha`
//!   — https://docs.github.com/en/rest/commits/commits
//! - `GET /repos/{owner}/{repo}/zipball/{ref}` (risposta 302) — https://docs.github.com/en/rest/repos/contents
pub mod ecosystem_repo;
pub mod model;
use plutonio_core::import::{RemoteSource, RepoInfo};
use plutonio_core::{AppError, ErrorCode};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use ureq::Agent;

/// Host consentiti. `codeload.github.com` è l'host verso cui ci si aspetta il
/// reindirizzamento dell'archivio: la documentazione non lo nomina, va confermato
/// con una chiamata reale (prova P2-17). Un host diverso viene rifiutato con un
/// messaggio che lo nomina.
pub const ALLOWED_HOSTS: &[&str] = &["api.github.com", "codeload.github.com"];
const API: &str = "https://api.github.com";
const USER_AGENT: &str = concat!("Plutonio/", env!("CARGO_PKG_VERSION"));
const MAX_JSON: u64 = 2 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;

pub struct GithubFetcher {
    agent: Agent,
    api_base: String,
    allowed_hosts: Vec<String>,
    allow_http_loopback: bool,
    requests: AtomicU64,
    hosts: std::sync::Mutex<Vec<String>>,
    /// Archivi direttamente da codeload (solo il modulo vero; le prove locali passano dall'API finta).
    codeload_base: Option<String>,
    /// Token GitHub di sola lettura della persona (D-41), letto quando serve; mandato **solo** all'API.
    token: Option<TokenSource>,
}

/// Fornisce il token di sola lettura (es. leggendo il file protetto con DPAPI); `None` se non c'è.
pub type TokenSource = std::sync::Arc<dyn Fn() -> Option<String> + Send + Sync>;

impl Default for GithubFetcher {
    fn default() -> Self {
        Self::new()
    }
}

/// Parte dell'indirizzo che identifica l'host (senza porta), in minuscolo.
fn host_of(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None; // credenziali nell'indirizzo: mai
    }
    let host = authority.rsplit_once(':').map(|(h, _)| h).unwrap_or(authority);
    Some((scheme.to_ascii_lowercase(), host.trim_end_matches('.').to_ascii_lowercase()))
}

/// Converte secondi dall'epoca Unix in orario UTC ISO-8601.
fn iso_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Algoritmo dei giorni civili (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn valid_repo(repo: &str) -> bool {
    let Some((owner, name)) = repo.split_once('/') else { return false };
    let ok = |s: &str, max: usize| !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) && s != "." && s != "..";
    ok(owner, 39) && ok(name, 100) && !owner.contains(['_', '.'])
}

fn valid_ref(reference: &str) -> bool {
    !reference.is_empty()
        && reference.len() <= 255
        && !reference.contains("..")
        && reference.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\' | b'#' | b'%'))
}

fn encode_ref(reference: &str) -> String {
    reference.split('/').map(|part| part.replace('+', "%2B")).collect::<Vec<_>>().join("/")
}

fn network(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::NetworkUnavailable, "GitHub non è raggiungibile. Controlla la connessione a Internet e riprova.")
        .with_details(json!({"cause": e.to_string()}))
}

impl GithubFetcher {
    pub fn new() -> Self {
        let agent: Agent = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(600)))
            .timeout_connect(Some(Duration::from_secs(20)))
            .user_agent(USER_AGENT)
            .build()
            .into();
        GithubFetcher { agent, api_base: API.into(), allowed_hosts: ALLOWED_HOSTS.iter().map(|h| h.to_string()).collect(), allow_http_loopback: false, requests: AtomicU64::new(0), hosts: Default::default(), codeload_base: Some("https://codeload.github.com".into()), token: None }
    }

    /// Solo per le prove: un server locale su 127.0.0.1 al posto di GitHub, in chiaro.
    #[doc(hidden)]
    pub fn for_local_tests(api_base: &str, extra_allowed: &[&str]) -> Self {
        let agent: Agent = Agent::config_builder()
            .https_only(false)
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(USER_AGENT)
            .build()
            .into();
        let mut allowed: Vec<String> = vec!["127.0.0.1".into()];
        allowed.extend(extra_allowed.iter().map(|h| h.to_string()));
        GithubFetcher { agent, api_base: api_base.trim_end_matches('/').into(), allowed_hosts: allowed, allow_http_loopback: true, requests: AtomicU64::new(0), hosts: Default::default(), codeload_base: None, token: None }
    }

    /// Controlla che un indirizzo sia ammesso: schema, host, nessuna credenziale.
    pub fn check_url(&self, url: &str) -> Result<(), AppError> {
        let refuse = |why: &str| {
            AppError::new(ErrorCode::NetworkUnavailable, format!("Indirizzo non consentito ({why}): Plutonio si collega solo a GitHub."))
                .with_details(json!({"url": url.chars().take(200).collect::<String>()}))
        };
        let (scheme, host) = host_of(url).ok_or_else(|| refuse("indirizzo non valido"))?;
        let loopback = self.allow_http_loopback && host == "127.0.0.1";
        if scheme != "https" && !(scheme == "http" && loopback) {
            return Err(refuse("serve HTTPS"));
        }
        if !self.allowed_hosts.iter().any(|h| *h == host) {
            return Err(refuse(&format!("host {host}")));
        }
        Ok(())
    }

    /// Host effettivamente contattati, in ordine e senza ripetizioni: serve alle prove (P2-17).
    pub fn hosts_contacted(&self) -> Vec<String> {
        self.hosts.lock().map(|h| h.clone()).unwrap_or_default()
    }

    fn get(&self, url: &str, accept: &str) -> Result<ureq::http::Response<ureq::Body>, AppError> {
        self.check_url(url)?;
        self.requests.fetch_add(1, Ordering::Relaxed);
        if let (Some((_, host)), Ok(mut seen)) = (host_of(url), self.hosts.lock()) {
            if !seen.iter().any(|h| *h == host) {
                seen.push(host.to_string());
            }
        }
        let mut req = self.agent.get(url).header("Accept", accept).header("X-GitHub-Api-Version", "2022-11-28");
        // Il token va solo all'API di GitHub, mai a codeload né a una destinazione di reindirizzamento.
        let to_api = url.starts_with(&format!("{}/repos/", self.api_base));
        let token = if to_api { self.token.as_ref().and_then(|t| t()) } else { None };
        if let Some(t) = token.as_deref().filter(|t| t.starts_with("github_pat_")) {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
        req.call().map_err(network)
    }

    /// Archivi direttamente da codeload.github.com (oltre all'API). Solo per il modulo vero.
    pub fn with_codeload(mut self, base: &str) -> Self {
        self.codeload_base = Some(base.trim_end_matches('/').to_string());
        self
    }

    /// Token di sola lettura della persona (D-41): alza il limite dell'API da 60 a 5.000 richieste l'ora.
    pub fn with_token(mut self, token: TokenSource) -> Self {
        self.token = Some(token);
        self
    }

    /// GET che segue i reindirizzamenti, controllando ogni destinazione.
    fn follow(&self, start: &str) -> Result<ureq::http::Response<ureq::Body>, AppError> {
        let mut url = start.to_string();
        let mut hops = 0;
        Ok(loop {
            let resp = self.get(&url, "application/vnd.github+json")?;
            let status = resp.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                hops += 1;
                if hops > MAX_REDIRECTS {
                    return Err(network("troppi reindirizzamenti"));
                }
                let location = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| network("reindirizzamento senza destinazione"))?;
                // Ogni destinazione è controllata prima di essere seguita (dentro `get`).
                url = location.to_string();
                continue;
            }
            self.check_status(&resp, "Archivio")?;
            break resp;
        })
    }

    /// Traduce le risposte di errore di GitHub in errori comprensibili.
    fn check_status(&self, resp: &ureq::http::Response<ureq::Body>, what: &str) -> Result<(), AppError> {
        let status = resp.status().as_u16();
        if (200..300).contains(&status) {
            return Ok(());
        }
        let header = |name: &str| resp.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
        let remaining = header("x-ratelimit-remaining");
        if status == 429 || (status == 403 && remaining.as_deref() == Some("0")) {
            let reset = header("x-ratelimit-reset").and_then(|s| s.parse::<u64>().ok()).map(iso_utc);
            let mut e = AppError::new(ErrorCode::RateLimited, "GitHub ha raggiunto il limite di richieste anonime (60 l'ora). Riprova più tardi.")
                .with_details(json!({"reset_at": reset, "status": status}));
            e.retryable = true;
            return Err(e);
        }
        if status == 404 || status == 451 {
            return Err(AppError::new(ErrorCode::SourceNotFound, format!("{what} non trovato su GitHub, oppure privato. Plutonio legge solo repository pubblici.")).with_details(json!({"status": status})));
        }
        let mut e = AppError::new(ErrorCode::NetworkUnavailable, format!("GitHub ha risposto con un errore ({status}). Riprova tra poco.")).with_details(json!({"status": status}));
        e.retryable = status >= 500;
        Err(e)
    }

    fn json(&self, url: &str, what: &str) -> Result<Value, AppError> {
        let mut resp = self.get(url, "application/vnd.github+json")?;
        self.check_status(&resp, what)?;
        let text = resp.body_mut().with_config().limit(MAX_JSON).read_to_string().map_err(network)?;
        serde_json::from_str(&text).map_err(|e| network(format!("risposta non valida: {e}")))
    }
}

impl RemoteSource for GithubFetcher {
    fn repo_info(&self, repo: &str) -> Result<RepoInfo, AppError> {
        if !valid_repo(repo) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Indica il repository nella forma proprietario/nome."));
        }
        let v = self.json(&format!("{}/repos/{repo}", self.api_base), "Repository")?;
        let full_name = v["full_name"].as_str().filter(|n| valid_repo(n)).unwrap_or(repo).to_string();
        let spdx = v["license"]["spdx_id"].as_str().filter(|s| !s.is_empty() && *s != "NOASSERTION").map(str::to_string);
        Ok(RepoInfo {
            html_url: format!("https://github.com/{full_name}"),
            full_name,
            default_branch: v["default_branch"].as_str().filter(|b| valid_ref(b)).unwrap_or("main").to_string(),
            license_spdx: spdx,
            stars: v["stargazers_count"].as_u64(),
            forks: v["forks_count"].as_u64(),
            pushed_at: v["pushed_at"].as_str().map(str::to_string),
            archived: v["archived"].as_bool(),
            source: "github_rest_api".into(),
        })
    }

    fn resolve_commit(&self, repo: &str, reference: &str) -> Result<String, AppError> {
        if !valid_repo(repo) || !valid_ref(reference) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Repository, ramo o tag non validi."));
        }
        // La documentazione indica `heads/RAMO` o `tags/TAG`; si prova prima il ramo, poi il tag.
        // Commit abbreviato (7-39 cifre esadecimali, come nella base dell'ecosistema): l'API lo accetta in `commits/{ref}`
        // (verificato il 2026-12-08); il commit restituito deve iniziare con quelle cifre.
        let hex = reference.bytes().all(|b| b.is_ascii_hexdigit());
        let short = hex && (7..40).contains(&reference.len());
        if reference.len() == 40 && hex {
            // Commit intero (come nella base): non serve chiedere a GitHub; se non esiste, lo dice il download.
            return Ok(reference.to_ascii_lowercase());
        }
        let candidates: Vec<String> = if short {
            vec![reference.to_ascii_lowercase(), format!("heads/{reference}"), format!("tags/{reference}")]
        } else if reference.starts_with("heads/") || reference.starts_with("tags/") {
            vec![reference.to_string()]
        } else {
            vec![format!("heads/{reference}"), format!("tags/{reference}")]
        };
        let mut last = None;
        for candidate in candidates {
            let url = format!("{}/repos/{repo}/commits/{}", self.api_base, encode_ref(&candidate));
            let mut resp = self.get(&url, "application/vnd.github.sha")?;
            match self.check_status(&resp, "Riferimento") {
                Ok(()) => {
                    let sha = resp.body_mut().with_config().limit(256).read_to_string().map_err(network)?.trim().to_ascii_lowercase();
                    if sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
                        if short && !candidate.contains('/') && !sha.starts_with(&reference.to_ascii_lowercase()) {
                            return Err(network("GitHub ha restituito un commit diverso da quello fissato"));
                        }
                        return Ok(sha);
                    }
                    return Err(network("GitHub non ha restituito un commit valido"));
                }
                Err(e) if matches!(e.code, ErrorCode::SourceNotFound) || e.details["status"] == 422 => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        Err(last.map(|_| AppError::new(ErrorCode::SourceNotFound, format!("Il ramo o tag «{reference}» non esiste in questo repository."))).unwrap_or_else(|| network("nessun riferimento")))
    }

    fn download_archive(&self, repo: &str, commit_sha: &str, dest: &Path, max_bytes: u64, cancel: &AtomicBool, progress: &dyn Fn(u64)) -> Result<u64, AppError> {
        if !valid_repo(repo) || !(commit_sha.len() == 40 && commit_sha.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Repository o versione non validi."));
        }
        // Prima l'archivio direttamente da codeload.github.com (lo stesso host verso cui rimanda l'API): non consuma
        // il limite di 60 richieste l'ora dell'API (dedotto, da confermare sul PC). Se non va, si passa dall'API.
        let direct = self.codeload_base.as_ref().map(|b| format!("{b}/{repo}/legacy.zip/{commit_sha}"));
        let mut resp = match direct.and_then(|u| self.follow(&u).ok()) {
            Some(r) => r,
            None => self.follow(&format!("{}/repos/{repo}/zipball/{commit_sha}", self.api_base))?,
        };

        let mut reader = resp.body_mut().with_config().limit(max_bytes.saturating_add(1)).reader();
        let mut file = std::fs::File::create(dest).map_err(|e| AppError::io(e))?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(file);
                let _ = std::fs::remove_file(dest);
                return Err(AppError::new(ErrorCode::Cancelled, "Importazione annullata."));
            }
            let n = match reader.read(&mut buf) {
                Ok(n) => n,
                Err(e) => {
                    drop(file);
                    let _ = std::fs::remove_file(dest);
                    let text = e.to_string();
                    if text.to_ascii_lowercase().contains("limit") {
                        return Err(AppError::new(ErrorCode::LimitExceeded, format!("L'archivio supera la dimensione massima di {} MB.", max_bytes / (1024 * 1024))));
                    }
                    return Err(network(text));
                }
            };
            if n == 0 {
                break;
            }
            total += n as u64;
            if total > max_bytes {
                drop(file);
                let _ = std::fs::remove_file(dest);
                return Err(AppError::new(ErrorCode::LimitExceeded, format!("L'archivio supera la dimensione massima di {} MB.", max_bytes / (1024 * 1024))));
            }
            file.write_all(&buf[..n]).map_err(|e| AppError::io(e))?;
            progress(total);
        }
        file.sync_all().map_err(|e| AppError::io(e))?;
        Ok(total)
    }

    fn requests_made(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_to_github_hosts() {
        let f = GithubFetcher::new();
        assert!(f.check_url("https://api.github.com/repos/a/b").is_ok());
        assert!(f.check_url("https://codeload.github.com/a/b/legacy.zip/x").is_ok());
        for bad in [
            "http://api.github.com/repos/a/b",
            "https://evil.example.net/x",
            "https://api.github.com.evil.net/x",
            "https://user:pass@api.github.com/x",
            "https://github.com.evil.net@evil.net/x",
            "ftp://api.github.com/x",
            "https://127.0.0.1/x",
            "not a url",
        ] {
            assert!(f.check_url(bad).is_err(), "{bad}");
        }
        assert!(f.check_url("https://API.GitHub.com./repos").is_ok());
    }

    #[test]
    fn repo_and_ref_validation() {
        assert!(valid_repo("obra/superpowers") && valid_repo("a-b/c.d_e"));
        for bad in ["obra", "obra/", "/x", "a/b/c", "a/..", "../x", "a b/c", "o_wner/x", "https://github.com/a/b"] {
            assert!(!valid_repo(bad), "{bad}");
        }
        assert!(valid_ref("main") && valid_ref("release/1.2") && valid_ref("v2.0.0"));
        for bad in ["", "a..b", "x y", "x:y", "x?y", "x#y", "x%2e"] {
            assert!(!valid_ref(bad), "{bad}");
        }
    }

    #[test]
    fn iso_time() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        // Valori confrontati con `date -u -d @N`.
        assert_eq!(iso_utc(1_796_648_700), "2026-12-07T13:05:00Z");
        assert_eq!(iso_utc(951_868_799), "2000-02-29T23:59:59Z");
    }
}
