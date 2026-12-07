//! Copia di lavoro del progetto (blueprint Fase 6 §2, §5 passo 6) e impronte dei file.
//!
//! Chi lavora su un compito non tocca mai la cartella vera del progetto: Plutonio ne fa una copia nei suoi dati,
//! senza i file che di solito contengono segreti, e alla fine confronta le impronte.
use plutonio_core::error::Result;
use plutonio_core::store::sha256_hex;
use plutonio_core::{AppError, ErrorCode};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Nomi esclusi dalla copia di lavoro (confrontati con ogni parte del percorso; `*` vale qualsiasi testo).
/// Segreti e credenziali, cartelle di Git e cartelle rigenerabili molto grandi. Valerio può aggiungerne.
pub const DEFAULT_EXCLUDED: &[&str] = &[
    ".git", ".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "*.kdbx", "id_rsa*", "id_ed25519*", "id_ecdsa*", ".ssh", ".aws",
    ".azure", ".gnupg", ".npmrc", ".pypirc", ".netrc", "credentials*", "*secret*", "*.token", "node_modules", "target", ".venv",
];
/// Limiti della copia: oltre, il compito non parte e l'app lo dice (blueprint §14).
pub const MAX_FILES: usize = 20_000;
pub const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// Percorso relativo (con `/`) → impronta `sha256:`.
pub type Snapshot = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CopyReport {
    pub files: usize,
    pub bytes: u64,
    /// Percorsi lasciati fuori (esclusi o collegamenti), relativi.
    pub skipped: Vec<String>,
    pub snapshot: Snapshot,
}

fn glob(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.to_lowercase(), name.to_lowercase());
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == n;
    }
    let mut rest = n.as_str();
    for (i, part) in parts.iter().enumerate() {
        if i == 0 {
            let Some(r) = rest.strip_prefix(part) else { return false };
            rest = r;
        } else if i == parts.len() - 1 {
            return rest.ends_with(part);
        } else {
            let Some(at) = rest.find(part) else { return false };
            rest = &rest[at + part.len()..];
        }
    }
    true
}

/// Il percorso relativo `rel` è escluso? Basta che una sua parte corrisponda a uno dei nomi.
pub fn excluded(rel: &str, patterns: &[String]) -> bool {
    rel.split('/').any(|part| patterns.iter().any(|p| glob(p, part)))
}

pub fn default_patterns() -> Vec<String> {
    DEFAULT_EXCLUDED.iter().map(|s| s.to_string()).collect()
}

fn io(e: std::io::Error, what: &str) -> AppError {
    AppError::new(ErrorCode::StorageError, format!("Plutonio non riesce a {what}.")).with_details(serde_json::json!({"io": e.to_string()}))
}

fn walk(root: &Path, dir: &Path, patterns: &[String], f: &mut dyn FnMut(&str, &Path) -> Result<()>, skipped: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir).map_err(|e| io(e, "leggere la cartella del progetto"))?.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let rel = path.strip_prefix(root).unwrap_or(&path).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        let ft = e.file_type().map_err(|e| io(e, "leggere la cartella del progetto"))?;
        if excluded(&rel, patterns) || ft.is_symlink() {
            skipped.push(rel);
            continue;
        }
        if ft.is_dir() {
            walk(root, &path, patterns, f, skipped)?;
        } else if ft.is_file() {
            f(&rel, &path)?;
        } else {
            skipped.push(rel);
        }
    }
    Ok(())
}

/// Copia `src` in `dst` (che non deve esistere) senza i file esclusi e senza seguire i collegamenti.
pub fn copy_project(src: &Path, dst: &Path, patterns: &[String]) -> Result<CopyReport> {
    if !src.is_dir() {
        return Err(AppError::new(ErrorCode::NotFound, "La cartella del progetto non esiste più su questo PC."));
    }
    if dst.exists() {
        return Err(AppError::new(ErrorCode::Conflict, "La copia di lavoro di questo compito esiste già."));
    }
    // Prima si misura, poi si copia: niente copie a metà di progetti troppo grandi.
    let (mut files, mut bytes, mut skipped) = (0usize, 0u64, vec![]);
    walk(src, src, patterns, &mut |_, p| {
        files += 1;
        bytes += std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        Ok(())
    }, &mut skipped)?;
    if files > MAX_FILES || bytes > MAX_BYTES {
        return Err(AppError::new(ErrorCode::LimitExceeded, "Il progetto è troppo grande per un compito: escludi le cartelle che non servono nelle impostazioni del progetto.")
            .with_details(serde_json::json!({"files": files, "bytes": bytes})));
    }
    std::fs::create_dir_all(dst).map_err(|e| io(e, "creare la copia di lavoro"))?;
    let mut snapshot = Snapshot::new();
    let mut skipped2 = vec![];
    walk(src, src, patterns, &mut |rel, p| {
        let bytes = std::fs::read(p).map_err(|e| io(e, "leggere un file del progetto"))?;
        let to = dst.join(rel);
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(|e| io(e, "creare la copia di lavoro"))?;
        }
        std::fs::write(&to, &bytes).map_err(|e| io(e, "scrivere la copia di lavoro"))?;
        snapshot.insert(rel.to_string(), sha256_hex(&bytes));
        Ok(())
    }, &mut skipped2)?;
    Ok(CopyReport { files: snapshot.len(), bytes, skipped: skipped2, snapshot })
}

/// Impronte di tutti i file di una cartella (senza esclusioni, senza seguire collegamenti).
pub fn snapshot(dir: &Path) -> Result<Snapshot> {
    let mut s = Snapshot::new();
    let mut skipped = vec![];
    walk(dir, dir, &[], &mut |rel, p| {
        let bytes = std::fs::read(p).map_err(|e| io(e, "leggere la copia di lavoro"))?;
        s.insert(rel.to_string(), sha256_hex(&bytes));
        Ok(())
    }, &mut skipped)?;
    // Un collegamento creato durante il passo è un cambiamento sospetto: compare con un'impronta fittizia.
    for rel in skipped {
        s.insert(rel, "link".into());
    }
    Ok(s)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Added,
    Modified,
    Deleted,
}

/// Differenze fra due fotografie: percorso, tipo, impronta prima, impronta dopo.
pub fn diff(before: &Snapshot, after: &Snapshot) -> Vec<(String, Change, Option<String>, Option<String>)> {
    let mut out = vec![];
    for (p, h) in after {
        match before.get(p) {
            None => out.push((p.clone(), Change::Added, None, Some(h.clone()))),
            Some(b) if b != h => out.push((p.clone(), Change::Modified, Some(b.clone()), Some(h.clone()))),
            _ => {}
        }
    }
    for (p, h) in before {
        if !after.contains_key(p) {
            out.push((p.clone(), Change::Deleted, Some(h.clone()), None));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
