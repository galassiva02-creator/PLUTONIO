//! Inventario di una sorgente: cartella o archivio zip.
//!
//! Regole: nessun collegamento simbolico viene seguito; nessun percorso della
//! sorgente viene usato per scrivere su disco; i limiti fermano l'importazione.
use crate::blobs::BlobStore;
use crate::{sha256_tagged, ImportError, Limits, Result};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Symlink,
    Skipped,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::File => "file",
            EntryKind::Symlink => "symlink",
            EntryKind::Skipped => "skipped",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub kind: EntryKind,
    pub hash: Option<String>,
    pub size: u64,
    pub is_text: bool,
    pub stored: bool,
    pub skip_reason: Option<String>,
}

#[derive(Debug, Default)]
pub struct Inventory {
    /// Percorso relativo (separatore `/`) → voce. Ordinato.
    pub entries: BTreeMap<String, Entry>,
    pub total_bytes: u64,
    /// Impronte scritte ora nell'archivio: da rimuovere se l'importazione non si conclude.
    pub new_blobs: Vec<String>,
}

impl Inventory {
    pub fn file_count(&self) -> u64 {
        self.entries.values().filter(|e| e.kind == EntryKind::File).count() as u64
    }

    pub fn file(&self, path: &str) -> Option<&Entry> {
        self.entries.get(path).filter(|e| e.kind == EntryKind::File)
    }

    /// Impronta dell'intero inventario: percorsi e impronte dei file, in ordine.
    pub fn content_hash(&self) -> String {
        self.tree_hash("")
    }

    /// Impronta dei file sotto `dir` (`""` = tutto), con percorsi relativi a `dir`.
    pub fn tree_hash(&self, dir: &str) -> String {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let mut acc = String::new();
        for (path, e) in &self.entries {
            if let (Some(rel), Some(hash)) = (path.strip_prefix(&prefix), &e.hash) {
                acc.push_str(rel);
                acc.push('\0');
                acc.push_str(hash);
                acc.push('\n');
            }
        }
        sha256_tagged(acc.as_bytes())
    }

    /// File direttamente o indirettamente sotto `dir`.
    pub fn files_under<'a>(&'a self, dir: &str) -> impl Iterator<Item = (&'a String, &'a Entry)> + 'a {
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        self.entries.iter().filter(move |(p, e)| e.kind == EntryKind::File && p.starts_with(&prefix))
    }

    fn add_file(&mut self, path: String, stored: crate::blobs::Stored) {
        self.total_bytes += stored.size;
        if stored.newly_written {
            self.new_blobs.push(stored.hash.clone());
        }
        self.entries.insert(
            path,
            Entry {
                kind: EntryKind::File,
                hash: Some(stored.hash),
                size: stored.size,
                is_text: stored.is_text,
                stored: stored.stored,
                skip_reason: None,
            },
        );
    }

    fn add_other(&mut self, path: String, kind: EntryKind, reason: Option<&str>) {
        self.entries.insert(
            path,
            Entry { kind, hash: None, size: 0, is_text: false, stored: false, skip_reason: reason.map(str::to_string) },
        );
    }
}

/// Cartelle di servizio che non fanno parte del contenuto da catalogare.
const SERVICE_DIRS: &[&str] = &[".git", "node_modules"];

