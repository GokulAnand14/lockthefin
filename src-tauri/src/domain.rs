use chrono::{DateTime, Duration, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Subject {
    Physics,
    Chemistry,
    Maths,
    MockTest,
    Revision,
}

impl Subject {
    pub const ALL: [Subject; 5] = [
        Subject::Physics,
        Subject::Chemistry,
        Subject::Maths,
        Subject::MockTest,
        Subject::Revision,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Subject::Physics => "Physics",
            Subject::Chemistry => "Chemistry",
            Subject::Maths => "Maths",
            Subject::MockTest => "Mock Test",
            Subject::Revision => "Revision",
        }
    }

    pub fn db_key(self) -> &'static str {
        match self {
            Subject::Physics => "physics",
            Subject::Chemistry => "chemistry",
            Subject::Maths => "maths",
            Subject::MockTest => "mock_test",
            Subject::Revision => "revision",
        }
    }

    pub fn from_db_key(key: &str) -> Self {
        match key {
            "physics" => Subject::Physics,
            "chemistry" => Subject::Chemistry,
            "maths" => Subject::Maths,
            "mock_test" => Subject::MockTest,
            "revision" => Subject::Revision,
            _ => Subject::Physics,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppRules {
    pub blocked_processes: Vec<String>,
    pub blocked_domains: Vec<String>,
    pub youtube_study_allow_keywords: Vec<String>,
    pub youtube_block_keywords: Vec<String>,
    pub study_allow_domains: Vec<String>,
}

impl Default for AppRules {
    fn default() -> Self {
        Self {
            blocked_processes: vec![
                "gta5.exe",
                "gtavlauncher.exe",
                "playgtav.exe",
                "rockstarlauncher.exe",
                "socialclubhelper.exe",
                "valorant.exe",
                "valorant-win64-shipping.exe",
                "steam.exe",
                "epicgameslauncher.exe",
                "discord.exe",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            blocked_domains: vec![
                "instagram.com",
                "reddit.com",
                "x.com",
                "twitter.com",
                "facebook.com",
                "twitch.tv",
                "netflix.com",
                "primevideo.com",
                "hotstar.com",
                "jiocinema.com",
                "snapchat.com",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            youtube_study_allow_keywords: vec![
                "physics",
                "chemistry",
                "maths",
                "mathematics",
                "jee",
                "iit",
                "ncert",
                "pyq",
                "organic",
                "inorganic",
                "electrostatics",
                "mechanics",
                "thermodynamics",
                "calculus",
                "algebra",
                "coordinate geometry",
                "mock",
                "revision",
                "one shot",
                "lecture",
                "physics wallah",
                "mohit tyagi",
                "eduniti",
                "dexterchem",
                "mathongo",
                "allen",
                "resonance",
                "unacademy",
                "vedantu",
                "khan academy",
                "3blue1brown",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            youtube_block_keywords: vec![
                "shorts",
                "gta",
                "gameplay",
                "gaming",
                "vlog",
                "roast",
                "meme",
                "trailer",
                "reaction",
                "standup",
                "comedy",
                "podcast",
                "prank",
                "highlights",
                "stream",
                "music video",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            study_allow_domains: vec![
                "nta.ac.in",
                "jeemain.nta.nic.in",
                "mathongo.com",
                "marks.app",
                "embibe.com",
                "ncert.nic.in",
                "khanacademy.org",
                "desmos.com",
                "wolframalpha.com",
                "pw.live",
                "unacademy.com",
                "allen.ac.in",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub jee_date: NaiveDate,
    pub daily_goal_minutes: u32,
    pub warning_seconds: u32,
    pub strict_youtube: bool,
    pub always_guard: bool,
    pub rules: AppRules,
}

impl Default for AppSettings {
    fn default() -> Self {
        let today = Local::now().date_naive();
        Self {
            jee_date: today + Duration::days(30),
            daily_goal_minutes: 480,
            warning_seconds: 10,
            strict_youtube: true,
            always_guard: false,
            rules: AppRules::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ForegroundSnapshot {
    pub pid: u32,
    pub exe_name: String,
    pub window_title: String,
    pub browser_url: Option<String>,
    pub hwnd: isize,
    pub running_blocked_processes: Vec<(u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViolationTarget {
    Process {
        pid: u32,
        exe_name: String,
    },
    BrowserTab {
        hwnd: isize,
        browser: String,
        title: String,
        url: Option<String>,
        allow_once_candidate: bool,
    },
}

impl ViolationTarget {
    pub fn dedupe_key(&self) -> String {
        match self {
            ViolationTarget::Process { exe_name, .. } => {
                format!("proc:{}", exe_name.to_lowercase())
            }
            ViolationTarget::BrowserTab { title, url, .. } => {
                if let Some(u) = url {
                    format!("tab:{}", u.to_lowercase())
                } else {
                    format!("title:{}", title.to_lowercase())
                }
            }
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            ViolationTarget::Process { exe_name, .. } => exe_name.clone(),
            ViolationTarget::BrowserTab { title, url, .. } => {
                if let Some(u) = url {
                    if !u.is_empty() {
                        return u.clone();
                    }
                }
                title.clone()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityClass {
    Productive,
    Neutral,
    Distraction,
}

impl ActivityClass {
    pub fn as_str(self) -> &'static str {
        match self {
            ActivityClass::Productive => "productive",
            ActivityClass::Neutral => "neutral",
            ActivityClass::Distraction => "distraction",
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvaluationResult {
    pub class: ActivityClass,
    pub label: String,
    pub violation: Option<ViolationTarget>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub subject: Subject,
    pub planned_minutes: u32,
    pub started_at: DateTime<Local>,
    pub distractions_hit: u32,
}

#[derive(Debug, Clone)]
pub struct ActiveBreak {
    pub ends_at: DateTime<Local>,
    pub duration_minutes: u32,
}

#[derive(Debug, Clone)]
pub struct PendingIntervention {
    pub target: ViolationTarget,
    pub reason: String,
    pub started_at: DateTime<Local>,
    pub total_seconds: u32,
}

pub fn is_browser_process(exe_name: &str) -> bool {
    matches!(
        exe_name.to_ascii_lowercase().as_str(),
        "chrome.exe" | "msedge.exe" | "brave.exe" | "vivaldi.exe" | "opera.exe" | "firefox.exe"
    )
}

pub fn is_study_desktop_app(exe_name: &str) -> bool {
    matches!(
        exe_name.to_ascii_lowercase().as_str(),
        "anki.exe"
            | "obsidian.exe"
            | "notion.exe"
            | "onenote.exe"
            | "acrord32.exe"
            | "acrobat.exe"
            | "sumatrapdf.exe"
            | "foxitpdfreader.exe"
            | "winword.exe"
            | "code.exe"
    )
}

pub fn evaluate_snapshot(
    snapshot: &ForegroundSnapshot,
    settings: &AppSettings,
    allow_once_titles: &HashSet<String>,
    in_earned_break: bool,
) -> EvaluationResult {
    if in_earned_break {
        return EvaluationResult {
            class: ActivityClass::Neutral,
            label: "Earned break active".to_string(),
            violation: None,
            reason: None,
        };
    }

    let exe_lower = snapshot.exe_name.to_ascii_lowercase();

    // Never flag LockTheFin itself while the user interacts with it.
    if exe_lower == "lockthefin.exe" {
        if let Some((pid, blocked_exe)) = snapshot.running_blocked_processes.first() {
            return EvaluationResult {
                class: ActivityClass::Distraction,
                label: format!("Blocked app running: {blocked_exe}"),
                violation: Some(ViolationTarget::Process {
                    pid: *pid,
                    exe_name: blocked_exe.clone(),
                }),
                reason: Some(format!("{blocked_exe} is running in the background.")),
            };
        }
        return EvaluationResult {
            class: ActivityClass::Productive,
            label: "LockTheFin".to_string(),
            violation: None,
            reason: None,
        };
    }

    // 1. Check any running blacklisted process (catches games launching or on another monitor).
    if let Some((pid, blocked_exe)) = snapshot.running_blocked_processes.first() {
        return EvaluationResult {
            class: ActivityClass::Distraction,
            label: format!("Blocked app: {blocked_exe}"),
            violation: Some(ViolationTarget::Process {
                pid: *pid,
                exe_name: blocked_exe.clone(),
            }),
            reason: Some(format!("{blocked_exe} is blocked during study focus.")),
        };
    }

    if contains_any(&exe_lower, &settings.rules.blocked_processes) {
        return EvaluationResult {
            class: ActivityClass::Distraction,
            label: format!("Blocked app: {}", snapshot.exe_name),
            violation: Some(ViolationTarget::Process {
                pid: snapshot.pid,
                exe_name: snapshot.exe_name.clone(),
            }),
            reason: Some(format!(
                "{} is on your distraction blocklist.",
                snapshot.exe_name
            )),
        };
    }

    // 2. Inspect browser tabs (Chrome, Edge, Brave, Firefox, etc.).
    if is_browser_process(&exe_lower) {
        return evaluate_browser_tab(snapshot, settings, allow_once_titles);
    }

    // 3. Local study apps.
    if is_study_desktop_app(&exe_lower) {
        return EvaluationResult {
            class: ActivityClass::Productive,
            label: format!("Study app: {}", snapshot.exe_name),
            violation: None,
            reason: None,
        };
    }

    EvaluationResult {
        class: ActivityClass::Neutral,
        label: if snapshot.exe_name.is_empty() {
            "Desktop".to_string()
        } else {
            snapshot.exe_name.clone()
        },
        violation: None,
        reason: None,
    }
}

fn evaluate_browser_tab(
    snapshot: &ForegroundSnapshot,
    settings: &AppSettings,
    allow_once_titles: &HashSet<String>,
) -> EvaluationResult {
    let title_lower = snapshot.window_title.to_ascii_lowercase();
    let url_lower = snapshot
        .browser_url
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    // Check explicit blocked domains in URL or browser title.
    for domain in &settings.rules.blocked_domains {
        let d = domain.trim().to_ascii_lowercase();
        if d.is_empty() {
            continue;
        }
        let stem = d.split('.').next().unwrap_or(&d);
        if url_lower.contains(&d) || (!stem.is_empty() && stem.len() >= 4 && title_lower.contains(stem))
        {
            return EvaluationResult {
                class: ActivityClass::Distraction,
                label: format!("Blocked site: {domain}"),
                violation: Some(ViolationTarget::BrowserTab {
                    hwnd: snapshot.hwnd,
                    browser: snapshot.exe_name.clone(),
                    title: snapshot.window_title.clone(),
                    url: snapshot.browser_url.clone(),
                    allow_once_candidate: false,
                }),
                reason: Some(format!("{domain} is blocked during study focus.")),
            };
        }
    }

    // Check explicit study allow domains.
    if contains_any(&url_lower, &settings.rules.study_allow_domains)
        || contains_any(&title_lower, &settings.rules.study_allow_domains)
    {
        return EvaluationResult {
            class: ActivityClass::Productive,
            label: "JEE Study Site".to_string(),
            violation: None,
            reason: None,
        };
    }

    // Special YouTube logic: distinguish JEE lectures from Shorts & rabbit holes.
    let is_youtube = url_lower.contains("youtube.com")
        || url_lower.contains("youtu.be")
        || title_lower.contains("youtube");

    if is_youtube {
        if url_lower.contains("/shorts") || title_lower.contains("#shorts") || title_lower.contains("shorts - youtube") {
            return EvaluationResult {
                class: ActivityClass::Distraction,
                label: "YouTube Shorts".to_string(),
                violation: Some(ViolationTarget::BrowserTab {
                    hwnd: snapshot.hwnd,
                    browser: snapshot.exe_name.clone(),
                    title: snapshot.window_title.clone(),
                    url: snapshot.browser_url.clone(),
                    allow_once_candidate: false,
                }),
                reason: Some("YouTube Shorts are blocked during JEE focus.".to_string()),
            };
        }

        if contains_any(&title_lower, &settings.rules.youtube_block_keywords)
            || contains_any(&url_lower, &settings.rules.youtube_block_keywords)
        {
            return EvaluationResult {
                class: ActivityClass::Distraction,
                label: "Distracting YouTube video".to_string(),
                violation: Some(ViolationTarget::BrowserTab {
                    hwnd: snapshot.hwnd,
                    browser: snapshot.exe_name.clone(),
                    title: snapshot.window_title.clone(),
                    url: snapshot.browser_url.clone(),
                    allow_once_candidate: false,
                }),
                reason: Some("Matched YouTube distraction keyword.".to_string()),
            };
        }

        if allow_once_titles.contains(&title_lower) {
            return EvaluationResult {
                class: ActivityClass::Productive,
                label: "Allowed JEE lecture".to_string(),
                violation: None,
                reason: None,
            };
        }

        if contains_any(&title_lower, &settings.rules.youtube_study_allow_keywords)
            || contains_any(&url_lower, &settings.rules.youtube_study_allow_keywords)
        {
            return EvaluationResult {
                class: ActivityClass::Productive,
                label: "JEE YouTube lecture".to_string(),
                violation: None,
                reason: None,
            };
        }

        let is_yt_home = is_youtube_home(&title_lower, &url_lower);
        if is_yt_home {
            return EvaluationResult {
                class: ActivityClass::Distraction,
                label: "YouTube home feed".to_string(),
                violation: Some(ViolationTarget::BrowserTab {
                    hwnd: snapshot.hwnd,
                    browser: snapshot.exe_name.clone(),
                    title: snapshot.window_title.clone(),
                    url: snapshot.browser_url.clone(),
                    allow_once_candidate: false,
                }),
                reason: Some(
                    "YouTube home feed pulls you into random videos. Open a specific lecture."
                        .to_string(),
                ),
            };
        }

        if settings.strict_youtube {
            return EvaluationResult {
                class: ActivityClass::Distraction,
                label: "Unverified YouTube video".to_string(),
                violation: Some(ViolationTarget::BrowserTab {
                    hwnd: snapshot.hwnd,
                    browser: snapshot.exe_name.clone(),
                    title: snapshot.window_title.clone(),
                    url: snapshot.browser_url.clone(),
                    allow_once_candidate: true,
                }),
                reason: Some(
                    "No JEE study keyword detected in title. Allow once if this is a lecture."
                        .to_string(),
                ),
            };
        }

        return EvaluationResult {
            class: ActivityClass::Neutral,
            label: "YouTube (non-strict)".to_string(),
            violation: None,
            reason: None,
        };
    }

    EvaluationResult {
        class: ActivityClass::Neutral,
        label: format!("Browser: {}", snapshot.exe_name),
        violation: None,
        reason: None,
    }
}

fn is_youtube_home(title_lower: &str, url_lower: &str) -> bool {
    if url_lower.contains("youtube.com")
        && !url_lower.contains("/watch")
        && !url_lower.contains("/playlist")
        && !url_lower.contains("/results")
    {
        return true;
    }
    let clean = title_lower
        .trim_end_matches(" - google chrome")
        .trim_end_matches(" - microsoft edge")
        .trim_end_matches(" - brave")
        .trim();
    clean == "youtube" || clean == "home - youtube"
}

fn contains_any(haystack: &str, needles: &[String]) -> bool {
    if haystack.is_empty() {
        return false;
    }
    needles.iter().any(|n| {
        let trimmed = n.trim();
        !trimmed.is_empty() && haystack.contains(&trimmed.to_ascii_lowercase())
    })
}

pub fn tokens_for_block(actual_minutes: u32, distractions_hit: u32) -> i64 {
    let base = (actual_minutes / 15) as i64;
    let clean_bonus = if actual_minutes >= 25 && distractions_hit == 0 {
        1
    } else {
        0
    };
    base + clean_bonus
}

pub fn break_cost_tokens(break_minutes: u32) -> i64 {
    let cost = ((break_minutes + 7) / 8) as i64;
    cost.max(1)
}

pub fn days_until_jee(jee_date: NaiveDate, today: NaiveDate) -> i64 {
    (jee_date - today).num_days()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(exe: &str, title: &str, url: Option<&str>) -> ForegroundSnapshot {
        ForegroundSnapshot {
            pid: 100,
            exe_name: exe.to_string(),
            window_title: title.to_string(),
            browser_url: url.map(String::from),
            hwnd: 1234,
            running_blocked_processes: vec![],
        }
    }

    #[test]
    fn blocks_gta5_even_in_background() {
        let mut s = snap("chrome.exe", "Electrostatics Lecture - YouTube", None);
        s.running_blocked_processes = vec![(555, "GTA5.exe".to_string())];
        let res = evaluate_snapshot(&s, &AppSettings::default(), &HashSet::new(), false);
        assert_eq!(res.class, ActivityClass::Distraction);
        assert!(matches!(res.violation, Some(ViolationTarget::Process { pid: 555, .. })));
    }

    #[test]
    fn allows_jee_physics_youtube_lecture() {
        let s = snap(
            "chrome.exe",
            "Electrostatics One Shot JEE Physics - YouTube - Google Chrome",
            Some("https://www.youtube.com/watch?v=abc123"),
        );
        let res = evaluate_snapshot(&s, &AppSettings::default(), &HashSet::new(), false);
        assert_eq!(res.class, ActivityClass::Productive);
        assert!(res.violation.is_none());
    }

    #[test]
    fn blocks_youtube_shorts_with_no_bypass() {
        let s = snap(
            "chrome.exe",
            "Funny clip - YouTube",
            Some("https://www.youtube.com/shorts/xyz"),
        );
        let res = evaluate_snapshot(&s, &AppSettings::default(), &HashSet::new(), false);
        assert_eq!(res.class, ActivityClass::Distraction);
        match res.violation {
            Some(ViolationTarget::BrowserTab {
                allow_once_candidate,
                ..
            }) => assert!(!allow_once_candidate),
            other => panic!("unexpected violation: {other:?}"),
        }
    }

    #[test]
    fn blocks_youtube_home_feed() {
        let s = snap(
            "chrome.exe",
            "YouTube - Google Chrome",
            Some("https://www.youtube.com/"),
        );
        let res = evaluate_snapshot(&s, &AppSettings::default(), &HashSet::new(), false);
        assert_eq!(res.class, ActivityClass::Distraction);
    }

    #[test]
    fn ambiguous_youtube_video_offers_allow_once() {
        let s = snap(
            "chrome.exe",
            "Rotational Motion L4 by Ashish Sir - YouTube",
            Some("https://www.youtube.com/watch?v=rot4"),
        );
        let settings = AppSettings::default();
        let res = evaluate_snapshot(&s, &settings, &HashSet::new(), false);
        assert_eq!(res.class, ActivityClass::Distraction);
        match res.violation {
            Some(ViolationTarget::BrowserTab {
                allow_once_candidate,
                ..
            }) => assert!(allow_once_candidate),
            other => panic!("unexpected violation: {other:?}"),
        }

        let mut allowed = HashSet::new();
        allowed.insert(s.window_title.to_ascii_lowercase());
        let res2 = evaluate_snapshot(&s, &settings, &allowed, false);
        assert_eq!(res2.class, ActivityClass::Productive);
        assert!(res2.violation.is_none());
    }

    #[test]
    fn blocks_instagram_even_without_url() {
        let s = snap("msedge.exe", "Instagram - Personal - Microsoft Edge", None);
        let res = evaluate_snapshot(&s, &AppSettings::default(), &HashSet::new(), false);
        assert_eq!(res.class, ActivityClass::Distraction);
    }

    #[test]
    fn allows_everything_during_earned_break() {
        let mut s = snap("GTA5.exe", "Grand Theft Auto V", None);
        s.running_blocked_processes = vec![(99, "GTA5.exe".to_string())];
        let res = evaluate_snapshot(&s, &AppSettings::default(), &HashSet::new(), true);
        assert!(res.violation.is_none());
    }

    #[test]
    fn token_math_rewards_clean_45m_block() {
        assert_eq!(tokens_for_block(45, 0), 4);
        assert_eq!(tokens_for_block(45, 2), 3);
        assert_eq!(break_cost_tokens(15), 2);
        assert_eq!(break_cost_tokens(30), 4);
    }
}
