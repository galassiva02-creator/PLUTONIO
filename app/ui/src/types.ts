// Tipi delle risposte del core. La fonte è il codice Rust in app/core; le prove end-to-end
// (app/ui/e2e) girano contro il core vero, quindi una differenza qui fa fallire una prova.

export type ErrorCode =
  | "validation_failed" | "not_found" | "conflict" | "invalid_transition" | "approval_required"
  | "approval_mismatch" | "schema_too_new" | "migration_failed" | "backup_failed" | "backup_unverified"
  | "storage_error" | "io_denied" | "internal"
  | "network_unavailable" | "rate_limited" | "source_not_found" | "archive_invalid" | "limit_exceeded"
  | "source_unreadable" | "cancelled"
  | "decision_blocked" | "audit_missing" | "audit_stale"
  | "model_unavailable" | "model_failed";

export interface AppError {
  code: ErrorCode;
  message: string;
  details: Record<string, unknown>;
  retryable: boolean;
}

export type Profile = "assisted" | "balanced" | "controlled_autonomy";
export type Origin = "extracted" | "declared" | "inferred" | "user";

export interface AppStatus {
  core_version: string;
  schema_version: number;
  data_dir: string;
  components: number;
  projects: number;
  audit_events: number;
  last_backup_at: string | null;
  warnings: string[];
}

export interface ComponentSummary {
  id: string;
  slug: string;
  name: string;
  component_type: string;
  portability: string;
  functional_roles: string[];
  description: string;
  license: string;
  hosts: string[];
  state: string;
  trust_level: string;
  has_executable_surface: boolean;
  archived: boolean;
  audit_outcome: Outcome | null;
  audit_stale: boolean;
}

export interface SearchResult {
  total: number;
  items: ComponentSummary[];
}

export interface Filters {
  component_type?: string[];
  state?: string[];
  portability?: string[];
  functional_role?: string[];
  host?: string[];
  license?: string[];
  has_executable_surface?: boolean;
  include_archived?: boolean;
  source_repository_id?: string;
  audit_outcome?: string[];
  decision?: string[];
}

export interface Attributed {
  value: string;
  origin: Origin;
  confidence?: number;
  method?: string;
  rationale?: string;
}

export interface Permission {
  scope: string;
  action: string;
  required: boolean;
  reason: string;
  evidence?: string;
  origin?: Origin;
}

export interface ExecutableSurface {
  kind: string;
  event?: string;
  command?: string;
  file_path?: string;
  pinned: boolean | string;
  fetches_from_network: boolean | string;
}

export interface ComponentRecord {
  id: string;
  slug: string;
  name: string;
  component_type: string;
  functional_roles: string[];
  domain_tags?: string[];
  portability: string;
  origin_kind: string;
  source: { kind: string; repository_url: string | null; commit_sha: string | null; path: string | null; imported_at?: string };
  version: {
    content_hash: string;
    declared_version?: Attributed;
    description: Attributed;
    triggers?: Attributed[];
    supported_hosts: "unknown" | Attributed[];
    supported_os?: "unknown" | string[];
    license: { value: string; evidence: string | null; scope: string };
    permissions: Permission[];
    executable_surfaces: ExecutableSurface[];
    network_domains?: string[];
    host_extras?: { plutonio?: { type_rule?: string; portability_method?: string; roles_method?: string; importer?: string } } & Record<string, unknown>;
  };
  state: string;
  trust_level: string;
}

export interface ComponentDetail {
  id: string;
  version_id: string;
  state: string;
  trust_level: string;
  archived_at: string | null;
  created_at: string;
  version_count: number;
  record: ComponentRecord;
  functional_roles: string[];
  roles_origin: "imported" | "user";
  source_repository_id: string | null;
}

export interface LoadReport {
  total: number;
  accepted: number;
  unchanged: number;
  new_versions: number;
  downgraded: number;
  rejected: { index: number; id: string | null; reason: string }[];
}

export interface Project {
  id: string;
  name: string;
  root_path: string | null;
  autonomy_profile: Profile | null;
  created_at: string;
  archived_at: string | null;
}

export interface Settings {
  default_autonomy_profile: Profile;
  ui_language: string;
}

