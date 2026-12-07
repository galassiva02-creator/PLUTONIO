//! Log tecnici locali, a rotazione. Ogni riga passa dal mascheramento dei segreti.
use crate::mask::Masker;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const LOG_FILE: &str = "plutonio.log";
pub const MAX_BYTES: u64 = 1024 * 1024;
pub const KEEP_FILES: usize = 5;

pub struct Logger {
    dir: PathBuf,
    max_bytes: u64,
}

impl Logger {
    pub fn new(logs_dir: &Path) -> Logger {
        Logger { dir: logs_dir.to_path_buf(), max_bytes: MAX_BYTES }
    }

    pub fn with_max_bytes(mut self, max: u64) -> Logger {
        self.max_bytes = max;
        self
    }

    fn rotate(&self) {
        let current = self.dir.join(LOG_FILE);
        let too_big = std::fs::metadata(&current).map(|m| m.len() >= self.max_bytes).unwrap_or(false);
        if !too_big {
            return;
        }
        let numbered = |n: usize| self.dir.join(format!("{LOG_FILE}.{n}"));
        let _ = std::fs::remove_file(numbered(KEEP_FILES - 1));
        for n in (1..KEEP_FILES - 1).rev() {
            let _ = std::fs::rename(numbered(n), numbered(n + 1));
        }
        let _ = std::fs::rename(&current, numbered(1));
    }

    /// Scrive una riga. Un errore di scrittura del log non ferma mai l'app.
    pub fn write(&self, masker: &Masker, level: &str, message: &str) {
        self.rotate();
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let clean = masker.mask_text(message).replace(['\n', '\r'], " ");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join(LOG_FILE)) {
            let _ = writeln!(f, "{at} {level} {clean}");
        }
    }
}
