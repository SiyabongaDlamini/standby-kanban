use crate::db::{ArchivedTask, Database, Task, TaskStatus, today_date_key};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Board,
    Focus,
    Log,
}

impl ViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ViewMode::Board => "board",
            ViewMode::Focus => "focus",
            ViewMode::Log => "log",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "focus" => ViewMode::Focus,
            "log" => ViewMode::Log,
            _ => ViewMode::Board,
        }
    }

    pub fn next(self) -> Self {
        match self {
            ViewMode::Board => ViewMode::Focus,
            ViewMode::Focus => ViewMode::Log,
            ViewMode::Log => ViewMode::Board,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            ViewMode::Board => ViewMode::Log,
            ViewMode::Focus => ViewMode::Board,
            ViewMode::Log => ViewMode::Focus,
        }
    }
}

/// Apple StandBy accent palettes — exact StandBy Gold (`#C69A34`) as the first default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentTheme {
    Gold,
    White,
    Orange,
    IceBlue,
    Mint,
    Lavender,
    Crimson,
}

impl AccentTheme {
    pub fn as_str(self) -> &'static str {
        match self {
            AccentTheme::Gold => "gold",
            AccentTheme::White => "white",
            AccentTheme::Orange => "orange",
            AccentTheme::IceBlue => "ice_blue",
            AccentTheme::Mint => "mint",
            AccentTheme::Lavender => "lavender",
            AccentTheme::Crimson => "crimson",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "white" => AccentTheme::White,
            "orange" => AccentTheme::Orange,
            "ice_blue" => AccentTheme::IceBlue,
            "mint" => AccentTheme::Mint,
            "lavender" => AccentTheme::Lavender,
            "crimson" => AccentTheme::Crimson,
            _ => AccentTheme::Gold,
        }
    }

    pub fn next(self) -> Self {
        match self {
            AccentTheme::Gold => AccentTheme::White,
            AccentTheme::White => AccentTheme::Orange,
            AccentTheme::Orange => AccentTheme::IceBlue,
            AccentTheme::IceBlue => AccentTheme::Mint,
            AccentTheme::Mint => AccentTheme::Lavender,
            AccentTheme::Lavender => AccentTheme::Crimson,
            AccentTheme::Crimson => AccentTheme::Gold,
        }
    }

    pub fn rgb(self) -> (f64, f64, f64) {
        match self {
            // Exact sampled StandBy Gold #C69A34 rgb(198, 154, 52)
            AccentTheme::Gold => (198.0 / 255.0, 154.0 / 255.0, 52.0 / 255.0),
            AccentTheme::White => (0.961, 0.961, 0.969),    // Apple Off-White #F5F5F7
            AccentTheme::Orange => (1.0, 0.624, 0.039),     // Apple Amber Orange #FF9F0A
            AccentTheme::IceBlue => (0.392, 0.824, 1.0),    // Apple Ice Blue #64D2FF
            AccentTheme::Mint => (0.188, 0.820, 0.345),     // Apple Green/Mint #30D158
            AccentTheme::Lavender => (0.749, 0.353, 0.949), // Apple Purple #BF5AF2
            AccentTheme::Crimson => (1.0, 0.231, 0.188),    // Apple Red #FF3B30
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizePreset {
    Pill,
    Compact,
    Standard,
    Large,
}

impl SizePreset {
    pub fn as_str(self) -> &'static str {
        match self {
            SizePreset::Pill => "pill",
            SizePreset::Compact => "compact",
            SizePreset::Standard => "standard",
            SizePreset::Large => "large",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "pill" => SizePreset::Pill,
            "compact" => SizePreset::Compact,
            "large" => SizePreset::Large,
            _ => SizePreset::Standard,
        }
    }

    pub fn dimensions(self) -> (f64, f64) {
        match self {
            SizePreset::Pill => (296.0, 48.0),
            SizePreset::Compact => (444.0, 212.0),
            SizePreset::Standard => (524.0, 246.0),
            SizePreset::Large => (612.0, 286.0),
        }
    }

    pub fn corner_radius(self) -> f64 {
        match self {
            SizePreset::Pill => 24.0,
            SizePreset::Compact => 28.0,
            SizePreset::Standard => 32.0,
            SizePreset::Large => 36.0,
        }
    }

    pub fn next(self) -> Self {
        match self {
            SizePreset::Compact => SizePreset::Standard,
            SizePreset::Standard => SizePreset::Large,
            SizePreset::Large => SizePreset::Pill,
            SizePreset::Pill => SizePreset::Standard,
        }
    }

    pub fn is_pill(self) -> bool {
        matches!(self, SizePreset::Pill)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCue {
    Tap,
    Add,
    Move,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    SetView(ViewMode),
    ToggleNightMode,
    CycleAccent,
    CycleOpacity,
    ToggleClickThrough,
    ToggleSound,
    CycleSize,
    TogglePill,
    SetSize(SizePreset),
    HideWindow,
    StartCapture,
    CommitCapture,
    CancelCapture,
    AdvanceTask(i64),
    RegressTask(i64),
    DeleteTask(i64),
    CompleteDoingAndNext,
    SwapToNextTodo,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HitTarget {
    pub rect: Rect,
    pub action: Action,
    pub secondary_action: Option<Action>,
}

pub struct AppConfig {
    pub view_mode: ViewMode,
    pub night_mode: bool,
    pub accent: AccentTheme,
    pub opacity: f64,
    pub size_preset: SizePreset,
    pub last_expanded_size: SizePreset,
    pub sound_enabled: bool,
    pub window_x: Option<f64>,
    pub window_y: Option<f64>,
}

impl AppConfig {
    pub fn load(db: &Database) -> Self {
        let view_mode = db
            .get_setting("view_mode")
            .map(|s| ViewMode::from_str(&s))
            .unwrap_or(ViewMode::Board);
        let night_mode = db.get_setting("night_mode").as_deref() == Some("1");
        let accent = db
            .get_setting("accent")
            .map(|s| AccentTheme::from_str(&s))
            .unwrap_or(AccentTheme::Gold);
        let opacity = db
            .get_setting("opacity")
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(0.92)
            .clamp(0.14, 0.96);
        let size_preset = db
            .get_setting("size_preset")
            .map(|s| SizePreset::from_str(&s))
            .unwrap_or(SizePreset::Standard);
        let last_expanded_size = db
            .get_setting("last_expanded_size")
            .map(|s| SizePreset::from_str(&s))
            .filter(|s| !s.is_pill())
            .unwrap_or(SizePreset::Standard);
        let sound_enabled = db.get_setting("sound_enabled").as_deref() != Some("0");
        let window_x = db
            .get_setting("window_x")
            .and_then(|s| s.parse::<f64>().ok());
        let window_y = db
            .get_setting("window_y")
            .and_then(|s| s.parse::<f64>().ok());

        Self {
            view_mode,
            night_mode,
            accent,
            opacity,
            size_preset,
            last_expanded_size,
            sound_enabled,
            window_x,
            window_y,
        }
    }

    pub fn save(&self, db: &Database) {
        db.set_setting("view_mode", self.view_mode.as_str());
        db.set_setting("night_mode", if self.night_mode { "1" } else { "0" });
        db.set_setting("accent", self.accent.as_str());
        db.set_setting("opacity", &format!("{:.2}", self.opacity));
        db.set_setting("size_preset", self.size_preset.as_str());
        db.set_setting("last_expanded_size", self.last_expanded_size.as_str());
        db.set_setting("sound_enabled", if self.sound_enabled { "1" } else { "0" });
        if let Some(x) = self.window_x {
            db.set_setting("window_x", &format!("{:.1}", x));
        }
        if let Some(y) = self.window_y {
            db.set_setting("window_y", &format!("{:.1}", y));
        }
    }
}

pub struct AppState {
    pub db: Database,
    pub config: AppConfig,
    pub tasks: Vec<Task>,
    pub archived: Vec<ArchivedTask>,

    // Inline quick-capture state
    pub capturing: bool,
    pub draft: String,
    pub caret_phase: f64,
    pub restore_click_through_after_capture: bool,

    // Click-through Ghost transparency state
    pub click_through: bool,
    pre_click_through_opacity: Option<f64>,

    // Scroll offsets for Todo / Log
    pub todo_scroll: usize,
    pub done_scroll: usize,
    pub log_scroll: usize,

    // Hover & animation state
    pub is_hovered: bool,
    pub hover_alpha: f64,
    pub cursor_x: f64,
    pub cursor_y: f64,
    pub hit_targets: Vec<HitTarget>,

    // Pending native AppKit window operations
    pub pending_show: bool,
    pub pending_hide: bool,
    pub pending_resize: bool,
    pub pending_click_through_sync: bool,
    pub pending_activate_keyboard: bool,
    pub pending_sound: Option<SoundCue>,

    last_checked_day: String,
    last_tick: Instant,
}

impl AppState {
    pub fn new() -> Self {
        let db = Database::open_default()
            .or_else(|_| Database::open_in_memory())
            .expect("SQLite init");
        Self::with_db(db)
    }

    pub fn new_preview() -> Self {
        let db = Database::open_in_memory().expect("in-memory SQLite");
        Self::with_db(db)
    }

    pub fn with_db(db: Database) -> Self {
        let _ = db.archive_done_before_today();
        let _ = db.enforce_single_doing();
        let config = AppConfig::load(&db);
        let tasks = db.load_active_tasks().unwrap_or_default();
        let archived = db.load_archived_tasks(40).unwrap_or_default();

        Self {
            db,
            config,
            tasks,
            archived,
            capturing: false,
            draft: String::new(),
            caret_phase: 0.0,
            restore_click_through_after_capture: false,
            click_through: false,
            pre_click_through_opacity: None,
            todo_scroll: 0,
            done_scroll: 0,
            log_scroll: 0,
            is_hovered: false,
            hover_alpha: 0.0,
            cursor_x: -1.0,
            cursor_y: -1.0,
            hit_targets: Vec::with_capacity(48),
            pending_show: false,
            pending_hide: false,
            pending_resize: false,
            pending_click_through_sync: false,
            pending_activate_keyboard: false,
            pending_sound: None,
            last_checked_day: today_date_key(),
            last_tick: Instant::now(),
        }
    }

    pub fn reload_lists(&mut self) {
        self.tasks = self.db.load_active_tasks().unwrap_or_default();
        self.archived = self.db.load_archived_tasks(40).unwrap_or_default();
        let todo_len = self.count_status(TaskStatus::Todo);
        if self.todo_scroll >= todo_len && todo_len > 0 {
            self.todo_scroll = todo_len.saturating_sub(1);
        }
        let done_len = self.count_status(TaskStatus::Done);
        if self.done_scroll >= done_len && done_len > 0 {
            self.done_scroll = done_len.saturating_sub(1);
        }
    }

    pub fn save_config(&self) {
        self.config.save(&self.db);
    }

    /// Returns true if a visual repaint is actually needed (so idle CPU stays ~0%).
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_tick);
        let dt_ms = elapsed.as_millis() as u64;
        self.last_tick += Duration::from_millis(dt_ms);
        let dt_sec = (dt_ms.min(500) as f64) / 1000.0;

        let mut dirty = false;

        // Smooth hover chrome fade
        let target_alpha = if self.is_hovered || self.capturing {
            1.0
        } else {
            0.0
        };
        if (self.hover_alpha - target_alpha).abs() > 0.002 {
            let speed = if target_alpha > self.hover_alpha {
                10.0
            } else {
                6.0
            };
            self.hover_alpha += (target_alpha - self.hover_alpha) * (dt_sec * speed).min(1.0);
            if (self.hover_alpha - target_alpha).abs() < 0.006 {
                self.hover_alpha = target_alpha;
            }
            dirty = true;
        }

        // Caret blink while typing a new task
        if self.capturing {
            let prev = (self.caret_phase as u64) % 2;
            self.caret_phase += dt_sec * 2.0;
            if (self.caret_phase as u64) % 2 != prev {
                dirty = true;
            }
        }

        // Midnight auto-archive rollover
        let today = today_date_key();
        if today != self.last_checked_day {
            self.last_checked_day = today;
            if let Ok(n) = self.db.archive_done_before_today() {
                if n > 0 {
                    self.reload_lists();
                    dirty = true;
                }
            }
        }

        dirty
    }

    pub fn apply_action(&mut self, action: Action) {
        let mut save = true;
        match action {
            Action::SetView(v) => {
                self.config.view_mode = v;
                self.capturing = false;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::ToggleNightMode => {
                self.config.night_mode = !self.config.night_mode;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::CycleAccent => {
                if self.config.night_mode {
                    self.config.night_mode = false;
                } else {
                    self.config.accent = self.config.accent.next();
                }
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::CycleOpacity => {
                // Cycles Deep OLED (0.94) -> Balanced (0.82) -> Frosted Glass (0.50) -> Ghost Read-Through (0.18)
                self.config.opacity = if self.config.opacity > 0.88 {
                    0.82
                } else if self.config.opacity > 0.65 {
                    0.50
                } else if self.config.opacity > 0.30 {
                    0.18
                } else {
                    0.94
                };
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::ToggleClickThrough => {
                self.click_through = !self.click_through;
                if self.click_through {
                    self.pre_click_through_opacity = Some(self.config.opacity);
                    self.config.opacity = 0.18;
                    self.capturing = false;
                    self.is_hovered = false;
                } else if let Some(prev) = self.pre_click_through_opacity.take() {
                    self.config.opacity = prev;
                }
                self.pending_click_through_sync = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::ToggleSound => {
                self.config.sound_enabled = !self.config.sound_enabled;
                if self.config.sound_enabled {
                    self.pending_sound = Some(SoundCue::Tap);
                }
            }
            Action::CycleSize => {
                if !self.config.size_preset.is_pill() {
                    self.config.last_expanded_size = self.config.size_preset;
                }
                self.config.size_preset = self.config.size_preset.next();
                if !self.config.size_preset.is_pill() {
                    self.config.last_expanded_size = self.config.size_preset;
                }
                self.pending_resize = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::TogglePill => {
                if self.config.size_preset.is_pill() {
                    self.config.size_preset = self.config.last_expanded_size;
                } else {
                    self.config.last_expanded_size = self.config.size_preset;
                    self.config.size_preset = SizePreset::Pill;
                }
                self.capturing = false;
                self.pending_resize = true;
                self.pending_show = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::SetSize(preset) => {
                if !preset.is_pill() {
                    self.config.last_expanded_size = preset;
                }
                self.config.size_preset = preset;
                self.pending_resize = true;
                self.pending_sound = Some(SoundCue::Tap);
            }
            Action::HideWindow => {
                self.capturing = false;
                self.pending_hide = true;
                save = false;
            }
            Action::StartCapture => {
                if self.click_through {
                    self.restore_click_through_after_capture = true;
                    self.click_through = false;
                    self.pending_click_through_sync = true;
                }
                if !self.config.size_preset.is_pill() {
                    self.config.view_mode = ViewMode::Board;
                }
                self.capturing = true;
                self.caret_phase = 0.0;
                self.pending_show = true;
                self.pending_activate_keyboard = true;
                save = false;
            }
            Action::CommitCapture => {
                let title = self.draft.trim().to_string();
                if !title.is_empty() && self.db.add_task(&title).is_ok() {
                    self.draft.clear();
                    self.todo_scroll = 0;
                    self.reload_lists();
                    self.pending_sound = Some(SoundCue::Add);
                }
                self.capturing = false;
                if self.restore_click_through_after_capture {
                    self.restore_click_through_after_capture = false;
                    self.click_through = true;
                    self.pending_click_through_sync = true;
                }
                save = false;
            }
            Action::CancelCapture => {
                self.capturing = false;
                self.draft.clear();
                if self.restore_click_through_after_capture {
                    self.restore_click_through_after_capture = false;
                    self.click_through = true;
                    self.pending_click_through_sync = true;
                }
                save = false;
            }
            Action::AdvanceTask(id) => {
                if let Some(cur) = self.tasks.iter().find(|t| t.id == id).map(|t| t.status) {
                    let next = cur.next();
                    if self.db.move_task(id, next).is_ok() {
                        self.reload_lists();
                        self.pending_sound = Some(if next == TaskStatus::Done {
                            SoundCue::Done
                        } else {
                            SoundCue::Move
                        });
                    }
                }
                save = false;
            }
            Action::RegressTask(id) => {
                if let Some(cur) = self.tasks.iter().find(|t| t.id == id).map(|t| t.status) {
                    let prev = cur.prev();
                    if self.db.move_task(id, prev).is_ok() {
                        self.reload_lists();
                        self.pending_sound = Some(SoundCue::Move);
                    }
                }
                save = false;
            }
            Action::DeleteTask(id) => {
                if self.db.delete_task(id).is_ok() {
                    self.reload_lists();
                    self.pending_sound = Some(SoundCue::Tap);
                }
                save = false;
            }
            Action::CompleteDoingAndNext => {
                if let Some(doing_id) = self
                    .tasks
                    .iter()
                    .find(|t| t.status == TaskStatus::Doing)
                    .map(|t| t.id)
                {
                    let next_todo = self
                        .tasks
                        .iter()
                        .find(|t| t.status == TaskStatus::Todo)
                        .map(|t| t.id);
                    if self.db.move_task(doing_id, TaskStatus::Done).is_ok() {
                        if let Some(nid) = next_todo {
                            let _ = self.db.move_task(nid, TaskStatus::Doing);
                        }
                        self.reload_lists();
                        self.pending_sound = Some(SoundCue::Done);
                    }
                } else if let Some(first_todo) = self
                    .tasks
                    .iter()
                    .find(|t| t.status == TaskStatus::Todo)
                    .map(|t| t.id)
                {
                    if self.db.move_task(first_todo, TaskStatus::Doing).is_ok() {
                        self.reload_lists();
                        self.pending_sound = Some(SoundCue::Move);
                    }
                }
                save = false;
            }
            Action::SwapToNextTodo => {
                let current_id = self
                    .tasks
                    .iter()
                    .find(|t| t.status == TaskStatus::Doing)
                    .map(|t| t.id);
                let next_todo = self
                    .tasks
                    .iter()
                    .find(|t| t.status == TaskStatus::Todo && Some(t.id) != current_id)
                    .map(|t| t.id);
                if let Some(nid) = next_todo {
                    if self.db.move_task(nid, TaskStatus::Doing).is_ok() {
                        self.reload_lists();
                        self.pending_sound = Some(SoundCue::Move);
                    }
                } else if let Some(cid) = current_id {
                    if self.db.move_task(cid, TaskStatus::Todo).is_ok() {
                        self.reload_lists();
                        self.pending_sound = Some(SoundCue::Move);
                    }
                }
                save = false;
            }
        }
        if save {
            self.save_config();
        }
    }

    pub fn count_status(&self, status: TaskStatus) -> usize {
        self.tasks.iter().filter(|t| t.status == status).count()
    }

    pub fn active_doing_task(&self) -> Option<&Task> {
        self.tasks.iter().find(|t| t.status == TaskStatus::Doing)
    }

    pub fn top_todo_task(&self) -> Option<&Task> {
        self.tasks.iter().find(|t| t.status == TaskStatus::Todo)
    }

    pub fn hit_test(&self, x: f64, y: f64, secondary: bool) -> Option<Action> {
        // Iterate in reverse so top-most controls ALWAYS win!
        for t in self.hit_targets.iter().rev() {
            if t.rect.contains(x, y) {
                if secondary {
                    return t.secondary_action.or(Some(t.action));
                }
                return Some(t.action);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_accent_is_exact_standby_gold_and_cycles() {
        let mut a = AccentTheme::Gold;
        let (r, g, b) = a.rgb();
        assert_eq!((r * 255.0).round() as u8, 198);
        assert_eq!((g * 255.0).round() as u8, 154);
        assert_eq!((b * 255.0).round() as u8, 52);

        for _ in 0..7 {
            a = a.next();
        }
        assert_eq!(a, AccentTheme::Gold);
    }

    #[test]
    fn complete_doing_auto_promotes_next_todo() {
        let mut st = AppState::new_preview();
        let t1 = st.db.add_task("First").unwrap();
        let t2 = st.db.add_task("Second").unwrap();
        st.db.move_task(t1.id, TaskStatus::Doing).unwrap();
        st.reload_lists();

        st.apply_action(Action::CompleteDoingAndNext);
        assert_eq!(st.active_doing_task().map(|t| t.id), Some(t2.id));
        assert_eq!(st.count_status(TaskStatus::Done), 1);
    }
}
