-- PLUTONIO — migrazione 0005: installazione sicura in Claude Code (Fase 5, blueprint §8).
-- Le migrazioni 0001–0004 non vengono modificate. Orari in UTC ISO-8601.
-- Schemi: install-plan, installation, owned-file, install-preview.

-- Pacchetto preparato da Plutonio a partire da un componente importato e approvato (blueprint §3 b, c):
-- una skill, un agent o un comando impacchettati in un plugin di Plutonio, oppure un plugin copiato com'era.
CREATE TABLE wrapped_package (
  id             TEXT PRIMARY KEY,
  version_id     TEXT NOT NULL REFERENCES component_version(id),
  kind           TEXT NOT NULL CHECK (kind IN ('wrapped_component','plugin_copy')),
  plugin_name    TEXT NOT NULL,
  plugin_version TEXT NOT NULL,
  staging_path   TEXT NOT NULL,             -- relativo alla cartella dati di Plutonio
  files_json     TEXT NOT NULL,             -- [{path, sha256}]
  content_hash   TEXT NOT NULL CHECK (content_hash LIKE 'sha256:%'),
  created_at     TEXT NOT NULL
) STRICT;
CREATE INDEX wrapped_package_version ON wrapped_package(version_id);

-- Piano di un'operazione sul Claude Code vero. Calcolato senza modificare nulla; immutabile.
CREATE TABLE install_plan (
  id              TEXT PRIMARY KEY,
  action          TEXT NOT NULL CHECK (action IN ('install','update','enable','disable','remove','rollback_version')),
  target_kind     TEXT NOT NULL CHECK (target_kind IN ('generated_package','component_version')),
  version_id      TEXT NOT NULL REFERENCES component_version(id),
  package_id      TEXT REFERENCES generated_package(id),
  wrapped_id      TEXT REFERENCES wrapped_package(id),
  plugin_name     TEXT NOT NULL,
  plugin_version  TEXT NOT NULL,
  scope           TEXT NOT NULL CHECK (scope IN ('user','local')),       -- project e managed fuori dalla Fase 5
  project_id      TEXT REFERENCES project(id),
  plan_json       TEXT NOT NULL,                                          -- schema install-plan
  preview_json    TEXT NOT NULL,                                          -- schema install-preview
  plan_hash       TEXT NOT NULL CHECK (plan_hash LIKE 'sha256:%'),   -- non unica: lo stesso piano si può ripetere (nuovo tentativo, disattiva/riattiva)
  needs_confirmation INTEGER NOT NULL CHECK (needs_confirmation IN (0,1)),
  created_at      TEXT NOT NULL,
  expires_at      TEXT NOT NULL,
  CHECK ((scope = 'local') = (project_id IS NOT NULL)),
  CHECK ((target_kind = 'generated_package') = (package_id IS NOT NULL)),
  CHECK ((target_kind = 'component_version') = (wrapped_id IS NOT NULL))
) STRICT;

CREATE INDEX install_plan_hash ON install_plan(plan_hash);

CREATE TRIGGER install_plan_immutable BEFORE UPDATE ON install_plan
BEGIN SELECT RAISE(ABORT, 'install_plan is immutable'); END;

-- Solo componenti approvati («approva» o «approva con limiti») e senza superfici eseguibili (T-23).
CREATE TRIGGER install_plan_only_approved BEFORE INSERT ON install_plan
BEGIN
  SELECT RAISE(ABORT, 'component_not_approved')
  WHERE NEW.action IN ('install','update','enable','rollback_version')
    AND NOT EXISTS (SELECT 1 FROM component_version v
                    WHERE v.id = NEW.version_id AND v.state IN ('approved','restricted'));
  SELECT RAISE(ABORT, 'unsupported_component_type')
  WHERE NEW.action IN ('install','update','enable','rollback_version')
    AND EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id AND v.has_executable_surface = 1);
END;

-- Copia di sicurezza di un file di impostazioni di Claude Code, prima di una modifica.
-- Il contenuto sta in un file nei dati di Plutonio (blob_path), mai nel registro.
CREATE TABLE settings_backup (
  id            TEXT PRIMARY KEY,
  plan_id       TEXT NOT NULL REFERENCES install_plan(id),
  file_kind     TEXT NOT NULL CHECK (file_kind IN ('user_settings','project_local_settings','installed_plugins','known_marketplaces')),
  existed       INTEGER NOT NULL CHECK (existed IN (0,1)),          -- 0: il file non c'era
  sha256        TEXT CHECK (sha256 LIKE 'sha256:%'),
  blob_path     TEXT,                                               -- relativo alla cartella dati di Plutonio
  verified      INTEGER NOT NULL DEFAULT 0 CHECK (verified IN (0,1)),  -- riletto e confrontato
  created_at    TEXT NOT NULL,
  CHECK ((existed = 1) = (sha256 IS NOT NULL AND blob_path IS NOT NULL))
) STRICT;
CREATE INDEX settings_backup_plan ON settings_backup(plan_id);

-- Esecuzione di un piano (schema installation, canonical-data-model §5).
CREATE TABLE installation (
  id              TEXT PRIMARY KEY,
  plan_id         TEXT NOT NULL UNIQUE REFERENCES install_plan(id),
  action          TEXT NOT NULL,
  state           TEXT NOT NULL DEFAULT 'planned' CHECK (state IN (
                    'planned','awaiting_approval','staging','validating','applying','health_check',
                    'installed','disabled','removing','removed',
                    'failed','rollback_pending','rolled_back','recovery_required')),
  approval_id     TEXT REFERENCES approval(id),
  backup_verified INTEGER NOT NULL DEFAULT 0 CHECK (backup_verified IN (0,1)),
  health_json     TEXT,
  health_status   TEXT CHECK (health_status IN ('ok','failed','not_verified')),
  remaining_json  TEXT,                                             -- che cosa resta da sistemare
  error_json      TEXT,
  previous_installation_id TEXT REFERENCES installation(id),        -- versione precedente, per tornare indietro
  started_at      TEXT NOT NULL,
  finished_at     TEXT,
  CHECK (state NOT IN ('failed','rolled_back','recovery_required') OR error_json IS NOT NULL),
  CHECK (state <> 'recovery_required' OR remaining_json IS NOT NULL)
) STRICT;
CREATE INDEX installation_state ON installation(state);

