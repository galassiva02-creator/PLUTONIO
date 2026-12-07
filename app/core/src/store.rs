//! Archivio locale: apertura, migrazioni, stato. Un database SQLite per installazione.
use crate::audit_log::{self, Actor, NewEvent, Outcome};
use crate::error::{AppError, ErrorCode, Result};
use crate::mask::Masker;
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const DB_FILE: &str = "plutonio.db";

pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Migrazioni dell'app, in ordine. Non si modifica mai una migrazione già rilasciata.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "init",
    sql: include_str!("../migrations/0001_init.sql"),
}];

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("sha256:{}", hex(Sha256::digest(bytes).as_slice()))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppStatus {
    pub core_version: String,
    pub schema_version: u32,
    pub data_dir: String,
    pub components: i64,
    pub projects: i64,
    pub audit_events: i64,
    pub last_backup_at: Option<String>,
    pub warnings: Vec<String>,
}

pub struct Store {
    conn: Connection,
    data_dir: PathBuf,
    masker: Masker,
}

impl Store {
    /// Apre (o crea) l'archivio nella cartella dei dati e applica le migrazioni mancanti.
    pub fn open(data_dir: &Path) -> Result<Store> {
        Store::open_with(data_dir, MIGRATIONS)
    }

    /// Come `open`, con un elenco di migrazioni esplicito (serve alle prove).
    pub fn open_with(data_dir: &Path, migrations: &[Migration]) -> Result<Store> {
        for sub in ["", "blobs", "backups", "logs"] {
            std::fs::create_dir_all(data_dir.join(sub)).map_err(AppError::io)?;
        }
        let db_path = data_dir.join(DB_FILE);
        let existed = db_path.exists();

        // Un database creato da un'app più nuova non si apre in scrittura.
        if existed {
            let ro = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let found = current_version(&ro)?;
            let known = migrations.iter().map(|m| m.version).max().unwrap_or(0);
            if found > known {
                return Err(AppError::new(
                    ErrorCode::SchemaTooNew,
                    "I dati sono stati creati da una versione più recente di Plutonio. Aggiorna l'app per aprirli.",
                )
                .with_details(json!({ "found": found, "supported": known })));
            }
        }

        let conn = Connection::open(&db_path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
               version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL
             ) STRICT;",
        )?;

