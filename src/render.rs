use crate::db::{Task, TaskStatus, format_archive_day};
use crate::icons::*;
use crate::state::*;
use crate::theme::*;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};

pub fn render_standby(state: &mut AppState, width: f64, height: f64) {
    state.hit_targets.clear();

    let theme = Theme::resolve(
        state.config.night_mode,
        state.config.accent,
        state.config.opacity,
    );
    let outer_r = state.config.size_preset.corner_radius();

    // 1. Deep translucent OLED obsidian glass (clipped cleanly to NSVisualEffectView mask)
    fill_rounded_rect(0.0, 0.0, width, height, outer_r, theme.glass_bg);

    // Whisper-subtle Apple edge hairline (tinted accent when click-through Ghost is active)
    let edge_col = if state.click_through {
        theme.accent.with_alpha(0.60)
    } else {
        theme.outer_border
    };
    stroke_rounded_rect(
        0.5,
        0.5,
        width - 1.0,
        height - 1.0,
        outer_r - 0.5,
        if state.click_through { 1.1 } else { 0.8 },
        edge_col,
    );

    if state.config.size_preset.is_pill() {
        render_mini_pill(state, &theme, width, height);
        return;
    }

    let scale = (height / 246.0).clamp(0.82, 1.24);

    // 2. Render active Apple StandBy Kanban view
    match state.config.view_mode {
        ViewMode::Board => render_board_view(state, &theme, width, height, scale),
        ViewMode::Focus => render_focus_view(state, &theme, width, height, scale),
        ViewMode::Log => render_log_view(state, &theme, width, height, scale),
    }

    // 3. Hover-only minimalist Apple StandBy chrome capsules (fade completely away when idle)
    if state.hover_alpha > 0.01 {
        render_hover_chrome(state, &theme, width, height, scale, state.hover_alpha);
    }
}

// ============================================================================
// MINI PILL MODE (296 x 48 floating capsule)
// ============================================================================

