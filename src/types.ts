export interface AppRules {
  blocked_processes: string[];
  blocked_domains: string[];
  youtube_study_allow_keywords: string[];
  youtube_block_keywords: string[];
  study_allow_domains: string[];
}

export interface AppSettings {
  jee_date: string;
  daily_goal_minutes: number;
  warning_seconds: number;
  strict_youtube: boolean;
  always_guard: boolean;
  rules: AppRules;
}

export interface WalletDto {
  tokens_balance: number;
  current_streak_days: number;
  last_streak_date: string | null;
}

export interface SubjectMinutesDto {
  key: string;
  label: string;
  minutes: number;
}

export interface InterventionRecordDto {
  timestamp: string;
  target_type: string;
  target_name: string;
  action_taken: string;
}

export interface TodayStatsDto {
  total_study_minutes: number;
  subject_minutes: SubjectMinutesDto[];
  completed_blocks: number;
  resisted_count: number;
  auto_closed_count: number;
  integrity_percent: number;
  recent_interventions: InterventionRecordDto[];
}

export interface ActiveSessionDto {
  subject: string;
  subject_label: string;
  planned_minutes: number;
  remaining_seconds: number;
  progress_ratio: number;
  distractions_hit: number;
}

export interface ActiveBreakDto {
  duration_minutes: number;
  remaining_seconds: number;
}

export interface InterventionDto {
  target_name: string;
  reason: string;
  remaining_seconds: number;
  total_seconds: number;
  allow_once_candidate: boolean;
}

export interface DetectorDto {
  exe_name: string;
  label: string;
  class: "productive" | "neutral" | "distraction";
}

export interface StatusBanner {
  text: string;
  is_error: boolean;
}

export interface UiStateSnapshot {
  days_until_jee: number;
  settings: AppSettings;
  wallet: WalletDto;
  today: TodayStatsDto;
  active_session: ActiveSessionDto | null;
  active_break: ActiveBreakDto | null;
  intervention: InterventionDto | null;
  detector: DetectorDto;
  db_path: string;
  status: StatusBanner | null;
  mini_mode: boolean;
}

export const SUBJECTS = [
  { key: "physics", label: "Physics" },
  { key: "chemistry", label: "Chemistry" },
  { key: "maths", label: "Maths" },
  { key: "mock_test", label: "Mock Test" },
  { key: "revision", label: "Revision" },
] as const;

export const DURATIONS = [25, 45, 60, 90] as const;