export interface Backup {
  id: string;
  file_name: string;
  kind: "manual" | "auto";
  label: string;
  created_at: string;
  schema_version: number;
  file_sha256: string;
  size: number;
  verified: boolean;
}

export interface PlanPreview {
  subject_type: string;
  subject_id: string;
  action: string;
  plan: { backup_created_at: string; replaces: string[]; keeps: string[]; safety_backup_first: boolean };
  plan_hash: string;
}

export interface Approval {
  id: string;
  decision: string;
  expires_at: string | null;
}

export interface AuditEvent {
  seq: number;
  id: string;
  at: string;
  actor: string;
  action: string;
  subject_type: string | null;
  subject_id: string | null;
  outcome: "ok" | "denied" | "failed";
  details: Record<string, unknown>;
}

export interface AuditPage {
  total: number;
  items: AuditEvent[];
}

export interface VerifyReport {
  intact: boolean;
  checked: number;
  first_broken_seq: number | null;
}

// ------------------------------------------------------------------ Fase 2: importazione

export type ImportSource =
  | { kind: "github"; repo: string; ref?: string }
  | { kind: "local_dir" | "archive"; path: string; declared_url?: string };

export interface DeclaredLicense {
  value: string;
  evidence: string | null;
  scope: string;
  origin: Origin;
}

export interface Metrics {
  observed_at: string;
  source: string;
  stars?: number | null;
  forks?: number | null;
  pushed_at?: string | null;
  archived?: boolean | null;
}

export interface ImportPreview {
  job_id: string;
  source: ImportSource;
  display_name: string;
  commit_sha: string;
  resolved_ref: string | null;
  file_count: number | "unknown";
  total_bytes: number | "unknown";
  declared_license: DeclaredLicense;
  metrics?: Metrics;
  warnings: string[];
  network_requests: number;
  already_imported?: boolean;
}

export interface ImportResult {
  job_id: string;
  import_id: string;
  repository_id: string;
  content_hash: string;
  file_count: number;
  total_bytes: number;
  skipped: { path: string; reason: string }[];
  components: Record<string, number>;
  versions_created: number;
  versions_unchanged: number;
  findings: Record<string, number>;
  executable_surfaces: number;
  scripts_executed: 0;
  duration_ms: number;
}

export interface ImportStatus {
  job_id: string;
  status: "previewed" | "running" | "completed" | "failed" | "cancelled";
  phase: string;
  done: number;
  total: number;
  preview: ImportPreview | null;
  result: ImportResult | null;
  error: AppError | null;
  cancel_requested?: boolean;
}

export interface SourceImport {
  id: string;
  commit_sha: string | null;
  imported_at: string;
  file_count: number | null;
  total_bytes: number | null;
  resolved_ref: string | null;
}

export interface SourceSummary {
  id: string;
  kind: "github" | "local_dir" | "archive" | string;
  url: string | null;
  display_name: string | null;
  declared_license: string;
  first_seen_at: string;
  last_checked_at: string | null;
  url_origin: string | null;
  component_count: number;
  import_count: number;
  last_import: (SourceImport & { content_hash: string | null; importer_version: string }) | null;
  metrics: Metrics | null;
}

export interface SourceDetail extends SourceSummary {
  imports: SourceImport[];
  metric_history: Metrics[];
  licenses: { scope: string; scope_path: string; value: string; evidence: string; origin: Origin; confidence: number | null; method: string | null }[];
  marketplace: { marketplace: string; plugin: string; source_type: string; source: unknown; fetched: boolean }[];
  component_types: { component_type: string; count: number }[];
}

export interface UpdateCheck {
  repository_id: string;
  repo: string;
  branch: string;
  imported_commit: string | null;
  current_commit: string;
  update_available: boolean;
  checked_at: string;
}

export interface ComponentFile {
  path: string;
  role: string;
  hash: string;
  size_bytes: number;
  is_text: boolean;
  stored: boolean;
}

export interface FileText {
  hash: string;
  size_bytes: number;
  is_text: boolean;
  stored: boolean;
  text: string | null;
  truncated: boolean;
}

export interface Finding {
  id: string;
  import_id: string;
  version_id: string | null;
  rule: string;
  severity: "info" | "low" | "medium" | "high";
  path: string | null;
  line: number | null;
  excerpt: string;
  message: string;
  status: "open" | "seen" | "false_positive";
  created_at: string;
  component_name: string | null;
  component_id: string | null;
}