fn render_mini_pill(state: &mut AppState, theme: &Theme, width: f64, height: f64) {
    let cy = height * 0.5;

    if state.capturing {
        // Inline Brain-Dump capture right inside the floating pill
        let pad = 12.0;
        let btn_d = 26.0;
        let box_x = pad;
        let box_y = 8.0;
        let box_h = height - 16.0;
        let box_w = width - pad * 2.0 - btn_d - 8.0;

        fill_rounded_rect(box_x, box_y, box_w, box_h, box_h * 0.5, theme.item_bg);
        stroke_rounded_rect(
            box_x,
            box_y,
            box_w,
            box_h,
            box_h * 0.5,
            1.1,
            theme.accent.with_alpha(0.75),
        );

        let font = apple_font(12.5, Weight::Medium, FontDesign::Default);
        let show_caret = (state.caret_phase as u64) % 2 == 0;
        if state.draft.is_empty() {
            let placeholder = if show_caret { "| New task..." } else { "New task..." };
            draw_text_left_mid(
                placeholder,
                box_x + 11.0,
                cy,
                box_w - 20.0,
                &font,
                theme.secondary,
                0.0,
            );
        } else {
            let shown = if show_caret {
                format!("{}|", state.draft)
            } else {
                state.draft.clone()
            };
            draw_text_left_mid(
                &shown,
                box_x + 11.0,
                cy,
                box_w - 20.0,
                &font,
                theme.primary,
                0.0,
            );
        }

        // Confirm '+' circle button
        let cx = width - pad - btn_d * 0.5;
        let btn_rect = Rect::new(cx - btn_d * 0.5, cy - btn_d * 0.5, btn_d, btn_d);
        let hovered = btn_rect.contains(state.cursor_x, state.cursor_y);
        fill_circle(
            cx,
            cy,
            btn_d * 0.5,
            if hovered {
                theme.accent
            } else {
                theme.accent.with_alpha(0.90)
            },
        );
        draw_plus_icon(cx, cy, 12.0, Rgba::new(0.05, 0.05, 0.06, 1.0));
        state.hit_targets.push(HitTarget {
            rect: btn_rect,
            action: Action::CommitCapture,
            secondary_action: None,
        });
        return;
    }

    // 1. Left single color-cycle dot
    let dot_cx = 20.0;
    let dot_rect = Rect::new(dot_cx - 11.0, cy - 11.0, 22.0, 22.0);
    if dot_rect.contains(state.cursor_x, state.cursor_y) {
        fill_circle(dot_cx, cy, 10.0, theme.pill_hover_bg.with_alpha(0.35));
    }
    fill_circle(dot_cx, cy, 4.8, theme.accent);
    stroke_circle(dot_cx, cy, 6.5, 0.9, theme.primary.with_alpha(0.45));
    state.hit_targets.push(HitTarget {
        rect: dot_rect,
        action: Action::CycleAccent,
        secondary_action: Some(Action::ToggleNightMode),
    });

    // 2. Counts + Active Doing/ToDo task (draggable glass area!)
    let todo = state.count_status(TaskStatus::Todo);
    let doing = state.count_status(TaskStatus::Doing);
    let done = state.count_status(TaskStatus::Done);
    let counts = format!("{todo}·{doing}·{done}");
    let count_font = apple_font(12.5, Weight::Bold, FontDesign::Tabular);
    draw_text_left_mid(&counts, 36.0, cy, 44.0, &count_font, theme.accent, 0.2);

    let title = state
        .active_doing_task()
        .or_else(|| state.top_todo_task())
        .map(|t| t.title.as_str())
        .unwrap_or("All clear");
    let title_font = apple_font(12.5, Weight::Medium, FontDesign::Default);
    draw_text_left_mid(title, 78.0, cy, width - 166.0, &title_font, theme.primary, 0.0);

    // 3. Right pill controls: [+] [Ghost ◐] [Open ⤢]
    let btn_sz = 22.0;
    let gap = 5.0;
    let mut rx = width - 14.0 - btn_sz;

    // Expand back to board
    {
        let r = Rect::new(rx, cy - btn_sz * 0.5, btn_sz, btn_sz);
        fill_circle(
            rx + btn_sz * 0.5,
            cy,
            btn_sz * 0.5,
            if r.contains(state.cursor_x, state.cursor_y) {
                theme.accent_dim.with_alpha(0.45)
            } else {
                theme.accent_dim.with_alpha(0.28)
            },
        );
        draw_size_icon(rx + btn_sz * 0.5, cy, 10.5, theme.accent);
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::TogglePill,
            secondary_action: None,
        });
        rx -= btn_sz + gap;
    }

    // Ghost / Opacity toggle (right-click for Click-Through!)
    {
        let r = Rect::new(rx, cy - btn_sz * 0.5, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) || theme.is_ghost {
            fill_circle(
                rx + btn_sz * 0.5,
                cy,
                btn_sz * 0.5,
                if theme.is_ghost {
                    theme.accent_dim.with_alpha(0.32)
                } else {
                    theme.pill_hover_bg.with_alpha(0.35)
                },
            );
        }
        draw_opacity_icon(
            rx + btn_sz * 0.5,
            cy,
            10.5,
            if theme.is_ghost {
                theme.accent
            } else {
                theme.primary.with_alpha(0.84)
            },
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleOpacity,
            secondary_action: Some(Action::ToggleClickThrough),
        });
        rx -= btn_sz + gap;
    }

    // Quick-add '+' inside pill
    {
        let r = Rect::new(rx, cy - btn_sz * 0.5, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(rx + btn_sz * 0.5, cy, btn_sz * 0.5, theme.pill_hover_bg.with_alpha(0.35));
        }
        draw_plus_icon(rx + btn_sz * 0.5, cy, 10.5, theme.primary.with_alpha(0.88));
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::StartCapture,
            secondary_action: None,
        });
    }
}

// ============================================================================
// VIEW 1: BOARD VIEW (To Do | Doing 1/1 | Done)
// ============================================================================

fn render_board_view(
    state: &mut AppState,
    theme: &Theme,
    width: f64,
    height: f64,
    scale: f64,
) {
    let side_pad = 14.0 * scale;
    let top_y = 32.0 * scale;
    let bottom_pad = 14.0 * scale;
    let gap = 10.0 * scale;
    let col_w = (width - side_pad * 2.0 - gap * 2.0) / 3.0;
    let col_h = height - top_y - bottom_pad;
    let col_r = 18.0 * scale;

    for (idx, status) in TaskStatus::ALL.iter().enumerate() {
        let cx = side_pad + (idx as f64) * (col_w + gap);
        let col_rect = Rect::new(cx, top_y, col_w, col_h);

        fill_rounded_rect(col_rect.x, col_rect.y, col_rect.w, col_rect.h, col_r, theme.card_bg);
        stroke_rounded_rect(
            col_rect.x + 0.4,
            col_rect.y + 0.4,
            col_rect.w - 0.8,
            col_rect.h - 0.8,
            col_r - 0.4,
            0.75,
            theme.card_border,
        );

        render_kanban_column(state, theme, *status, col_rect, scale);
    }
}

