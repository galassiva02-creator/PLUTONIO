# Modello dati canonico — PLUTONIO

**Versione dello schema:** 0.1 (bozza) · **Data:** 7 dicembre 2026 · **Stato:** proposta di discovery, da approvare.
**Fonte:** master v0.3 §4.3, §20, §21.2, §21.3, §22.1, §24.

Il modello canonico è indipendente da Claude Code e da qualsiasi altro runtime. Gli adapter traducono da e verso i formati esterni. Questo documento è la specifica logica; lo schema SQL e i JSON Schema eseguibili si scrivono in Fase 1, dopo l'approvazione, partendo da qui.

## 1. Regole generali

1. **Identificatori:** ogni entità ha un `id` stabile (ULID) generato da Plutonio. Gli identificatori esterni (URL, nome del plugin) sono attributi, non chiavi.
2. **Tre valori per i fatti incerti:** un campo può essere *noto*, `unknown` (non rilevato) o `not_applicable`. Non si usa mai un valore plausibile al posto di `unknown`.
3. **Origine di ogni dato:** ogni attributo descrittivo rilevante porta `origin` ∈ {`extracted` (letto dalla fonte), `declared` (dichiarato dall'autore), `inferred` (dedotto da Plutonio), `user` (inserito dall'utente)}. I dati `inferred` hanno `method`, `confidence` (0–1) e `rationale`.
4. **Immutabilità delle versioni:** una `ComponentVersion` non si modifica. Un cambiamento del contenuto crea una nuova versione.
5. **Tempo:** tutti i timestamp in UTC, formato ISO 8601.
6. **Hash:** SHA-256, con prefisso `sha256:`.
7. **Cancellazione:** logica (campo `archived_at`), salvo richiesta esplicita dell'utente; l'audit log non si cancella.
8. **Confine di progetto:** ogni dato di conoscenza ha `project_id`; `NULL` significa "globale", ed è ammesso solo per catalogo e policy, mai per la memoria.

## 2. Vocabolari controllati

**`component_type` (asse tecnico, uno solo):** `skill`, `rule_context`, `agent`, `plugin`, `mcp_server`, `hook`, `command`, `workflow`, `cli_tool`, `framework_sdk`, `connector_service`, `runtime_host`, `model`, `documentation`, `output_style`, `lsp_server`, `monitor`, `executable`, `unknown`.

> Gli ultimi quattro tipi prima di `unknown` non sono nel master: sono stati aggiunti perché la documentazione ufficiale di Claude Code (letta il 7 dicembre 2026) li prevede come componenti di un plugin (stili di output, server LSP, monitor in background, eseguibili in `bin/`). Vanno riconosciuti almeno per poterne segnalare il rischio.

**`functional_role` (asse funzionale, uno o più):** `agent_harness`, `cross_cutting`, `domain`, `host_specific`, `integration`. Ogni ruolo può avere etichette libere di dominio (`ui_ux`, `security`, `marketing`…).

**`portability`:** `host_specific`, `cross_agent`, `multi_host_declared`, `unknown`.

**`trust_level`:** `untrusted` (predefinito), `reviewed`, `trusted_source`, `generated_by_plutonio`. Il livello non sostituisce mai l'approvazione.

**`permission.action`:** `read`, `write`, `execute`, `network`, `secrets`, `account`, `admin`.
**`permission.scope`:** `workspace`, `project`, `user_config`, `system`, `domain:<nome>`.

## 3. Entità

### 3.1 Catalogo

