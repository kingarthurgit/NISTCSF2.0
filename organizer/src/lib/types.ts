// Mirrors the serde shapes in src-tauri/core. Keep in sync by hand;
// the surface is small.

export type DateScheme = "none" | "year" | "year_month";

export interface Matcher {
  extensions?: string[];
  name_regex?: string;
  older_than_days?: number;
}

export interface Rule {
  id: string;
  name: string;
  enabled: boolean;
  priority: number;
  matcher: Matcher;
  destination: string;
  date_subfolders: boolean;
  reason: string;
}

export interface RuleSet {
  rules: Rule[];
  date_scheme: DateScheme;
}

export interface AppSettings {
  roots: string[];
  excludes: string[];
  detect_duplicates: boolean;
  rules: RuleSet;
  onboarding_done: boolean;
}

export type MoveKind = "category" | "duplicate";

export interface PlannedMove {
  source: string;
  destination: string;
  rule_id: string;
  rule_name: string;
  reason: string;
  size: number;
  kind: MoveKind;
}

export interface CategoryCount {
  rule_id: string;
  rule_name: string;
  files: number;
  bytes: number;
}

export interface PlanSummary {
  files_scanned: number;
  bytes_scanned: number;
  files_to_move: number;
  bytes_to_move: number;
  duplicate_files: number;
  duplicate_wasted_bytes: number;
  clutter_score: number;
  by_category: CategoryCount[];
  scan_errors: string[];
}

export interface MovePlan {
  id: string;
  created_at: string;
  moves: PlannedMove[];
  summary: PlanSummary;
}

export interface ScanProgress {
  files_seen: number;
  bytes_seen: number;
  current_path: string;
  phase: "walking" | "hashing";
}

export interface ExecuteProgress {
  done: number;
  total: number;
  current_path: string;
}

export interface MoveError {
  source: string;
  error: string;
}

export interface ExecutionReport {
  run_id: string;
  moved_files: number;
  moved_bytes: number;
  skipped: MoveError[];
  journal_path: string;
}

export interface RunSummary {
  id: string;
  started_at: string;
  moves: number;
  bytes: number;
  undone: boolean;
}

export interface UndoError {
  path: string;
  error: string;
}

export interface UndoReport {
  run_id: string;
  restored_files: number;
  errors: UndoError[];
}
