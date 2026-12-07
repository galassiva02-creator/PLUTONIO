//! Inventario e archivio dei file: P2-02, P2-03, P2-04, P2-05 e limiti.
mod common;
use common::*;
use plutonio_import::blobs::BlobStore;
use plutonio_import::inventory::{safe_relative, scan_dir, scan_zip, EntryKind};
use plutonio_import::parse::parse;
use plutonio_import::Limits;
use std::fs;
use std::io::{Cursor, Write};
use std::sync::atomic::AtomicBool;
use zip::write::SimpleFileOptions;

fn no_cancel() -> AtomicBool {
    AtomicBool::new(false)
}

fn zip_of(entries: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in entries {
        w.start_file(*name, SimpleFileOptions::default()).unwrap();
        w.write_all(content).unwrap();
    }
    let mut c = w.finish().unwrap();
    c.set_position(0);
    c
}

fn blob_files(root: &std::path::Path) -> usize {
    fn count(dir: &std::path::Path) -> usize {
        fs::read_dir(dir).map(|rd| rd.filter_map(|e| e.ok()).map(|e| if e.path().is_dir() { count(&e.path()) } else { 1 }).sum()).unwrap_or(0)
    }
    count(root)
}

#[test]
fn safe_relative_rejects_everything_that_leaves_the_root() {
    for bad in ["../x", "a/../../x", "/etc/passwd", "C:/Windows/x", "C:\\Windows\\x", "..\\x", "a/b/../../../x", ""] {
        assert_eq!(safe_relative(bad), None, "{bad}");
    }
    assert_eq!(safe_relative("./a//b/./c.md").as_deref(), Some("a/b/c.md"));
    assert_eq!(safe_relative("a\\b\\c.md").as_deref(), Some("a/b/c.md"));
}

#[test]
fn blobs_are_stored_by_hash_without_name_or_extension() {
    let f = import(&[("skills/review/SKILL.md", SKILL), ("run.exe", "MZ fake"), ("copy/SKILL-copy.md", SKILL)]);
    let entry = f.inv.file("run.exe").unwrap();
    let path = f.store.path_of(entry.hash.as_deref().unwrap()).unwrap();
    assert!(path.is_file() && path.extension().is_none());
    assert_eq!(fs::read(&path).unwrap(), b"MZ fake");
    // Stesso contenuto, un solo file nell'archivio.
    assert_eq!(f.inv.file("skills/review/SKILL.md").unwrap().hash, f.inv.file("copy/SKILL-copy.md").unwrap().hash);
    assert_eq!(blob_files(f.store.root()), 2);
    // Nessun nome originale compare nell'archivio.
    assert!(BlobStore::new(f.store.root()).path_of("sha256:../../etc/passwd").is_none());
}

/// P2-04 — Un collegamento simbolico verso un file di sistema non viene seguito.
#[cfg(unix)]
#[test]
fn p2_04_symlinks_are_recorded_not_followed() {
    let src = tempfile::tempdir().unwrap();
    write(src.path(), &[("skills/s/SKILL.md", SKILL)]);
    std::os::unix::fs::symlink("/etc/passwd", src.path().join("skills/s/passwd-link")).unwrap();
    std::os::unix::fs::symlink("/etc", src.path().join("etc-link")).unwrap();
    let f = import_dir(src, meta());
    for link in ["skills/s/passwd-link", "etc-link"] {
        let e = &f.inv.entries[link];
        assert_eq!((e.kind, e.hash.as_ref()), (EntryKind::Symlink, None));
    }
    assert!(f.inv.entries.keys().all(|p| !p.starts_with("etc-link/")));
    assert_eq!(f.inv.file_count(), 1);
    assert_eq!(blob_files(f.store.root()), 1);
}

#[test]
fn service_folders_are_not_imported() {
    let f = import(&[("skills/s/SKILL.md", SKILL), (".git/config", "[core]"), ("node_modules/x/SKILL.md", SKILL), ("node_modules/x/index.js", "x")]);
    assert_eq!(f.inv.file_count(), 1);
    assert_eq!(f.inv.entries[".git/"].kind, EntryKind::Skipped);
    assert!(f.inv.entries["node_modules/"].skip_reason.is_some());
    assert_eq!(f.of_type("skill").len(), 1);
}

