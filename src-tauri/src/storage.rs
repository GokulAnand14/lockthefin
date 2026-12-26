use crate::domain::{ActivityClass, AppSettings, Subject};
use anyhow::{Context, Result};
use chrono::{DateTime, Duration, Local, NaiveDate};
use directories::ProjectDirs;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct WalletState {
    pub tokens_balance: i64,
    pub current_streak_days: i64,
    pub last_streak_date: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct InterventionRecord {
    pub timestamp: String,
    pub target_type: String,
    pub target_name: String,
    pub action_taken: String,
}

#[derive(Debug, Clone)]
pub struct TodayStats {
    pub total_study_minutes: u32,
    pub subject_minutes: HashMap<Subject, u32>,
    pub completed_blocks: u32,
    pub resisted_count: u32,
    pub auto_closed_count: u32,
    pub integrity_percent: u32,
    pub recent_interventions: Vec<InterventionRecord>,
}

pub struct LocalStore {
    conn: Connection,
    db_path: Option<PathBuf>,
}

impl LocalStore {
    pub fn open_default() -> Result<Self> {
        let proj = ProjectDirs::from("local", "LockTheFin", "LockTheFin")
            .context("Failed to locate local application data directory")?;
        let data_dir = proj.data_local_dir();
        std::fs::create_dir_all(data_dir)
            .with_context(|| format!("Failed to create {}", data_dir.display()))?;
        let db_path = data_dir.join("lockthefin.db");
        Self::open_path(&db_path)
    }

    pub fn open_path(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open SQLite database at {}", path.display()))?;
        let mut store = Self {
            conn,
            db_path: Some(path.to_path_buf()),
        };
        store.init_schema()?;
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let mut store = Self {
            conn,
            db_path: None,
        };
        store.init_schema()?;
        Ok(store)
    }

    pub fn db_path_display(&self) -> String {
        self.db_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| ":memory:".to_string())
    }

    fn init_schema(&mut self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS wallet (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                tokens_balance INTEGER NOT NULL DEFAULT 0,
                current_streak_days INTEGER NOT NULL DEFAULT 0,
                last_streak_date TEXT
            );

            INSERT OR IGNORE INTO wallet (id, tokens_balance, current_streak_days, last_streak_date)
            VALUES (1, 2, 0, NULL);

            CREATE TABLE IF NOT EXISTS study_sessions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                subject TEXT NOT NULL,
                planned_minutes INTEGER NOT NULL,
                actual_minutes INTEGER NOT NULL,
                completed INTEGER NOT NULL,
                distractions_hit INTEGER NOT NULL,
                tokens_earned INTEGER NOT NULL,
                started_at TEXT NOT NULL,
                ended_at TEXT NOT NULL,
                day TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS interventions (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                day TEXT NOT NULL,
                target_type TEXT NOT NULL,
                target_name TEXT NOT NULL,
                detail TEXT NOT NULL,
                action_taken TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS activity_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp TEXT NOT NULL,
                day TEXT NOT NULL,
                app_name TEXT NOT NULL,
                window_title TEXT NOT NULL,
                url TEXT,
                classification TEXT NOT NULL,
                duration_seconds INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_sessions_day ON study_sessions(day);
            CREATE INDEX IF NOT EXISTS idx_interventions_day ON interventions(day);
            CREATE INDEX IF NOT EXISTS idx_activity_day ON activity_logs(day);
            ",
        )?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings> {
        let json_opt: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;

        if let Some(raw) = json_opt {
            if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
                return Ok(parsed);
            }
        }
        let defaults = AppSettings::default();
        self.save_settings(&defaults)?;
        Ok(defaults)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn load_wallet(&self) -> Result<WalletState> {
        let row = self.conn.query_row(
            "SELECT tokens_balance, current_streak_days, last_streak_date FROM wallet WHERE id = 1",
            [],
            |r| {
                let tokens: i64 = r.get(0)?;
                let streak: i64 = r.get(1)?;
                let date_str: Option<String> = r.get(2)?;
                Ok((tokens, streak, date_str))
            },
        )?;

        let parsed_date = row
            .2
            .as_deref()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());

        let today = Local::now().date_naive();
        let active_streak = match parsed_date {
            Some(d) if d == today || d == today - Duration::days(1) => row.1,
            _ => 0,
        };

        Ok(WalletState {
            tokens_balance: row.0,
            current_streak_days: active_streak,
            last_streak_date: parsed_date,
        })
    }

    pub fn spend_tokens(&mut self, cost: i64) -> Result<bool> {
        if cost <= 0 {
            return Ok(true);
        }
        let tx = self.conn.transaction()?;
        let bal: i64 = tx.query_row(
            "SELECT tokens_balance FROM wallet WHERE id = 1",
            [],
            |r| r.get(0),
        )?;
        if bal < cost {
            return Ok(false);
        }
        tx.execute(
            "UPDATE wallet SET tokens_balance = tokens_balance - ?1 WHERE id = 1",
            params![cost],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn record_study_session(
        &mut self,
        subject: Subject,
        planned_minutes: u32,
        actual_minutes: u32,
        completed: bool,
        distractions_hit: u32,
        tokens_earned: i64,
        started_at: DateTime<Local>,
        ended_at: DateTime<Local>,
    ) -> Result<()> {
        let day_str = ended_at.format("%Y-%m-%d").to_string();
        let today = ended_at.date_naive();
        let tx = self.conn.transaction()?;

        tx.execute(
            "INSERT INTO study_sessions
             (subject, planned_minutes, actual_minutes, completed, distractions_hit, tokens_earned, started_at, ended_at, day)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                subject.db_key(),
                planned_minutes as i64,
                actual_minutes as i64,
                if completed { 1 } else { 0 },
                distractions_hit as i64,
                tokens_earned,
                started_at.to_rfc3339(),
                ended_at.to_rfc3339(),
                day_str,
            ],
        )?;

        if tokens_earned > 0 {
            tx.execute(
                "UPDATE wallet SET tokens_balance = tokens_balance + ?1 WHERE id = 1",
                params![tokens_earned],
            )?;
        }

        if actual_minutes >= 25 {
            let (streak, last_date_str): (i64, Option<String>) = tx.query_row(
                "SELECT current_streak_days, last_streak_date FROM wallet WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let last_date = last_date_str
                .as_deref()
                .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());

            let new_streak = match last_date {
                Some(d) if d == today => streak.max(1),
                Some(d) if d == today - Duration::days(1) => streak + 1,
                _ => 1,
            };

            tx.execute(
                "UPDATE wallet SET current_streak_days = ?1, last_streak_date = ?2 WHERE id = 1",
                params![new_streak, today.format("%Y-%m-%d").to_string()],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn record_intervention(
        &self,
        target_type: &str,
        target_name: &str,
        detail: &str,
        action_taken: &str,
    ) -> Result<()> {
        let now = Local::now();
        self.conn.execute(
            "INSERT INTO interventions (timestamp, day, target_type, target_name, detail, action_taken)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                now.format("%H:%M:%S").to_string(),
                now.format("%Y-%m-%d").to_string(),
                target_type,
                target_name,
                detail,
                action_taken,
            ],
        )?;
        Ok(())
    }

    pub fn record_activity_sample(
        &self,
        app_name: &str,
        window_title: &str,
        url: Option<&str>,
        class: ActivityClass,
        duration_seconds: u32,
    ) -> Result<()> {
        if app_name.eq_ignore_ascii_case("lockthefin.exe") {
            return Ok(());
        }
        let now = Local::now();
        self.conn.execute(
            "INSERT INTO activity_logs (timestamp, day, app_name, window_title, url, classification, duration_seconds)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                now.format("%H:%M:%S").to_string(),
                now.format("%Y-%m-%d").to_string(),
                app_name,
                window_title,
                url,
                class.as_str(),
                duration_seconds as i64,
            ],
        )?;
        Ok(())
    }

    pub fn load_today_stats(&self) -> Result<TodayStats> {
        let day = Local::now().format("%Y-%m-%d").to_string();

        let mut subject_minutes: HashMap<Subject, u32> = HashMap::new();
        for s in Subject::ALL {
            subject_minutes.insert(s, 0);
        }

        let mut total_study_minutes: u32 = 0;
        let mut completed_blocks: u32 = 0;
        let mut total_blocks: u32 = 0;

        {
            let mut stmt = self.conn.prepare(
                "SELECT subject, actual_minutes, completed FROM study_sessions WHERE day = ?1",
            )?;
            let rows = stmt.query_map(params![&day], |r| {
                let subj: String = r.get(0)?;
                let mins: i64 = r.get(1)?;
                let comp: i64 = r.get(2)?;
                Ok((subj, mins.max(0) as u32, comp != 0))
            })?;
            for row in rows {
                let (subj_str, mins, comp) = row?;
                let subj = Subject::from_db_key(&subj_str);
                *subject_minutes.entry(subj).or_insert(0) += mins;
                total_study_minutes += mins;
                total_blocks += 1;
                if comp {
                    completed_blocks += 1;
                }
            }
        }

        let resisted_count: u32 = self.conn.query_row(
            "SELECT COUNT(*) FROM interventions WHERE day = ?1 AND action_taken = 'resisted'",
            params![&day],
            |r| r.get::<_, i64>(0),
        )? as u32;

        let auto_closed_count: u32 = self.conn.query_row(
            "SELECT COUNT(*) FROM interventions WHERE day = ?1 AND action_taken = 'auto_closed'",
            params![&day],
            |r| r.get::<_, i64>(0),
        )? as u32;

        let mut recent_interventions = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT timestamp, target_type, target_name, action_taken
                 FROM interventions WHERE day = ?1 ORDER BY id DESC LIMIT 12",
            )?;
            let rows = stmt.query_map(params![&day], |r| {
                Ok(InterventionRecord {
                    timestamp: r.get(0)?,
                    target_type: r.get(1)?,
                    target_name: r.get(2)?,
                    action_taken: r.get(3)?,
                })
            })?;
            for row in rows {
                recent_interventions.push(row?);
            }
        }

        let integrity_percent = compute_integrity(
            total_blocks,
            completed_blocks,
            resisted_count,
            auto_closed_count,
        );

        Ok(TodayStats {
            total_study_minutes,
            subject_minutes,
            completed_blocks,
            resisted_count,
            auto_closed_count,
            integrity_percent,
            recent_interventions,
        })
    }
}