export interface FindingPage {
  total: number;
  items: Finding[];
}

// ------------------------------------------------------------------ Fase 3: verifica

export type Outcome = "compatible" | "compatible_with_conditions" | "redundant" | "conflicting" | "not_verifiable" | "blocked";
export type Effect = "info" | "condition" | "redundant" | "conflict" | "not_verifiable" | "block";
export type Decision = "approved" | "restricted" | "rejected";

export interface AuditScope {
  kind: "all" | "source" | "component" | "unverified";
  ref?: string;
}

export interface Evidence {
  path: string;
  line?: number | null;
  excerpt?: string;
}

export interface AuditReason {
  rule: string;
  rule_version: number;
  effect: Effect;
  message: string;
  evidence: Evidence[];
  origin: "extracted" | "declared" | "inferred";
  confidence?: number;
  method?: string;
  finding_id?: string;
  related_version_id?: string;
}

export interface AuditCondition {
  kind: string;
  value: string;
  rule: string;
}

export interface Redistribution {
  status: "allowed" | "allowed_with_conditions" | "blocked";
  reasons: string[];
}

export interface NotPerformed {
  check: string;
  reason: string;
}

export interface AuditResult {
  id: string;
  audit_run_id: string;
  version_id: string;
  component_id: string;
  content_hash: string;
  analyzer_version: string;
  rules_version: string;
  outcome: Outcome;
  reasons: AuditReason[];
  conditions: AuditCondition[];
  checks_performed: string[];
  checks_not_performed: NotPerformed[];
  redistribution: Redistribution;
  trust_level: string;
  report_hash: string;
  stale: boolean;
  created_at: string;
}

export interface RelationEnd {
  component_id?: string;
  name?: string;
  component_type?: string;
}

export interface Relation {
  id: string;
  type: "duplicates" | "conflicts_with" | "contains";
  from_version_id: string;
  to_version_id: string;
  origin: string;
  confidence?: number;
  score?: number;
  method?: string;
  rule: string;
  explanation?: string;
  consequence?: string;
  evidence: Evidence[];
  created_at: string;
  from: RelationEnd;
  to: RelationEnd;
}

export interface RelationPage {
  total: number;
  items: Relation[];
}

export interface AuditRun {
  id: string;
  scope: AuditScope;
  analyzer_version: string;
  rules_version: string;
  status: "running" | "completed" | "failed" | "cancelled";
  phase: string;
  done_units: number;
  total_units: number;
  started_at: string;
  finished_at: string | null;
  summary?: { by_outcome: Record<string, number>; duplicates: number; conflicts: number };
  error?: AppError;
  cancel_requested?: boolean;
}

export interface AuditSummary {
  total: number;
  by_outcome: Record<Outcome, number>;
  not_audited: number;
  stale: number;
  duplicates: number;
  conflicts: number;
  rules_version: string;
  analyzer_version: string;
  last_run: AuditRun | null;
}

export interface AuditGet {
  version_id: string;
  result: AuditResult | null;
  relations: Relation[];
}

export interface DecidePreview {
  version_id: string;
  name: string;
  component_type: string;
  plan_hash: string;
  state: string;
  trust_level: string;
  outcome: Outcome | null;
  stale: boolean;
  conditions: AuditCondition[] | null;
  redistribution: Redistribution | null;
  checks_not_performed: NotPerformed[] | null;
  allowed_decisions: Decision[];
  blocked_reason: { code: string; message: string } | null;
  note: string;
}

// ---------------------------------------------------------------- Builder (Fase 4)

export interface BuilderRuntime {
  found: boolean;
  ready: boolean;
  path?: string | null;
  version?: string | null;
  auth_method?: string | null;
  outcome: string;
  message: string;
}

export interface BuilderSettings {
  consent: boolean;
  model: "sonnet" | "opus" | "haiku";
  models?: string[];
}

export interface QuestionOption {
  label: string;
  meaning: string;
}

export interface BuilderQuestion {
  text: string;
  topic: string;
  why: string;
  options: QuestionOption[];
  default_if_unsure?: string;
}

