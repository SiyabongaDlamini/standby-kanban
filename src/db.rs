use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeZone};
use rusqlite::{Connection, Result, params};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Todo,
    Doing,
    Done,
}

impl TaskStatus {
    pub const ALL: [TaskStatus; 3] = [TaskStatus::Todo, TaskStatus::Doing, TaskStatus::Done];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Doing => "doing",
            Self::Done => "done",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Todo => "To Do",
            Self::Doing => "Doing",
            Self::Done => "Done",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "doing" => Self::Doing,
            "done" => Self::Done,
            _ => Self::Todo,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Todo => Self::Doing,
            Self::Doing => Self::Done,
            Self::Done => Self::Todo,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Todo => Self::Done,
            Self::Doing => Self::Todo,
            Self::Done => Self::Doing,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub status: TaskStatus,
    pub duration_secs: Option<i64>,
    pub started_at: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct ArchivedTask {
    #[allow(dead_code)]
    pub id: i64,
    pub title: String,
    pub completed_at: i64,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open_default() -> Result<Self> {
        let db_path = default_db_path();
        if let Some(parent) = db_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let conn = Connection::open(&db_path)?;

        // WAL + FULL synchronous guarantees crash-safe local durability on sudden power loss.
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = FULL;
            PRAGMA foreign_keys = ON;
            ",
        )?;

        let db = Self { conn };
        db.init_schema()?;
        db.enforce_single_doing()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS tasks (
                id            INTEGER PRIMARY KEY AUTOINCREMENT,
                title         TEXT NOT NULL,
                status        TEXT NOT NULL CHECK (status IN ('todo', 'doing', 'done')) DEFAULT 'todo',
                position      INTEGER NOT NULL DEFAULT 0,
                created_at    INTEGER NOT NULL,
                completed_at  INTEGER,
                archived_at   INTEGER,
                duration_secs INTEGER,
                started_at    INTEGER
            );

            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;

        self.ensure_column("tasks", "completed_at", "INTEGER")?;
        self.ensure_column("tasks", "archived_at", "INTEGER")?;
        self.ensure_column("tasks", "duration_secs", "INTEGER")?;
        self.ensure_column("tasks", "started_at", "INTEGER")?;
        Ok(())
    }

    fn ensure_column(&self, table: &str, col: &str, col_type: &str) -> Result<()> {
        let mut stmt = self.conn.prepare(&format!("PRAGMA table_info({table})"))?;
        let exists = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .any(|name| name == col);

        if !exists {
            self.conn
                .execute(&format!("ALTER TABLE {table} ADD COLUMN {col} {col_type}"), [])?;
        }
        Ok(())
    }

    /// Strict WIP limit of 1 active task in `Doing`.
    pub fn enforce_single_doing(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE tasks
             SET status = 'todo', completed_at = NULL, started_at = NULL
             WHERE status = 'doing'
               AND archived_at IS NULL
               AND id NOT IN (
                   SELECT id FROM tasks
                   WHERE status = 'doing' AND archived_at IS NULL
                   ORDER BY id DESC
                   LIMIT 1
               )",
            [],
        )?;
        Ok(())
    }

    pub fn load_active_tasks(&self) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, status, duration_secs, started_at
             FROM tasks
             WHERE archived_at IS NULL
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let status_str: String = row.get(2)?;
            Ok(Task {
                id: row.get(0)?,
                title: row.get(1)?,
                status: TaskStatus::from_str(&status_str),
                duration_secs: row.get(3)?,
                started_at: row.get(4)?,
            })
        })?;

        let mut tasks = Vec::new();
        for task in rows {
            tasks.push(task?);
        }
        Ok(tasks)
    }

    pub fn load_archived_tasks(&self, limit: usize) -> Result<Vec<ArchivedTask>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, COALESCE(completed_at, archived_at, created_at) AS done_ts
             FROM tasks
             WHERE archived_at IS NOT NULL
             ORDER BY done_ts DESC, id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |row| {
            Ok(ArchivedTask {
                id: row.get(0)?,
                title: row.get(1)?,
                completed_at: row.get(2)?,
            })
        })?;

        let mut archived = Vec::new();
        for row in rows {
            archived.push(row?);
        }
        Ok(archived)
    }

    pub fn add_task(&self, title: &str) -> Result<Task> {
        self.add_task_with_duration(title, None)
    }

    pub fn add_task_with_duration(&self, title: &str, duration_secs: Option<i64>) -> Result<Task> {
        let now = now_epoch();
        let duration_secs = duration_secs.filter(|&d| d > 0);
        self.conn.execute(
            "INSERT INTO tasks (title, status, created_at, duration_secs) VALUES (?1, 'todo', ?2, ?3)",
            params![title, now, duration_secs],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(Task {
            id,
            title: title.to_string(),
            status: TaskStatus::Todo,
            duration_secs,
            started_at: None,
        })
    }

    /// Moves a task while atomically enforcing the strict single-task lock in `Doing`.
    pub fn move_task(&mut self, id: i64, status: TaskStatus) -> Result<()> {
        let now = now_epoch();
        let tx = self.conn.transaction()?;

        if status == TaskStatus::Doing {
            tx.execute(
                "UPDATE tasks
                 SET status = 'todo', completed_at = NULL, started_at = NULL
                 WHERE status = 'doing' AND archived_at IS NULL AND id != ?1",
                params![id],
            )?;
        }

        let completed_at: Option<i64> = if status == TaskStatus::Done {
            Some(now)
        } else {
            None
        };
        let started_at: Option<i64> = if status == TaskStatus::Doing {
            Some(now)
        } else {
            None
        };

        tx.execute(
            "UPDATE tasks SET status = ?1, completed_at = ?2, started_at = ?3 WHERE id = ?4",
            params![status.as_str(), completed_at, started_at, id],
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn archive_done_before(&self, cutoff_epoch: i64) -> Result<usize> {
        let now = now_epoch();
        let count = self.conn.execute(
            "UPDATE tasks
             SET archived_at = ?1,
                 completed_at = COALESCE(completed_at, created_at)
             WHERE status = 'done'
               AND archived_at IS NULL
               AND COALESCE(completed_at, created_at) < ?2",
            params![now, cutoff_epoch],
        )?;
        Ok(count)
    }

    pub fn archive_done_before_today(&self) -> Result<usize> {
        self.archive_done_before(start_of_today_epoch())
    }

    pub fn delete_task(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        if cfg!(test) {
            // still persist in-memory during tests
        }
        let _ = self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        );
    }
}

pub fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn today_date_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn start_of_today_epoch() -> i64 {
    let today = Local::now().date_naive();
    let naive = today.and_hms_opt(0, 0, 0).expect("valid midnight");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.timestamp())
        .unwrap_or_else(now_epoch)
}

