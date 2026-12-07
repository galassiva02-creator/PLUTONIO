// Tipi delle risposte del core. La fonte è il codice Rust in app/core; le prove end-to-end
// (app/ui/e2e) girano contro il core vero, quindi una differenza qui fa fallire una prova.

export type ErrorCode =
  | "validation_failed" | "not_found" | "conflict" | "invalid_transition" | "approval_required"
  | "approval_mismatch" | "schema_too_new" | "migration_failed" | "backup_failed" | "backup_unverified"
  | "storage_error" | "io_denied" | "internal"
  | "network_unavailable" | "rate_limited" | "source_not_found" | "archive_invalid" | "limit_exceeded"
  | "source_unreadable" | "cancelled";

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
