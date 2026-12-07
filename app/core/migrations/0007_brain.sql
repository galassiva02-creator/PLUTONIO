-- PLUTONIO — migrazione 0007: Second Brain (Fase 7, blueprint §9).
-- Le migrazioni 0001–0006 non vengono modificate: le tabelle knowledge_item, knowledge_version,
-- chunk ed edge della 0001 restano e si completano. Orari in UTC ISO-8601.
-- Schemi: knowledge-item, search-result, brain-answer, lesson, brain-export.

-- ---------- Voci di conoscenza: campi nuovi ----------
-- origin: user (aggiunta da Valerio), plutonio (fonte automatica: decisioni, incidenti, risultati),
-- model (proposta del modello). origin_ref: oggetto di Plutonio da cui nasce (es. «task_run:<id>»).
ALTER TABLE knowledge_item ADD COLUMN origin TEXT NOT NULL DEFAULT 'user' CHECK (origin IN ('user','plutonio','model'));
ALTER TABLE knowledge_item ADD COLUMN origin_ref TEXT;
ALTER TABLE knowledge_item ADD COLUMN media_type TEXT;
ALTER TABLE knowledge_item ADD COLUMN updated_at TEXT;
CREATE INDEX knowledge_item_project ON knowledge_item(project_id, kind, state);
CREATE UNIQUE INDEX knowledge_item_origin_ref ON knowledge_item(project_id, origin_ref) WHERE origin_ref IS NOT NULL;

-- Tipi ammessi (blueprint §9).
CREATE TRIGGER knowledge_item_kind_insert BEFORE INSERT ON knowledge_item
BEGIN
  SELECT RAISE(ABORT, 'knowledge_kind_invalid')
  WHERE NEW.kind NOT IN ('document','decision','sop','incident','lesson','note','task_result');
END;
CREATE TRIGGER knowledge_item_kind_update BEFORE UPDATE OF kind ON knowledge_item
BEGIN
  SELECT RAISE(ABORT, 'knowledge_kind_invalid')
  WHERE NEW.kind NOT IN ('document','decision','sop','incident','lesson','note','task_result');
END;

-- Invariante 7: ciò che crea il modello non è mai «fatto verificato» né «decisione approvata».
CREATE TRIGGER knowledge_item_model_status_insert BEFORE INSERT ON knowledge_item
WHEN NEW.origin = 'model' AND NEW.epistemic_status IN ('verified_fact','approved_decision')
BEGIN
  SELECT RAISE(ABORT, 'model_item_overclaims');
END;
CREATE TRIGGER knowledge_item_model_status_update BEFORE UPDATE OF epistemic_status ON knowledge_item
WHEN NEW.origin = 'model' AND NEW.epistemic_status IN ('verified_fact','approved_decision')
BEGIN
  SELECT RAISE(ABORT, 'model_item_overclaims');
END;

-- Una voce non cambia progetto.
CREATE TRIGGER knowledge_item_project_fixed BEFORE UPDATE OF project_id ON knowledge_item
WHEN NEW.project_id <> OLD.project_id
BEGIN
  SELECT RAISE(ABORT, 'knowledge_project_fixed');
END;

-- Lezioni e procedure: pubblicate solo dopo l'approvazione di Valerio (T-24, NFR-12).
CREATE TRIGGER knowledge_item_publish_requires_review BEFORE UPDATE OF state ON knowledge_item
WHEN NEW.state IN ('approved','published') AND NEW.kind IN ('lesson','sop')
BEGIN
  SELECT RAISE(ABORT, 'lesson_not_approved')
  WHERE NOT EXISTS (SELECT 1 FROM lesson_review r WHERE r.item_id = NEW.id
                      AND r.stage IN ('approved','published') AND r.approved_by = 'user');
END;
CREATE TRIGGER knowledge_item_publish_requires_review_insert BEFORE INSERT ON knowledge_item
WHEN NEW.state IN ('approved','published') AND NEW.kind IN ('lesson','sop')
BEGIN
  SELECT RAISE(ABORT, 'lesson_not_approved');
END;

-- ---------- Pezzi: stesso progetto della voce, indice per parole ----------
CREATE TRIGGER chunk_project_matches BEFORE INSERT ON chunk
BEGIN
  SELECT RAISE(ABORT, 'chunk_project_mismatch')
  WHERE NOT EXISTS (SELECT 1 FROM knowledge_version kv JOIN knowledge_item ki ON ki.id = kv.item_id
                    WHERE kv.id = NEW.version_id AND ki.project_id = NEW.project_id);
END;
CREATE TRIGGER chunk_immutable BEFORE UPDATE ON chunk
BEGIN
  SELECT RAISE(ABORT, 'chunk_immutable');
