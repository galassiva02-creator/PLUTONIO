//! Lettura del commit di una cartella che è un clone Git, senza avviare `git`.
//!
//! Si leggono solo `.git/HEAD`, il file del riferimento e `.git/packed-refs`.
//! Se qualcosa non torna, il commit resta sconosciuto: non si deduce nulla.
use std::fs;
use std::path::Path;

const MAX_REF_FILE: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitInfo {
    pub commit_sha: Option<String>,
    pub branch: Option<String>,
    /// Indirizzo `origin` letto da `.git/config`, se presente e HTTPS.
    pub origin_url: Option<String>,
}

fn is_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn read_small(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_REF_FILE {
        return None;
    }
    fs::read_to_string(path).ok()
}

pub fn read(root: &Path) -> GitInfo {
    let git = root.join(".git");
    let mut info = GitInfo::default();
    let Ok(meta) = fs::symlink_metadata(&git) else { return info };
    if !meta.is_dir() {
        return info; // worktree o sottomodulo (`.git` è un file): non si segue
    }
    let Some(head) = read_small(&git.join("HEAD")) else { return info };
    let head = head.trim();
    if is_sha(head) {
        info.commit_sha = Some(head.to_string());
    } else if let Some(reference) = head.strip_prefix("ref: ") {
        let reference = reference.trim();
        let safe = reference.starts_with("refs/")
            && !reference.contains("..")
            && !reference.contains('\\')
            && !reference.contains(':');
        if safe {
            info.branch = reference.strip_prefix("refs/heads/").map(str::to_string);
            let loose = read_small(&git.join(reference)).map(|s| s.trim().to_string()).filter(|s| is_sha(s));
            info.commit_sha = loose.or_else(|| {
                read_small(&git.join("packed-refs")).and_then(|packed| {
                    packed.lines().find_map(|line| {
                        let (sha, name) = line.split_once(' ')?;
                        (name.trim() == reference && is_sha(sha)).then(|| sha.to_string())
                    })
                })
            });
        }
    }
    info.origin_url = read_small(&git.join("config")).and_then(|cfg| origin_url(&cfg));
    info
}

fn origin_url(config: &str) -> Option<String> {
    let mut in_origin = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_origin = line == "[remote \"origin\"]";
        } else if in_origin {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "url" {
                    let url = value.trim();
                    // Solo indirizzi HTTPS senza credenziali incorporate.
                    let ok = url.starts_with("https://") && !url["https://".len()..].split('/').next().unwrap_or("").contains('@');
                    return ok.then(|| url.trim_end_matches(".git").to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(head: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".git/refs/heads")).unwrap();
        fs::write(dir.path().join(".git/HEAD"), head).unwrap();
        dir
    }

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn reads_loose_packed_and_detached() {
        let d = repo("ref: refs/heads/main\n");
        fs::write(d.path().join(".git/refs/heads/main"), format!("{SHA}\n")).unwrap();
        assert_eq!(read(d.path()), GitInfo { commit_sha: Some(SHA.into()), branch: Some("main".into()), origin_url: None });

        let d = repo("ref: refs/heads/dev\n");
        fs::write(d.path().join(".git/packed-refs"), format!("# pack-refs\n{SHA} refs/heads/dev\n")).unwrap();
        assert_eq!(read(d.path()).commit_sha.as_deref(), Some(SHA));

        let d = repo(&format!("{SHA}\n"));
        assert_eq!(read(d.path()).commit_sha.as_deref(), Some(SHA));
    }

    #[test]
    fn unknown_stays_unknown() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(read(d.path()), GitInfo::default());
        let d = repo("ref: refs/heads/../../../etc/passwd\n");
        assert_eq!(read(d.path()).commit_sha, None);
        let d = repo("ref: refs/heads/main\n");
        assert_eq!(read(d.path()).commit_sha, None);
    }

    #[test]
    fn origin_with_credentials_is_not_recorded() {
        let d = repo(&format!("{SHA}\n"));
        fs::write(d.path().join(".git/config"), "[remote \"origin\"]\n\turl = https://user:tok@github.com/a/b.git\n").unwrap();
        assert_eq!(read(d.path()).origin_url, None);
        fs::write(d.path().join(".git/config"), "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://github.com/a/b.git\n").unwrap();
        assert_eq!(read(d.path()).origin_url.as_deref(), Some("https://github.com/a/b"));
    }
}