| Entità | Scopo | Campi principali |
|---|---|---|
| **SourceRepository** | Fonte esterna | `id`, `kind` (github, git, local_dir, archive, generated), `url`, `owner`, `name`, `default_branch`, `declared_license` (SPDX o `unknown`), `is_archived`, `is_fork`, `first_seen_at`, `last_checked_at` |
| **RepositoryMetricSnapshot** | Metriche dinamiche, mai sovrascritte | `repository_id`, `captured_at`, `source` (per esempio "GitHub Search API"), `stars`, `forks`, `open_issues`, `last_push_at` |
| **Import** | Un'operazione di importazione | `id`, `repository_id`, `commit_sha`, `ref`, `tree_hash`, `imported_at`, `importer_version`, `scripts_executed` (sempre `false`), `file_count`, `total_bytes` |
| **FileEntry** | Inventario dei file | `import_id`, `path`, `sha256`, `size`, `kind` (text, binary, script, manifest, license, symlink), `is_executable`, `blob_ref` (archivio per contenuto) |
| **Component** | Identità stabile di un componente | `id`, `slug`, `name`, `component_type`, `functional_roles[]`, `portability`, `source_repository_id`, `path_in_source`, `parent_component_id` (per esempio la skill dentro un plugin), `origin_kind` (imported, derived, generated) |
| **ComponentVersion** | Contenuto in un momento preciso | `id`, `component_id`, `import_id`, `content_hash`, `declared_version`, `description`, `purpose`, `triggers[]`, `inputs[]`, `outputs[]`, `supported_hosts[]`, `supported_os[]`, `runtime_requirements[]`, `network_domains[]`, `license` (SPDX o `unknown`), `license_evidence` (percorso del file e riga), `license_scope` (repository, component, file), `host_extras` (campi specifici dell'host, in JSON) |
| **Dependency** | Dipendenza dichiarata o rilevata | `from_version_id`, `kind` (component, package, binary, service, runtime), `name`, `version_constraint`, `pinned` (bool), `optional`, `origin` |
| **Capability** | Capacità atomica | `id`, `key` (per esempio `review.project`), `description`, `inputs`, `outputs`, `conditions` |
| **ComponentCapability** | Collegamento | `version_id`, `capability_id`, `direction` (provides, requires), `origin` |
| **PermissionRequirement** | Permesso richiesto | `version_id`, `scope`, `action`, `required`, `reason`, `evidence` (file e riga), `origin` |
| **ExecutableSurface** | Tutto ciò che può eseguire codice | `version_id`, `kind` (hook, script, mcp_command, monitor, bin, install_script, package_lifecycle), `event` (per gli hook), `command`, `file_path`, `pinned` (bool), `fetches_from_network` (true, false, unknown) |

### 3.2 Analisi e approvazione

| Entità | Scopo | Campi principali |
|---|---|---|
| **AnalysisRun** | Un'esecuzione dell'auditor | `id`, `version_id`, `analyzer`, `analyzer_version`, `started_at`, `finished_at`, `outcome` (compatible, compatible_with_conditions, redundant, conflicting, unverifiable, blocked), `limits` (che cosa non è stato controllato) |
| **Finding** | Evidenza | `id`, `analysis_run_id`, `category` (format, dependency, license, security, semantic, compatibility), `severity` (info, low, medium, high, blocking), `title`, `explanation`, `evidence` (file, riga, estratto mascherato), `status` (open, accepted_risk, resolved, false_positive), `reviewed_by` |
| **Approval** | Decisione esplicita dell'utente | `id`, `subject_type`, `subject_id`, `plan_hash` (il piano approvato è immutabile), `decision` (approved, restricted, rejected), `conditions`, `decided_by`, `decided_at`, `expires_at` |

### 3.3 Pacchetti e installazione

| Entità | Scopo | Campi principali |
|---|---|---|
| **Package** | Insieme versionato di componenti | `id`, `name`, `description`, `author`, `origin_kind` (composed, generated, hybrid) |
| **PackageVersion** | Manifest canonico (§21.2 del master) | `id`, `package_id`, `version`, `components[]` (riferimento a `ComponentVersion` + hash), `target_runtimes[]`, `dependencies[]`, `capabilities`, `permissions[]` con motivazione, `install_steps[]` e `remove_steps[]` dichiarativi, `health_checks[]`, `license`, `redistribution_notes`, `manifest_hash` |
| **Runtime** | Host rilevato | `id`, `host` (per esempio `claude-code`), `version`, `os`, `executable_path`, `config_paths` (user, project), `detected_at`, `consent_ref` |
| **Adapter** | Implementazione del contratto | `id`, `host`, `adapter_version`, `supported_operations{}` (ognuna: supported, unsupported, experimental), `supported_component_types[]` |
| **InstallPlan** | Piano, generato senza modificare nulla | `id`, `package_version_id`, `runtime_id`, `scope` (user, project, local), `operations[]` (create, modify, delete, run_command), `preview_diff`, `required_approvals[]`, `plan_hash` |
| **Installation** | Installazione effettiva | `id`, `plan_id`, `state`, `started_at`, `finished_at`, `approval_id`, `health_result` |
| **OwnedFile** | Manifest dei file posseduti (§22.1) | `installation_id`, `path`, `operation` (created, modified), `sha256_after`, `backup_ref`, `sha256_before` |
| **Backup** | Copia ripristinabile | `id`, `installation_id`, `created_at`, `items[]` (percorso, hash, blob), `verified` |

### 3.4 Progetti, policy, esecuzione

| Entità | Scopo | Campi principali |
|---|---|---|
| **Project** | Contesto di lavoro | `id`, `name`, `root_path`, `autonomy_profile` (eredita dal globale se assente), `created_at` |
| **Policy** | Regola | `id`, `scope` (global, project, runtime), `rule`, `effect` (allow, ask, deny), `priority`; la più restrittiva prevale |
| **PermissionGrant** | Autorizzazione concessa | `id`, `subject` (component, package, agent), `action`, `resource`, `scope`, `granted_by`, `granted_at`, `expires_at`, `revoked_at` |
| **Workflow / Task / Run** | Orchestrazione (Fase 6) | Definiti ora solo come segnaposto: `Run` ha `state`, `plan_hash`, `log_ref`, `evidence[]` |
| **AuditEvent** | Registro non modificabile | `id`, `at`, `actor` (user, plutonio, adapter), `action`, `subject`, `outcome`, `details` (mascherati), `prev_event_hash` (catena di hash) |

### 3.5 Second Brain

| Entità | Scopo | Campi principali |
|---|---|---|
| **KnowledgeItem** | Documento, decisione, SOP, nota, incidente, lezione, ipotesi | `id`, `project_id`, `kind`, `title`, `epistemic_status` (verified_fact, source_claim, inference, hypothesis, preference, approved_decision), `access_level`, `source_ref`, `created_at`, `state` (proposed, under_review, approved, published, archived) |
| **KnowledgeVersion** | Storia | `item_id`, `version`, `content_ref` (archivio per contenuto), `sha256`, `author`, `created_at`, `supersedes` |
| **Chunk** | Unità di ricerca | `version_id`, `ordinal`, `section`, `line_start`, `line_end`, `text` (indicizzato in FTS5); gli embedding, quando ci saranno, stanno in una tabella separata con `provider` e `model` |
| **KnowledgeEdge** | Relazione tipizzata | `id`, `type`, `from_ref`, `to_ref`, `project_id`, `origin`, `confidence`, `method`, `verification_state`, `created_at` |


### 3.6 Ecosistema e primo avvio (Fase 9, progettato, non implementato)

| Entità | Scopo | Campi principali |
|---|---|---|
| `Device` | Questo PC | `id`, `name`, `public_key_fingerprint`, `created_at` |
| `Ecosystem` | Ecosistema condiviso tra i PC | `id`, `name`, `founder_device_id`, `shared_location` (cartella o file), `created_at` |
| `EcosystemMember` | PC accettato | `ecosystem_id`, `device_id`, `public_key`, `accepted_at`, `revoked_at` |
| `EcosystemChange` | Cambio di configurazione firmato | `device_id`, `seq`, `kind`, `payload`, `signature`, `applied_at` |
| `ExpectedComponent` | Voce prevista (dalla base o dall'ecosistema) | `source_url`, `commit`, `technical_type`, `functional_role`, `requirements`, `claude_compat`, `install_mode`, `license`, `readiness`, `component_id` (se nel catalogo) |
| `SetupRun` / `SetupStep` | Giro del primo avvio | `step`, `outcome` (`ok`, `todo`, `impossible`), `reason`, `actions` |

Stati di preparazione (`readiness`): `da_importare → da_verificare → da_installare → da_configurare → pronto`; fuori percorso `solo_riferimento`, `escluso`. `pronto` è calcolato su ogni PC da `Installation` e controllo di salute, mai copiato dalla base o da un altro PC.

## 4. Relazioni

Tipi ammessi (dal §20.3 del master): `contains`, `depends_on`, `requires_capability`, `provides_capability`, `conflicts_with`, `duplicates`, `supersedes`, `compatible_with`, `installed_in`, `generated_from`, `derived_from`, `verified_by`, `approved_by`, `used_by_project`, `resolves`, `learned_from`.

Ogni relazione ha: `id`, `type`, `from`, `to`, `origin`, `created_at`, `verification_state` (unverified, verified, rejected). Se `origin = inferred`: anche `confidence` e `method`.

Le relazioni strutturali (`contains`, `depends_on`, `installed_in`) sono tabelle dedicate con vincoli; quelle semantiche (`duplicates`, `conflicts_with`, `resolves`…) stanno nella tabella generica degli archi.

## 5. Stati e transizioni

**Componente (per versione):**
`discovered → imported → parsed → analyzing → reviewed → approved | restricted | rejected`

**Installazione:**
`planned → awaiting_approval → staging → validating → applying → health_check → installed`
In errore: `failed → rollback_pending → rolled_back | recovery_required`.
Dopo: `installed → disabled → installed`, `installed → removing → removed`.

**Run:** `queued → planned → awaiting_approval → running → verifying → succeeded | failed | cancelled`.

**Lezione (Second Brain):** `proposed → repeatability_check → under_review → approved → published`.

Vincoli (da far rispettare nel codice e nel database):

1. Nessuna transizione salta uno stato obbligatorio. Esempio: `approved` è raggiungibile solo da `reviewed`, e solo con un'`Approval` valida.
2. `applying` richiede un `InstallPlan` il cui `plan_hash` coincide con quello dell'`Approval`. Se il piano cambia, l'approvazione decade.
3. `applying` richiede un `Backup` con `verified = true`.
4. Un `ComponentVersion` con un `Finding` di severità `blocking` aperto non può diventare `approved`.
5. Una nuova `ComponentVersion` parte sempre da `imported`, anche se la versione precedente era approvata.
6. Ogni transizione scrive un `AuditEvent`.
7. Solo l'attore `user` può creare un'`Approval`.

## 6. Invarianti verificabili

| # | Invariante | Test |
|---|---|---|
| I-1 | `Import.scripts_executed` è sempre `false` | T-01 |
| I-2 | Nessun campo descrittivo è valorizzato senza `origin` | T-06 |
| I-3 | Nessuna `Installation` in stato `installed` senza `OwnedFile` e `Backup` | T-09, T-10 |
| I-4 | La rimozione tocca solo percorsi presenti in `OwnedFile` con hash invariato | T-11 |
| I-5 | Nessuna query di conoscenza restituisce righe con `project_id` diverso da quello autorizzato | T-15 |
| I-6 | Nessun valore che corrisponde a un segreto noto compare in `AuditEvent.details` o nei report | T-14 |
| I-7 | Le metriche di popolarità non compaiono in nessuna regola di approvazione | T-20 |

## 7. Esempio (illustrativo, non normativo)

```json
{
  "schema_version": "0.1",
  "id": "01JEXAMPLE0000000000000000",
  "slug": "project-review",
  "name": "Project Review Skill",
  "component_type": "skill",
  "functional_roles": ["cross_cutting"],
  "portability": "cross_agent",
  "origin_kind": "generated",
  "version": {
    "content_hash": "sha256:…",
    "description": {"value": "Analizza un progetto e propone miglioramenti", "origin": "user"},
    "supported_hosts": [{"value": "claude-code", "origin": "declared"}],
    "supported_os": "unknown",
    "license": {"value": "unknown", "evidence": null, "scope": "component"},
    "capabilities": {"provides": ["review.project"], "requires": ["filesystem.read.workspace"]},
    "permissions": [{"scope": "workspace", "action": "read", "required": true, "reason": "Legge i file del progetto"}],
    "executable_surfaces": []
  },
  "state": "imported",
  "trust_level": "generated_by_plutonio"
}
```

## 8. Migrazioni e versionamento dello schema

- Lo schema ha una versione (`schema_version`) salvata nel database e in ogni file esportato.
- Migrazioni numerate, applicate in transazione, precedute da backup automatico del file di database.
- Regola di compatibilità: i file esportati con una versione minore precedente restano leggibili; un cambio incompatibile incrementa la versione maggiore e fornisce un convertitore.
- Ogni schema JSON ha casi di prova validi e non validi (§21.3 e §26.2 del master).

## 9. Punti aperti

1. **Granularità delle licenze.** Caso reale trovato oggi: `anthropics/skills` non ha una licenza a livello di repository, ma un file `LICENSE.txt` dentro ogni skill. Il campo `license_scope` nasce da qui; va verificato su altri repository.
2. **Componenti duplicati per host.** Caso reale: `DietrichGebert/ponytail` contiene le stesse 6 skill in `skills/` e in `.openclaw/skills/`. Serve una regola per riconoscere le copie per host come un solo componente con più destinazioni.
3. **Dimensione.** Caso reale: `affaan-m/ECC` contiene 1.089 `SKILL.md`, 311 agent e 454 command. L'import deve reggere questi volumi senza bloccare l'interfaccia.
4. **Chiave delle capacità.** Il vocabolario delle `Capability` (per esempio `review.project`) va definito con pochi esempi reali prima di generalizzare.
