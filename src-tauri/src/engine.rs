use crate::domain::{
    break_cost_tokens, days_until_jee, evaluate_snapshot, tokens_for_block, ActiveBreak,
    ActiveSession, AppRules, AppSettings, ForegroundSnapshot, PendingIntervention, Subject,
    ViolationTarget,
};
use crate::enforcer::enforce_violation;
use crate::storage::{InterventionRecord, LocalStore, TodayStats, WalletState};
use chrono::{DateTime, Duration, Local, NaiveDate};
use serde::Serialize;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct StatusBanner {
    pub text: String,
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubjectMinutesDto {
    pub key: String,
    pub label: String,
    pub minutes: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterventionRecordDto {
    pub timestamp: String,
    pub target_type: String,
    pub target_name: String,
    pub action_taken: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TodayStatsDto {
    pub total_study_minutes: u32,
    pub subject_minutes: Vec<SubjectMinutesDto>,
    pub completed_blocks: u32,
    pub resisted_count: u32,
    pub auto_closed_count: u32,
    pub integrity_percent: u32,
    pub recent_interventions: Vec<InterventionRecordDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WalletDto {
    pub tokens_balance: i64,
    pub current_streak_days: i64,
    pub last_streak_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveSessionDto {
    pub subject: String,
    pub subject_label: String,
    pub planned_minutes: u32,
    pub remaining_seconds: i64,
    pub progress_ratio: f32,
    pub distractions_hit: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveBreakDto {
    pub duration_minutes: u32,
    pub remaining_seconds: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct InterventionDto {
    pub target_name: String,
    pub reason: String,
    pub remaining_seconds: u32,
    pub total_seconds: u32,
    pub allow_once_candidate: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectorDto {
    pub exe_name: String,
    pub label: String,
    pub class: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UiStateSnapshot {
    pub days_until_jee: i64,
    pub settings: AppSettings,
    pub wallet: WalletDto,
    pub today: TodayStatsDto,
    pub active_session: Option<ActiveSessionDto>,
    pub active_break: Option<ActiveBreakDto>,
    pub intervention: Option<InterventionDto>,
    pub detector: DetectorDto,
    pub db_path: String,
    pub status: Option<StatusBanner>,
    pub mini_mode: bool,
}

pub struct FocusEngine {
    store: LocalStore,
    settings: AppSettings,
    wallet: WalletState,
    today_stats: TodayStats,
    active_session: Option<ActiveSession>,
    active_break: Option<ActiveBreak>,
    pending_intervention: Option<PendingIntervention>,
    allow_once_titles: HashSet<String>,
    last_detector: DetectorDto,
    last_activity_logged_at: DateTime<Local>,
    status: Option<StatusBanner>,
    mini_mode: bool,
    shared_blocked_procs: Arc<RwLock<Vec<String>>>,
}

impl FocusEngine {
    pub fn new(shared_blocked_procs: Arc<RwLock<Vec<String>>>) -> anyhow::Result<Self> {
        let store = LocalStore::open_default()?;
        let settings = store.load_settings().unwrap_or_default();
        if let Ok(mut guard) = shared_blocked_procs.write() {
            *guard = settings.rules.blocked_processes.clone();
        }
        let wallet = store.load_wallet().unwrap_or(WalletState {
            tokens_balance: 2,
            current_streak_days: 0,
            last_streak_date: None,
        });
        let today_stats = store.load_today_stats().unwrap_or_else(|_| TodayStats {
            total_study_minutes: 0,
            subject_minutes: Default::default(),
            completed_blocks: 0,
            resisted_count: 0,
            auto_closed_count: 0,
            integrity_percent: 100,
            recent_interventions: vec![],
        });

        Ok(Self {
            store,
            settings,
            wallet,
            today_stats,
            active_session: None,
            active_break: None,
            pending_intervention: None,
            allow_once_titles: HashSet::new(),
            last_detector: DetectorDto {
                exe_name: String::new(),
                label: "Initializing monitor".to_string(),
                class: "neutral".to_string(),
            },
            last_activity_logged_at: Local::now(),
            status: None,
            mini_mode: false,
            shared_blocked_procs,
        })
    }

    pub fn snapshot(&self) -> UiStateSnapshot {
        let now = Local::now();
        let days_left = days_until_jee(self.settings.jee_date, now.date_naive());

        let active_session = self.active_session.as_ref().map(|s| {
            let ends_at = s.started_at + Duration::minutes(s.planned_minutes as i64);
            let remaining_seconds = (ends_at - now).num_seconds().max(0);
            let total_secs = (s.planned_minutes * 60).max(1) as f32;
            let progress_ratio = 1.0 - (remaining_seconds as f32 / total_secs).clamp(0.0, 1.0);
            ActiveSessionDto {
                subject: s.subject.db_key().to_string(),
                subject_label: s.subject.label().to_string(),
                planned_minutes: s.planned_minutes,
                remaining_seconds,
                progress_ratio,
                distractions_hit: s.distractions_hit,
            }
        });

        let active_break = self.active_break.as_ref().map(|b| {
            let remaining_seconds = (b.ends_at - now).num_seconds().max(0);
            ActiveBreakDto {
                duration_minutes: b.duration_minutes,
                remaining_seconds,
            }
        });

        let intervention = self.pending_intervention.as_ref().map(|p| {
            let elapsed = (now - p.started_at).num_seconds().max(0) as u32;
            let remaining_seconds = p.total_seconds.saturating_sub(elapsed);
            let allow_once_candidate = matches!(
                p.target,
                ViolationTarget::BrowserTab {
                    allow_once_candidate: true,
                    ..
                }
            );
            InterventionDto {
                target_name: p.target.display_name(),
                reason: p.reason.clone(),
                remaining_seconds,
                total_seconds: p.total_seconds,
                allow_once_candidate,
            }
        });

        let subject_minutes = Subject::ALL
            .iter()
            .map(|&subj| SubjectMinutesDto {
                key: subj.db_key().to_string(),
                label: subj.label().to_string(),
                minutes: *self.today_stats.subject_minutes.get(&subj).unwrap_or(&0),
            })
            .collect();

        let recent_interventions = self
            .today_stats
            .recent_interventions
            .iter()
            .map(|r: &InterventionRecord| InterventionRecordDto {
                timestamp: r.timestamp.clone(),
                target_type: r.target_type.clone(),
                target_name: r.target_name.clone(),
                action_taken: r.action_taken.clone(),
            })
            .collect();

        UiStateSnapshot {
            days_until_jee: days_left,
            settings: self.settings.clone(),
            wallet: WalletDto {
                tokens_balance: self.wallet.tokens_balance,
                current_streak_days: self.wallet.current_streak_days,
                last_streak_date: self
                    .wallet
                    .last_streak_date
                    .map(|d| d.format("%Y-%m-%d").to_string()),
            },
            today: TodayStatsDto {
                total_study_minutes: self.today_stats.total_study_minutes,
                subject_minutes,
                completed_blocks: self.today_stats.completed_blocks,
                resisted_count: self.today_stats.resisted_count,
                auto_closed_count: self.today_stats.auto_closed_count,
                integrity_percent: self.today_stats.integrity_percent,
                recent_interventions,
            },
            active_session,
            active_break,
            intervention,
            detector: self.last_detector.clone(),
            db_path: self.store.db_path_display(),
            status: self.status.clone(),
            mini_mode: self.mini_mode,
        }
    }

    pub fn set_mini_mode(&mut self, enabled: bool, app: Option<&AppHandle>) {
        if enabled && self.pending_intervention.is_some() {
            return;
        }
        self.mini_mode = enabled;
        apply_window_mode(app, enabled, self.pending_intervention.is_some());
    }

    pub fn start_focus(&mut self, subject_key: &str, minutes: u32) {
        let subject = Subject::from_db_key(subject_key);
        let clamped_mins = minutes.clamp(5, 180);
        self.active_break = None;
        self.pending_intervention = None;
        self.active_session = Some(ActiveSession {
            subject,
            planned_minutes: clamped_mins,
            started_at: Local::now(),
            distractions_hit: 0,
        });
        self.status = Some(StatusBanner {
            text: format!("Locked in for {}m on {}.", clamped_mins, subject.label()),
            is_error: false,
        });
    }

    pub fn end_focus_early(&mut self, app: Option<&AppHandle>) {
        self.finish_focus_session(app, false);
    }

    pub fn start_break(&mut self, minutes: u32) {
        let clamped = minutes.clamp(5, 60);
        let cost = break_cost_tokens(clamped);
        match self.store.spend_tokens(cost) {
            Ok(true) => {
                self.active_session = None;
                self.pending_intervention = None;
                self.active_break = Some(ActiveBreak {
                    ends_at: Local::now() + Duration::minutes(clamped as i64),
                    duration_minutes: clamped,
                });
                self.refresh_stats();
                self.status = Some(StatusBanner {
                    text: format!("Earned {clamped}m break unlocked (-{cost} tokens)."),
                    is_error: false,
                });
            }
            Ok(false) => {
                self.status = Some(StatusBanner {
                    text: format!(
                        "Need {cost} tokens for a {clamped}m break. Complete a focus block first."
                    ),
                    is_error: true,
                });
            }
            Err(e) => {
                self.status = Some(StatusBanner {
                    text: format!("Token error: {e}"),
                    is_error: true,
                });
            }
        }
    }

    pub fn finish_break_early(&mut self, subject_key: &str, minutes: u32) {
        self.active_break = None;
        self.start_focus(subject_key, minutes);
    }

    pub fn mark_resisted(&mut self, app: Option<&AppHandle>) {
        if let Some(pending) = self.pending_intervention.take() {
            let target_type = match &pending.target {
                ViolationTarget::Process { .. } => "process",
                ViolationTarget::BrowserTab { .. } => "browser_tab",
            };
            let _ = self.store.record_intervention(
                target_type,
                &pending.target.display_name(),
                &pending.reason,
                "resisted",
            );
            self.status = Some(StatusBanner {
                text: format!("Resisted {}.", pending.target.display_name()),
                is_error: false,
            });
            self.refresh_stats();
        }
        self.sync_window_topmost(app);
    }

    pub fn allow_lecture_once(&mut self, app: Option<&AppHandle>) {
        if let Some(pending) = self.pending_intervention.take() {
            if let ViolationTarget::BrowserTab {
                title,
                allow_once_candidate: true,
                ..
            } = pending.target
            {
                self.allow_once_titles.insert(title.to_ascii_lowercase());
                let _ = self.store.record_intervention(
                    "browser_tab",
                    &title,
                    "User verified JEE lecture",
                    "allowed_lecture",
                );
                self.status = Some(StatusBanner {
                    text: "Allowed lecture for this session.".to_string(),
                    is_error: false,
                });
                self.refresh_stats();
            }
        }
        self.sync_window_topmost(app);
    }

    pub fn update_settings(
        &mut self,
        jee_date_str: &str,
        daily_goal_minutes: u32,
        warning_seconds: u32,
        strict_youtube: bool,
        always_guard: bool,
    ) {
        let trimmed = jee_date_str.trim();
        match NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
            Ok(date) => {
                self.settings.jee_date = date;
                self.settings.daily_goal_minutes = daily_goal_minutes.clamp(60, 900);
                self.settings.warning_seconds = warning_seconds.clamp(5, 30);
                self.settings.strict_youtube = strict_youtube;
                self.settings.always_guard = always_guard;
                self.persist_settings("Settings saved.");
            }
            Err(_) => {
                self.status = Some(StatusBanner {
                    text: "Use YYYY-MM-DD format for JEE date.".to_string(),
                    is_error: true,
                });
            }
        }
    }

    pub fn update_rules(&mut self, rules: AppRules) {
        self.settings.rules = rules;
        self.persist_settings("Rules updated.");
    }

    pub fn clear_status(&mut self) {
        self.status = None;
    }

    pub fn process_tick(&mut self, snap: ForegroundSnapshot, app: Option<&AppHandle>) {
        let now = Local::now();

        if let Some(session) = &self.active_session {
            let ends_at = session.started_at + Duration::minutes(session.planned_minutes as i64);
            if now >= ends_at {
                self.finish_focus_session(app, true);
            }
        }

        if let Some(brk) = &self.active_break {
            if now >= brk.ends_at {
                self.active_break = None;
                self.status = Some(StatusBanner {
                    text: "Break complete. Lock back in for your next block.".to_string(),
                    is_error: false,
                });
                if self.mini_mode {
                    self.mini_mode = false;
                    apply_window_mode(app, false, false);
                }
                reveal_window(app, false);
            }
        }

        let in_break = self.active_break.is_some();
        let eval = evaluate_snapshot(&snap, &self.settings, &self.allow_once_titles, in_break);

        let secs_since_log = (now - self.last_activity_logged_at).num_seconds();
        if secs_since_log >= 10 {
            let _ = self.store.record_activity_sample(
                &snap.exe_name,
                &snap.window_title,
                snap.browser_url.as_deref(),
                eval.class,
                secs_since_log as u32,
            );
            self.last_activity_logged_at = now;
        }

        self.last_detector = DetectorDto {
            exe_name: if snap.exe_name.is_empty() {
                "Desktop".to_string()
            } else {
                snap.exe_name.clone()
            },
            label: eval.label.clone(),
            class: eval.class.as_str().to_string(),
        };

        let guard_active = self.active_session.is_some() || self.settings.always_guard;
        if guard_active && !in_break {
            self.update_intervention(app, &snap, eval.violation, eval.reason);
        } else if self.pending_intervention.is_some() {
            self.pending_intervention = None;
            self.sync_window_topmost(app);
        }
    }

    fn update_intervention(
        &mut self,
        app: Option<&AppHandle>,
        snap: &ForegroundSnapshot,
        violation: Option<ViolationTarget>,
        reason: Option<String>,
    ) {
        let now = Local::now();
        match (&self.pending_intervention, violation) {
            (None, Some(target)) => {
                if let Some(sess) = &mut self.active_session {
                    sess.distractions_hit += 1;
                }
                self.pending_intervention = Some(PendingIntervention {
                    target,
                    reason: reason.unwrap_or_else(|| "Distraction detected".to_string()),
                    started_at: now,
                    total_seconds: self.settings.warning_seconds.max(3),
                });
                if self.mini_mode {
                    self.mini_mode = false;
                    apply_window_mode(app, false, true);
                }
                reveal_window(app, true);
            }
            (Some(pending), Some(new_target)) => {
                if pending.target.dedupe_key() != new_target.dedupe_key()
                    && !snap.exe_name.eq_ignore_ascii_case("lockthefin.exe")
                {
                    self.pending_intervention = Some(PendingIntervention {
                        target: new_target,
                        reason: reason.unwrap_or_else(|| "Distraction detected".to_string()),
                        started_at: now,
                        total_seconds: self.settings.warning_seconds.max(3),
                    });
                }
                self.check_countdown_expiry(app);
            }
            (Some(pending), None) => {
                let is_self = snap.exe_name.eq_ignore_ascii_case("lockthefin.exe");
                if is_self {
                    match pending.target {
                        ViolationTarget::BrowserTab { .. } => {
                            self.check_countdown_expiry(app);
                        }
                        ViolationTarget::Process { .. } => {
                            self.mark_resisted(app);
                        }
                    }
                } else {
                    self.mark_resisted(app);
                }
            }
            (None, None) => {}
        }
    }

    fn check_countdown_expiry(&mut self, app: Option<&AppHandle>) {
        let Some(pending) = self.pending_intervention.clone() else {
            return;
        };
        let elapsed = (Local::now() - pending.started_at).num_seconds().max(0) as u32;
        if elapsed < pending.total_seconds {
            return;
        }

        let target_type = match &pending.target {
            ViolationTarget::Process { .. } => "process",
            ViolationTarget::BrowserTab { .. } => "browser_tab",
        };
        let target_name = pending.target.display_name();

        set_window_topmost(app, false);
        match enforce_violation(&pending.target) {
            Ok(msg) => {
                let _ = self.store.record_intervention(
                    target_type,
                    &target_name,
                    &pending.reason,
                    "auto_closed",
                );
                self.status = Some(StatusBanner {
                    text: msg,
                    is_error: false,
                });
            }
            Err(e) => {
                let _ = self.store.record_intervention(
                    target_type,
                    &target_name,
                    &format!("{}: {e}", pending.reason),
                    "enforce_failed",
                );
                self.status = Some(StatusBanner {
                    text: format!("Close {target_name} manually ({e})"),
                    is_error: true,
                });
            }
        }

        self.pending_intervention = None;
        self.refresh_stats();
    }

    fn finish_focus_session(&mut self, app: Option<&AppHandle>, completed: bool) {
        let Some(session) = self.active_session.take() else {
            return;
        };
        let now = Local::now();
        let elapsed_secs = (now - session.started_at).num_seconds().max(0) as u32;
        let actual_minutes = if completed {
            session.planned_minutes
        } else {
            elapsed_secs / 60
        };
        let earned = if completed || actual_minutes >= 25 {
            tokens_for_block(actual_minutes, session.distractions_hit)
        } else {
            0
        };

        if let Err(e) = self.store.record_study_session(
            session.subject,
            session.planned_minutes,
            actual_minutes,
            completed,
            session.distractions_hit,
            earned,
            session.started_at,
            now,
        ) {
            self.status = Some(StatusBanner {
                text: format!("Failed to save study session: {e}"),
                is_error: true,
            });
        } else if completed {
            self.status = Some(StatusBanner {
                text: format!(
                    "Block done: +{} tokens ({}m {}).",
                    earned,
                    actual_minutes,
                    session.subject.label()
                ),
                is_error: false,
            });
            reveal_window(app, self.mini_mode);
        } else {
            self.status = Some(StatusBanner {
                text: format!("Ended early: {actual_minutes}m logged, +{earned} tokens."),
                is_error: false,
            });
        }

        self.pending_intervention = None;
        self.sync_window_topmost(app);
        self.refresh_stats();
    }

    fn sync_window_topmost(&self, app: Option<&AppHandle>) {
        set_window_topmost(app, self.mini_mode || self.pending_intervention.is_some());
    }

    fn persist_settings(&mut self, ok_msg: &str) {
        if let Ok(mut guard) = self.shared_blocked_procs.write() {
            *guard = self.settings.rules.blocked_processes.clone();
        }
        match self.store.save_settings(&self.settings) {
            Ok(()) => {
                self.status = Some(StatusBanner {
                    text: ok_msg.to_string(),
                    is_error: false,
                });
            }
            Err(e) => {
                self.status = Some(StatusBanner {
                    text: format!("Failed to save settings: {e}"),
                    is_error: true,
                });
            }
        }
    }

    fn refresh_stats(&mut self) {
        if let Ok(w) = self.store.load_wallet() {
            self.wallet = w;
        }
        if let Ok(s) = self.store.load_today_stats() {
            self.today_stats = s;
        }
    }
}

pub fn spawn_monitor_loop(
    engine: Arc<Mutex<FocusEngine>>,
    shared_blocked_procs: Arc<RwLock<Vec<String>>>,
    app: AppHandle,
) {
    std::thread::Builder::new()
        .name("win-focus-monitor".to_string())
        .spawn(move || {
            let monitor = crate::win_monitor::WindowsMonitor::new();
            loop {
                let procs = shared_blocked_procs
                    .read()
                    .map(|g| g.clone())
                    .unwrap_or_default();
                let snap = monitor.capture_snapshot(&procs);
                let payload = {
                    if let Ok(mut guard) = engine.lock() {
                        guard.process_tick(snap, Some(&app));
                        Some(guard.snapshot())
                    } else {
                        None
                    }
                };
                if let Some(ui_state) = payload {
                    let _ = app.emit("state-update", ui_state);
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        })
        .expect("Failed to spawn Windows monitor thread");
}

pub fn reveal_window(app: Option<&AppHandle>, always_on_top: bool) {
    let Some(app) = app else { return };
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_always_on_top(always_on_top);
        let _ = win.set_focus();
    }
}

fn set_window_topmost(app: Option<&AppHandle>, always_on_top: bool) {
    let Some(app) = app else { return };
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(always_on_top);
    }
}

fn apply_window_mode(app: Option<&AppHandle>, mini: bool, intervention_active: bool) {
    let Some(app) = app else { return };
    let Some(win) = app.get_webview_window("main") else {
        return;
    };

    if mini {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_resizable(false);
        let _ = win.set_min_size(Some(tauri::LogicalSize::new(200.0, 70.0)));
        let _ = win.set_size(tauri::LogicalSize::new(224.0, 82.0));
        let _ = win.set_always_on_top(true);

        if let Ok(Some(monitor)) = win.current_monitor() {
            let scale = monitor.scale_factor();
            let mon_pos = monitor.position();
            let mon_size = monitor.size();
            let width_px = (224.0 * scale) as i32;
            let margin_px = (18.0 * scale) as i32;
            let x = mon_pos.x + (mon_size.width as i32) - width_px - margin_px;
            let y = mon_pos.y + margin_px;
            let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
        }
    } else {
        let _ = win.set_always_on_top(intervention_active);
        let _ = win.set_resizable(true);
        let _ = win.set_min_size(Some(tauri::LogicalSize::new(720.0, 500.0)));
        let _ = win.set_size(tauri::LogicalSize::new(840.0, 580.0));
        let _ = win.center();
    }
}