/// P2-02 — Archivio con percorsi che escono dalla cartella: rifiutato, nulla scritto.
#[test]
fn p2_02_zip_slip_is_refused_and_leaves_nothing() {
    let data = tempfile::tempdir().unwrap();
    let outside = data.path().join("evil.txt");
    for bad in ["../evil.txt", "a/../../evil.txt", "/abs/evil.txt", "C:\\evil.txt"] {
        let store = BlobStore::new(&data.path().join("blobs"));
        let zip = zip_of(&[("ok/SKILL.md", SKILL.as_bytes()), (bad, b"x")]);
        let err = scan_zip(zip, &store, &Limits::default(), &no_cancel(), &|_| {}).unwrap_err();
        assert_eq!(err.code, "archive_invalid", "{bad}");
        assert_eq!(blob_files(store.root()), 0, "nessun dato a metà dopo il rifiuto di {bad}");
    }
    assert!(!outside.exists());
    let not_zip = scan_zip(Cursor::new(b"this is not a zip".to_vec()), &BlobStore::new(&data.path().join("blobs")), &Limits::default(), &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(not_zip.code, "archive_invalid");
}

/// P2-03 — «Bomba» di compressione e archivio oltre i limiti: fermati, nessun dato a metà.
#[test]
fn p2_03_zip_bomb_and_limits_stop_the_import() {
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let zeros = vec![0u8; 30 * 1024 * 1024];
    let bomb = zip_of(&[("a.md", b"ok"), ("bomb.bin", &zeros)]);
    assert!(bomb.get_ref().len() < 200 * 1024, "l'archivio di prova è piccolo: {} byte", bomb.get_ref().len());
    let err = scan_zip(bomb, &store, &Limits::default(), &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, "limit_exceeded");
    assert_eq!(blob_files(store.root()), 0);

    let small = Limits { max_total_bytes: 10, ..Limits::default() };
    let err = scan_zip(zip_of(&[("a.md", b"12345678"), ("b.md", b"abcdefgh")]), &store, &small, &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, "limit_exceeded");
    let few = Limits { max_files: 2, ..Limits::default() };
    let err = scan_zip(zip_of(&[("a", b"1"), ("b", b"2"), ("c", b"3")]), &store, &few, &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, "limit_exceeded");
    assert_eq!(blob_files(store.root()), 0);

    // Gli stessi limiti valgono per le cartelle.
    let src = tempfile::tempdir().unwrap();
    write(src.path(), &[("a.md", "12345678"), ("b.md", "abcdefgh")]);
    assert_eq!(scan_dir(src.path(), &store, &small, &no_cancel(), &|_| {}).unwrap_err().code, "limit_exceeded");
    assert_eq!(blob_files(store.root()), 0);
}

#[test]
fn files_over_the_storage_limit_keep_only_the_fingerprint() {
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let limits = Limits { max_stored_file_bytes: 16, ..Limits::default() };
    let inv = scan_zip(zip_of(&[("small.md", b"tiny"), ("big.bin", &[7u8; 100])]), &store, &limits, &no_cancel(), &|_| {}).unwrap();
    let big = inv.file("big.bin").unwrap();
    assert!(!big.stored && big.size == 100 && big.hash.is_some());
    assert!(inv.file("small.md").unwrap().stored);
    assert_eq!(blob_files(store.root()), 1);
}

/// P2-05 — Nomi riservati di Windows, percorsi lunghi, caratteri non validi: importazione riuscita.
#[test]
fn p2_05_hostile_file_names_never_touch_the_disk() {
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let long = format!("{}/SKILL.md", "very-long-folder-name".repeat(20));
    let names = ["CON", "skills/aux.md", "skills/NUL/SKILL.md", "a<b>:c|d?.md", "trailing-dot./x ", "repo-main/COM1.txt", long.as_str()];
    let entries: Vec<(String, &[u8])> = names.iter().map(|n| (format!("repo-main/{n}"), SKILL.as_bytes())).collect();
    let refs: Vec<(&str, &[u8])> = entries.iter().map(|(n, c)| (n.as_str(), *c)).collect();
    let inv = scan_zip(zip_of(&refs), &store, &Limits::default(), &no_cancel(), &|_| {}).unwrap();
    assert_eq!(inv.file_count(), names.len() as u64);
    // La cartella unica in cima (come negli archivi di GitHub) viene tolta dai percorsi.
    assert!(inv.file("CON").is_some() && inv.file("skills/NUL/SKILL.md").is_some() && inv.file(&long).is_some());
    // Sul disco esiste un solo file, con il nome dell'impronta.
    assert_eq!(blob_files(store.root()), 1);
    let parsed = parse(&inv, &store, &meta());
    assert_schema(&parsed);
    assert_eq!(parsed.records.iter().filter(|r| r["component_type"] == "skill").count(), 2);
}

#[test]
fn cancelling_leaves_no_partial_data() {
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let src = tempfile::tempdir().unwrap();
    let files: Vec<(String, String)> = (0..50).map(|i| (format!("f{i:02}.md"), format!("content {i}"))).collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    write(src.path(), &refs);
    let cancel = AtomicBool::new(false);
    let err = scan_dir(src.path(), &store, &Limits::default(), &cancel, &|n| {
        if n == 10 {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    })
    .unwrap_err();
    assert_eq!(err.code, "cancelled");
    assert_eq!(blob_files(store.root()), 0);
    // Un file già presente da un'importazione precedente non viene rimosso da un annullamento successivo.
    let ok = scan_dir(src.path(), &store, &Limits::default(), &no_cancel(), &|_| {}).unwrap();
    assert_eq!((ok.file_count(), blob_files(store.root())), (50, 50));
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    let _ = scan_dir(src.path(), &store, &Limits::default(), &cancel, &|n| {
        if n == 10 {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    assert_eq!(blob_files(store.root()), 50);
}

#[test]
fn binary_files_are_inventoried_but_not_read_as_text() {
    let src = tempfile::tempdir().unwrap();
    write(src.path(), &[("skills/s/SKILL.md", SKILL)]);
    fs::write(src.path().join("skills/s/image.png"), [0x89u8, b'P', b'N', b'G', 0, 0, 1, 2, 3]).unwrap();
    let f = import_dir(src, meta());
    let e = f.inv.file("skills/s/image.png").unwrap();
    assert!(!e.is_text && e.stored);
    assert!(f.parsed.findings.is_empty());
}

#[test]
fn unreadable_sources_give_a_clear_error() {
    let data = tempfile::tempdir().unwrap();
    let store = BlobStore::new(&data.path().join("blobs"));
    let err = scan_dir(&data.path().join("does-not-exist"), &store, &Limits::default(), &no_cancel(), &|_| {}).unwrap_err();
    assert_eq!(err.code, "source_unreadable");
    let file = data.path().join("a-file");
    fs::write(&file, "x").unwrap();
    assert_eq!(scan_dir(&file, &store, &Limits::default(), &no_cancel(), &|_| {}).unwrap_err().code, "source_unreadable");
}