END;

CREATE VIRTUAL TABLE chunk_fts USING fts5(
  chunk_id UNINDEXED, project_id UNINDEXED, section, text,
  tokenize = 'unicode61 remove_diacritics 2'
);
CREATE TRIGGER chunk_fts_insert AFTER INSERT ON chunk
BEGIN
  INSERT INTO chunk_fts (chunk_id, project_id, section, text) VALUES (NEW.id, NEW.project_id, NEW.section, NEW.text);
END;
CREATE TRIGGER chunk_fts_delete AFTER DELETE ON chunk
BEGIN
  DELETE FROM chunk_fts WHERE chunk_id = OLD.id;
END;

-- ---------- Modello locale e vettori ----------
CREATE TABLE embedding_model (
  id            TEXT PRIMARY KEY,
  provider      TEXT NOT NULL,
  model         TEXT NOT NULL,
  revision      TEXT NOT NULL,
  license       TEXT NOT NULL,
  dim           INTEGER NOT NULL CHECK (dim BETWEEN 1 AND 8192),
  leaves_device INTEGER NOT NULL CHECK (leaves_device IN (0,1)),
  files_json    TEXT NOT NULL,                    -- percorso, byte, sha256 di ogni file
  state         TEXT NOT NULL CHECK (state IN ('downloading','ready','failed','removed')),
  consented_at  TEXT,                             -- sì di Valerio allo scaricamento
  created_at    TEXT NOT NULL,
  UNIQUE (provider, model, revision),
  CHECK (state <> 'ready' OR consented_at IS NOT NULL OR provider = 'test-hashing')
) STRICT;

