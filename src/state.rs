use crate::db::{ArchivedTask, Database, Task, TaskStatus, now_epoch, today_date_key};
use std::time::{Duration, Instant};

const MAX_TASK_DURATION_SECS: i64 = 7 * 24 * 3600;

#[derive(Debug, Clone, Copy)]
struct ActiveTaskTimer {
    task_id: i64,
    duration_secs: i64,
    started_instant: Instant,
    started_epoch: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DurationUnit {
    Hours,
    Minutes,
    Seconds,
}

impl DurationUnit {
    fn multiplier(self) -> f64 {
        match self {
            DurationUnit::Hours => 3600.0,
            DurationUnit::Minutes => 60.0,
            DurationUnit::Seconds => 1.0,
        }
    }

    fn bit(self) -> u8 {
        match self {
            DurationUnit::Hours => 1,
            DurationUnit::Minutes => 2,
            DurationUnit::Seconds => 4,
        }
    }
}

fn parse_unit_word(raw: &str, allow_single_letter: bool) -> Option<DurationUnit> {
    match raw.to_ascii_lowercase().as_str() {
        "h" if allow_single_letter => Some(DurationUnit::Hours),
        "hr" | "hrs" | "hour" | "hours" => Some(DurationUnit::Hours),
        "m" if allow_single_letter => Some(DurationUnit::Minutes),
        "min" | "mins" | "minute" | "minutes" => Some(DurationUnit::Minutes),
        "s" if allow_single_letter => Some(DurationUnit::Seconds),
        "sec" | "secs" | "second" | "seconds" => Some(DurationUnit::Seconds),
        _ => None,
    }
}

fn parse_positive_number(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let mut has_digit = false;
    let mut dot_count = 0usize;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            has_digit = true;
        } else if b == b'.' {
            dot_count += 1;
            if dot_count > 1 {
                return None;
            }
        } else {
            return None;
        }
    }
    if !has_digit {
        return None;
    }
    let val = s.parse::<f64>().ok()?;
    if val.is_finite() && val > 0.0 {
        Some(val)
    } else {
        None
    }
}

/// Parses compact tokens like `25m`, `1.5h`, `45s`, `1h30m`, `2m30s`, `15min`.
fn parse_compact_duration_token(tok: &str) -> Option<(f64, u8)> {
    let bytes = tok.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut i = 0usize;
    let mut total_secs = 0.0f64;
    let mut used_mask = 0u8;
    let mut parts = 0usize;

    while i < bytes.len() {
        let num_start = i;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        let num = parse_positive_number(&tok[num_start..i])?;

        let unit_start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        if unit_start == i {
            return None;
        }
        let unit = parse_unit_word(&tok[unit_start..i], true)?;
        if (used_mask & unit.bit()) != 0 {
            return None;
        }
        used_mask |= unit.bit();
        total_secs += num * unit.multiplier();
        parts += 1;
    }

    if parts == 0 {
        return None;
    }
    Some((total_secs, used_mask))
}

/// Parses a duration phrase like `25m`, `1h 30m`, `15 min`, `(20m)`, `[1h 15m]`, `@10m`.
fn parse_duration_phrase(raw: &str) -> Option<i64> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if (s.starts_with('(') && s.ends_with(')')) || (s.starts_with('[') && s.ends_with(']')) {
        s = s[1..s.len() - 1].trim();
    }
    if let Some(rest) = s.strip_prefix('@').or_else(|| s.strip_prefix('/')) {
        s = rest.trim();
    }
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.is_empty() || tokens.len() > 6 {
        return None;
    }

    let mut i = 0usize;
    let mut total_secs = 0.0f64;
    let mut used_mask = 0u8;

    while i < tokens.len() {
        if let Some((secs, mask)) = parse_compact_duration_token(tokens[i]) {
            if (used_mask & mask) != 0 {
                return None;
            }
            used_mask |= mask;
            total_secs += secs;
            i += 1;
        } else if i + 1 < tokens.len() {
            let num = parse_positive_number(tokens[i])?;
            let unit = parse_unit_word(tokens[i + 1], false)?;
            if (used_mask & unit.bit()) != 0 {
                return None;
            }
            used_mask |= unit.bit();
            total_secs += num * unit.multiplier();
            i += 2;
        } else {
            return None;
        }
    }

    let rounded = total_secs.round() as i64;
    if (1..=MAX_TASK_DURATION_SECS).contains(&rounded) {
        Some(rounded)
    } else {
        None
    }
}

