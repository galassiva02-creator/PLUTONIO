-- PLUTONIO — migrazione 0008: altri programmi, esportazioni, raccolte firmate, automazioni (Fase 8, blueprint §8).
-- Le migrazioni 0001–0007 non vengono modificate. Orari in UTC ISO-8601.
-- Schemi: runtime-info, portable-skill-report, skill-install-plan, collection-manifest, automation.
-- Scelta tecnica (tappa 8.0): le installazioni negli altri programmi hanno tabelle proprie, invece di
-- una colonna in `installation`, per lasciare intatte le regole della Fase 5 (ambiti e plugin di Claude Code).

-- ---------- Programmi trovati sul PC ----------
CREATE TABLE runtime (
  id            TEXT PRIMARY KEY CHECK (id IN ('claude_code','gemini_cli','codex')),
  found         INTEGER NOT NULL CHECK (found IN (0,1)),
  version       TEXT,
  exe_path      TEXT,
  dirs_json     TEXT NOT NULL,              -- cartelle delle skill note per quel programma, con esistenza
  capabilities_json TEXT NOT NULL,          -- operazione → supported | export_only | unsupported | not_verified
  detected_at   TEXT NOT NULL,
  CHECK (found = 1 OR (version IS NULL AND exe_path IS NULL))
) STRICT;

-- ---------- Portabilità ----------
-- Esito delle regole P per una versione di componente (blueprint §3).
CREATE TABLE portability_finding (
  id            TEXT PRIMARY KEY,
  version_id    TEXT NOT NULL REFERENCES component_version(id),
  rules_version TEXT NOT NULL,
  verdict       TEXT NOT NULL CHECK (verdict IN ('cross_agent','host_specific','unknown')),
  report_json   TEXT NOT NULL,              -- schema portable-skill-report
  created_at    TEXT NOT NULL
) STRICT;
CREATE INDEX portability_finding_version ON portability_finding(version_id, created_at);

-- Esportazione in una cartella di Plutonio (formato aperto, estensione Gemini, plugin Codex).
CREATE TABLE export_bundle (
  id            TEXT PRIMARY KEY,
  version_id    TEXT NOT NULL REFERENCES component_version(id),
  format        TEXT NOT NULL CHECK (format IN ('agent_skill','gemini_extension','codex_plugin')),
  path          TEXT NOT NULL,              -- relativo alla cartella dati di Plutonio
  files_json    TEXT NOT NULL,              -- [{path, sha256}]
  content_hash  TEXT NOT NULL CHECK (content_hash LIKE 'sha256:%'),
  not_ported_json TEXT NOT NULL,            -- ciò che non è stato portato, con il motivo
  created_at    TEXT NOT NULL
) STRICT;

-- Solo componenti approvati e con licenza che permette la ridistribuzione (regola L-01 della Fase 3).
CREATE TRIGGER export_bundle_only_approved BEFORE INSERT ON export_bundle
BEGIN
  SELECT RAISE(ABORT, 'component_not_approved')
  WHERE NOT EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id AND v.state IN ('approved','restricted'));
END;

-- ---------- Installazione di skill negli altri programmi ----------
CREATE TABLE skill_install_plan (
  id            TEXT PRIMARY KEY,
  action        TEXT NOT NULL CHECK (action IN ('install','disable','enable','remove')),
  runtime_id    TEXT NOT NULL CHECK (runtime_id IN ('gemini_cli','codex')),
  version_id    TEXT NOT NULL REFERENCES component_version(id),
  skill_name    TEXT NOT NULL,
  target        TEXT NOT NULL CHECK (target IN ('shared_agents','gemini_own','codex_own')),  -- ~/.agents/skills, ~/.gemini/skills, ~/.codex/skills
  scope         TEXT NOT NULL CHECK (scope IN ('user','project')),
  project_id    TEXT REFERENCES project(id),
  dest_dir      TEXT NOT NULL,
  readers_json  TEXT NOT NULL,              -- programmi che vedranno la skill
  plan_json     TEXT NOT NULL,              -- schema skill-install-plan
  plan_hash     TEXT NOT NULL CHECK (plan_hash LIKE 'sha256:%'),
  needs_confirmation INTEGER NOT NULL CHECK (needs_confirmation IN (0,1)),
  created_at    TEXT NOT NULL,
  expires_at    TEXT NOT NULL,
  CHECK ((scope = 'project') = (project_id IS NOT NULL))
) STRICT;

CREATE TRIGGER skill_install_plan_immutable BEFORE UPDATE ON skill_install_plan
BEGIN SELECT RAISE(ABORT, 'skill_install_plan is immutable'); END;

-- Come nella Fase 5: solo componenti approvati e senza superfici eseguibili (T-23).
CREATE TRIGGER skill_install_plan_only_approved BEFORE INSERT ON skill_install_plan
BEGIN
  SELECT RAISE(ABORT, 'component_not_approved')
  WHERE NEW.action IN ('install','enable')
    AND NOT EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id AND v.state IN ('approved','restricted'));
  SELECT RAISE(ABORT, 'unsupported_component_type')
  WHERE NEW.action IN ('install','enable')
    AND EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id AND v.has_executable_surface = 1);
END;

CREATE TABLE skill_installation (
  id            TEXT PRIMARY KEY,
  plan_id       TEXT NOT NULL UNIQUE REFERENCES skill_install_plan(id),
  state         TEXT NOT NULL CHECK (state IN ('applying','installed','disabled','removed','failed','rolled_back')),
  approval_id   TEXT REFERENCES approval(id),
  files_json    TEXT,                       -- file posseduti: [{path, sha256}]
  backup_path   TEXT,                       -- copia di ciò che c'era prima, relativa ai dati di Plutonio
  health_status TEXT CHECK (health_status IN ('ok','failed','not_verified')),
  health_json   TEXT,
  error_json    TEXT,
  started_at    TEXT NOT NULL,
  finished_at   TEXT,
  CHECK (state NOT IN ('failed','rolled_back') OR error_json IS NOT NULL)
) STRICT;
CREATE INDEX skill_installation_state ON skill_installation(state);

