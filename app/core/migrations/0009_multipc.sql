-- PLUTONIO — migrazione 0009: più computer, base dell'ecosistema, primo avvio (Fase 9, blueprint §6).
-- Le migrazioni 0001–0008 non vengono modificate. Orari in UTC ISO-8601.
-- Il database resta su ogni PC: nel repository dell'ecosistema vanno solo file JSON firmati (§3.2).

-- ---------- Questo PC ----------
-- Una sola riga. L'identità è la chiave di firma del PC (tabella signing_key della Fase 8).
CREATE TABLE device (
  id              TEXT PRIMARY KEY CHECK (id = 'this'),
  device_id       TEXT NOT NULL,
  name            TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
  key_fingerprint TEXT NOT NULL,
  created_at      TEXT NOT NULL
) STRICT;

-- ---------- Ecosistema a cui questo PC appartiene (al massimo uno) ----------
CREATE TABLE ecosystem (
  id                  TEXT PRIMARY KEY,
  singleton           INTEGER NOT NULL DEFAULT 1 UNIQUE CHECK (singleton = 1),
  name                TEXT NOT NULL,
  transport           TEXT NOT NULL CHECK (transport IN ('github','folder')),
  location            TEXT NOT NULL,          -- proprietario/nome del repository, oppure cartella
  founder_fingerprint TEXT NOT NULL,
  token_path          TEXT,                   -- file protetto con DPAPI; mai il token in chiaro nel database
  joined_at           TEXT NOT NULL,
  last_pull_at        TEXT
) STRICT;

-- PC membri visti nel repository. Solo 'accepted' conta; 'pending' aspetta il sì di Valerio.
CREATE TABLE ecosystem_member (
  fingerprint   TEXT PRIMARY KEY,
  public_key    TEXT NOT NULL,
  device_name   TEXT NOT NULL,
  state         TEXT NOT NULL CHECK (state IN ('pending','accepted','revoked')),
  is_self       INTEGER NOT NULL DEFAULT 0 CHECK (is_self IN (0,1)),
  first_seen_at TEXT NOT NULL,
  decided_at    TEXT
) STRICT;

-- Cambi di configurazione firmati. 'outbox' = scritti qui e non ancora inviati.
CREATE TABLE ecosystem_change (
  device_fingerprint TEXT NOT NULL,
  seq                INTEGER NOT NULL CHECK (seq >= 1),
  kind               TEXT NOT NULL,
  payload_json       TEXT NOT NULL,
  signed_json        TEXT NOT NULL,           -- il file firmato così com'è
  created_at         TEXT NOT NULL,
  state              TEXT NOT NULL CHECK (state IN ('outbox','applied','waiting_member','ignored')),
  applied_at         TEXT,
  PRIMARY KEY (device_fingerprint, seq)
) STRICT;

-- File del repository ignorati e perché (T-30).
CREATE TABLE ecosystem_problem (
  id       INTEGER PRIMARY KEY,
  path     TEXT NOT NULL,
  reason   TEXT NOT NULL,
  seen_at  TEXT NOT NULL,
  UNIQUE (path, reason)
) STRICT;

-- ---------- Componenti previsti (base §5 o ecosistema) ----------
-- Lo stato di preparazione "pronto" non si salva: si calcola dalle installazioni (blueprint §5.2).
CREATE TABLE expected_component (
  id            TEXT PRIMARY KEY,
  origin        TEXT NOT NULL CHECK (origin IN ('base','ecosystem')),
  entry_json    TEXT NOT NULL,              -- scheda (schema ecosystem-base, voce)
  excluded      INTEGER NOT NULL DEFAULT 0 CHECK (excluded IN (0,1)),
  component_id  TEXT REFERENCES component(id),
  updated_at    TEXT NOT NULL
) STRICT;

-- ---------- Primo avvio guidato ----------
CREATE TABLE setup_run (
  id          TEXT PRIMARY KEY,
  started_at  TEXT NOT NULL,
  finished_at TEXT,
  report_json TEXT                          -- schema setup-report
) STRICT;

CREATE TABLE setup_step (
  run_id   TEXT NOT NULL REFERENCES setup_run(id),
  step     TEXT NOT NULL CHECK (step IN ('ecosystem','computer','claude_code','second_brain','orchestrator','components','final_check')),
  outcome  TEXT NOT NULL CHECK (outcome IN ('ok','todo','impossible')),
  reason   TEXT NOT NULL,
  actions_json TEXT NOT NULL,
  PRIMARY KEY (run_id, step)
) STRICT;