        let mut store = Store { conn, data_dir: data_dir.to_path_buf(), masker: Masker::default() };
        store.migrate(migrations)?;
        Ok(store)
    }

    fn migrate(&mut self, migrations: &[Migration]) -> Result<()> {
        let from = current_version(&self.conn)?;
        // Una migrazione già applicata non deve essere cambiata dopo.
        for m in migrations.iter().filter(|m| m.version <= from) {
            let recorded: String = self.conn.query_row(
                "SELECT checksum FROM schema_migrations WHERE version = ?1",
                [m.version],
                |r| r.get(0),
            )?;
            if recorded != sha256_hex(m.sql.as_bytes()) {
                return Err(AppError::new(
                    ErrorCode::MigrationFailed,
                    "Lo schema dei dati non corrisponde a quello atteso da questa versione dell'app.",
                )
                .with_details(json!({ "version": m.version })));
            }
        }
        let pending: Vec<&Migration> = migrations.iter().filter(|m| m.version > from).collect();
        if pending.is_empty() {
            return Ok(());
        }
        // Prima di toccare dati esistenti: copia verificata.
        let backup = if from > 0 { Some(self.snapshot(&format!("pre-migration-v{from}"))?) } else { None };

        for m in pending {
            let tx = self.conn.transaction()?;
            let applied = tx.execute_batch(m.sql).and_then(|_| {
                tx.execute(
                    "INSERT INTO schema_migrations (version, name, checksum, applied_at)
                     VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
                    rusqlite::params![m.version, m.name, sha256_hex(m.sql.as_bytes())],
                )
            });
            if let Err(e) = applied {
                drop(tx); // annulla tutta la migrazione: il database resta com'era
                let err = AppError::new(
                    ErrorCode::MigrationFailed,
                    "L'aggiornamento dei dati non è riuscito. I dati sono rimasti com'erano.",
                )
                .with_details(json!({ "version": m.version, "name": m.name, "cause": e.to_string() }));
                // Se il registro esiste già, l'errore vi resta scritto.
                if from > 0 {
                    let _ = audit_log::append(&self.conn, &self.masker, NewEvent {
                        actor: Actor::Plutonio,
                        action: "store.migration",
                        subject_type: Some("schema"),
                        subject_id: Some(&m.version.to_string()),
                        outcome: Outcome::Failed,
                        details: err.details.clone(),
                    });
                }
                return Err(err);
            }
            audit_log::append(&tx, &self.masker, NewEvent {
                actor: Actor::Plutonio,
                action: if from == 0 && m.version == 1 { "store.created" } else { "store.migration" },
                subject_type: Some("schema"),
                subject_id: Some(&m.version.to_string()),
                outcome: Outcome::Ok,
                details: json!({ "name": m.name, "backup": backup.as_ref().map(|b| b.file_name.clone()) }),
            })?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Copia coerente e verificata del database nella cartella dei backup.
    pub(crate) fn snapshot(&self, label: &str) -> Result<Snapshot> {
        let stamp: String = self
            .conn
            .query_row("SELECT strftime('%Y%m%dT%H%M%fZ','now')", [], |r| r.get(0))?;
        let file_name = format!("{}-{}-{}.db", stamp.replace('.', ""), label, &ulid::Ulid::generate().to_string()[20..]);
        let path = self.data_dir.join("backups").join(&file_name);
        let fail = |cause: String| {
            AppError::new(ErrorCode::BackupFailed, "Non è stato possibile creare la copia di sicurezza.")
                .with_details(json!({ "cause": cause }))
        };
        self.conn
            .execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])
            .map_err(|e| fail(e.to_string()))?;
        // Verifica: la copia si apre, è integra e ha lo stesso contenuto dell'originale.
        let copy = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| fail(e.to_string()))?;
        let integrity: String = copy
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|e| fail(e.to_string()))?;
        let fingerprint = content_fingerprint(&copy)?;
        if integrity != "ok" || fingerprint != content_fingerprint(&self.conn)? {
            let _ = std::fs::remove_file(&path);
            return Err(AppError::new(
                ErrorCode::BackupUnverified,
                "La copia di sicurezza non ha superato la verifica ed è stata scartata.",
            ));
        }
        drop(copy);
        let bytes = std::fs::read(&path).map_err(AppError::io)?;
        Ok(Snapshot { file_name, path, file_sha256: sha256_hex(&bytes), content_fingerprint: fingerprint, size: bytes.len() as u64 })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn masker(&self) -> &Masker {
        &self.masker
    }

    pub fn masker_mut(&mut self) -> &mut Masker {
        &mut self.masker
    }

    pub fn schema_version(&self) -> Result<u32> {
        current_version(&self.conn)
    }

    /// Impronta del contenuto (tutte le tabelle, tutte le righe).
    pub fn content_fingerprint(&self) -> Result<String> {
        content_fingerprint(&self.conn)
    }

    pub fn status(&self) -> Result<AppStatus> {
        let count = |table: &str| -> Result<i64> {
            Ok(self.conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))?)
        };
        let last_backup_at: Option<String> = self.conn.query_row(
            "SELECT max(at) FROM audit_event WHERE action = 'backup.created' AND outcome = 'ok'",
            [],
            |r| r.get(0),
        )?;
        let mut warnings = Vec::new();
        if last_backup_at.is_none() {
            warnings.push("Nessun backup ancora eseguito.".to_string());
        }
        if !audit_log::verify(&self.conn)?.intact {
            warnings.push("Il registro delle attività risulta alterato.".to_string());
        }
        Ok(AppStatus {
            core_version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version: self.schema_version()?,
            data_dir: self.data_dir.to_string_lossy().into_owned(),
            components: self.conn.query_row("SELECT count(*) FROM component WHERE archived_at IS NULL", [], |r| r.get(0))?,
            projects: self.conn.query_row("SELECT count(*) FROM project WHERE archived_at IS NULL", [], |r| r.get(0))?,
            audit_events: count("audit_event")?,
            last_backup_at,
            warnings,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Snapshot {
    pub file_name: String,
    #[serde(skip)]
    pub path: PathBuf,
    pub file_sha256: String,
    pub content_fingerprint: String,
    pub size: u64,
}

fn current_version(conn: &Connection) -> Result<u32> {
    let has_table: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='schema_migrations'",
        [],
        |r| r.get(0),
    )?;
    if has_table == 0 {
        return Ok(0);
    }
    Ok(conn.query_row("SELECT coalesce(max(version),0) FROM schema_migrations", [], |r| r.get(0))?)
}

/// Hash deterministico di schema e righe di tutte le tabelle ordinarie.
pub fn content_fingerprint(conn: &Connection) -> Result<String> {
    use rusqlite::types::ValueRef;
    let mut hasher = Sha256::new();
    let mut tables = conn.prepare(
        "SELECT name, coalesce(sql,'') FROM sqlite_master
         WHERE type IN ('table','index','trigger') AND name NOT LIKE 'sqlite_%'
           AND name NOT LIKE 'component_fts_%'
         ORDER BY type, name",
    )?;
    let entries: Vec<(String, String)> = tables
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (name, sql) in &entries {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(sql.as_bytes());
        hasher.update([0]);
    }
    let mut names = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'
           AND name NOT LIKE 'component_fts_%' ORDER BY name",
    )?;
    let table_names: Vec<String> = names.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    for t in table_names {
        hasher.update(t.as_bytes());
        hasher.update([1]);
        // Le righe si ordinano per il loro hash: l'esito non dipende dall'ordine fisico.
        let mut stmt = conn.prepare(&format!("SELECT * FROM \"{t}\""))?;
        let cols = stmt.column_count();
        let mut rows = stmt.query([])?;
        let mut digests: Vec<[u8; 32]> = Vec::new();
        while let Some(r) = rows.next()? {
            let mut row = Sha256::new();
            for i in 0..cols {
                match r.get_ref(i)? {
                    ValueRef::Null => row.update([0xff]),
                    ValueRef::Integer(v) => row.update(v.to_le_bytes()),
                    ValueRef::Real(v) => row.update(v.to_le_bytes()),
                    ValueRef::Text(b) | ValueRef::Blob(b) => {
                        row.update((b.len() as u64).to_le_bytes());
                        row.update(b);
                    }
                }
            }
            let mut d = [0u8; 32];
            d.copy_from_slice(row.finalize().as_slice());
            digests.push(d);
        }
        digests.sort_unstable();
        for d in digests {
            hasher.update(d);
        }
    }
    Ok(format!("sha256:{}", hex(hasher.finalize().as_slice())))
}