CREATE TABLE installation_state_transition (
  from_state TEXT NOT NULL,
  to_state   TEXT NOT NULL,
  PRIMARY KEY (from_state, to_state)
) STRICT, WITHOUT ROWID;
INSERT INTO installation_state_transition VALUES
  ('planned','awaiting_approval'), ('planned','staging'),
  ('awaiting_approval','staging'),
  ('staging','validating'), ('validating','applying'), ('applying','health_check'),
  ('health_check','installed'), ('health_check','disabled'), ('health_check','removed'),
  ('installed','disabled'), ('disabled','installed'), ('installed','removing'), ('disabled','removing'),
  ('removing','removed'),
  ('staging','failed'), ('validating','failed'), ('applying','failed'), ('health_check','failed'), ('removing','failed'),
  ('failed','rollback_pending'), ('rollback_pending','rolled_back'), ('rollback_pending','recovery_required'),
  ('planned','failed'), ('awaiting_approval','failed');

CREATE TRIGGER installation_transition BEFORE UPDATE OF state ON installation
WHEN NEW.state IS NOT OLD.state
BEGIN
  SELECT RAISE(ABORT, 'invalid_transition')
  WHERE NOT EXISTS (SELECT 1 FROM installation_state_transition
                    WHERE from_state = OLD.state AND to_state = NEW.state);
  -- Vincoli 2 e 3 del modello: si applica solo con approvazione legata all'impronta del piano
  -- e con copia di sicurezza verificata.
  SELECT RAISE(ABORT, 'approval_required')
  WHERE NEW.state = 'applying'
    AND NOT EXISTS (SELECT 1 FROM approval a JOIN install_plan p ON p.id = NEW.plan_id
                    WHERE a.id = NEW.approval_id AND a.subject_type = 'install_plan'
                      AND a.subject_id = p.id AND a.plan_hash = p.plan_hash
                      AND a.decision = 'approved' AND a.decided_by = 'user');
  SELECT RAISE(ABORT, 'backup_required')
  WHERE NEW.state = 'applying' AND NEW.backup_verified = 0;
  -- I-3: installato solo con controllo di salute riuscito e file posseduti registrati.
  SELECT RAISE(ABORT, 'health_check_required')
  WHERE NEW.state = 'installed' AND COALESCE(NEW.health_status, '') <> 'ok';
  SELECT RAISE(ABORT, 'owned_files_required')
  WHERE NEW.state = 'installed' AND OLD.state = 'health_check'
    AND (SELECT action FROM install_plan WHERE id = NEW.plan_id) IN ('install','update','rollback_version')
    AND NOT EXISTS (SELECT 1 FROM owned_file f WHERE f.installation_id = NEW.id);
END;

-- Un passo dell'applicazione o del ritorno indietro.
CREATE TABLE installation_step (
  installation_id TEXT NOT NULL REFERENCES installation(id),
  seq             INTEGER NOT NULL CHECK (seq >= 1),
  kind            TEXT NOT NULL CHECK (kind IN ('write_marketplace_files','update_marketplace_index','marketplace_add',
                    'plugin_install','plugin_update','plugin_enable','plugin_disable','plugin_uninstall',
                    'remove_marketplace_files','marketplace_remove')),
  status          TEXT NOT NULL CHECK (status IN ('pending','ok','failed','compensated','compensation_failed','skipped')),
  exit_code       INTEGER,
  result_json     TEXT,                                             -- riga --json di Claude Code, già mascherata
  started_at      TEXT,
  finished_at     TEXT,
  PRIMARY KEY (installation_id, seq)
) STRICT;

-- Manifest dei file posseduti (master §22.1): solo file del marketplace di Plutonio.
CREATE TABLE owned_file (
  installation_id TEXT NOT NULL REFERENCES installation(id),
  path            TEXT NOT NULL CHECK (path NOT LIKE '/%' AND path NOT LIKE '%..%' AND path NOT LIKE '%\%' AND path NOT LIKE '_:%'),
  operation       TEXT NOT NULL CHECK (operation IN ('created','removed')),
  sha256_after    TEXT NOT NULL CHECK (sha256_after LIKE 'sha256:%'),
  size            INTEGER NOT NULL CHECK (size >= 0),
  recorded_at     TEXT NOT NULL,
  PRIMARY KEY (installation_id, path, operation)
) STRICT;

-- Plugin presenti nel marketplace locale di Plutonio e se il marketplace l'ha aggiunto Plutonio.
CREATE TABLE marketplace_state (
  key        TEXT PRIMARY KEY CHECK (key IN ('added_by_plutonio','added_at','path')),
  value      TEXT NOT NULL,
  updated_at TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- Un'approvazione d'installazione si usa una volta sola.
CREATE TRIGGER install_approval_single_use BEFORE UPDATE OF approval_id ON installation
WHEN NEW.approval_id IS NOT NULL AND NEW.approval_id IS NOT OLD.approval_id
BEGIN
  SELECT RAISE(ABORT, 'approval_already_used')
  WHERE EXISTS (SELECT 1 FROM installation i WHERE i.approval_id = NEW.approval_id AND i.id <> NEW.id);
END;
