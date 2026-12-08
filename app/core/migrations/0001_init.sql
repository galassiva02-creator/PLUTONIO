-- PLUTONIO, migrazione 0001: schema della Fase 1.
-- Fonte: architecture/canonical-data-model.md. Orari in UTC ISO 8601, id ULID, hash "sha256:<hex>".

-- ---------- Sistema ----------
CREATE TABLE settings (
  key        TEXT PRIMARY KEY,
  value      TEXT NOT NULL,           -- JSON
  updated_at TEXT NOT NULL
) STRICT;

-- ---------- Registro attivita' (solo in aggiunta, catena di hash) ----------
CREATE TABLE audit_event (
  seq             INTEGER PRIMARY KEY AUTOINCREMENT,
  id              TEXT NOT NULL UNIQUE,
  at              TEXT NOT NULL,
  actor           TEXT NOT NULL CHECK (actor IN ('user','plutonio','adapter')),
  action          TEXT NOT NULL CHECK (length(action) > 0),
  subject_type    TEXT,
  subject_id      TEXT,
  outcome         TEXT NOT NULL CHECK (outcome IN ('ok','denied','failed')),
  details         TEXT NOT NULL DEFAULT '{}',   -- JSON gia' mascherato
  prev_event_hash TEXT NOT NULL,
  event_hash      TEXT NOT NULL UNIQUE
) STRICT;

CREATE TRIGGER audit_event_no_update BEFORE UPDATE ON audit_event
BEGIN SELECT RAISE(ABORT, 'audit_event is append-only'); END;

CREATE TRIGGER audit_event_no_delete BEFORE DELETE ON audit_event
BEGIN SELECT RAISE(ABORT, 'audit_event is append-only'); END;

CREATE TRIGGER audit_event_chain BEFORE INSERT ON audit_event
BEGIN
  SELECT RAISE(ABORT, 'audit chain broken')
  WHERE NEW.prev_event_hash IS NOT COALESCE(
    (SELECT event_hash FROM audit_event ORDER BY seq DESC LIMIT 1),
    'sha256:0000000000000000000000000000000000000000000000000000000000000000');
END;

-- ---------- Progetti, policy, approvazioni ----------
CREATE TABLE project (
  id               TEXT PRIMARY KEY,
  name             TEXT NOT NULL CHECK (length(trim(name)) > 0),
  root_path        TEXT,
  autonomy_profile TEXT CHECK (autonomy_profile IN ('assisted','balanced','controlled_autonomy')), -- NULL = eredita
  created_at       TEXT NOT NULL,
  archived_at      TEXT
) STRICT;

CREATE TABLE policy (
  id         TEXT PRIMARY KEY,
  scope      TEXT NOT NULL CHECK (scope IN ('global','project','runtime')),
  project_id TEXT REFERENCES project(id),
  rule       TEXT NOT NULL,
  effect     TEXT NOT NULL CHECK (effect IN ('allow','ask','deny')),
  priority   INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  CHECK ((scope = 'project') = (project_id IS NOT NULL))
) STRICT;

CREATE TABLE approval (
  id           TEXT PRIMARY KEY,
  subject_type TEXT NOT NULL,
  subject_id   TEXT NOT NULL,
  plan_hash    TEXT NOT NULL CHECK (plan_hash LIKE 'sha256:%'),
  decision     TEXT NOT NULL CHECK (decision IN ('approved','restricted','rejected')),
  conditions   TEXT,
  decided_by   TEXT NOT NULL CHECK (decided_by = 'user'),   -- solo l'utente approva
  decided_at   TEXT NOT NULL,
  expires_at   TEXT,
  consumed_at  TEXT
) STRICT;
CREATE INDEX approval_subject ON approval(subject_type, subject_id);

-- ---------- Catalogo ----------
CREATE TABLE source_repository (
  id               TEXT PRIMARY KEY,
  kind             TEXT NOT NULL CHECK (kind IN ('github','git','local_dir','archive','generated')),
  url              TEXT,
  declared_license TEXT NOT NULL DEFAULT 'unknown',
  first_seen_at    TEXT NOT NULL,
  last_checked_at  TEXT,
  UNIQUE (kind, url)
) STRICT;

CREATE TABLE import (
  id               TEXT PRIMARY KEY,
  repository_id    TEXT NOT NULL REFERENCES source_repository(id),
  commit_sha       TEXT,
  imported_at      TEXT NOT NULL,
  importer_version TEXT NOT NULL,
  scripts_executed INTEGER NOT NULL DEFAULT 0 CHECK (scripts_executed = 0),  -- invariante I-1
  file_count       INTEGER,
  total_bytes      INTEGER
) STRICT;

