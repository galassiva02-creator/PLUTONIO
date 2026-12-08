//! Archivio dei file importati: un file per impronta, senza estensione.
//!
//! Il nome sul disco è l'impronta del contenuto, mai il nome originale: nomi
//! riservati di Windows, percorsi lunghi o estensioni eseguibili non toccano
//! il disco, e un file importato non si può avviare con un doppio clic.
use crate::{hex, ImportError, Limits, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct BlobStore {
    root: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub hash: String,
    pub size: u64,
    pub is_text: bool,
    /// Falso se il file supera il limite: resta solo l'impronta.
    pub stored: bool,
    /// Vero se il file è stato scritto ora (non era già nell'archivio).
    pub newly_written: bool,
}

fn valid_hash(hash: &str) -> Option<&str> {
    let h = hash.strip_prefix("sha256:")?;
    (h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then_some(h)
}

/// Testo se il campione è UTF-8 valido e senza byte NUL.
pub fn looks_like_text(sample: &[u8]) -> bool {
    if sample.contains(&0) {
        return false;
    }
    match std::str::from_utf8(sample) {
        Ok(_) => true,
        // Un carattere tagliato a fine campione non rende binario il file.
        Err(e) => e.error_len().is_none() && sample.len() - e.valid_up_to() < 4,
    }
}

impl BlobStore {
    pub fn new(root: &Path) -> Self {
        BlobStore { root: root.to_path_buf() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path_of(&self, hash: &str) -> Option<PathBuf> {
        let h = valid_hash(hash)?;
        Some(self.root.join(&h[..2]).join(h))
    }

    pub fn contains(&self, hash: &str) -> bool {
        self.path_of(hash).map(|p| p.is_file()).unwrap_or(false)
    }

    /// Legge da `reader` fino alla fine, calcola l'impronta e conserva il contenuto
    /// se non supera `limits.max_stored_file_bytes`. `budget` è quanto si può ancora
    /// leggere in tutto: superarlo è un errore di limite.
    pub fn put_stream(&self, reader: &mut dyn Read, limits: &Limits, budget: u64) -> Result<Stored> {
        fs::create_dir_all(&self.root).map_err(io("creazione dell'archivio dei file"))?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let tmp = self.root.join(format!("tmp-{nanos}-{}", TMP_COUNTER.fetch_add(1, Ordering::Relaxed)));
        let result = self.put_stream_inner(reader, limits, budget, &tmp);
        if result.is_err() || tmp.exists() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }

    fn put_stream_inner(&self, reader: &mut dyn Read, limits: &Limits, budget: u64, tmp: &Path) -> Result<Stored> {
        let mut hasher = Sha256::new();
        let mut out = Some(fs::File::create(tmp).map_err(io("scrittura nell'archivio dei file"))?);
        let mut size: u64 = 0;
        let mut sample: Vec<u8> = Vec::new();
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| ImportError::unreadable(format!("Lettura non riuscita: {e}")))?;
            if n == 0 {
                break;
            }
            size += n as u64;
            if size > budget {
                return Err(ImportError::limit("La fonte è troppo grande: supera il limite di Plutonio."));
            }
            hasher.update(&buf[..n]);
            if sample.len() < 8192 {
                let take = (8192 - sample.len()).min(n);
                sample.extend_from_slice(&buf[..take]);
            }
            if size > limits.max_stored_file_bytes {
                out = None; // oltre il limite: si continua solo a calcolare l'impronta
            } else if let Some(f) = out.as_mut() {
                f.write_all(&buf[..n]).map_err(io("scrittura nell'archivio dei file"))?;
            }
        }
        let hash = format!("sha256:{}", hex(&hasher.finalize()));
        let is_text = looks_like_text(&sample);
        let Some(file) = out else {
            return Ok(Stored { hash, size, is_text, stored: false, newly_written: false });
        };
        file.sync_all().map_err(io("scrittura nell'archivio dei file"))?;
        drop(file);
        let dest = self.path_of(&hash).expect("impronta appena calcolata");
        if dest.is_file() {
            return Ok(Stored { hash, size, is_text, stored: true, newly_written: false });
        }
        fs::create_dir_all(dest.parent().expect("cartella dell'impronta")).map_err(io("scrittura nell'archivio dei file"))?;
        fs::rename(tmp, &dest).map_err(io("scrittura nell'archivio dei file"))?;
        Ok(Stored { hash, size, is_text, stored: true, newly_written: true })
    }

    /// Legge al massimo `max` byte di un file conservato.
    pub fn read(&self, hash: &str, max: u64) -> Result<Vec<u8>> {
        let path = self
            .path_of(hash)
            .ok_or_else(|| ImportError::unreadable("Impronta non valida."))?;
        let file = fs::File::open(&path).map_err(|_| ImportError::unreadable("File non presente nell'archivio."))?;
        let mut out = Vec::new();
        file.take(max).read_to_end(&mut out).map_err(io("lettura dall'archivio dei file"))?;
        Ok(out)
    }

    pub fn read_text(&self, hash: &str, max: u64) -> Result<String> {
        Ok(String::from_utf8_lossy(&self.read(hash, max)?).into_owned())
    }

    /// Rimuove un file dall'archivio (usato per non lasciare dati a metà).
    pub fn remove(&self, hash: &str) {
        if let Some(p) = self.path_of(hash) {
            let _ = fs::remove_file(p);
        }
    }
}

fn io(what: &'static str) -> impl Fn(std::io::Error) -> ImportError {
    move |e| ImportError::unreadable(format!("Errore durante {what}: {e}"))
}
