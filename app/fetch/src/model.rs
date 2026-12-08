//! Scaricamento del modello locale del Second Brain (blueprint Fase 7 §2, §8).
//!
//! Stesse regole del resto del modulo: solo `GET`, solo HTTPS, nessuna credenziale,
//! reindirizzamenti controllati uno per uno. Host ammessi: `huggingface.co` e, per i
//! reindirizzamenti dei file grandi, i suoi sottodomini e quelli di `hf.co` (l'host esatto della
//! rete di distribuzione non è documentato in modo stabile: si annota quello visto davvero, P7-17).
//! L'integrità non dipende dall'host: ogni file ha un'impronta SHA-256 fissata e controllata.
use plutonio_core::{AppError, ErrorCode};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use ureq::Agent;

const USER_AGENT: &str = concat!("Plutonio/", env!("CARGO_PKG_VERSION"));
const MAX_REDIRECTS: usize = 5;
pub const MODEL_BASE: &str = "https://huggingface.co";

/// Host ammesso per lo scaricamento del modello.
pub fn model_host_allowed(host: &str) -> bool {
    host == "huggingface.co" || host.ends_with(".huggingface.co") || host == "hf.co" || host.ends_with(".hf.co")
}

#[derive(Debug, Clone, Serialize)]
pub struct Downloaded {
    pub bytes: u64,
    pub sha256: String,
    /// Host da cui sono arrivati davvero i byte (dopo i reindirizzamenti).
    pub final_host: String,
}

pub struct ModelFetcher {
    agent: Agent,
    base: String,
    loopback: bool,
}

fn net(e: impl std::fmt::Display) -> AppError {
    AppError::new(ErrorCode::NetworkUnavailable, "Hugging Face non è raggiungibile. Controlla la connessione a Internet e riprova.")
        .with_details(serde_json::json!({"cause": e.to_string()}))
}

fn split_host(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let host = authority.rsplit_once(':').map(|(h, _)| h).unwrap_or(authority);
    Some((scheme.to_ascii_lowercase(), host.trim_end_matches('.').to_ascii_lowercase()))
}

impl Default for ModelFetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelFetcher {
    pub fn new() -> Self {
        let agent: Agent = Agent::config_builder()
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(3600)))
            .timeout_connect(Some(Duration::from_secs(20)))
            .user_agent(USER_AGENT)
            .build()
            .into();
        ModelFetcher { agent, base: MODEL_BASE.into(), loopback: false }
    }

    /// Solo per le prove: server locale su 127.0.0.1, in chiaro.
    #[doc(hidden)]
    pub fn for_local_tests(base: &str) -> Self {
        let agent: Agent = Agent::config_builder()
            .https_only(false)
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(30)))
            .user_agent(USER_AGENT)
            .build()
            .into();
        ModelFetcher { agent, base: base.trim_end_matches('/').into(), loopback: true }
    }

    pub fn check_url(&self, url: &str) -> Result<String, AppError> {
        let refuse = |why: &str| {
            AppError::new(ErrorCode::NetworkUnavailable, format!("Indirizzo non consentito per il modello ({why})."))
                .with_details(serde_json::json!({"url": url.chars().take(200).collect::<String>()}))
        };
        let (scheme, host) = split_host(url).ok_or_else(|| refuse("indirizzo non valido"))?;
        let lo = self.loopback && host == "127.0.0.1";
        if scheme != "https" && !(scheme == "http" && lo) {
            return Err(refuse("serve HTTPS"));
        }
        if !lo && !model_host_allowed(&host) {
            return Err(refuse(&format!("host {host}")));
        }
        Ok(host)
    }

    /// Scarica `repo` a `revision`, file `path`, in `dest`; controlla dimensione massima e impronta
    /// attesa. Il file parziale viene tolto se qualcosa va storto.
    pub fn download_file(
        &self,
        repo: &str,
        revision: &str,
        path: &str,
        expected_sha256: &str,
        max_bytes: u64,
        dest: &Path,
        cancel: &AtomicBool,
        progress: &dyn Fn(u64),
    ) -> Result<Downloaded, AppError> {
        let ok_seg = |s: &str| !s.is_empty() && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
        if !repo.split('/').all(ok_seg) || repo.split('/').count() != 2 || !(revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit())) || !path.split('/').all(ok_seg) {
            return Err(AppError::new(ErrorCode::ValidationFailed, "Il modello da scaricare non è valido."));
        }
        let mut url = format!("{}/{repo}/resolve/{revision}/{path}", self.base);
        let mut hops = 0;
        let (mut resp, host) = loop {
            let host = self.check_url(&url)?;
            let resp = self.agent.get(&url).call().map_err(net)?;
            let status = resp.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                hops += 1;
                if hops > MAX_REDIRECTS {
                    return Err(net("troppi reindirizzamenti"));
                }
                let loc = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or_else(|| net("reindirizzamento senza destinazione"))?;
                url = if loc.starts_with('/') { format!("{}{loc}", url.split('/').take(3).collect::<Vec<_>>().join("/")) } else { loc.to_string() };
                continue;
            }
            if !(200..300).contains(&status) {
                return Err(AppError::new(ErrorCode::SourceNotFound, format!("Hugging Face ha risposto {status} per {path}.")).with_details(serde_json::json!({"status": status})));
            }
            break (resp, host);
        };
        let tmp = dest.with_extension("part");
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(AppError::io)?;
        }
        let result = (|| {
            let mut reader = resp.body_mut().with_config().limit(max_bytes.saturating_add(1)).reader();
            let mut file = std::fs::File::create(&tmp).map_err(AppError::io)?;
            let mut h = Sha256::new();
            let mut buf = vec![0u8; 256 * 1024];
            let mut total = 0u64;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err(AppError::new(ErrorCode::Cancelled, "Download annullato."));
                }
                let n = reader.read(&mut buf).map_err(net)?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                if total > max_bytes {
                    return Err(AppError::new(ErrorCode::LimitExceeded, format!("{path} è più grande del previsto.")));
                }
                h.update(&buf[..n]);
                file.write_all(&buf[..n]).map_err(AppError::io)?;
                progress(total);
            }
            file.sync_all().map_err(AppError::io)?;
            let sha = format!("{:x}", h.finalize());
            if sha != expected_sha256 {
                return Err(AppError::new(ErrorCode::ValidationFailed, format!("{path}: il file non è quello atteso (impronta diversa) ed è stato scartato.")).with_details(serde_json::json!({"sha256": sha, "expected": expected_sha256})));
            }
            Ok(Downloaded { bytes: total, sha256: sha, final_host: host.clone() })
        })();
        match result {
            Ok(d) => {
                std::fs::rename(&tmp, dest).map_err(AppError::io)?;
                Ok(d)
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_huggingface_hosts() {
        let f = ModelFetcher::new();
        assert!(f.check_url("https://huggingface.co/x").is_ok());
        assert!(f.check_url("https://cas-bridge.xethub.hf.co/x").is_ok());
        assert!(f.check_url("https://cdn-lfs.huggingface.co/x").is_ok());
        for bad in ["http://huggingface.co/x", "https://evilhuggingface.co/x", "https://hf.co.evil.com/x", "https://user:p@huggingface.co/x", "https://github.com/x"] {
            assert!(f.check_url(bad).is_err(), "{bad}");
        }
    }
}