CREATE TABLE component (
  id                   TEXT PRIMARY KEY,
  slug                 TEXT NOT NULL,
  name                 TEXT NOT NULL,
  component_type       TEXT NOT NULL CHECK (component_type IN ('skill','rule_context','agent','plugin','mcp_server','hook','command','workflow','cli_tool','framework_sdk','connector_service','runtime_host','model','documentation','output_style','lsp_server','monitor','executable','unknown')),
  functional_roles     TEXT NOT NULL DEFAULT '[]',  -- JSON
  domain_tags          TEXT NOT NULL DEFAULT '[]',  -- JSON
  portability          TEXT NOT NULL CHECK (portability IN ('host_specific','cross_agent','multi_host_declared','unknown')),
  origin_kind          TEXT NOT NULL CHECK (origin_kind IN ('imported','derived','generated')),
  source_repository_id TEXT REFERENCES source_repository(id),
  path_in_source       TEXT,
  parent_component_id  TEXT,
  created_at           TEXT NOT NULL,
  archived_at          TEXT
) STRICT;
CREATE INDEX component_type_idx ON component(component_type);

CREATE TABLE component_version (
  id               TEXT PRIMARY KEY,
  component_id     TEXT NOT NULL REFERENCES component(id),
  import_id        TEXT REFERENCES import(id),
  content_hash     TEXT NOT NULL CHECK (content_hash LIKE 'sha256:%'),
  description      TEXT NOT NULL DEFAULT '',
  license_value    TEXT NOT NULL DEFAULT 'unknown',
  license_evidence TEXT,
  license_scope    TEXT NOT NULL DEFAULT 'unknown',
  supported_hosts  TEXT NOT NULL DEFAULT '"unknown"',  -- JSON
  has_executable_surface INTEGER NOT NULL DEFAULT 0 CHECK (has_executable_surface IN (0,1)),
  state            TEXT NOT NULL DEFAULT 'imported' CHECK (state IN ('discovered','imported','parsed','analyzing','reviewed','approved','restricted','rejected')),
  trust_level      TEXT NOT NULL DEFAULT 'untrusted' CHECK (trust_level IN ('untrusted','reviewed','trusted_source','generated_by_plutonio')),
  record_json      TEXT NOT NULL,                      -- record canonico completo (schema component)
  created_at       TEXT NOT NULL,
  UNIQUE (component_id, content_hash),
  CHECK (license_value = 'unknown' OR license_evidence IS NOT NULL)
) STRICT;
CREATE INDEX component_version_state ON component_version(state);

-- Una versione e' immutabile: cambiano solo stato e livello di fiducia.
CREATE TRIGGER component_version_immutable BEFORE UPDATE OF
  component_id, import_id, content_hash, description, license_value, license_evidence,
  license_scope, supported_hosts, has_executable_surface, record_json, created_at
ON component_version
BEGIN SELECT RAISE(ABORT, 'component_version is immutable'); END;

-- Una versione nuova parte al massimo da 'imported'/'parsed' (vincolo 5).
CREATE TRIGGER component_version_initial_state BEFORE INSERT ON component_version
WHEN NEW.state NOT IN ('discovered','imported','parsed')
BEGIN SELECT RAISE(ABORT, 'invalid initial state'); END;

-- Transizioni ammesse (canonical-data-model §5).
CREATE TABLE component_state_transition (
  from_state TEXT NOT NULL,
  to_state   TEXT NOT NULL,
  PRIMARY KEY (from_state, to_state)
) STRICT, WITHOUT ROWID;
INSERT INTO component_state_transition VALUES
  ('discovered','imported'), ('imported','parsed'), ('parsed','analyzing'), ('analyzing','reviewed'),
  ('reviewed','approved'), ('reviewed','restricted'), ('reviewed','rejected'),
  ('approved','reviewed'), ('restricted','reviewed'), ('rejected','reviewed');

CREATE TRIGGER component_version_transition BEFORE UPDATE OF state ON component_version
WHEN NEW.state IS NOT OLD.state
BEGIN
  SELECT RAISE(ABORT, 'invalid_transition')
  WHERE NOT EXISTS (SELECT 1 FROM component_state_transition
                    WHERE from_state = OLD.state AND to_state = NEW.state);
  SELECT RAISE(ABORT, 'approval_required')
  WHERE NEW.state IN ('approved','restricted','rejected')
    AND NOT EXISTS (SELECT 1 FROM approval a
                    WHERE a.subject_type = 'component_version' AND a.subject_id = NEW.id
                      AND a.decision = NEW.state AND a.decided_by = 'user'
                      AND a.plan_hash = NEW.content_hash);
