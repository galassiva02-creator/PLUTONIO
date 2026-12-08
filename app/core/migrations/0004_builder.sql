-- PLUTONIO — migrazione 0004: Builder conversazionale e Plugin Factory (Fase 4, blueprint §8).
-- Le migrazioni 0001–0003 non vengono modificate. Orari in UTC ISO-8601.
-- Schemi: build-spec, build-plan, builder-question, generated-file-set, model-call.

-- Una conversazione del Builder.
CREATE TABLE builder_session (
  id              TEXT PRIMARY KEY,
  status          TEXT NOT NULL CHECK (status IN (
                    'understanding','asking','spec_ready','planning','plan_ready',
                    'generating','verifying','done','failed','cancelled')),
  request_text    TEXT NOT NULL,              -- richiesta iniziale, già mascherata
  model           TEXT NOT NULL,              -- alias passato a --model, es. 'sonnet'
  provider        TEXT NOT NULL CHECK (provider IN ('claude_code','scripted')),
  cli_version     TEXT,                       -- versione di Claude Code usata
  questions_asked INTEGER NOT NULL DEFAULT 0 CHECK (questions_asked BETWEEN 0 AND 5),
  error_json      TEXT,
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL,
  CHECK (status <> 'failed' OR error_json IS NOT NULL)
) STRICT;
CREATE INDEX builder_session_status ON builder_session(status);

-- Una domanda e la sua risposta. La risposta «scegli tu» diventa un'assunzione.
CREATE TABLE builder_turn (
  id           TEXT PRIMARY KEY,
  session_id   TEXT NOT NULL REFERENCES builder_session(id),
  seq          INTEGER NOT NULL CHECK (seq >= 1),
  question_json TEXT NOT NULL,                -- schema builder-question
  answer_text  TEXT,                          -- già mascherata; NULL finché non risponde
  answered_by  TEXT CHECK (answered_by IN ('user','user_said_choose','default')),
  created_at   TEXT NOT NULL,
  answered_at  TEXT,
  UNIQUE (session_id, seq),
  CHECK ((answer_text IS NULL) = (answered_by IS NULL))
) STRICT;

-- Specifica validata (schema build-spec). Immutabile: una correzione è una riga nuova.
CREATE TABLE build_spec (
  id          TEXT PRIMARY KEY,
  session_id  TEXT NOT NULL REFERENCES builder_session(id),
  spec_json   TEXT NOT NULL,
  created_at  TEXT NOT NULL
) STRICT;

-- Piano validato (schema build-plan). Immutabile.
CREATE TABLE build_plan (
  id          TEXT PRIMARY KEY,
  spec_id     TEXT NOT NULL REFERENCES build_spec(id),
  mode        TEXT NOT NULL CHECK (mode IN ('find','configure','compose','generate','hybrid')),
  plan_json   TEXT NOT NULL,
  confirmed_at TEXT,                          -- quando l'utente preme «Costruisci»
  created_at  TEXT NOT NULL
) STRICT;

-- Pacchetto generato nella cartella di staging di Plutonio.
CREATE TABLE generated_package (
  id               TEXT PRIMARY KEY,
  plan_id          TEXT NOT NULL REFERENCES build_plan(id),
  plugin_name      TEXT NOT NULL,
  plugin_version   TEXT NOT NULL,
  staging_path     TEXT NOT NULL,             -- relativo alla cartella dati di Plutonio
  file_set_json    TEXT NOT NULL,             -- testi del modello (schema generated-file-set): servono a rigenerare
  files_json       TEXT NOT NULL,             -- [{path, sha256, provenance}]
  content_hash     TEXT NOT NULL CHECK (content_hash LIKE 'sha256:%'),
  verify_status    TEXT NOT NULL CHECK (verify_status IN ('pending','ready','ready_with_limits','failed')),
  verify_json      TEXT,                      -- schemi, regole Fase 3, claude plugin validate, profilo separato
  version_id       TEXT REFERENCES component_version(id),  -- quando salvato nel catalogo
  created_at       TEXT NOT NULL,
  CHECK (verify_status = 'pending' OR verify_json IS NOT NULL),
  CHECK (version_id IS NULL OR verify_status IN ('ready','ready_with_limits'))
) STRICT;

-- Registro delle chiamate al modello (schema model-call). Solo hash del testo inviato.
CREATE TABLE model_call (
  id                TEXT PRIMARY KEY,
  session_id        TEXT NOT NULL REFERENCES builder_session(id),
  step              TEXT NOT NULL CHECK (step IN ('understand','ask','spec','plan','generate')),
  provider          TEXT NOT NULL CHECK (provider IN ('claude_code','scripted')),
  model             TEXT NOT NULL,
  cli_version       TEXT,
  outcome           TEXT NOT NULL CHECK (outcome IN ('ok','schema_error','timeout','not_installed','too_old',
                      'not_logged_in','api_key_auth','process_error','refused','limit_reached')),
  input_sha256      TEXT NOT NULL CHECK (input_sha256 LIKE 'sha256:%'),
  masked_secrets    INTEGER NOT NULL DEFAULT 0 CHECK (masked_secrets >= 0),
  cost_usd_estimate REAL,
  duration_ms       INTEGER NOT NULL CHECK (duration_ms >= 0),
  started_at        TEXT NOT NULL
) STRICT;
CREATE INDEX model_call_session ON model_call(session_id);

-- Impostazioni del Builder: consenso all'invio dei dati e modello scelto.
CREATE TABLE builder_setting (
  key        TEXT PRIMARY KEY CHECK (key IN ('consent_send_to_claude','model')),
  value      TEXT NOT NULL,
  updated_at TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- Specifiche e piani sono immutabili, come le versioni dei componenti.
CREATE TRIGGER build_spec_immutable BEFORE UPDATE ON build_spec
BEGIN SELECT RAISE(ABORT, 'build_spec is immutable'); END;
CREATE TRIGGER build_plan_immutable BEFORE UPDATE OF spec_id, mode, plan_json, created_at ON build_plan
BEGIN SELECT RAISE(ABORT, 'build_plan is immutable'); END;