fn trim_trailing_separator(s: &str) -> &str {
    let mut out = s.trim_end();
    if let Some(last) = out.chars().last() {
        if matches!(last, '-' | '—' | '–' | ':' | '|' | '/') {
            let prefix = &out[..out.len() - last.len_utf8()];
            if prefix.is_empty() || prefix.ends_with(char::is_whitespace) || matches!(last, ':' | '|' | '—' | '–') {
                out = prefix.trim_end();
            }
        }
    }
    out
}

fn trim_leading_separator(s: &str) -> &str {
    let mut out = s.trim_start();
    if let Some(first) = out.chars().next() {
        if matches!(first, '-' | '—' | '–' | ':' | '|' | '/') {
            let suffix = &out[first.len_utf8()..];
            if suffix.is_empty() || suffix.starts_with(char::is_whitespace) || matches!(first, ':' | '|' | '—' | '–') {
                out = suffix.trim_start();
            }
        }
    }
    out
}

fn word_spans(s: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    for (idx, ch) in s.char_indices() {
        if ch.is_whitespace() {
            if let Some(st) = start.take() {
                spans.push((st, idx));
            }
        } else if start.is_none() {
            start = Some(idx);
        }
    }
    if let Some(st) = start {
        spans.push((st, s.len()));
    }
    spans
}