pub fn format_archive_day(epoch: i64) -> String {
    let today = Local::now().date_naive();
    if let Some(dt) = Local.timestamp_opt(epoch, 0).single() {
        let date = dt.date_naive();
        if date == today {
            return "Today".to_string();
        }
        if let Some(yesterday) = today.pred_opt() {
            if date == yesterday {
                return "Yesterday".to_string();
            }
        }
        return dt.format("%b %d").to_string();
    }
    "Earlier".to_string()
}

pub fn default_db_path() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let mut p = PathBuf::from(home);
        p.push("Library");
        p.push("Application Support");
        p.push("StandByKanban");
        p.push("kanban.db");
        return p;
    }
    PathBuf::from("kanban.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_single_task_doing_lock() {
        let mut db = Database::open_in_memory().unwrap();
        let a = db.add_task("Task A").unwrap();
        let b = db.add_task("Task B").unwrap();

        db.move_task(a.id, TaskStatus::Doing).unwrap();
        db.move_task(b.id, TaskStatus::Doing).unwrap();

        let tasks = db.load_active_tasks().unwrap();
        let doing: Vec<_> = tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Doing)
            .collect();
        let todo: Vec<_> = tasks
            .iter()
            .filter(|t| t.status == TaskStatus::Todo)
            .collect();

        assert_eq!(doing.len(), 1);
        assert_eq!(doing[0].id, b.id);
        assert_eq!(todo.len(), 1);
        assert_eq!(todo[0].id, a.id);
    }

    #[test]
    fn daily_auto_archive_cleans_previous_days_done() {
        let mut db = Database::open_in_memory().unwrap();
        let old_done = db.add_task("Finished yesterday").unwrap();
        let fresh_done = db.add_task("Finished today").unwrap();

        db.move_task(old_done.id, TaskStatus::Done).unwrap();
        db.move_task(fresh_done.id, TaskStatus::Done).unwrap();

        let cutoff = start_of_today_epoch();
        db.conn
            .execute(
                "UPDATE tasks SET completed_at = ?1 WHERE id = ?2",
                params![cutoff - 3600, old_done.id],
            )
            .unwrap();

        let archived_count = db.archive_done_before(cutoff).unwrap();
        assert_eq!(archived_count, 1);

        let active = db.load_active_tasks().unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].id, fresh_done.id);

        let archived = db.load_archived_tasks(20).unwrap();
        assert_eq!(archived.len(), 1);
        assert_eq!(archived[0].id, old_done.id);
    }

    #[test]
    fn task_duration_persists_across_status_moves() {
        let mut db = Database::open_in_memory().unwrap();
        let t = db.add_task_with_duration("Deep work", Some(1500)).unwrap();
        assert_eq!(t.duration_secs, Some(1500));
        assert_eq!(t.started_at, None);

        db.move_task(t.id, TaskStatus::Doing).unwrap();
        let loaded = db.load_active_tasks().unwrap();
        assert_eq!(loaded[0].duration_secs, Some(1500));
        assert!(loaded[0].started_at.is_some());

        db.move_task(t.id, TaskStatus::Done).unwrap();
        let loaded = db.load_active_tasks().unwrap();
        assert_eq!(loaded[0].duration_secs, Some(1500));
        assert_eq!(loaded[0].started_at, None);

        // Moving back to Doing restores started_at while keeping duration_secs intact
        db.move_task(t.id, TaskStatus::Doing).unwrap();
        let loaded = db.load_active_tasks().unwrap();
        assert_eq!(loaded[0].duration_secs, Some(1500));
        assert!(loaded[0].started_at.is_some());
    }
}