export interface Understanding {
  goal: string;
  expected_result: string;
}

export interface BuildSpec {
  id: string;
  title: string;
  goal: string;
  behavior: string[];
  triggers: string[];
  outputs: string[];
  must_not?: string[];
  completion_criteria: string[];
  test_cases: { request: string; expected: string }[];
  assumptions: { topic: string; choice: string; reason: string; by: string }[];
}

export interface PlanReuse {
  version_id: string;
  name: string;
  role: string;
  decision: "approved" | "restricted";
  limits?: string[];
  license: string;
}

export interface BuildPlan {
  id: string;
  mode: "find" | "configure" | "compose" | "generate" | "hybrid";
  rationale: string;
  reuse: PlanReuse[];
  generate: { kind: "skill" | "agent" | "command"; name: string; purpose: string }[];
  excluded: { version_id: string; reason: string; detail: string }[];
  limits: string[];
}

export interface PackageFileEntry {
  path: string;
  sha256: string;
  provenance: "original" | "derived" | "generated";
}

export interface AdapterResult {
  operation: string;
  status: "ok" | "unsupported" | "not_verified" | "failed";
  adapter: { host: string; adapter_version: string; runtime_version: string };
  data?: Record<string, unknown>;
  errors: { code: string; message: string; recoverable: boolean }[];
}

export interface PackageVerify {
  generation_rules: string;
  rules_version: string;
  notes: string[];
  sensitive_data_in: string[];
  audit: { components: { name: string; component_type: string; path: string; outcome: Outcome; reasons: { rule: string; effect: string; message: string }[] }[]; findings: { rule: string; severity: string; path: string | null; message: string }[] };
  validate: AdapterResult;
  trial_install: AdapterResult;
}

export type VerifyStatus = "pending" | "ready" | "ready_with_limits" | "failed";

export interface GeneratedPackage {
  id: string;
  plugin_name: string;
  plugin_version: string;
  content_hash: string;
  verify_status: VerifyStatus;
  verify: PackageVerify;
  files: PackageFileEntry[];
  version_id: string | null;
  created_at: string;
}

export type SessionStatus = "understanding" | "asking" | "spec_ready" | "planning" | "plan_ready" | "generating" | "verifying" | "done" | "failed" | "cancelled";

export interface BuilderSessionDetail {
  session: {
    id: string;
    status: SessionStatus;
    request: string;
    model: string;
    cli_version: string | null;
    questions_asked: number;
    error: { code: string; message: string } | null;
    created_at: string;
    updated_at: string;
  };
  turns: { seq: number; question: BuilderQuestion; answer: string | null; answered_by: "user" | "user_said_choose" | "default" | null }[];
  spec: { id: string; spec: BuildSpec } | null;
  plan: { id: string; plan: BuildPlan; confirmed_at: string | null } | null;
  package: GeneratedPackage | null;
  model_calls: number;
  cost_usd_estimate: number | null;
}

export interface BuilderSessionSummary {
  id: string;
  status: SessionStatus;
  request: string;
  model: string;
  created_at: string;
  updated_at: string;
}

export interface BuilderJob {
  running: boolean;
  action: string;
  session_id: string | null;
  result: ({ kind?: string; session_id?: string; plan_id?: string; package_id?: string } & Record<string, unknown>) | null;
  error: AppError | null;
}

// ---------- Fase 5: installazione in Claude Code ----------
export type InstallAction = "install" | "update" | "enable" | "disable" | "remove" | "rollback_version";
export type InstallReason = "install" | "first_install" | "new_permission" | "remove" | "rollback_version" | "restore_settings" | "manual_change";

export interface InstallPreview {
  plan_id: string;
  plan_hash: string;
  action: InstallAction;
  title: string;
  where: string;
  what_it_does: string;
  adds: { kind: string; name: string; description: string }[];
  settings_changes: { file: string; line: string }[];
  permissions: string[];
  how_to_remove: string;
  warnings: string[];
  confirmation: { needed: boolean; reasons: InstallReason[] };
  expires_at: string;
}

export interface InstallPrepared {
  installation_id: string;
  plan_hash: string;
  preview: InstallPreview;
  file_changes: { path: string; change: "added" | "changed" | "removed" | "unchanged" }[];
  previous_version: string | null;
  version: string;
}

