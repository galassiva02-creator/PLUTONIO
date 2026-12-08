-- PLUTONIO — migrazione 0006: orchestratore (Fase 6, blueprint §9).
-- Le migrazioni 0001–0005 non vengono modificate. Orari in UTC ISO-8601.
-- Schemi: capability-profile, task-plan, task-run, task-step-event, task-result.

-- ---------- Profili di capacità (master §7.1) ----------
-- Vocabolario delle capacità (canonical-data-model: Capability).
CREATE TABLE capability (
  key          TEXT PRIMARY KEY CHECK (key GLOB '[a-z]*.[a-z]*' AND key NOT GLOB '*[^a-z_.]*' AND length(key) <= 80),
  description  TEXT,
  created_at   TEXT NOT NULL
) STRICT;

-- Collegamento componente ↔ capacità (canonical-data-model: ComponentCapability).
-- origin: declared (dai file), inferred (dal modello, con confidenza), user (corretto da Valerio).
CREATE TABLE component_capability (
  version_id   TEXT NOT NULL REFERENCES component_version(id),
  capability   TEXT NOT NULL REFERENCES capability(key),
  direction    TEXT NOT NULL CHECK (direction IN ('provides','requires')),
  origin       TEXT NOT NULL CHECK (origin IN ('declared','inferred','user')),
  confidence   REAL CHECK (confidence IS NULL OR (confidence >= 0 AND confidence <= 1)),
  evidence     TEXT,
  present      INTEGER NOT NULL DEFAULT 1 CHECK (present IN (0,1)),   -- 0: tolta da Valerio (solo origin user)
  recorded_at  TEXT NOT NULL,
  PRIMARY KEY (version_id, capability, direction),
  CHECK (present = 1 OR origin = 'user'),
  CHECK ((origin = 'inferred') = (confidence IS NOT NULL))        -- invariante 7: le deduzioni sono marcate
) STRICT;
CREATE INDEX component_capability_key ON component_capability(capability, direction);

-- Profilo calcolato per versione (schema capability-profile), rigenerabile.
CREATE TABLE capability_profile (
  version_id    TEXT PRIMARY KEY REFERENCES component_version(id),
  profile_json  TEXT NOT NULL,
  eligible      INTEGER NOT NULL CHECK (eligible IN (0,1)),
  computed_at   TEXT NOT NULL
) STRICT;

-- Un profilo è ammesso ai piani solo se la versione è approvata e senza parti eseguibili.
CREATE TRIGGER capability_profile_eligible_insert BEFORE INSERT ON capability_profile
WHEN NEW.eligible = 1
BEGIN
  SELECT RAISE(ABORT, 'component_not_eligible')
  WHERE NOT EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id
                      AND v.state IN ('approved','restricted') AND v.has_executable_surface = 0);
END;
CREATE TRIGGER capability_profile_eligible_update BEFORE UPDATE ON capability_profile
WHEN NEW.eligible = 1
BEGIN
  SELECT RAISE(ABORT, 'component_not_eligible')
  WHERE NOT EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id
                      AND v.state IN ('approved','restricted') AND v.has_executable_surface = 0);
END;

-- ---------- Consenso per progetto (blueprint §2 «Dati che escono dal PC») ----------
CREATE TABLE project_consent (
  project_id   TEXT PRIMARY KEY REFERENCES project(id),
  granted_at   TEXT NOT NULL,
  revoked_at   TEXT,
  excluded_json TEXT NOT NULL DEFAULT '[]'                        -- file esclusi dalla copia di lavoro
) STRICT;

-- ---------- Compiti ----------
-- Piano (schema task-plan). Immutabile: un piano diverso è un piano nuovo.
CREATE TABLE task_plan (
  id                 TEXT PRIMARY KEY,
  project_id         TEXT NOT NULL REFERENCES project(id),
  plan_json          TEXT NOT NULL,
  plan_hash          TEXT NOT NULL CHECK (plan_hash LIKE 'sha256:%'),
  writes             INTEGER NOT NULL CHECK (writes IN (0,1)),
  estimated_cost_usd REAL NOT NULL CHECK (estimated_cost_usd >= 0),
  needs_confirmation INTEGER NOT NULL CHECK (needs_confirmation IN (0,1)),
  created_at         TEXT NOT NULL,
  expires_at         TEXT NOT NULL
) STRICT;
CREATE INDEX task_plan_project ON task_plan(project_id);
CREATE TRIGGER task_plan_immutable BEFORE UPDATE ON task_plan
BEGIN SELECT RAISE(ABORT, 'task_plan is immutable'); END;