fn render_kanban_column(
    state: &mut AppState,
    theme: &Theme,
    status: TaskStatus,
    rect: Rect,
    scale: f64,
) {
    let pad = 10.0 * scale;
    let header_cy = rect.y + 18.0 * scale;
    let count = state.count_status(status);

    // Bold SF Pro Rounded StandBy column header
    let header_font = apple_font(13.5 * scale, Weight::Bold, FontDesign::Rounded);
    draw_text_left_mid(
        status.label(),
        rect.x + pad,
        header_cy,
        rect.w * 0.56,
        &header_font,
        theme.accent,
        -0.1,
    );

    // Right side of header: count badge (+ quick-add '+' circle in To Do)
    let count_font = apple_font(11.0 * scale, Weight::Semibold, FontDesign::Tabular);
    if status == TaskStatus::Todo {
        let plus_d = 18.0 * scale;
        let plus_cx = rect.x + rect.w - pad - plus_d * 0.5;
        let plus_rect = Rect::new(
            plus_cx - plus_d * 0.5,
            header_cy - plus_d * 0.5,
            plus_d,
            plus_d,
        );
        let hovered = plus_rect.contains(state.cursor_x, state.cursor_y);
        fill_circle(
            plus_cx,
            header_cy,
            plus_d * 0.5,
            if state.capturing || hovered {
                theme.accent
            } else {
                theme.accent_dim.with_alpha(0.35)
            },
        );
        draw_plus_icon(
            plus_cx,
            header_cy,
            9.5 * scale,
            if state.capturing || hovered {
                Rgba::new(0.05, 0.05, 0.06, 1.0)
            } else {
                theme.accent
            },
        );
        state.hit_targets.push(HitTarget {
            rect: plus_rect,
            action: if state.capturing {
                Action::CommitCapture
            } else {
                Action::StartCapture
            },
            secondary_action: Some(Action::CancelCapture),
        });

        draw_text_right_mid(
            &count.to_string(),
            plus_cx - plus_d * 0.5 - 6.0 * scale,
            header_cy,
            30.0 * scale,
            &count_font,
            theme.secondary,
            0.0,
        );
    } else if status == TaskStatus::Doing {
        draw_text_right_mid(
            &format!("{count}/1"),
            rect.x + rect.w - pad,
            header_cy,
            34.0 * scale,
            &count_font,
            if count == 1 {
                theme.accent.with_alpha(0.85)
            } else {
                theme.secondary
            },
            0.0,
        );
    } else {
        draw_text_right_mid(
            &count.to_string(),
            rect.x + rect.w - pad,
            header_cy,
            30.0 * scale,
            &count_font,
            theme.secondary,
            0.0,
        );
    }

    // Cards list region
    let mut y = rect.y + 34.0 * scale;
    let item_h = 28.0 * scale;
    let item_gap = 6.0 * scale;
    let item_r = 9.5 * scale;
    let item_w = rect.w - pad * 2.0;
    let max_y = rect.y + rect.h - pad;

    // Inline Quick-Capture input row at top of To Do when capturing
    if status == TaskStatus::Todo && state.capturing {
        let cap_rect = Rect::new(rect.x + pad, y, item_w, item_h);
        fill_rounded_rect(cap_rect.x, cap_rect.y, cap_rect.w, cap_rect.h, item_r, theme.item_hover_bg);
        stroke_rounded_rect(
            cap_rect.x,
            cap_rect.y,
            cap_rect.w,
            cap_rect.h,
            item_r,
            1.15,
            theme.accent.with_alpha(0.85),
        );

        let font = apple_font(11.5 * scale, Weight::Medium, FontDesign::Default);
        let show_caret = (state.caret_phase as u64) % 2 == 0;
        let text = if state.draft.is_empty() {
            if show_caret { "| Type task..." } else { "Type task..." }.to_string()
        } else if show_caret {
            format!("{}|", state.draft)
        } else {
            state.draft.clone()
        };
        let col = if state.draft.is_empty() {
            theme.secondary
        } else {
            theme.primary
        };
        draw_text_left_mid(
            &text,
            cap_rect.x + 8.0 * scale,
            cap_rect.y + cap_rect.h * 0.5,
            cap_rect.w - 16.0 * scale,
            &font,
            col,
            0.0,
        );
        y += item_h + item_gap;
    }

    let col_tasks: Vec<Task> = state
        .tasks
        .iter()
        .filter(|t| t.status == status)
        .cloned()
        .collect();

    if col_tasks.is_empty() && !(status == TaskStatus::Todo && state.capturing) {
        let empty_font = apple_font(11.2 * scale, Weight::Regular, FontDesign::Default);
        let empty_msg = match status {
            TaskStatus::Todo => "Click + to add",
            TaskStatus::Doing => "1 task lock",
            TaskStatus::Done => "Resets daily",
        };
        draw_text_centered_at(
            empty_msg,
            rect.x + rect.w * 0.5,
            rect.y + rect.h * 0.56,
            item_w,
            &empty_font,
            theme.tertiary.with_alpha(0.70),
            0.0,
            None,
        );
        return;
    }

    let scroll = match status {
        TaskStatus::Todo => state.todo_scroll,
        TaskStatus::Done => state.done_scroll,
        TaskStatus::Doing => 0,
    };

    let task_font = apple_font(11.5 * scale, Weight::Medium, FontDesign::Default);
    let doing_font = apple_font(12.0 * scale, Weight::Semibold, FontDesign::Default);

    for task in col_tasks.iter().skip(scroll) {
        if y + item_h > max_y + 1.0 {
            // Subtle overflow indicator dot if more tasks below
            let more_font = apple_font(9.5 * scale, Weight::Semibold, FontDesign::Tabular);
            draw_text_centered_at(
                "···",
                rect.x + rect.w * 0.5,
                rect.y + rect.h - 6.0 * scale,
                30.0,
                &more_font,
                theme.tertiary,
                1.0,
                None,
            );
            break;
        }

        let card_rect = Rect::new(rect.x + pad, y, item_w, item_h);
        let card_hovered = card_rect.contains(state.cursor_x, state.cursor_y);
        let is_doing = status == TaskStatus::Doing;
        let is_done = status == TaskStatus::Done;

        let fill = if is_doing {
            if card_hovered {
                theme.accent_dim.with_alpha(0.40)
            } else {
                theme.accent_dim.with_alpha(0.28)
            }
        } else if card_hovered {
            theme.item_hover_bg
        } else {
            theme.item_bg
        };

        fill_rounded_rect(card_rect.x, card_rect.y, card_rect.w, card_rect.h, item_r, fill);

        if is_doing {
            stroke_rounded_rect(
                card_rect.x + 0.5,
                card_rect.y + 0.5,
                card_rect.w - 1.0,
                card_rect.h - 1.0,
                item_r - 0.5,
                1.2,
                theme.accent.with_alpha(0.82),
            );
        }

        let del_w = if card_hovered { 18.0 * scale } else { 4.0 * scale };
        let text_col = if is_done {
            theme.secondary.with_alpha(0.68)
        } else if is_doing {
            theme.primary
        } else {
            theme.primary.with_alpha(0.92)
        };

        draw_text_left_mid(
            &task.title,
            card_rect.x + 8.5 * scale,
            card_rect.y + card_rect.h * 0.5,
            card_rect.w - 12.0 * scale - del_w,
            if is_doing { &doing_font } else { &task_font },
            text_col,
            0.0,
        );

        // Full-card hit target: Left-click advances, Right-click moves back
        state.hit_targets.push(HitTarget {
            rect: card_rect,
            action: Action::AdvanceTask(task.id),
            secondary_action: Some(Action::RegressTask(task.id)),
        });

        // Hover-revealed crisp 'x' delete button on top of card right edge
        if card_hovered {
            let del_cx = card_rect.x + card_rect.w - 11.0 * scale;
            let del_cy = card_rect.y + card_rect.h * 0.5;
            let del_rect = Rect::new(
                del_cx - 9.0 * scale,
                card_rect.y,
                18.0 * scale,
                card_rect.h,
            );
            let del_hov = del_rect.contains(state.cursor_x, state.cursor_y);
            draw_close_icon(
                del_cx,
                del_cy,
                7.2 * scale,
                if del_hov {
                    theme.danger_red
                } else {
                    theme.secondary
                },
            );
            state.hit_targets.push(HitTarget {
                rect: del_rect,
                action: Action::DeleteTask(task.id),
                secondary_action: None,
            });
        }

        y += item_h + item_gap;
    }
}