export interface InstallHealth {
  status: "ok" | "failed" | "not_verified";
  checked_at: string;
  checks: { name: string; ok: boolean; detail: string }[];
}

export interface Installation {
  id: string;
  action: InstallAction;
  state: string;
  steps: { seq: number; kind: string; status: string; exit_code: number | null }[];
  health?: InstallHealth;
  remaining?: string[];
  error?: { code: string; message: string };
  started_at: string;
  finished_at?: string;
}

export interface InstallRun {
  result: { state: string; error?: { code: string; message: string }; remaining?: string[]; files_left?: string[]; previous_version_kept_at?: string; reload_hint?: string };
  installation: Installation;
}

export interface InstalledItem {
  installation_id: string;
  plugin_name: string;
  version: string;
  scope: "user" | "local";
  project_id: string | null;
  project_name: string | null;
  state: "installed" | "disabled";
  health: InstallHealth | null;
  since: string | null;
  source: "generated_package" | "component_version";
  can_rollback: boolean;
  update: { package_id: string; version: string } | null;
}

export interface InstallList {
  installed: InstalledItem[];
  inventory: Omit<AdapterResult, "data"> & { data: { plugins?: { id: string; version: string; scope: string; enabled: boolean; project_path: string | null; managed_by_plutonio: boolean }[]; loose_skills?: { name: string; where: string }[] } };
}

export interface InstallEnvironment extends AdapterResult {
  config_dir: string | null;
  config_dir_source: string | null;
  marketplace_dir: string;
}

export interface SettingsBackupEntry {
  id: string;
  file: string;
  existed: boolean;
  path: string | null;
  created_at: string;
  action: InstallAction;
  plugin_name: string;
}

// ---------------------------------------------------------------- Fase 8: altri programmi, raccolte, automazioni
export interface RuntimeInfo {
  runtime: "gemini_cli" | "codex" | "claude_code";
  found: boolean;
  version: string | null;
  skill_dirs: { target: string; scope: string; path: string; exists: boolean }[];
  capabilities: Record<string, string>;
}
export interface SkillSource { target: string; readers: string[]; path: string; skills: number }
export interface RuntimeList { runtimes: RuntimeInfo[]; skill_sources: SkillSource[] }
export interface PortFinding { rule: string; severity: "error" | "warning" | "info"; message: string; path?: string | null }
export interface PortReport { skill_name: string; verdict: "cross_agent" | "host_specific" | "unknown"; findings: PortFinding[]; changes?: unknown[] }
export interface SkillPlan {
  plan_id: string;
  plan_hash: string;
  needs_confirmation: boolean;
  preview: { what: string; readers: string[]; readers_found: string[]; files: number; changes: string[]; warnings: string[]; profile: string };
}
export interface SkillInstallation {
  installation_id: string;
  state: "installed" | "disabled";
  runtime: string;
  target: string;
  scope: string;
  skill_name: string;
  dest_dir: string;
  version_id: string;
  readers: string[];
  health: string | null;
  at: string | null;
}
export interface KeyStatus { exists: boolean; fingerprint?: string; protected: boolean }
export interface CollectionRow { collection_id: string; direction: "created" | "imported"; name: string; path: string; fingerprint: string; signature_state: string; created_at: string; items: number }
export interface CollectionItemPreview { name: string; format: string; license: string; files?: number }
export interface Automation {
  id: string;
  kind: "source_updates" | "reaudit" | "brain_reindex" | "recurring_task";
  label: string;
  every_minutes: number;
  project_id: string | null;
  task_plan_id: string | null;
  max_usd_per_run: number | null;
  max_usd_per_month: number | null;
  state: "active" | "paused" | "needs_approval";
  next_due_at: string;
  status: { last: { outcome: string; due_at: string; cost_usd: number; summary: Record<string, unknown> | null } | null; missed_last_30_days: number; spent_this_month_usd: number };
}
export interface AutomationRun { run_id: string; due_at: string; outcome: string; task_run_id: string | null; cost_usd: number; summary: Record<string, unknown> | null }
export interface TickResult { now: string; ran: Record<string, unknown>[]; notices: { kind: string; label?: string; outcome: string; summary?: Record<string, unknown> }[] }