/// Controlla un percorso relativo proveniente dalla sorgente. Restituisce il
/// percorso normalizzato con `/`, oppure `None` se esce dalla radice.
pub fn safe_relative(raw: &str) -> Option<String> {
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in normalized.split('/') {
        match part {
            "" | "." => continue,
            ".." => return None,
            p if parts.is_empty() && p.len() >= 2 && p.as_bytes()[1] == b':' => return None,
            p => parts.push(p),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(ImportError::cancelled())
    } else {
        Ok(())
    }
}

/// Inventario di una cartella locale. Non segue i collegamenti simbolici.
pub fn scan_dir(
    root: &Path,
    store: &BlobStore,
    limits: &Limits,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<Inventory> {
    let meta = fs::symlink_metadata(root).map_err(|_| ImportError::unreadable("La cartella indicata non esiste o non è leggibile."))?;
    if !meta.is_dir() {
        return Err(ImportError::unreadable("Il percorso indicato non è una cartella."));
    }
    let mut inv = Inventory::default();
    let result = walk(root, "", store, limits, cancel, progress, &mut inv);
    finish(result, inv, store)
}

fn finish(result: Result<()>, inv: Inventory, store: &BlobStore) -> Result<Inventory> {
    match result {
        Ok(()) => Ok(inv),
        Err(e) => {
            for hash in &inv.new_blobs {
                store.remove(hash);
            }
            Err(e)
        }
    }
}

fn walk(
    dir: &Path,
    rel: &str,
    store: &BlobStore,
    limits: &Limits,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
    inv: &mut Inventory,
) -> Result<()> {
    let mut children: Vec<fs::DirEntry> = fs::read_dir(dir)
        .map_err(|e| ImportError::unreadable(format!("Cartella non leggibile ({rel}): {e}")))?
        .filter_map(|e| e.ok())
        .collect();
    children.sort_by_key(|e| e.file_name());
    for child in children {
        check(cancel)?;
        let name = child.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let meta = match fs::symlink_metadata(child.path()) {
            Ok(m) => m,
            Err(e) => {
                inv.add_other(path, EntryKind::Skipped, Some(&format!("non leggibile: {e}")));
                continue;
            }
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            inv.add_other(path, EntryKind::Symlink, None);
        } else if ft.is_dir() {
            if SERVICE_DIRS.contains(&name.as_str()) {
                inv.add_other(format!("{path}/"), EntryKind::Skipped, Some("cartella di servizio non importata"));
            } else {
                walk(&child.path(), &path, store, limits, cancel, progress, inv)?;
            }
        } else if ft.is_file() {
            if inv.entries.len() as u64 >= limits.max_files {
                return Err(ImportError::limit(format!("La fonte contiene più di {} file: è oltre il limite di Plutonio.", limits.max_files)));
            }
            let budget = limits.max_total_bytes.saturating_sub(inv.total_bytes);
            match fs::File::open(child.path()) {
                Ok(mut f) => {
                    let stored = store.put_stream(&mut f, limits, budget)?;
                    inv.add_file(path, stored);
                    progress(inv.entries.len() as u64);
                }
                Err(e) => inv.add_other(path, EntryKind::Skipped, Some(&format!("non leggibile: {e}"))),
            }
        } else {
            inv.add_other(path, EntryKind::Skipped, Some("non è un file normale"));
        }
    }
    Ok(())
}

/// Inventario di un archivio zip. Se tutte le voci stanno sotto una sola
/// cartella (come negli archivi di GitHub), quella cartella viene tolta dai percorsi.
pub fn scan_zip<R: Read + Seek>(
    reader: R,
    store: &BlobStore,
    limits: &Limits,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<Inventory> {
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| ImportError::archive(format!("Il file non è un archivio zip leggibile: {e}")))?;
    if archive.len() as u64 > limits.max_files.saturating_mul(2) {
        return Err(ImportError::limit(format!("L'archivio contiene più di {} voci.", limits.max_files)));
    }
    let mut inv = Inventory::default();
    let result = read_zip(&mut archive, store, limits, cancel, progress, &mut inv);
    finish(result, inv, store).map(strip_single_top_dir)
}

fn read_zip<R: Read + Seek>(
    archive: &mut zip::ZipArchive<R>,
    store: &BlobStore,
    limits: &Limits,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
    inv: &mut Inventory,
) -> Result<()> {
    for index in 0..archive.len() {
        check(cancel)?;
        let mut file = archive
            .by_index(index)
            .map_err(|e| ImportError::archive(format!("Voce dell'archivio non leggibile: {e}")))?;
        let raw = String::from_utf8_lossy(file.name_raw()).into_owned();
        let is_dir = file.is_dir() || raw.ends_with('/') || raw.ends_with('\\');
        let Some(path) = safe_relative(&raw) else {
            if is_dir && raw.trim_matches(|c| c == '/' || c == '\\' || c == '.').is_empty() {
                continue;
            }
            return Err(ImportError::archive(format!(
                "L'archivio contiene un percorso che esce dalla cartella ({}): importazione rifiutata.",
                raw.chars().take(120).collect::<String>()
            )));
        };
        if is_dir {
            continue;
        }
        if path.split('/').any(|part| SERVICE_DIRS.contains(&part)) {
            continue;
        }
        if file.is_symlink() {
            inv.add_other(path, EntryKind::Symlink, None);
            continue;
        }
        if inv.entries.len() as u64 >= limits.max_files {
            return Err(ImportError::limit(format!("L'archivio contiene più di {} file.", limits.max_files)));
        }
        let (declared, compressed) = (file.size(), file.compressed_size());
        if declared > 1024 * 1024 && declared / compressed.max(1) > limits.max_compression_ratio {
            return Err(ImportError::limit(format!(
                "Una voce dell'archivio ha un rapporto di compressione anomalo ({path}): importazione fermata."
            )));
        }
        let budget = limits.max_total_bytes.saturating_sub(inv.total_bytes);
        let stored = store
            .put_stream(&mut file, limits, budget)
            .map_err(|e| if e.code == "source_unreadable" { ImportError::archive(e.message) } else { e })?;
        inv.add_file(path, stored);
        progress(inv.entries.len() as u64);
    }
    Ok(())
}

fn strip_single_top_dir(inv: Inventory) -> Inventory {
    let mut tops = inv.entries.keys().map(|p| p.split('/').next().unwrap_or(""));
    let Some(first) = tops.next() else { return inv };
    let first = first.to_string();
    let single = inv.entries.keys().all(|p| p.len() > first.len() + 1 && p.starts_with(&first) && p.as_bytes()[first.len()] == b'/');
    if !single {
        return inv;
    }
    let Inventory { entries, total_bytes, new_blobs } = inv;
    let entries = entries.into_iter().map(|(p, e)| (p[first.len() + 1..].to_string(), e)).collect();
    Inventory { entries, total_bytes, new_blobs }
}

/// Numero di file e dimensione dichiarata di un archivio, senza estrarre nulla (per l'anteprima).
pub fn zip_summary<R: Read + Seek>(reader: R) -> Result<(u64, u64)> {
    let mut archive = zip::ZipArchive::new(reader).map_err(|e| ImportError::archive(format!("Il file non è un archivio zip leggibile: {e}")))?;
    let (mut files, mut bytes) = (0u64, 0u64);
    for index in 0..archive.len() {
        let file = archive.by_index_raw(index).map_err(|e| ImportError::archive(format!("Voce dell'archivio non leggibile: {e}")))?;
        if !file.is_dir() {
            files += 1;
            bytes = bytes.saturating_add(file.size());
        }
    }
    Ok((files, bytes))
}
