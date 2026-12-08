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

-- ---------- Regola generale delle autorizzazioni (D-40, blueprint §5-quinquies) ----------
-- Un solo gesto della persona («Prepara tutto») vale come consenso permanente per i componenti previsti
-- (base ed ecosistema, non esclusi). Il consenso è un'approvazione dell'utente (approval.decided_by = 'user')
-- e si può ritirare. Le voci coperte si approvano senza altre conferme solo se la verifica non le blocca.
CREATE TABLE standing_consent (
  id           TEXT PRIMARY KEY,
  approval_id  TEXT NOT NULL REFERENCES approval(id),
  granted_at   TEXT NOT NULL,
  revoked_at   TEXT
) STRICT;

-- Versione di un componente previsto approvata grazie al consenso permanente.
CREATE TABLE standing_grant (
  version_id   TEXT PRIMARY KEY REFERENCES component_version(id),
  consent_id   TEXT NOT NULL REFERENCES standing_consent(id),
  expected_id  TEXT NOT NULL REFERENCES expected_component(id),
  approval_id  TEXT NOT NULL REFERENCES approval(id),
  granted_at   TEXT NOT NULL
) STRICT;

-- La regola della Fase 5 resta per tutto il resto: si installano solo versioni approvate e, se hanno
-- parti che eseguono programmi, solo quelle previste coperte da un consenso permanente attivo.
DROP TRIGGER install_plan_only_approved;
CREATE TRIGGER install_plan_only_approved BEFORE INSERT ON install_plan
BEGIN
  SELECT RAISE(ABORT, 'component_not_approved')
  WHERE NEW.action IN ('install','update','enable','rollback_version')
    AND NOT EXISTS (SELECT 1 FROM component_version v
                    WHERE v.id = NEW.version_id AND v.state IN ('approved','restricted'));
  SELECT RAISE(ABORT, 'unsupported_component_type')
  WHERE NEW.action IN ('install','update','enable','rollback_version')
    AND EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id AND v.has_executable_surface = 1)
    AND NOT EXISTS (SELECT 1 FROM standing_grant g JOIN standing_consent c ON c.id = g.consent_id
                    WHERE g.version_id = NEW.version_id AND c.revoked_at IS NULL);
END;

-- ---------- Connettori remoti in Claude Code (D-36, tappa 9.6) ----------
-- Indirizzo dato dalla persona per i connettori che non ne hanno uno fisso (es. n8n).
CREATE TABLE connector_url (
  expected_id TEXT PRIMARY KEY REFERENCES expected_component(id),
  url         TEXT NOT NULL CHECK (url LIKE 'https://%'),
  set_at      TEXT NOT NULL
) STRICT;

-- Connettori visti o aggiunti da Plutonio in ambito user. owned = 1 solo se l'ha aggiunto Plutonio:
-- un connettore che c'era già non si sovrascrive mai (stesso nome) e si toglie solo col sì (D-40 B).
CREATE TABLE connector_installation (
  name        TEXT PRIMARY KEY CHECK (length(name) BETWEEN 1 AND 64),
  expected_id TEXT REFERENCES expected_component(id),
  url         TEXT NOT NULL,
  owned       INTEGER NOT NULL CHECK (owned IN (0,1)),
  state       TEXT NOT NULL CHECK (state IN ('added','present','conflict','failed','removed')),
  status      TEXT NOT NULL CHECK (status IN ('connected','needs_auth','failed','unknown')),
  detail      TEXT,
  added_at    TEXT NOT NULL,
  checked_at  TEXT,
  removed_at  TEXT
) STRICT;

-- ---------- Programmi esterni della base (D-36, D-40, tappa 9.7) ----------
-- owned = 1 solo se l'ha installato Plutonio; un programma che c'era già non si reinstalla e non si disinstalla.
CREATE TABLE program_installation (
  expected_id  TEXT PRIMARY KEY REFERENCES expected_component(id),
  channel      TEXT NOT NULL CHECK (channel IN ('winget','npm_global','uv_tool')),
  package      TEXT NOT NULL,
  version      TEXT NOT NULL,
  owned        INTEGER NOT NULL CHECK (owned IN (0,1)),
  state        TEXT NOT NULL CHECK (state IN ('installed','present','failed','removed')),
  detail       TEXT,
  installed_at TEXT NOT NULL,
  checked_at   TEXT,
  removed_at   TEXT
) STRICT;

-- ---------- Ponte con Claude Code (D-38, tappa 9.9) ----------
-- Note proposte da Claude con il connettore `plutonio-brain`: non entrano nel Second Brain finché la
-- persona non le approva in Plutonio. È l'unica tabella in cui scrive il connettore.
CREATE TABLE brain_proposal (
  id          TEXT PRIMARY KEY,
  project_id  TEXT NOT NULL REFERENCES project(id),
  title       TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  body        TEXT NOT NULL CHECK (length(body) BETWEEN 1 AND 20000),
  source      TEXT NOT NULL CHECK (source IN ('claude_code')),
  created_at  TEXT NOT NULL,
  decision    TEXT CHECK (decision IN ('approved','rejected')),
  decided_at  TEXT,
  item_id     TEXT REFERENCES knowledge_item(id),
  CHECK ((decision IS NULL) = (decided_at IS NULL))
) STRICT;

-- ---------- Ciò che c'era già in Claude Code (D-39, D-40 B, tappa 9.10) ----------
-- Voci trovate in Claude Code e non installate da Plutonio. Si tolgono solo col sì, con copia; si rimettono com'erano.
CREATE TABLE existing_component (
  id            TEXT PRIMARY KEY,                       -- tipo:nome (es. plugin:foo@mano)
  kind          TEXT NOT NULL CHECK (kind IN ('plugin','skill','connector')),
  name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
  scope         TEXT NOT NULL CHECK (scope IN ('user','local','project','managed','unknown')),
  location      TEXT,                                   -- cartella del plugin o della skill; per i connettori l'indirizzo o il comando
  detail_json   TEXT NOT NULL DEFAULT '{}',
  present       INTEGER NOT NULL CHECK (present IN (0,1)),
  version_id    TEXT REFERENCES component_version(id),  -- copia in sola lettura nel catalogo, se verificabile
  verdict       TEXT NOT NULL DEFAULT 'unknown' CHECK (verdict IN ('ok','warning','blocked','not_verifiable','unknown')),
  verdict_note  TEXT,
  proposal      TEXT NOT NULL DEFAULT 'keep' CHECK (proposal IN ('keep','keep_warn','remove','view_only')),
  state         TEXT NOT NULL DEFAULT 'present' CHECK (state IN ('present','removed','restored','gone')),
  backup_path   TEXT,
  first_seen    TEXT NOT NULL,
  last_seen     TEXT NOT NULL,
  removed_at    TEXT,
  restored_at   TEXT
) STRICT;