// ============================================================================
// VIEW 2: APPLE STANDBY FOCUS VIEW (Exact visual sibling of StandBy Timer!)
// ============================================================================

fn render_focus_view(
    state: &mut AppState,
    theme: &Theme,
    width: f64,
    height: f64,
    scale: f64,
) {
    let cy = height * 0.50;
    let btn_r = 28.0 * scale;
    let left_pad = 30.0 * scale;

    // 1. Primary circular StandBy Gold-ringed Complete button (exact Pause button twin!)
    let c1_x = left_pad + btn_r;
    let c1_rect = Rect::new(c1_x - btn_r, cy - btn_r, btn_r * 2.0, btn_r * 2.0);
    let c1_hov = c1_rect.contains(state.cursor_x, state.cursor_y);
    fill_circle(
        c1_x,
        cy,
        btn_r,
        if c1_hov {
            theme.accent_dim.with_alpha(0.42)
        } else {
            theme.accent_dim.with_alpha(0.28)
        },
    );
    stroke_circle(c1_x, cy, btn_r - 1.5, 3.0 * scale, theme.accent);
    draw_check_icon(c1_x, cy, 24.0 * scale, theme.accent);
    state.hit_targets.push(HitTarget {
        rect: c1_rect,
        action: Action::CompleteDoingAndNext,
        secondary_action: None,
    });

    // 2. Secondary circular dark-graphite Swap/Next button (exact X button twin!)
    let c2_x = c1_x + btn_r * 2.0 + 14.0 * scale;
    let c2_rect = Rect::new(c2_x - btn_r, cy - btn_r, btn_r * 2.0, btn_r * 2.0);
    let c2_hov = c2_rect.contains(state.cursor_x, state.cursor_y);
    fill_circle(
        c2_x,
        cy,
        btn_r,
        if c2_hov {
            theme.item_hover_bg
        } else {
            theme.item_bg
        },
    );
    draw_arrow_right(c2_x, cy, 22.0 * scale, theme.primary.with_alpha(0.92));
    state.hit_targets.push(HitTarget {
        rect: c2_rect,
        action: Action::SwapToNextTodo,
        secondary_action: None,
    });

    // 3. Right oversized Apple StandBy single-task headline (exact timer digits placement!)
    let text_x = c2_x + btn_r + 22.0 * scale;
    let text_w = (width - text_x - 24.0 * scale).max(120.0);

    let doing = state.active_doing_task();
    let up_next = state.top_todo_task();

    let eyebrow = if doing.is_some() {
        "Current Focus"
    } else if up_next.is_some() {
        "Up Next"
    } else {
        "StandBy Kanban"
    };
    let eye_font = apple_font(12.5 * scale, Weight::Semibold, FontDesign::Default);
    draw_text_right_mid(
        eyebrow,
        width - 24.0 * scale,
        height * 0.25,
        text_w,
        &eye_font,
        theme.accent.with_alpha(0.88),
        0.1,
    );

    let headline = doing
        .or(up_next)
        .map(|t| t.title.as_str())
        .unwrap_or("All tasks done");
    let head_size = if headline.len() > 26 {
        24.0 * scale
    } else if headline.len() > 16 {
        29.0 * scale
    } else {
        36.0 * scale
    };
    let head_font = apple_font(head_size, Weight::Bold, FontDesign::Rounded);
    let y_offset = if headline.len() > 22 {
        head_size * 0.92
    } else {
        head_size * 0.62
    };
    let head_rect = CGRect::new(
        CGPoint::new(text_x, cy - y_offset),
        CGSize::new(text_w, head_size * 2.5),
    );
    draw_text_ex(
        headline,
        head_rect,
        &head_font,
        theme.accent,
        Align::Right,
        -0.5,
        false,
        None,
    );

    // 4. Bottom subtle status & quick-add pills (identical bottom row geometry to StandBy Timer!)
    let todo_c = state.count_status(TaskStatus::Todo);
    let done_c = state.count_status(TaskStatus::Done);
    let foot_y = height - 34.0 * scale;
    let pill_h = 22.0 * scale;

    // Bottom-left quick capture pill
    let add_w = 78.0 * scale;
    let add_rect = Rect::new(22.0 * scale, foot_y, add_w, pill_h);
    fill_rounded_rect(
        add_rect.x,
        add_rect.y,
        add_rect.w,
        add_rect.h,
        pill_h * 0.5,
        if add_rect.contains(state.cursor_x, state.cursor_y) {
            theme.item_hover_bg
        } else {
            theme.item_bg
        },
    );
    let foot_font = apple_font(10.5 * scale, Weight::Semibold, FontDesign::Default);
    draw_text_centered_at(
        "+ New Task",
        add_rect.x + add_rect.w * 0.5,
        add_rect.y + add_rect.h * 0.5,
        add_rect.w,
        &foot_font,
        theme.primary.with_alpha(0.90),
        0.1,
        None,
    );
    state.hit_targets.push(HitTarget {
        rect: add_rect,
        action: Action::StartCapture,
        secondary_action: None,
    });

    // Subtle daily progress label
    draw_text_left_mid(
        &format!("{todo_c} Waiting  ·  {done_c} Done Today"),
        add_rect.x + add_rect.w + 12.0 * scale,
        add_rect.y + add_rect.h * 0.5,
        240.0 * scale,
        &foot_font,
        theme.secondary,
        0.1,
    );
}