-- ---------- Raccolte firmate ----------
-- Solo la chiave pubblica: la privata resta fuori dal database, protetta da Windows (DPAPI).
CREATE TABLE signing_key (
  id            TEXT PRIMARY KEY,
  algorithm     TEXT NOT NULL CHECK (algorithm = 'ed25519'),
  public_key    TEXT NOT NULL UNIQUE,       -- base64, 32 byte
  fingerprint   TEXT NOT NULL UNIQUE CHECK (fingerprint LIKE 'sha256:%'),
  protected_path TEXT NOT NULL,             -- file con la chiave privata cifrata, relativo ai dati di Plutonio
  state         TEXT NOT NULL CHECK (state IN ('active','retired')),
  created_at    TEXT NOT NULL
) STRICT;
CREATE UNIQUE INDEX signing_key_one_active ON signing_key(state) WHERE state = 'active';

-- Chiavi di cui Valerio si fida per importare raccolte (la propria è sempre fra queste).
CREATE TABLE trusted_key (
  fingerprint   TEXT PRIMARY KEY CHECK (fingerprint LIKE 'sha256:%'),
  public_key    TEXT NOT NULL,
  label         TEXT NOT NULL,
  origin        TEXT NOT NULL CHECK (origin IN ('own','user_trusted')),
  approval_id   TEXT REFERENCES approval(id),
  trusted_at    TEXT NOT NULL,
  revoked_at    TEXT,
  CHECK (origin = 'own' OR approval_id IS NOT NULL)
) STRICT;

CREATE TABLE collection (
  id            TEXT PRIMARY KEY,
  direction     TEXT NOT NULL CHECK (direction IN ('created','imported')),
  name          TEXT NOT NULL,
  path          TEXT NOT NULL,
  manifest_json TEXT NOT NULL,              -- schema collection-manifest
  manifest_sha256 TEXT NOT NULL CHECK (manifest_sha256 LIKE 'sha256:%'),
  key_fingerprint TEXT NOT NULL CHECK (key_fingerprint LIKE 'sha256:%'),
  signature_state TEXT NOT NULL CHECK (signature_state IN ('signed_by_me','trusted','unknown_key','invalid')),
  created_at    TEXT NOT NULL
) STRICT;

-- Una raccolta con firma non valida non entra mai nel catalogo (blueprint §3).
CREATE TABLE collection_item (
  collection_id TEXT NOT NULL REFERENCES collection(id),
  version_id    TEXT REFERENCES component_version(id),
  name          TEXT NOT NULL,
  format        TEXT NOT NULL CHECK (format IN ('claude_plugin','agent_skill')),
  content_hash  TEXT NOT NULL CHECK (content_hash LIKE 'sha256:%'),
  PRIMARY KEY (collection_id, name)
) STRICT;
CREATE TRIGGER collection_item_valid_signature BEFORE INSERT ON collection_item
BEGIN
  SELECT RAISE(ABORT, 'collection_signature_invalid')
  WHERE EXISTS (SELECT 1 FROM collection c WHERE c.id = NEW.collection_id AND c.signature_state = 'invalid');
END;

-- ---------- Automazioni (solo ad app aperta) ----------
CREATE TABLE automation (
  id            TEXT PRIMARY KEY,
  kind          TEXT NOT NULL CHECK (kind IN ('source_updates','reaudit','brain_reindex','recurring_task')),
  label         TEXT NOT NULL,
  every_minutes INTEGER NOT NULL CHECK (every_minutes BETWEEN 60 AND 43200),
  project_id    TEXT REFERENCES project(id),
  task_plan_id  TEXT REFERENCES task_plan(id),   -- modello di compito approvato
  plan_hash     TEXT CHECK (plan_hash LIKE 'sha256:%'),
  max_usd_per_run   REAL CHECK (max_usd_per_run > 0 AND max_usd_per_run <= 5),
  max_usd_per_month REAL CHECK (max_usd_per_month > 0 AND max_usd_per_month <= 50),
  approval_id   TEXT REFERENCES approval(id),
  state         TEXT NOT NULL CHECK (state IN ('active','paused','needs_approval')),
  next_due_at   TEXT NOT NULL,
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL,
  -- Un compito ricorrente ha sempre modello approvato, tetto e approvazione (blueprint §5).
  CHECK (kind <> 'recurring_task' OR (task_plan_id IS NOT NULL AND plan_hash IS NOT NULL AND project_id IS NOT NULL
                                       AND max_usd_per_run IS NOT NULL AND max_usd_per_month IS NOT NULL
                                       AND (approval_id IS NOT NULL OR state = 'needs_approval')))
) STRICT;

CREATE TABLE automation_run (
  id            TEXT PRIMARY KEY,
  automation_id TEXT NOT NULL REFERENCES automation(id),
  due_at        TEXT NOT NULL,
  outcome       TEXT NOT NULL CHECK (outcome IN ('ok','failed','skipped_missed','stopped_budget','stopped_plan_changed','stopped_offline','running')),
  task_run_id   TEXT REFERENCES task_run(id),
  cost_usd      REAL NOT NULL DEFAULT 0 CHECK (cost_usd >= 0),
  summary_json  TEXT,
  started_at    TEXT NOT NULL,
  finished_at   TEXT
) STRICT;
CREATE INDEX automation_run_by_automation ON automation_run(automation_id, due_at);