END;

CREATE TABLE permission_requirement (
  version_id TEXT NOT NULL REFERENCES component_version(id),
  scope      TEXT NOT NULL,
  action     TEXT NOT NULL CHECK (action IN ('read','write','execute','network','secrets','account','admin')),
  required   INTEGER NOT NULL CHECK (required IN (0,1)),
  reason     TEXT NOT NULL,
  evidence   TEXT,
  origin     TEXT CHECK (origin IN ('extracted','declared','inferred','user'))
) STRICT;
CREATE INDEX permission_requirement_version ON permission_requirement(version_id);

CREATE TABLE executable_surface (
  version_id           TEXT NOT NULL REFERENCES component_version(id),
  kind                 TEXT NOT NULL CHECK (kind IN ('hook','script','mcp_command','monitor','bin','install_script','package_lifecycle')),
  event                TEXT,
  command              TEXT,
  file_path            TEXT,
  pinned               TEXT NOT NULL,
  fetches_from_network TEXT NOT NULL
) STRICT;
CREATE INDEX executable_surface_version ON executable_surface(version_id);

-- Host supportati, uno per riga ('unknown' se non noto): serve ai filtri.
CREATE TABLE component_version_host (
  version_id TEXT NOT NULL REFERENCES component_version(id),
  host       TEXT NOT NULL,
  PRIMARY KEY (version_id, host)
) STRICT, WITHOUT ROWID;

CREATE VIRTUAL TABLE component_fts USING fts5(
  version_id UNINDEXED, name, slug, description, tags,
  tokenize = 'unicode61 remove_diacritics 2'
);

-- ---------- Second Brain (solo schema in Fase 1; confine di progetto obbligatorio) ----------
CREATE TABLE knowledge_item (
  id               TEXT PRIMARY KEY,
  project_id       TEXT NOT NULL REFERENCES project(id),
  kind             TEXT NOT NULL,
  title            TEXT NOT NULL,
  epistemic_status TEXT NOT NULL CHECK (epistemic_status IN ('verified_fact','source_claim','inference','hypothesis','preference','approved_decision')),
  access_level     TEXT NOT NULL DEFAULT 'project',
  source_ref       TEXT,
  state            TEXT NOT NULL DEFAULT 'proposed' CHECK (state IN ('proposed','under_review','approved','published','archived')),
  created_at       TEXT NOT NULL
) STRICT;

CREATE TABLE knowledge_version (
  id          TEXT PRIMARY KEY,
  item_id     TEXT NOT NULL REFERENCES knowledge_item(id),
  version     INTEGER NOT NULL,
  content_ref TEXT NOT NULL,
  sha256      TEXT NOT NULL CHECK (sha256 LIKE 'sha256:%'),
  author      TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  supersedes  TEXT,
  UNIQUE (item_id, version)
) STRICT;

CREATE TABLE chunk (
  id         TEXT PRIMARY KEY,
  version_id TEXT NOT NULL REFERENCES knowledge_version(id),
  project_id TEXT NOT NULL REFERENCES project(id),
  ordinal    INTEGER NOT NULL,
  section    TEXT,
  line_start INTEGER,
  line_end   INTEGER,
  text       TEXT NOT NULL
) STRICT;
CREATE INDEX chunk_project ON chunk(project_id);

CREATE TABLE edge (
  id                 TEXT PRIMARY KEY,
  type               TEXT NOT NULL CHECK (type IN ('contains','depends_on','requires_capability','provides_capability','conflicts_with','duplicates','supersedes','compatible_with','installed_in','generated_from','derived_from','verified_by','approved_by','used_by_project','resolves','learned_from')),
  from_ref           TEXT NOT NULL,
  to_ref             TEXT NOT NULL,
  project_id         TEXT REFERENCES project(id),
  origin             TEXT NOT NULL CHECK (origin IN ('extracted','declared','inferred','user')),
  confidence         REAL CHECK (confidence BETWEEN 0 AND 1),
  method             TEXT,
  verification_state TEXT NOT NULL DEFAULT 'unverified' CHECK (verification_state IN ('unverified','verified','rejected')),
  created_at         TEXT NOT NULL,
  CHECK (origin <> 'inferred' OR (confidence IS NOT NULL AND method IS NOT NULL))
) STRICT;
CREATE INDEX edge_from ON edge(from_ref, type);
CREATE INDEX edge_to ON edge(to_ref, type);