// ============================================================================
// VIEW 3: DAILY SQLITE ARCHIVE LOG VIEW
// ============================================================================

fn render_log_view(
    state: &mut AppState,
    theme: &Theme,
    width: f64,
    height: f64,
    scale: f64,
) {
    let side_pad = 14.0 * scale;
    let top_y = 32.0 * scale;
    let bottom_pad = 14.0 * scale;
    let box_rect = Rect::new(
        side_pad,
        top_y,
        width - side_pad * 2.0,
        height - top_y - bottom_pad,
    );
    let r = 18.0 * scale;

    fill_rounded_rect(box_rect.x, box_rect.y, box_rect.w, box_rect.h, r, theme.card_bg);
    stroke_rounded_rect(
        box_rect.x + 0.4,
        box_rect.y + 0.4,
        box_rect.w - 0.8,
        box_rect.h - 0.8,
        r - 0.4,
        0.75,
        theme.card_border,
    );

    let pad = 14.0 * scale;
    let header_font = apple_font(13.5 * scale, Weight::Bold, FontDesign::Rounded);
    draw_text_left_mid(
        "Completed Log",
        box_rect.x + pad,
        box_rect.y + 19.0 * scale,
        box_rect.w * 0.6,
        &header_font,
        theme.accent,
        0.0,
    );

    let today_done: Vec<String> = state
        .tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Done)
        .map(|t| t.title.clone())
        .collect();

    let total = today_done.len() + state.archived.len();
    let count_font = apple_font(11.0 * scale, Weight::Semibold, FontDesign::Tabular);
    draw_text_right_mid(
        &format!("{total} total"),
        box_rect.x + box_rect.w - pad,
        box_rect.y + 19.0 * scale,
        80.0 * scale,
        &count_font,
        theme.secondary,
        0.0,
    );

    if total == 0 {
        let empty_font = apple_font(12.0 * scale, Weight::Regular, FontDesign::Default);
        draw_text_centered_at(
            "Completed tasks auto-archive here each morning",
            box_rect.x + box_rect.w * 0.5,
            box_rect.y + box_rect.h * 0.55,
            box_rect.w - pad * 2.0,
            &empty_font,
            theme.tertiary.with_alpha(0.80),
            0.0,
            None,
        );
        return;
    }

    // Build flat display rows: (day_tag, title)
    let mut rows: Vec<(String, String)> = Vec::with_capacity(total);
    for t in today_done {
        rows.push(("Today".to_string(), t));
    }
    for item in &state.archived {
        rows.push((format_archive_day(item.completed_at), item.title.clone()));
    }

    let mut y = box_rect.y + 36.0 * scale;
    let row_h = 26.0 * scale;
    let row_gap = 5.0 * scale;
    let max_y = box_rect.y + box_rect.h - 10.0 * scale;
    let row_w = box_rect.w - pad * 2.0;

    let day_font = apple_font(10.5 * scale, Weight::Semibold, FontDesign::Default);
    let title_font = apple_font(11.5 * scale, Weight::Medium, FontDesign::Default);

    for (day, title) in rows.iter().skip(state.log_scroll) {
        if y + row_h > max_y {
            break;
        }
        fill_rounded_rect(box_rect.x + pad, y, row_w, row_h, 8.5 * scale, theme.item_bg);
        draw_text_left_mid(
            title,
            box_rect.x + pad + 10.0 * scale,
            y + row_h * 0.5,
            row_w - 86.0 * scale,
            &title_font,
            theme.primary.with_alpha(0.85),
            0.0,
        );
        draw_text_right_mid(
            day,
            box_rect.x + pad + row_w - 10.0 * scale,
            y + row_h * 0.5,
            70.0 * scale,
            &day_font,
            theme.accent.with_alpha(0.85),
            0.0,
        );
        y += row_h + row_gap;
    }
}