-- Componenti usati da ciascun passo: solo versioni con profilo ammesso (T-23 per l'orchestratore).
CREATE TABLE task_plan_component (
  plan_id     TEXT NOT NULL REFERENCES task_plan(id),
  step_id     TEXT NOT NULL CHECK (step_id GLOB 's[0-9]*' AND length(step_id) <= 3),
  version_id  TEXT NOT NULL REFERENCES component_version(id),
  kind        TEXT NOT NULL CHECK (kind IN ('skill','agent','command')),
  invoke_as   TEXT NOT NULL,
  PRIMARY KEY (plan_id, step_id, version_id)
) STRICT;
CREATE TRIGGER task_plan_component_eligible BEFORE INSERT ON task_plan_component
BEGIN
  SELECT RAISE(ABORT, 'component_not_eligible')
  WHERE NOT EXISTS (SELECT 1 FROM capability_profile p WHERE p.version_id = NEW.version_id AND p.eligible = 1)
     OR NOT EXISTS (SELECT 1 FROM component_version v WHERE v.id = NEW.version_id
                      AND v.state IN ('approved','restricted') AND v.has_executable_surface = 0);
END;

-- Esecuzione di un piano (schema task-run; canonical-data-model Run).
CREATE TABLE task_run (
  id             TEXT PRIMARY KEY,
  plan_id        TEXT NOT NULL UNIQUE REFERENCES task_plan(id),
  project_id     TEXT NOT NULL REFERENCES project(id),
  state          TEXT NOT NULL DEFAULT 'queued' CHECK (state IN (
                   'queued','planned','awaiting_approval','running','verifying','succeeded','failed','cancelled')),
  changes_state  TEXT NOT NULL DEFAULT 'none' CHECK (changes_state IN ('none','changes_ready','applied','discarded','reverted')),
  approval_id    TEXT REFERENCES approval(id),
  workdir_path   TEXT,                                            -- copia di lavoro, relativa alla cartella dati
  cost_usd_total REAL NOT NULL DEFAULT 0 CHECK (cost_usd_total >= 0),
  result_json    TEXT,                                            -- schema task-result
  error_json     TEXT,
  created_at     TEXT NOT NULL,
  started_at     TEXT,
  finished_at    TEXT,
  CHECK (state <> 'failed' OR error_json IS NOT NULL),
  CHECK (changes_state = 'none' OR state IN ('succeeded','failed','cancelled')),
  CHECK (workdir_path IS NULL OR (workdir_path NOT LIKE '/%' AND workdir_path NOT LIKE '%..%' AND workdir_path NOT LIKE '_:%'))
) STRICT;
CREATE INDEX task_run_state ON task_run(state);

CREATE TABLE task_run_state_transition (
  from_state TEXT NOT NULL,
  to_state   TEXT NOT NULL,
  PRIMARY KEY (from_state, to_state)
) STRICT, WITHOUT ROWID;
INSERT INTO task_run_state_transition VALUES
  ('queued','planned'), ('planned','awaiting_approval'), ('planned','running'), ('awaiting_approval','running'),
  ('running','verifying'), ('verifying','succeeded'), ('verifying','failed'), ('running','failed'),
  ('queued','failed'), ('planned','failed'), ('awaiting_approval','failed'),
  ('queued','cancelled'), ('planned','cancelled'), ('awaiting_approval','cancelled'), ('running','cancelled'), ('verifying','cancelled');

CREATE TABLE task_run_changes_transition (
  from_state TEXT NOT NULL,
  to_state   TEXT NOT NULL,
  PRIMARY KEY (from_state, to_state)
) STRICT, WITHOUT ROWID;
INSERT INTO task_run_changes_transition VALUES
  ('none','changes_ready'), ('changes_ready','applied'), ('changes_ready','discarded'), ('applied','reverted');

CREATE TRIGGER task_run_transition BEFORE UPDATE OF state ON task_run
WHEN NEW.state IS NOT OLD.state
BEGIN
  SELECT RAISE(ABORT, 'invalid_transition')
  WHERE NOT EXISTS (SELECT 1 FROM task_run_state_transition WHERE from_state = OLD.state AND to_state = NEW.state);
  -- Si parte solo con un'approvazione dell'utente legata all'impronta del piano.
  SELECT RAISE(ABORT, 'approval_required')
  WHERE NEW.state = 'running'
    AND NOT EXISTS (SELECT 1 FROM approval a JOIN task_plan p ON p.id = NEW.plan_id
                    WHERE a.id = NEW.approval_id AND a.subject_type = 'task_plan'
                      AND a.subject_id = p.id AND a.plan_hash = p.plan_hash
                      AND a.decision = 'approved' AND a.decided_by = 'user');
  -- Primo compito su un progetto: serve il consenso valido all'invio dei file.
  SELECT RAISE(ABORT, 'project_consent_required')
  WHERE NEW.state = 'running'
    AND NOT EXISTS (SELECT 1 FROM project_consent c WHERE c.project_id = NEW.project_id AND c.revoked_at IS NULL);
  -- Riuscito solo se ogni passo è passato (T-18).
  SELECT RAISE(ABORT, 'steps_not_passed')
  WHERE NEW.state = 'succeeded'
    AND (NOT EXISTS (SELECT 1 FROM task_step s WHERE s.run_id = NEW.id)
         OR EXISTS (SELECT 1 FROM task_step s WHERE s.run_id = NEW.id AND s.state <> 'passed'));
END;

CREATE TRIGGER task_run_changes BEFORE UPDATE OF changes_state ON task_run
WHEN NEW.changes_state IS NOT OLD.changes_state
BEGIN
  SELECT RAISE(ABORT, 'invalid_transition')
  WHERE NOT EXISTS (SELECT 1 FROM task_run_changes_transition WHERE from_state = OLD.changes_state AND to_state = NEW.changes_state);
  -- Applica solo con copia di sicurezza verificata di ogni file che sovrascrive o cancella.
  SELECT RAISE(ABORT, 'backup_required')
  WHERE NEW.changes_state = 'applied'
    AND EXISTS (SELECT 1 FROM task_change c WHERE c.run_id = NEW.id AND c.change IN ('modified','deleted')
                  AND c.backup_verified = 0);
  -- Applica solo con conferma esplicita dell'utente (blueprint §6), mai dal solo profilo.
  SELECT RAISE(ABORT, 'apply_confirmation_required')
  WHERE NEW.changes_state = 'applied'
    AND NOT EXISTS (SELECT 1 FROM approval a WHERE a.subject_type = 'task_changes' AND a.subject_id = NEW.id
                      AND a.decision = 'approved' AND a.decided_by = 'user' AND a.conditions IS NOT 'autonomy_profile');
END;

-- Un'approvazione di un piano si usa una volta sola.
CREATE TRIGGER task_run_approval_single_use BEFORE UPDATE OF approval_id ON task_run
WHEN NEW.approval_id IS NOT NULL AND NEW.approval_id IS NOT OLD.approval_id
BEGIN
  SELECT RAISE(ABORT, 'approval_already_used')
  WHERE EXISTS (SELECT 1 FROM task_run r WHERE r.approval_id = NEW.approval_id AND r.id <> NEW.id);
END;

-- Passo del grafo.
CREATE TABLE task_step (
  run_id       TEXT NOT NULL REFERENCES task_run(id),
  step_id      TEXT NOT NULL CHECK (step_id GLOB 's[0-9]*' AND length(step_id) <= 3),
  mode         TEXT NOT NULL CHECK (mode IN ('read','write')),
  tools_json   TEXT NOT NULL,                                     -- strumenti concessi, dal piano
  state        TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','running','verifying','passed','failed','blocked_by_guard','cancelled')),
  attempts     INTEGER NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 3),
  session_id   TEXT,
  cost_usd     REAL CHECK (cost_usd IS NULL OR cost_usd >= 0),
  turns        INTEGER,
  duration_ms  INTEGER,
  error        TEXT,
  output_text  TEXT,                                             -- risposta finale del passo, mascherata
  PRIMARY KEY (run_id, step_id),
  -- Nessuno strumento che esegue comandi o va in rete (blueprint §2).
  CHECK (tools_json NOT LIKE '%Bash%' AND tools_json NOT LIKE '%PowerShell%' AND tools_json NOT LIKE '%Web%' AND tools_json NOT LIKE '%mcp__%'),
  CHECK (mode = 'write' OR (tools_json NOT LIKE '%"Edit"%' AND tools_json NOT LIKE '%"Write"%')),
  CHECK (state NOT IN ('failed','blocked_by_guard') OR error IS NOT NULL)
) STRICT;

