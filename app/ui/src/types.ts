// Tipi delle risposte del core. La fonte è il codice Rust in app/core; le prove end-to-end
// (app/ui/e2e) girano contro il core vero, quindi una differenza qui fa fallire una prova.

export type ErrorCode =
  | "validation_failed" | "not_found" | "conflict" | "invalid_transition" | "approval_required"
  | "approval_mismatch" | "schema_too_new" | "migration_failed" | "backup_failed" | "backup_unverified"
  | "storage_error" | "io_denied" | "internal";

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