// ============================================================================
// HOVER-ONLY APPLE STANDBY CHROME (Pixel-faithful twin of standby-timer!)
// ============================================================================

fn render_hover_chrome(
    state: &mut AppState,
    theme: &Theme,
    width: f64,
    height: f64,
    scale: f64,
    alpha: f64,
) {
    let bar_h = 22.0 * scale;
    let bar_y = 6.0 * scale;
    let side_pad = 14.0 * scale;

    // Left capsule: Board | Focus | Log
    let views = [
        (ViewMode::Board, "Board"),
        (ViewMode::Focus, "Focus"),
        (ViewMode::Log, "Log"),
    ];
    let item_w = 50.0 * scale;
    let left_w = item_w * 3.0 + 4.0;
    fill_rounded_rect(
        side_pad,
        bar_y,
        left_w,
        bar_h,
        bar_h * 0.5,
        Rgba::new(0.04, 0.04, 0.05, 0.90 * alpha),
    );
    stroke_rounded_rect(
        side_pad,
        bar_y,
        left_w,
        bar_h,
        bar_h * 0.5,
        0.75,
        theme.outer_border.with_alpha(0.24 * alpha),
    );

    let tab_font = apple_font(9.8 * scale, Weight::Semibold, FontDesign::Default);
    for (i, (mode, label)) in views.iter().enumerate() {
        let tx = side_pad + 2.0 + (i as f64) * item_w;
        let rect = Rect::new(tx, bar_y, item_w, bar_h);
        let active = state.config.view_mode == *mode;
        let hovered = rect.contains(state.cursor_x, state.cursor_y);
        if active {
            fill_rounded_rect(
                tx + 1.0,
                bar_y + 2.0,
                item_w - 2.0,
                bar_h - 4.0,
                (bar_h - 4.0) * 0.5,
                theme.accent_dim.with_alpha(0.36 * alpha),
            );
        } else if hovered {
            fill_rounded_rect(
                tx + 1.0,
                bar_y + 2.0,
                item_w - 2.0,
                bar_h - 4.0,
                (bar_h - 4.0) * 0.5,
                theme.pill_bg.with_alpha(0.18 * alpha),
            );
        }
        let col = if active {
            theme.accent.with_alpha(alpha)
        } else {
            theme.primary.with_alpha(0.80 * alpha)
        };
        draw_text_centered_at(
            label,
            tx + item_w * 0.5,
            bar_y + bar_h * 0.5,
            item_w,
            &tab_font,
            col,
            0.1,
            None,
        );
        state.hit_targets.push(HitTarget {
            rect,
            action: Action::SetView(*mode),
            secondary_action: None,
        });
    }

    // Right capsule: [Night] [Accent Dot] [Opacity/Ghost] [Sound] [Mini Pill] [Size] [Hide]
    let btn_sz = 20.0 * scale;
    let btn_gap = 3.0 * scale;
    let btn_count = 7usize;
    let right_w =
        (btn_count as f64) * btn_sz + ((btn_count - 1) as f64) * btn_gap + 10.0 * scale;
    let right_x = width - side_pad - right_w;

    fill_rounded_rect(
        right_x,
        bar_y,
        right_w,
        bar_h,
        bar_h * 0.5,
        Rgba::new(0.04, 0.04, 0.05, 0.90 * alpha),
    );
    stroke_rounded_rect(
        right_x,
        bar_y,
        right_w,
        bar_h,
        bar_h * 0.5,
        0.75,
        theme.outer_border.with_alpha(0.24 * alpha),
    );

    let b_cy = bar_y + bar_h * 0.5;
    let mut bx = right_x + 5.0 * scale;

    // 1. Night Mode
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) || state.config.night_mode {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                if state.config.night_mode {
                    theme.accent.with_alpha(0.26 * alpha)
                } else {
                    theme.pill_hover_bg.with_alpha(0.22 * alpha)
                },
            );
        }
        draw_moon(
            bx + btn_sz * 0.5,
            b_cy,
            10.2 * scale,
            if state.config.night_mode {
                theme.accent.with_alpha(alpha)
            } else {
                theme.primary.with_alpha(0.84 * alpha)
            },
            state.config.night_mode,
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::ToggleNightMode,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 2. Single Color-Cycle Dot (exact StandBy Gold default #C69A34!)
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                theme.pill_hover_bg.with_alpha(0.22 * alpha),
            );
        }
        let (ar, ag, ab) = state.config.accent.rgb();
        fill_circle(bx + btn_sz * 0.5, b_cy, 4.3 * scale, Rgba::new(ar, ag, ab, alpha));
        stroke_circle(
            bx + btn_sz * 0.5,
            b_cy,
            5.7 * scale,
            0.9,
            theme.primary.with_alpha(0.48 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleAccent,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 3. Opacity / Ghost Mode (Left-click cycles opacity down to Ghost; Right-click = Click-Through!)
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) || theme.is_ghost {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                if theme.is_ghost {
                    theme.accent.with_alpha(0.26 * alpha)
                } else {
                    theme.pill_hover_bg.with_alpha(0.22 * alpha)
                },
            );
        }
        draw_opacity_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.8 * scale,
            if theme.is_ghost {
                theme.accent.with_alpha(alpha)
            } else {
                theme.primary.with_alpha(0.84 * alpha)
            },
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleOpacity,
            secondary_action: Some(Action::ToggleClickThrough),
        });
        bx += btn_sz + btn_gap;
    }

    // 4. Apple System Sound toggle
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                theme.pill_hover_bg.with_alpha(0.22 * alpha),
            );
        }
        draw_sound_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.8 * scale,
            theme.primary.with_alpha(
                if state.config.sound_enabled {
                    0.86
                } else {
                    0.42
                } * alpha,
            ),
            state.config.sound_enabled,
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::ToggleSound,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 5. Minimize to Mini Pill
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                theme.pill_hover_bg.with_alpha(0.22 * alpha),
            );
        }
        draw_pill_icon(
            bx + btn_sz * 0.5,
            b_cy,
            10.2 * scale,
            theme.primary.with_alpha(0.84 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::TogglePill,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 6. Cycle Widget Size (Compact / Standard / Large)
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                theme.pill_hover_bg.with_alpha(0.22 * alpha),
            );
        }
        draw_size_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.8 * scale,
            theme.primary.with_alpha(0.84 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::CycleSize,
            secondary_action: None,
        });
        bx += btn_sz + btn_gap;
    }

    // 7. Hide to Menu Bar
    {
        let r = Rect::new(bx, bar_y + 1.0, btn_sz, btn_sz);
        if r.contains(state.cursor_x, state.cursor_y) {
            fill_circle(
                bx + btn_sz * 0.5,
                b_cy,
                btn_sz * 0.45,
                theme.danger_red.with_alpha(0.32 * alpha),
            );
        }
        draw_close_icon(
            bx + btn_sz * 0.5,
            b_cy,
            9.2 * scale,
            theme.primary.with_alpha(0.84 * alpha),
        );
        state.hit_targets.push(HitTarget {
            rect: r,
            action: Action::HideWindow,
            secondary_action: None,
        });
    }

    // Subtle Apple home-indicator drag pill at bottom center on hover
    let pill_w = 42.0 * scale;
    let pill_h = 3.0 * scale;
    fill_rounded_rect(
        (width - pill_w) * 0.5,
        height - 7.0 * scale,
        pill_w,
        pill_h,
        pill_h * 0.5,
        theme.primary.with_alpha(0.24 * alpha),
    );
}