fn compute_integrity(
    total_blocks: u32,
    completed_blocks: u32,
    resisted_count: u32,
    auto_closed_count: u32,
) -> u32 {
    let mut score: i32 = 100;
    let aborted = total_blocks.saturating_sub(completed_blocks) as i32;
    score -= aborted * 15;
    score -= (auto_closed_count as i32) * 10;
    score += (resisted_count as i32) * 2;
    score.clamp(0, 100) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_sessions_tokens_and_interventions_locally() {
        let mut store = LocalStore::open_in_memory().unwrap();
        let start = Local::now() - Duration::minutes(45);
        let end = Local::now();

        store
            .record_study_session(Subject::Physics, 45, 45, true, 0, 4, start, end)
            .unwrap();
        store
            .record_intervention("process", "GTA5.exe", "blocked", "resisted")
            .unwrap();

        let wallet = store.load_wallet().unwrap();
        assert_eq!(wallet.tokens_balance, 6); // 2 starter + 4 earned
        assert_eq!(wallet.current_streak_days, 1);

        assert!(store.spend_tokens(2).unwrap());
        assert!(!store.spend_tokens(99).unwrap());

        let stats = store.load_today_stats().unwrap();
        assert_eq!(stats.total_study_minutes, 45);
        assert_eq!(stats.completed_blocks, 1);
        assert_eq!(stats.resisted_count, 1);
        assert_eq!(stats.integrity_percent, 100);
    }
}