CREATE TABLE task_step_state_transition (
  from_state TEXT NOT NULL,
  to_state   TEXT NOT NULL,
  PRIMARY KEY (from_state, to_state)
) STRICT, WITHOUT ROWID;
INSERT INTO task_step_state_transition VALUES
  ('pending','running'), ('running','verifying'), ('verifying','passed'), ('verifying','failed'),
  ('running','failed'), ('running','blocked_by_guard'), ('verifying','blocked_by_guard'),
  ('pending','cancelled'), ('running','cancelled'), ('verifying','cancelled'), ('failed','running');

CREATE TRIGGER task_step_transition BEFORE UPDATE OF state ON task_step
WHEN NEW.state IS NOT OLD.state
BEGIN
  SELECT RAISE(ABORT, 'invalid_transition')
  WHERE NOT EXISTS (SELECT 1 FROM task_step_state_transition WHERE from_state = OLD.state AND to_state = NEW.state);
  SELECT RAISE(ABORT, 'run_not_running')
  WHERE NEW.state = 'running'
    AND NOT EXISTS (SELECT 1 FROM task_run r WHERE r.id = NEW.run_id AND r.state = 'running');
  -- Un passo con verifica passa solo con un verdetto «pass» registrato.
  SELECT RAISE(ABORT, 'verification_required')
  WHERE NEW.state = 'passed'
    AND NOT EXISTS (SELECT 1 FROM task_verification v WHERE v.run_id = NEW.run_id AND v.step_id = NEW.step_id AND v.verdict = 'pass')
    OR (NEW.state = 'passed' AND EXISTS (SELECT 1 FROM task_verification v
          WHERE v.run_id = NEW.run_id AND v.step_id = NEW.step_id AND v.verdict <> 'pass'));
