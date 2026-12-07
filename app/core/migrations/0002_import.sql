-- PLUTONIO — migrazione 0002: importazione (Fase 2, blueprint §11).
-- La 0001 non viene modificata. Orari in UTC ISO-8601; impronte con prefisso 'sha256:'.

-- Lavoro di importazione: anteprima, avanzamento, esito.
CREATE TABLE import_job (
  id            TEXT PRIMARY KEY,
  source_kind   TEXT NOT NULL CHECK (source_kind IN ('github','local_dir','archive')),
  source_ref    TEXT NOT NULL,              -- indirizzo o percorso indicato dall'utente
  status        TEXT NOT NULL CHECK (status IN ('previewed','running','completed','failed','cancelled')),
  phase         TEXT NOT NULL DEFAULT '',   -- fase corrente leggibile (download, inventory, parse, save)
  done_units    INTEGER NOT NULL DEFAULT 0,
  total_units   INTEGER NOT NULL DEFAULT 0,
  preview_json  TEXT,                       -- schema import-preview
  result_json   TEXT,                       -- schema import-result
  error_json    TEXT,                       -- schema ipc-error
  import_id     TEXT REFERENCES import(id),
  created_at    TEXT NOT NULL,
  finished_at   TEXT
) STRICT;
CREATE INDEX import_job_status ON import_job(status);

-- Contenuto dei file, una volta sola per impronta. Il contenuto sta su disco
-- in <dati>/blobs/<aa>/<impronta>, senza estensione (blueprint §10).
CREATE TABLE blob (
  hash        TEXT PRIMARY KEY CHECK (hash LIKE 'sha256:%'),
  size_bytes  INTEGER NOT NULL CHECK (size_bytes >= 0),
  is_text     INTEGER NOT NULL CHECK (is_text IN (0,1)),
  stored      INTEGER NOT NULL CHECK (stored IN (0,1)),  -- 0: solo impronta (file oltre il limite)
  created_at  TEXT NOT NULL
) STRICT;

-- Inventario: ogni voce vista in un'importazione, anche quelle saltate.
CREATE TABLE source_file (
  import_id   TEXT NOT NULL REFERENCES import(id),
  path        TEXT NOT NULL,                -- relativo alla radice, separatore '/'
  entry_kind  TEXT NOT NULL CHECK (entry_kind IN ('file','symlink','skipped')),
  blob_hash   TEXT REFERENCES blob(hash),
  size_bytes  INTEGER,
  skip_reason TEXT,
  PRIMARY KEY (import_id, path),
  CHECK (entry_kind <> 'file' OR blob_hash IS NOT NULL),
  CHECK (entry_kind <> 'skipped' OR skip_reason IS NOT NULL)
) STRICT, WITHOUT ROWID;

-- File che compongono una versione di componente.
CREATE TABLE component_file (
  version_id  TEXT NOT NULL REFERENCES component_version(id),
  path        TEXT NOT NULL,                -- relativo alla radice della sorgente
  blob_hash   TEXT NOT NULL REFERENCES blob(hash),
  role        TEXT NOT NULL CHECK (role IN ('definition','manifest','support','script','license')),
  PRIMARY KEY (version_id, path)
) STRICT, WITHOUT ROWID;

-- Segnalazioni: indizi da leggere, non verdetti.
CREATE TABLE finding (
  id          TEXT PRIMARY KEY,
  import_id   TEXT NOT NULL REFERENCES import(id),
  version_id  TEXT REFERENCES component_version(id),
  rule        TEXT NOT NULL CHECK (rule IN (
                'prompt_injection','data_exfiltration','plaintext_credential','unpinned_version',
                'install_script','path_escape','unreadable_format','license_conflict',
                'ignored_by_host','external_source_not_fetched')),
  severity    TEXT NOT NULL CHECK (severity IN ('info','low','medium','high')),
  path        TEXT,
  line        INTEGER,
  excerpt     TEXT NOT NULL DEFAULT '',     -- gia' mascherato
  message     TEXT NOT NULL,
  status      TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','seen','false_positive')),
  created_at  TEXT NOT NULL
) STRICT;
CREATE INDEX finding_version ON finding(version_id);
CREATE INDEX finding_import ON finding(import_id);

-- Di una segnalazione cambia solo lo stato.
CREATE TRIGGER finding_immutable BEFORE UPDATE OF
  id, import_id, version_id, rule, severity, path, line, excerpt, message, created_at
ON finding
BEGIN SELECT RAISE(ABORT, 'finding is immutable'); END;

-- Metriche del repository: fotografie con data e fonte, mai criterio di approvazione.
CREATE TABLE repository_metric (
  repository_id TEXT NOT NULL REFERENCES source_repository(id),
  observed_at   TEXT NOT NULL,
  source        TEXT NOT NULL,              -- es. 'github_rest_api'
  stars         INTEGER,
  forks         INTEGER,
  pushed_at     TEXT,
  archived      INTEGER CHECK (archived IN (0,1)),
  PRIMARY KEY (repository_id, observed_at)
) STRICT, WITHOUT ROWID;

-- Evidenze di licenza a ogni livello; la scelta finale sta in component_version.
CREATE TABLE license_evidence (
  import_id   TEXT NOT NULL REFERENCES import(id),
  scope       TEXT NOT NULL CHECK (scope IN ('repository','component','file')),
  scope_path  TEXT NOT NULL,                -- '' per il repository
  value       TEXT NOT NULL,                -- identificatore SPDX oppure 'unknown'
  evidence    TEXT NOT NULL,                -- file o campo da cui e' stata letta
  origin      TEXT NOT NULL CHECK (origin IN ('extracted','declared','inferred','user')),
  confidence  REAL CHECK (confidence IS NULL OR (confidence >= 0 AND confidence <= 1)),
  method      TEXT,
  CHECK (origin <> 'inferred' OR (confidence IS NOT NULL AND method IS NOT NULL))
) STRICT;
CREATE INDEX license_evidence_import ON license_evidence(import_id);

-- Voci di marketplace, comprese le sorgenti esterne registrate e non scaricate.
CREATE TABLE marketplace_entry (
  import_id        TEXT NOT NULL REFERENCES import(id),
  marketplace_name TEXT NOT NULL,
  plugin_name      TEXT NOT NULL,
  source_type      TEXT NOT NULL CHECK (source_type IN (
                     'relative','github','url','git-subdir','npm','archive','command','unknown')),
  source_json      TEXT NOT NULL,
  fetched          INTEGER NOT NULL CHECK (fetched IN (0,1)),
  CHECK (source_type = 'relative' OR fetched = 0),   -- le sorgenti esterne non si scaricano
  PRIMARY KEY (import_id, marketplace_name, plugin_name)
) STRICT, WITHOUT ROWID;

-- Dati della sorgente che la 0001 non prevedeva.
ALTER TABLE source_repository ADD COLUMN display_name TEXT;
ALTER TABLE source_repository ADD COLUMN url_origin TEXT CHECK (url_origin IS NULL OR url_origin IN ('extracted','declared','user'));
ALTER TABLE import ADD COLUMN content_hash TEXT;      -- impronta dell'intero inventario
ALTER TABLE import ADD COLUMN resolved_ref TEXT;      -- ramo o tag richiesto

-- I ruoli corretti a mano dall'utente non vengono sovrascritti da una reimportazione.
ALTER TABLE component ADD COLUMN roles_origin TEXT NOT NULL DEFAULT 'imported' CHECK (roles_origin IN ('imported','user'));