/// Extracts an optional custom task timer duration from user input while stripping it from
/// the displayed title so the timer stays invisible on the UI.
///
/// Examples:
/// - `"Write report 25m"` -> `("Write report", Some(1500))`
/// - `"Deep work (1h 30m)"` -> `("Deep work", Some(5400))`
/// - `"10s Test task"` -> `("Test task", Some(10))`
/// - `"Review PR #42"` -> `("Review PR #42", None)`
pub fn parse_task_input(raw: &str) -> (String, Option<i64>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), None);
    }

    // If the entire entry is a duration (e.g. "10s"), keep it as the title so it's never blank.
    if let Some(secs) = parse_duration_phrase(trimmed) {
        return (trimmed.to_string(), Some(secs));
    }

    // Check trailing bracketed duration: e.g. "Deep work (1h 30m)" or "Fix bug [15 min]"
    for (open, close) in [('(', ')'), ('[', ']')] {
        if trimmed.ends_with(close) {
            if let Some(open_idx) = trimmed.rfind(open) {
                let candidate = &trimmed[open_idx..];
                if let Some(secs) = parse_duration_phrase(candidate) {
                    let prefix = trim_trailing_separator(&trimmed[..open_idx]);
                    if !prefix.is_empty() {
                        return (prefix.to_string(), Some(secs));
                    }
                }
            }
        }
    }

    let spans = word_spans(trimmed);
    if spans.len() >= 2 {
        let max_k = (spans.len() - 1).min(6);

        // Trailing duration phrase (longest match first, e.g. "1h 30m" before "30m")
        for k in (1..=max_k).rev() {
            let split_idx = spans[spans.len() - k].0;
            let candidate = &trimmed[split_idx..];
            if let Some(secs) = parse_duration_phrase(candidate) {
                let prefix = trim_trailing_separator(&trimmed[..split_idx]);
                if !prefix.is_empty() {
                    return (prefix.to_string(), Some(secs));
                }
            }
        }

        // Leading duration phrase (longest match first, e.g. "25m Write report")
        for k in (1..=max_k).rev() {
            let split_idx = spans[k - 1].1;
            let candidate = &trimmed[..split_idx];
            if let Some(secs) = parse_duration_phrase(candidate) {
                let rest = trim_leading_separator(&trimmed[split_idx..]);
                if !rest.is_empty() {
                    return (rest.to_string(), Some(secs));
                }
            }
        }
    }

    (trimmed.to_string(), None)
}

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
    TimerComplete,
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
    active_timer: Option<ActiveTaskTimer>,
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

        let mut state = Self {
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
            active_timer: None,
        };
        state.sync_active_timer();
        state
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
        self.sync_active_timer();
    }

    fn sync_active_timer(&mut self) {
        let active = self.active_doing_task().and_then(|t| {
            let dur = t.duration_secs.filter(|&d| d > 0)?;
            Some((t.id, dur, t.started_at))
        });

        match active {
            Some((task_id, duration_secs, started_at)) => {
                let now_ts = now_epoch();
                let started_epoch = started_at.unwrap_or(now_ts);
                let unchanged = self.active_timer.is_some_and(|cur| {
                    cur.task_id == task_id
                        && cur.duration_secs == duration_secs
                        && cur.started_epoch == started_epoch
                });
                if !unchanged {
                    let elapsed_secs = now_ts.saturating_sub(started_epoch).max(0) as u64;
                    let started_instant = Instant::now()
                        .checked_sub(Duration::from_secs(elapsed_secs))
                        .unwrap_or_else(Instant::now);
                    self.active_timer = Some(ActiveTaskTimer {
                        task_id,
                        duration_secs,
                        started_instant,
                        started_epoch,
                    });
                }
            }
            None => {
                self.active_timer = None;
            }
        }
    }

    fn check_task_timer(&mut self, now_inst: Instant, now_ts: i64) -> bool {
        let Some(timer) = self.active_timer else {
            return false;
        };
        let mono_done = now_inst.saturating_duration_since(timer.started_instant)
            >= Duration::from_secs(timer.duration_secs as u64);
        // Wall-clock fallback with +1s grace catches macOS sleep/wake without sub-second early firing.
        let wall_done = now_ts.saturating_sub(timer.started_epoch) >= timer.duration_secs + 1;

        if !mono_done && !wall_done {
            return false;
        }

        self.complete_doing_from_timer(timer.task_id)
    }

    fn complete_doing_from_timer(&mut self, expected_doing_id: i64) -> bool {
        let Some(doing_id) = self
            .active_doing_task()
            .map(|t| t.id)
            .filter(|&id| id == expected_doing_id)
        else {
            self.sync_active_timer();
            return false;
        };

        let next_todo = self.top_todo_task().map(|t| t.id);
        if self.db.move_task(doing_id, TaskStatus::Done).is_ok() {
            if let Some(nid) = next_todo {
                let _ = self.db.move_task(nid, TaskStatus::Doing);
            }
            self.active_timer = None;
            self.reload_lists();
            self.pending_sound = Some(SoundCue::TimerComplete);
            return true;
        }
        false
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

        // Hidden active-task timer completion -> auto-move Doing to Done & pull next To Do
        if self.check_task_timer(now, now_epoch()) {
            dirty = true;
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
                let raw = self.draft.trim().to_string();
                if !raw.is_empty() {
                    let (title, duration_secs) = parse_task_input(&raw);
                    if self.db.add_task_with_duration(&title, duration_secs).is_ok() {
                        self.draft.clear();
                        self.todo_scroll = 0;
                        self.reload_lists();
                        self.pending_sound = Some(SoundCue::Add);
                    }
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

    #[test]
    fn parse_task_input_extracts_custom_durations_cleanly() {
        assert_eq!(
            parse_task_input("Write report 25m"),
            ("Write report".to_string(), Some(1500))
        );
        assert_eq!(
            parse_task_input("Quick check 45s"),
            ("Quick check".to_string(), Some(45))
        );
        assert_eq!(
            parse_task_input("Deep work 1h 30m"),
            ("Deep work".to_string(), Some(5400))
        );
        assert_eq!(
            parse_task_input("Deep work 1h30m"),
            ("Deep work".to_string(), Some(5400))
        );
        assert_eq!(
            parse_task_input("Fix auth (15 min)"),
            ("Fix auth".to_string(), Some(900))
        );
        assert_eq!(
            parse_task_input("Ship feature - 1.5h"),
            ("Ship feature".to_string(), Some(5400))
        );
        assert_eq!(
            parse_task_input("Refactor @20m"),
            ("Refactor".to_string(), Some(1200))
        );
        assert_eq!(
            parse_task_input("25m Write report"),
            ("Write report".to_string(), Some(1500))
        );
        assert_eq!(parse_task_input("10s"), ("10s".to_string(), Some(10)));

        // Normal titles without durations stay untouched
        assert_eq!(
            parse_task_input("Ship v0.2 DMG"),
            ("Ship v0.2 DMG".to_string(), None)
        );
        assert_eq!(
            parse_task_input("Review PR #42"),
            ("Review PR #42".to_string(), None)
        );
        assert_eq!(
            parse_task_input("Call at 9am"),
            ("Call at 9am".to_string(), None)
        );
        assert_eq!(
            parse_task_input("Fix bug 0m"),
            ("Fix bug 0m".to_string(), None)
        );
    }

    #[test]
    fn hidden_timer_auto_completes_pulls_next_and_allows_manual_move_back() {
        let mut st = AppState::new_preview();

        // Add two tasks with custom durations via quick capture
        st.draft = "Second task 20s".to_string();
        st.apply_action(Action::CommitCapture);
        st.draft = "First task 10s".to_string();
        st.apply_action(Action::CommitCapture);

        // Titles have duration stripped so nothing shows on the UI
        assert!(st.tasks.iter().any(|t| t.title == "First task" && t.duration_secs == Some(10)));
        assert!(st.tasks.iter().any(|t| t.title == "Second task" && t.duration_secs == Some(20)));
        // Timer does NOT start while tasks are still in To Do
        assert!(st.active_timer.is_none());

        let first_id = st.tasks.iter().find(|t| t.title == "First task").unwrap().id;
        let second_id = st.tasks.iter().find(|t| t.title == "Second task").unwrap().id;

        // Move first task to Doing -> hidden timer starts
        st.apply_action(Action::AdvanceTask(first_id));
        st.pending_sound = None;
        let timer_before = st.active_timer.expect("timer should start in Doing");
        assert_eq!(timer_before.task_id, first_id);
        assert_eq!(timer_before.duration_secs, 10);

        // Not expired yet at +5s
        let mid = timer_before.started_instant + Duration::from_secs(5);
        assert!(!st.check_task_timer(mid, timer_before.started_epoch + 5));
        assert_eq!(st.active_doing_task().map(|t| t.id), Some(first_id));

        // Adding a new To Do task does not disturb the running Doing timer
        st.draft = "Third task 30m".to_string();
        st.apply_action(Action::CommitCapture);
        st.pending_sound = None;
        assert_eq!(
            st.active_timer.map(|t| t.started_instant),
            Some(timer_before.started_instant)
        );

        // Expire at +10s -> First task moves to Done, top To Do (Third task) is pulled to Doing
        let third_id = st.tasks.iter().find(|t| t.title == "Third task").unwrap().id;
        let done_inst = timer_before.started_instant + Duration::from_secs(10);
        assert!(st.check_task_timer(done_inst, timer_before.started_epoch + 10));
        assert_eq!(st.pending_sound, Some(SoundCue::TimerComplete));
        assert_eq!(
            st.tasks.iter().find(|t| t.id == first_id).unwrap().status,
            TaskStatus::Done
        );
        assert_eq!(st.active_doing_task().map(|t| t.id), Some(third_id));
        assert_eq!(st.active_timer.map(|t| t.task_id), Some(third_id));
        assert_eq!(st.active_timer.map(|t| t.duration_secs), Some(1800));

        // User wasn't actually done -> manually moves First task back from Done to Doing
        st.apply_action(Action::RegressTask(first_id));
        assert_eq!(st.active_doing_task().map(|t| t.id), Some(first_id));
        assert_eq!(
            st.tasks.iter().find(|t| t.id == third_id).unwrap().status,
            TaskStatus::Todo
        );
        // Fresh timer starts for First task with its original 10s duration
        assert_eq!(st.active_timer.map(|t| t.task_id), Some(first_id));
        assert_eq!(st.active_timer.map(|t| t.duration_secs), Some(10));
        let _ = second_id;
    }

    #[test]
    fn hidden_timer_clears_doing_when_todo_is_empty() {
        let mut st = AppState::new_preview();
        let t = st.db.add_task_with_duration("Solo task", Some(5)).unwrap();
        st.reload_lists();

        st.apply_action(Action::AdvanceTask(t.id));
        st.pending_sound = None;
        let timer = st.active_timer.expect("timer active");

        let expired = timer.started_instant + Duration::from_secs(5);
        assert!(st.check_task_timer(expired, timer.started_epoch + 5));
        assert_eq!(st.pending_sound, Some(SoundCue::TimerComplete));
        assert!(st.active_doing_task().is_none());
        assert!(st.active_timer.is_none());
        assert_eq!(st.count_status(TaskStatus::Done), 1);
    }
}