END;

-- Eventi registrati durante un passo (schema task-step-event), già mascherati.
CREATE TABLE task_event (
  run_id     TEXT NOT NULL REFERENCES task_run(id),
  step_id    TEXT NOT NULL,
  seq        INTEGER NOT NULL CHECK (seq >= 0),
  at         TEXT NOT NULL,
  kind       TEXT NOT NULL CHECK (kind IN ('session_started','init_checked','tool_used','skill_used','agent_used',
                 'permission_denied','guard_violation','limit_reached','session_ended','verification')),
  event_json TEXT NOT NULL,
  PRIMARY KEY (run_id, step_id, seq)
) STRICT;
CREATE TRIGGER task_event_append_only_u BEFORE UPDATE ON task_event
BEGIN SELECT RAISE(ABORT, 'task_event is append-only'); END;
CREATE TRIGGER task_event_append_only_d BEFORE DELETE ON task_event
BEGIN SELECT RAISE(ABORT, 'task_event is append-only'); END;

-- Verifiche di un passo: controlli fissi o controllore indipendente.
CREATE TABLE task_verification (
  run_id     TEXT NOT NULL REFERENCES task_run(id),
  step_id    TEXT NOT NULL,
  method     TEXT NOT NULL CHECK (method IN ('model','fixed')),
  verdict    TEXT NOT NULL CHECK (verdict IN ('pass','fail','unknown')),
  notes      TEXT,
  session_id TEXT,
  at         TEXT NOT NULL,
  PRIMARY KEY (run_id, step_id, method),
  FOREIGN KEY (run_id, step_id) REFERENCES task_step(run_id, step_id)
) STRICT;

-- File cambiati nella copia di lavoro, e il loro destino nel progetto vero.
CREATE TABLE task_change (
  run_id          TEXT NOT NULL REFERENCES task_run(id),
  path            TEXT NOT NULL CHECK (length(path) > 0 AND path NOT LIKE '/%' AND path NOT LIKE '_:%'
                                       AND path NOT LIKE '%\%' AND path <> '..' AND path NOT LIKE '../%'
                                       AND path NOT LIKE '%/../%' AND path NOT LIKE '%/..'),
  change          TEXT NOT NULL CHECK (change IN ('added','modified','deleted')),
  sha_before      TEXT CHECK (sha_before IS NULL OR sha_before LIKE 'sha256:%'),
  sha_after       TEXT CHECK (sha_after IS NULL OR sha_after LIKE 'sha256:%'),
  backup_path     TEXT,                                           -- copia dell'originale, relativa alla cartella dati
  backup_verified INTEGER NOT NULL DEFAULT 0 CHECK (backup_verified IN (0,1)),
  PRIMARY KEY (run_id, path),
  CHECK ((change = 'added') = (sha_before IS NULL)),
  CHECK ((change = 'deleted') = (sha_after IS NULL)),
  CHECK (backup_verified = 0 OR backup_path IS NOT NULL)
) STRICT;

-- Impostazioni dei compiti (centro di controllo, blueprint Fase 6 §3): limiti predefiniti e modello.
CREATE TABLE task_setting (
  key        TEXT PRIMARY KEY CHECK (key IN ('limits','model')),
  value      TEXT NOT NULL,
  updated_at TEXT NOT NULL
) STRICT, WITHOUT ROWID;