CREATE TABLE chunk_vector (
  chunk_id    TEXT NOT NULL REFERENCES chunk(id) ON DELETE CASCADE,
  model_id    TEXT NOT NULL REFERENCES embedding_model(id),
  project_id  TEXT NOT NULL REFERENCES project(id),
  vector      BLOB NOT NULL,
  created_at  TEXT NOT NULL,
  PRIMARY KEY (chunk_id, model_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX chunk_vector_project ON chunk_vector(project_id, model_id);

-- Vettore: stesso progetto del pezzo, lunghezza giusta, modello pronto.
CREATE TRIGGER chunk_vector_checks BEFORE INSERT ON chunk_vector
BEGIN
  SELECT RAISE(ABORT, 'chunk_project_mismatch')
  WHERE NOT EXISTS (SELECT 1 FROM chunk c WHERE c.id = NEW.chunk_id AND c.project_id = NEW.project_id);
  SELECT RAISE(ABORT, 'vector_dim_mismatch')
  WHERE NOT EXISTS (SELECT 1 FROM embedding_model m WHERE m.id = NEW.model_id AND m.dim * 4 = length(NEW.vector));
  SELECT RAISE(ABORT, 'embedding_model_not_ready')
  WHERE NOT EXISTS (SELECT 1 FROM embedding_model m WHERE m.id = NEW.model_id AND m.state = 'ready');
END;
CREATE TRIGGER chunk_vector_delete_with_chunk AFTER DELETE ON chunk
BEGIN
  DELETE FROM chunk_vector WHERE chunk_id = OLD.id;
END;

-- ---------- Condivisione esplicita fra progetti (T-15) ----------
CREATE TABLE knowledge_share (
  item_id        TEXT NOT NULL REFERENCES knowledge_item(id),
  to_project_id  TEXT NOT NULL REFERENCES project(id),
  shared_at      TEXT NOT NULL,
  revoked_at     TEXT,
  PRIMARY KEY (item_id, to_project_id)
) STRICT, WITHOUT ROWID;
CREATE TRIGGER knowledge_share_other_project BEFORE INSERT ON knowledge_share
BEGIN
  SELECT RAISE(ABORT, 'share_same_project')
  WHERE EXISTS (SELECT 1 FROM knowledge_item i WHERE i.id = NEW.item_id AND i.project_id = NEW.to_project_id);
END;

-- ---------- Collegamenti del Second Brain ----------
-- Separati da «edge» (che resta per i componenti): tipi propri, sempre dentro un progetto.
CREATE TABLE knowledge_link (
  id                 TEXT PRIMARY KEY,
  project_id         TEXT NOT NULL REFERENCES project(id),
  type               TEXT NOT NULL CHECK (type IN ('mentions','about','records','resolves','learned_from','derived_from','supersedes','relates_to')),
  from_ref           TEXT NOT NULL,              -- «item:<id>»
  to_ref             TEXT NOT NULL,              -- «item:<id>», «component:<id>», «task_run:<id>», «installation:<id>»…
  origin             TEXT NOT NULL CHECK (origin IN ('extracted','declared','inferred','user')),
  confidence         REAL CHECK (confidence IS NULL OR (confidence >= 0 AND confidence <= 1)),
  method             TEXT,
  verification_state TEXT NOT NULL DEFAULT 'unverified' CHECK (verification_state IN ('unverified','verified','rejected')),
  created_at         TEXT NOT NULL,
  UNIQUE (project_id, type, from_ref, to_ref),
  CHECK (origin <> 'inferred' OR (confidence IS NOT NULL AND method IS NOT NULL))
) STRICT;
CREATE INDEX knowledge_link_from ON knowledge_link(project_id, from_ref);
CREATE INDEX knowledge_link_to ON knowledge_link(project_id, to_ref);

-- ---------- Lezioni: ripetibilità, revisione, approvazione (T-24) ----------
CREATE TABLE lesson_review (
  item_id                TEXT PRIMARY KEY REFERENCES knowledge_item(id),
  stage                  TEXT NOT NULL CHECK (stage IN ('proposed','repeatability_check','under_review','approved','published','rejected')),
  incident_refs_json     TEXT NOT NULL DEFAULT '[]',
  single_case_confirmed  INTEGER NOT NULL DEFAULT 0 CHECK (single_case_confirmed IN (0,1)),
  reviewed_at            TEXT,
  approved_by            TEXT CHECK (approved_by IS NULL OR approved_by = 'user'),
  approved_at            TEXT,
  CHECK ((stage IN ('approved','published')) = (approved_by IS NOT NULL AND approved_at IS NOT NULL) OR stage = 'rejected')
) STRICT;
-- Ripetibilità: almeno due incidenti collegati, oppure la conferma esplicita di Valerio.
CREATE TRIGGER lesson_review_repeatable BEFORE UPDATE OF stage ON lesson_review
WHEN NEW.stage IN ('under_review','approved','published')
BEGIN
  SELECT RAISE(ABORT, 'lesson_not_repeatable')
  WHERE json_array_length(NEW.incident_refs_json) < 2 AND NEW.single_case_confirmed = 0;
END;
-- Ordine degli stati, senza salti.
CREATE TRIGGER lesson_review_order BEFORE UPDATE OF stage ON lesson_review
WHEN NOT (
     (OLD.stage = 'proposed' AND NEW.stage IN ('repeatability_check','rejected'))
  OR (OLD.stage = 'repeatability_check' AND NEW.stage IN ('under_review','rejected'))
  OR (OLD.stage = 'under_review' AND NEW.stage IN ('approved','rejected'))
  OR (OLD.stage = 'approved' AND NEW.stage IN ('published','rejected'))
  OR OLD.stage = NEW.stage)
BEGIN
  SELECT RAISE(ABORT, 'lesson_stage_skip');
END;
CREATE TRIGGER lesson_review_starts_proposed BEFORE INSERT ON lesson_review
WHEN NEW.stage <> 'proposed'
BEGIN
  SELECT RAISE(ABORT, 'lesson_stage_skip');
END;

-- ---------- Domande al Second Brain ----------
CREATE TABLE brain_question (
  id              TEXT PRIMARY KEY,
  project_id      TEXT NOT NULL REFERENCES project(id),
  question        TEXT NOT NULL,                  -- mascherata
  chunk_refs_json TEXT NOT NULL,                  -- riferimenti dei pezzi mandati, non il testo
  answer_json     TEXT,                           -- schema brain-answer
  state           TEXT NOT NULL CHECK (state IN ('running','answered','failed','cancelled')),
  cost_usd        REAL CHECK (cost_usd IS NULL OR cost_usd >= 0),
  created_at      TEXT NOT NULL,
  finished_at     TEXT
) STRICT;
CREATE INDEX brain_question_project ON brain_question(project_id, created_at);
-- Una domanda manda contenuti a Claude: serve il consenso del progetto (lo stesso della Fase 6).
CREATE TRIGGER brain_question_consent BEFORE INSERT ON brain_question
BEGIN
  SELECT RAISE(ABORT, 'project_consent_required')
  WHERE NOT EXISTS (SELECT 1 FROM project_consent c WHERE c.project_id = NEW.project_id AND c.revoked_at IS NULL);
END;

-- ---------- Impostazioni del Second Brain per progetto ----------
CREATE TABLE brain_project_settings (
  project_id     TEXT PRIMARY KEY REFERENCES project(id),
  use_in_tasks   INTEGER NOT NULL DEFAULT 0 CHECK (use_in_tasks IN (0,1)),  -- procedure pubblicate nel pianificatore
  updated_at     TEXT NOT NULL
) STRICT;
