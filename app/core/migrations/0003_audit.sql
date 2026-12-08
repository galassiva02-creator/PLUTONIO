-- PLUTONIO — migrazione 0003: verifica dei componenti (Fase 3, blueprint §11).
-- Le migrazioni 0001 e 0002 non vengono modificate. Orari in UTC ISO-8601.
-- Regole e fonti: architecture/audit-rules.md.

-- Regole in vigore, con versione e fonte. Le scrive il core all'avvio di una verifica.
CREATE TABLE audit_rule (
  rule_id           TEXT NOT NULL CHECK (rule_id GLOB '[FDWLSRC]-[0-9][0-9]'),
  rule_version      INTEGER NOT NULL CHECK (rule_version >= 1),
  rules_version     TEXT NOT NULL,              -- insieme di regole, es. '2026-12-07.1'
  title             TEXT NOT NULL,
  source            TEXT NOT NULL,              -- link alla fonte ufficiale
  source_checked_at TEXT NOT NULL,              -- data di lettura della fonte
  PRIMARY KEY (rule_id, rule_version)
) STRICT, WITHOUT ROWID;

-- Una verifica lanciata dall'utente (schema audit-run).
CREATE TABLE audit_run (
  id               TEXT PRIMARY KEY,
  scope_kind       TEXT NOT NULL CHECK (scope_kind IN ('component','source','unverified','all')),
  scope_ref        TEXT,
  analyzer_version TEXT NOT NULL,
  rules_version    TEXT NOT NULL,
  status           TEXT NOT NULL CHECK (status IN ('running','completed','failed','cancelled')),
  phase            TEXT NOT NULL DEFAULT '',
  done_units       INTEGER NOT NULL DEFAULT 0,
  total_units      INTEGER NOT NULL DEFAULT 0,
  summary_json     TEXT,
  error_json       TEXT,
  started_at       TEXT NOT NULL,
  finished_at      TEXT,
  CHECK ((scope_kind IN ('component','source')) = (scope_ref IS NOT NULL)),
  CHECK (status <> 'completed' OR (summary_json IS NOT NULL AND finished_at IS NOT NULL)),
  CHECK (status <> 'failed' OR error_json IS NOT NULL)
) STRICT;
CREATE INDEX audit_run_status ON audit_run(status);

-- Esito di una versione in una verifica (schema audit-result). Immutabile, tranne «da rifare».
CREATE TABLE audit_result (
  id               TEXT PRIMARY KEY,
  audit_run_id     TEXT NOT NULL REFERENCES audit_run(id),
  version_id       TEXT NOT NULL REFERENCES component_version(id),
  content_hash     TEXT NOT NULL CHECK (content_hash LIKE 'sha256:%'),
  analyzer_version TEXT NOT NULL,
  rules_version    TEXT NOT NULL,
  outcome          TEXT NOT NULL CHECK (outcome IN ('compatible','compatible_with_conditions','redundant','conflicting','not_verifiable','blocked')),
  redistribution   TEXT NOT NULL CHECK (redistribution IN ('allowed','allowed_with_conditions','blocked')),
  report_json      TEXT NOT NULL,               -- esito completo (schema audit-result)
  report_hash      TEXT NOT NULL CHECK (report_hash LIKE 'sha256:%'),
  stale            INTEGER NOT NULL DEFAULT 0 CHECK (stale IN (0,1)),
  created_at       TEXT NOT NULL,
  UNIQUE (audit_run_id, version_id)
) STRICT;
CREATE INDEX audit_result_version ON audit_result(version_id, created_at);
CREATE INDEX audit_result_outcome ON audit_result(outcome);

CREATE TRIGGER audit_result_immutable BEFORE UPDATE OF
  id, audit_run_id, version_id, content_hash, analyzer_version, rules_version,
  outcome, redistribution, report_json, report_hash, created_at
ON audit_result
BEGIN SELECT RAISE(ABORT, 'audit_result is immutable'); END;

CREATE TRIGGER audit_result_no_delete BEFORE DELETE ON audit_result
BEGIN SELECT RAISE(ABORT, 'audit_result is immutable'); END;

-- «Da rifare» si mette, non si toglie: un esito nuovo è una riga nuova.
CREATE TRIGGER audit_result_stale_one_way BEFORE UPDATE OF stale ON audit_result
WHEN OLD.stale = 1 AND NEW.stale = 0
BEGIN SELECT RAISE(ABORT, 'audit_result stale cannot be cleared'); END;

-- L'esito deve riguardare il contenuto esatto della versione.
CREATE TRIGGER audit_result_hash_matches BEFORE INSERT ON audit_result
WHEN NEW.content_hash IS NOT (SELECT content_hash FROM component_version WHERE id = NEW.version_id)
BEGIN SELECT RAISE(ABORT, 'audit_result content_hash mismatch'); END;

-- Un componente bloccato dalla verifica non si approva, nemmeno con limiti (D-19, blueprint §4).
-- Conta l'esito più recente della versione; il controllo «manca la verifica» e
-- «verifica da rifare» lo fa il comando component_decide.
CREATE TRIGGER component_version_not_blocked BEFORE UPDATE OF state ON component_version
WHEN NEW.state IN ('approved','restricted') AND NEW.state IS NOT OLD.state
BEGIN
  SELECT RAISE(ABORT, 'decision_blocked')
  WHERE (SELECT outcome FROM audit_result
          WHERE version_id = NEW.id
          ORDER BY created_at DESC, id DESC LIMIT 1) = 'blocked';
END;

-- Relazioni della verifica nella tabella edge della 0001 (schema relation).
ALTER TABLE edge ADD COLUMN rule TEXT;
ALTER TABLE edge ADD COLUMN score REAL CHECK (score IS NULL OR (score >= 0 AND score <= 1));
ALTER TABLE edge ADD COLUMN explanation TEXT;
ALTER TABLE edge ADD COLUMN consequence TEXT;
ALTER TABLE edge ADD COLUMN evidence_json TEXT;
ALTER TABLE edge ADD COLUMN audit_run_id TEXT REFERENCES audit_run(id);
CREATE INDEX edge_audit_run ON edge(audit_run_id);
