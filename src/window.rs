use crate::db::TaskStatus;
use crate::render::render_standby;
use crate::state::{Action, AppState, SizePreset, SoundCue, ViewMode};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameVibrantDark, NSApplication,
    NSApplicationActivationPolicy, NSColor, NSEvent, NSEventModifierFlags,
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer, NSMenu, NSMenuItem, NSPanel, NSPasteboard, NSPasteboardTypeString,
    NSScreen, NSSound, NSStatusBar, NSStatusItem, NSTrackingArea, NSTrackingAreaOptions, NSView,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{
    NSDefaultRunLoopMode, NSObject, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes, NSString,
    NSTimer,
};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

// macOS NSStatusWindowLevel = 25 (floats above normal apps, floating palettes, and full-screen Spaces)
const STANDBY_WINDOW_LEVEL: isize = 25;

#[derive(Default)]
struct DragState {
    dragging: bool,
    start_mouse: CGPoint,
    start_origin: CGPoint,
    scroll_accum_x: f64,
    scroll_accum_y: f64,
}

type HotkeyQueue = Arc<Mutex<VecDeque<Action>>>;

pub struct StandByPanelIvars;

define_class!(
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByKanbanPanel"]
    #[ivars = StandByPanelIvars]
    pub struct StandByPanel;

    impl StandByPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main_window(&self) -> bool {
            false
        }
    }
);

impl StandByPanel {
    pub fn new(mtm: MainThreadMarker, frame: CGRect) -> Retained<Self> {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let this = mtm.alloc::<Self>().set_ivars(StandByPanelIvars);
        let panel: Retained<Self> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: style,
                backing: objc2_app_kit::NSBackingStoreType::Buffered,
                defer: false
            ]
        };

        panel.setLevel(STANDBY_WINDOW_LEVEL);
        panel.setFloatingPanel(true);
        panel.setHidesOnDeactivate(false);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setMovableByWindowBackground(false);
        panel.setIgnoresMouseEvents(false);
        panel.setAcceptsMouseMovedEvents(true);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );

        panel
    }
}

pub struct StandByViewIvars {
    state: RefCell<AppState>,
    drag: RefCell<DragState>,
    tracking_area: RefCell<Option<Retained<NSTrackingArea>>>,
    vfx_view: RefCell<Option<Retained<NSVisualEffectView>>>,
    hotkey_queue: HotkeyQueue,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByKanbanView"]
    #[ivars = StandByViewIvars]
    pub struct StandByView;

    impl StandByView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty_rect: CGRect) {
            let bounds = self.bounds();
            let mut state = self.ivars().state.borrow_mut();
            render_standby(&mut state, bounds.size.width, bounds.size.height);
        }

        #[unsafe(method(updateTrackingAreas))]
        fn update_tracking_areas(&self) {
            unsafe {
                let _: () = msg_send![super(self), updateTrackingAreas];
            }
            if let Some(old) = self.ivars().tracking_area.borrow_mut().take() {
                self.removeTrackingArea(&old);
            }
            let opts = NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect;
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    self.bounds(),
                    opts,
                    Some(self),
                    None,
                )
            };
            self.addTrackingArea(&area);
            *self.ivars().tracking_area.borrow_mut() = Some(area);
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            {
                let mut st = self.ivars().state.borrow_mut();
                st.is_hovered = true;
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            {
                let mut st = self.ivars().state.borrow_mut();
                st.is_hovered = false;
                st.cursor_x = -1.0;
                st.cursor_y = -1.0;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            {
                let mut st = self.ivars().state.borrow_mut();
                st.is_hovered = true;
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
            }
            self.setNeedsDisplay(true);
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let hit = {
                let mut st = self.ivars().state.borrow_mut();
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
                st.hit_test(pt.x, pt.y, false)
            };

            if let Some(action) = hit {
                self.perform_action(action);
                return;
            }

            // Clicking outside while capturing commits/exits cleanly
            let was_capturing = self.ivars().state.borrow().capturing;
            if was_capturing {
                self.perform_action(Action::CancelCapture);
            }

            // Smooth free-drag anywhere on empty glass
            if let Some(win) = self.window() {
                let mut drag = self.ivars().drag.borrow_mut();
                drag.dragging = true;
                drag.start_mouse = NSEvent::mouseLocation();
                drag.start_origin = win.frame().origin;
            }
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let hit = {
                let mut st = self.ivars().state.borrow_mut();
                st.cursor_x = pt.x;
                st.cursor_y = pt.y;
                st.hit_test(pt.x, pt.y, true)
            };
            if let Some(action) = hit {
                self.perform_action(action);
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {
            let (dragging, start_mouse, start_origin) = {
                let d = self.ivars().drag.borrow();
                (d.dragging, d.start_mouse, d.start_origin)
            };
            if !dragging {
                return;
            }
            if let Some(win) = self.window() {
                let cur = NSEvent::mouseLocation();
                let new_origin = CGPoint::new(
                    start_origin.x + (cur.x - start_mouse.x),
                    start_origin.y + (cur.y - start_mouse.y),
                );
                win.setFrameOrigin(new_origin);
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            let was_dragging = {
                let mut d = self.ivars().drag.borrow_mut();
                let w = d.dragging;
                d.dragging = false;
                w
            };
            if was_dragging {
                if let Some(win) = self.window() {
                    let origin = win.frame().origin;
                    let mut st = self.ivars().state.borrow_mut();
                    st.config.window_x = Some(origin.x);
                    st.config.window_y = Some(origin.y);
                    st.save_config();
                }
            }
        }

        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let dx = event.scrollingDeltaX();
            let dy = event.scrollingDeltaY();
            let pt = self.convertPoint_fromView(event.locationInWindow(), None);
            let w = self.bounds().size.width;
            let threshold = if event.hasPreciseScrollingDeltas() { 26.0 } else { 1.5 };

            let mut view_action: Option<Action> = None;
            let mut scrolled = false;

            {
                let mut d = self.ivars().drag.borrow_mut();
                d.scroll_accum_x += dx;
                d.scroll_accum_y += dy;

                if d.scroll_accum_x.abs() >= threshold
                    && d.scroll_accum_x.abs() > d.scroll_accum_y.abs()
                {
                    let next = d.scroll_accum_x < 0.0;
                    d.scroll_accum_x = 0.0;
                    d.scroll_accum_y = 0.0;
                    let st = self.ivars().state.borrow();
                    if !st.config.size_preset.is_pill() {
                        view_action = Some(Action::SetView(if next {
                            st.config.view_mode.next()
                        } else {
                            st.config.view_mode.prev()
                        }));
                    }
                } else if d.scroll_accum_y.abs() >= threshold {
                    let down = d.scroll_accum_y < 0.0;
                    d.scroll_accum_y = 0.0;
                    d.scroll_accum_x = 0.0;
                    let mut st = self.ivars().state.borrow_mut();
                    match st.config.view_mode {
                        ViewMode::Board => {
                            if pt.x < w / 3.0 {
                                let max_s = st.count_status(TaskStatus::Todo).saturating_sub(1);
                                if down {
                                    st.todo_scroll = (st.todo_scroll + 1).min(max_s);
                                } else {
                                    st.todo_scroll = st.todo_scroll.saturating_sub(1);
                                }
                                scrolled = true;
                            } else if pt.x > (w * 2.0) / 3.0 {
                                let max_s = st.count_status(TaskStatus::Done).saturating_sub(1);
                                if down {
                                    st.done_scroll = (st.done_scroll + 1).min(max_s);
                                } else {
                                    st.done_scroll = st.done_scroll.saturating_sub(1);
                                }
                                scrolled = true;
                            }
                        }
                        ViewMode::Log => {
                            let max_s = (st.count_status(TaskStatus::Done) + st.archived.len())
                                .saturating_sub(1);
                            if down {
                                st.log_scroll = (st.log_scroll + 1).min(max_s);
                            } else {
                                st.log_scroll = st.log_scroll.saturating_sub(1);
                            }
                            scrolled = true;
                        }
                        ViewMode::Focus => {}
                    }
                }
            }

            if let Some(act) = view_action {
                self.perform_action(act);
            } else if scrolled {
                self.setNeedsDisplay(true);
            }
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            let key_code = event.keyCode();
            let mods = event.modifierFlags();
            let is_cmd = mods.contains(NSEventModifierFlags::Command);
            let is_capturing = self.ivars().state.borrow().capturing;

            if is_capturing {
                match key_code {
                    36 | 76 => {
                        // Return / Enter
                        self.perform_action(Action::CommitCapture);
                        return;
                    }
                    53 => {
                        // Escape
                        self.perform_action(Action::CancelCapture);
                        return;
                    }
                    51 => {
                        // Backspace
                        self.ivars().state.borrow_mut().draft.pop();
                        self.setNeedsDisplay(true);
                        return;
                    }
                    _ => {}
                }

                // Native macOS Cmd+V paste via NSPasteboard
                if is_cmd {
                    let ch = event
                        .charactersIgnoringModifiers()
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    if ch.eq_ignore_ascii_case("v") {
                        let pb = NSPasteboard::generalPasteboard();
                        if let Some(pasted) = unsafe { pb.stringForType(NSPasteboardTypeString) } {
                            let clean = pasted.to_string().replace(['\n', '\r'], " ");
                            let mut st = self.ivars().state.borrow_mut();
                            for c in clean.chars() {
                                if st.draft.chars().count() < 64 {
                                    st.draft.push(c);
                                }
                            }
                            self.setNeedsDisplay(true);
                        }
                    }
                    return;
                }

                if let Some(chars) = event.characters() {
                    let s = chars.to_string();
                    let mut st = self.ivars().state.borrow_mut();
                    let mut changed = false;
                    for c in s.chars() {
                        if !c.is_control() && st.draft.chars().count() < 64 {
                            st.draft.push(c);
                            changed = true;
                        }
                    }
                    if changed {
                        drop(st);
                        self.setNeedsDisplay(true);
                    }
                }
                return;
            }

            // Standard keyboard shortcuts when focused (mirrors standby-timer)
            let chars = event
                .charactersIgnoringModifiers()
                .map(|s| s.to_string())
                .unwrap_or_default();

            let action = match key_code {
                53 => Some(Action::HideWindow), // Escape
                123 => Some(Action::SetView(
                    self.ivars().state.borrow().config.view_mode.prev(),
                )),
                124 => Some(Action::SetView(
                    self.ivars().state.borrow().config.view_mode.next(),
                )),
                _ => match chars.to_lowercase().as_str() {
                    "n" => Some(Action::StartCapture),
                    "m" => Some(Action::ToggleNightMode),
                    "c" => Some(Action::CycleAccent),
                    "t" => Some(Action::CycleOpacity),
                    "g" => Some(Action::ToggleClickThrough),
                    "s" => Some(Action::ToggleSound),
                    "p" => Some(Action::TogglePill),
                    "h" => Some(Action::HideWindow),
                    "0" => Some(Action::SetSize(SizePreset::Pill)),
                    "1" => Some(Action::SetSize(SizePreset::Compact)),
                    "2" => Some(Action::SetSize(SizePreset::Standard)),
                    "3" => Some(Action::SetSize(SizePreset::Large)),
                    _ => None,
                },
            };

            if let Some(act) = action {
                self.perform_action(act);
            }
        }

        #[unsafe(method(onTick:))]
        fn on_tick(&self, _timer: &NSTimer) {
            // Drain any global hotkey actions queued from background callback
            let mut queued = Vec::new();
            if let Ok(mut q) = self.ivars().hotkey_queue.lock() {
                while let Some(a) = q.pop_front() {
                    queued.push(a);
                }
            }
            for act in queued {
                self.perform_action(act);
            }

            // Only redraw when hover animation, capture caret, task timer, or midnight rollover changed!
            let (dirty, sound_cue) = {
                let mut st = self.ivars().state.borrow_mut();
                let d = st.tick();
                let cue = st.pending_sound.take();
                (d, cue)
            };
            if let Some(cue) = sound_cue {
                self.play_feedback(cue);
            }
            if dirty {
                self.apply_pending_window_ops();
                self.setNeedsDisplay(true);
            }
        }
    }
);

impl StandByView {
    pub fn new(
        mtm: MainThreadMarker,
        frame: CGRect,
        state: AppState,
        vfx_view: Retained<NSVisualEffectView>,
        hotkey_queue: HotkeyQueue,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(StandByViewIvars {
            state: RefCell::new(state),
            drag: RefCell::new(DragState::default()),
            tracking_area: RefCell::new(None),
            vfx_view: RefCell::new(Some(vfx_view)),
            hotkey_queue,
        });
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.setAutoresizingMask(
            objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable
                | objc2_app_kit::NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        view
    }

    fn play_feedback(&self, cue: SoundCue) {
        if cue != SoundCue::TimerComplete {
            // Subtle native Apple Force Touch trackpad haptic on direct user interactions
            let performer = NSHapticFeedbackManager::defaultPerformer();
            performer.performFeedbackPattern_performanceTime(
                NSHapticFeedbackPattern::Generic,
                NSHapticFeedbackPerformanceTime::Now,
            );
        }

        let sound_on = self.ivars().state.borrow().config.sound_enabled;
        if !sound_on {
            return;
        }
        let (sound_name, volume) = match cue {
            SoundCue::Tap => ("Pop", 0.32),
            SoundCue::Add | SoundCue::Move => ("Tink", 0.32),
            SoundCue::Done => ("Glass", 0.32),
            SoundCue::TimerComplete => ("Glass", 0.78),
        };
        let ns_name = NSString::from_str(sound_name);
        if let Some(sound) = NSSound::soundNamed(&ns_name) {
            sound.setLoops(false);
            sound.stop();
            sound.setVolume(volume);
            sound.play();
        }
    }

    pub fn perform_action(&self, action: Action) {
        let sound_cue = {
            let mut st = self.ivars().state.borrow_mut();
            st.apply_action(action);
            st.pending_sound.take()
        };
        if let Some(cue) = sound_cue {
            self.play_feedback(cue);
        }
        self.apply_pending_window_ops();
        self.setNeedsDisplay(true);
    }

    /// Exact 2x Retina rounded-rect mask so NSVisualEffectView clips behind-window HUD blur & shadow cleanly.
    fn make_rounded_mask_image(w: f64, h: f64, radius: f64) -> Retained<objc2_app_kit::NSImage> {
        use objc2_app_kit::{NSBezierPath, NSBitmapImageRep, NSColor, NSGraphicsContext, NSImage};
        let scale = 2.0f64;
        let pw = (w * scale).round() as isize;
        let ph = (h * scale).round() as isize;
        let color_space = unsafe { objc2_app_kit::NSCalibratedRGBColorSpace };
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                pw,
                ph,
                8,
                4,
                true,
                false,
                color_space,
                0,
                0,
            )
        }
        .expect("mask bitmap rep");
        rep.setSize(CGSize::new(w, h));

        if let Some(base_ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
            let cg = base_ctx.CGContext();
            let ctx = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, true);
            ctx.saveGraphicsState();
            NSGraphicsContext::setCurrentContext(Some(&ctx));
            objc2_core_graphics::CGContext::translate_ctm(Some(&cg), 0.0, h);
            objc2_core_graphics::CGContext::scale_ctm(Some(&cg), 1.0, -1.0);

            NSColor::blackColor().setFill();
            let rect = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h));
            let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius);
            path.fill();

            ctx.restoreGraphicsState();
            NSGraphicsContext::setCurrentContext(None);
        }

        let img = NSImage::initWithSize(NSImage::alloc(), CGSize::new(w, h));
        img.addRepresentation(&rep);
        img
    }

    fn apply_pending_window_ops(&self) {
        let (resize_to, should_show, should_hide, sync_ct, ct_val, activate_kb, is_ghost) = {
            let mut st = self.ivars().state.borrow_mut();
            let r = if st.pending_resize {
                st.pending_resize = false;
                Some((
                    st.config.size_preset.dimensions(),
                    st.config.size_preset.corner_radius(),
                ))
            } else {
                None
            };
            let s = st.pending_show;
            st.pending_show = false;
            let h = st.pending_hide;
            st.pending_hide = false;
            let sc = st.pending_click_through_sync;
            st.pending_click_through_sync = false;
            let cv = st.click_through;
            let ak = st.pending_activate_keyboard;
            st.pending_activate_keyboard = false;
            let ghost = st.config.opacity < 0.35;
            (r, s, h, sc, cv, ak, ghost)
        };

        // Disable macOS HUD blur in Ghost Read-Through mode so text behind the board stays 100% razor sharp!
        if let Some(ref vfx) = *self.ivars().vfx_view.borrow() {
            vfx.setHidden(is_ghost);
        }

        if let Some(((nw, nh), radius)) = resize_to {
            if let Some(win) = self.window() {
                let old = win.frame();
                let new_x = old.origin.x + (old.size.width - nw);
                let new_y = old.origin.y + (old.size.height - nh);
                let new_frame = CGRect::new(CGPoint::new(new_x, new_y), CGSize::new(nw, nh));
                win.setFrame_display_animate(new_frame, true, true);

                if let Some(ref vfx) = *self.ivars().vfx_view.borrow() {
                    vfx.setFrame(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(nw, nh)));
                    if let Some(layer) = vfx.layer() {
                        layer.setCornerRadius(radius);
                    }
                    let mask = Self::make_rounded_mask_image(nw, nh, radius);
                    vfx.setMaskImage(Some(&mask));
                }
                win.invalidateShadow();

                let mut st = self.ivars().state.borrow_mut();
                st.config.window_x = Some(new_x);
                st.config.window_y = Some(new_y);
                st.save_config();
            }
        }

        if sync_ct {
            if let Some(win) = self.window() {
                win.setIgnoresMouseEvents(ct_val);
            }
        }

        if should_show {
            if let Some(win) = self.window() {
                win.orderFrontRegardless();
            }
        }

        if activate_kb {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
            if let Some(win) = self.window() {
                win.makeKeyAndOrderFront(None);
                win.makeFirstResponder(Some(self));
            }
        }

        if should_hide {
            if let Some(win) = self.window() {
                win.orderOut(None);
            }
        }
    }

    pub fn reset_position_top_right(&self, mtm: MainThreadMarker) {
        if let Some(win) = self.window() {
            let frame = win.frame();
            let origin = default_top_right_origin(mtm, frame.size.width, frame.size.height);
            win.setFrameOrigin(origin);
            win.orderFrontRegardless();
            let mut st = self.ivars().state.borrow_mut();
            st.config.window_x = Some(origin.x);
            st.config.window_y = Some(origin.y);
            st.save_config();
        }
    }
}

pub struct MenuHandlerIvars {
    panel: Retained<StandByPanel>,
    view: Retained<StandByView>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "StandByKanbanMenuHandler"]
    #[ivars = MenuHandlerIvars]
    pub struct MenuHandler;

    unsafe impl NSObjectProtocol for MenuHandler {}

    impl MenuHandler {
        #[unsafe(method(toggleShow:))]
        fn toggle_show(&self, _sender: Option<&AnyObject>) {
            let panel = &self.ivars().panel;
            if panel.isVisible() {
                panel.orderOut(None);
            } else {
                panel.orderFrontRegardless();
            }
        }

        #[unsafe(method(quickCapture:))]
        fn quick_capture(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::StartCapture);
        }

        #[unsafe(method(showBoard:))]
        fn show_board(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetView(ViewMode::Board));
        }

        #[unsafe(method(showFocus:))]
        fn show_focus(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetView(ViewMode::Focus));
        }

        #[unsafe(method(showLog:))]
        fn show_log(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::SetView(ViewMode::Log));
        }

        #[unsafe(method(togglePill:))]
        fn toggle_pill(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::TogglePill);
        }

        #[unsafe(method(toggleClickThrough:))]
        fn toggle_click_through(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::ToggleClickThrough);
        }

        #[unsafe(method(cycleAccent:))]
        fn cycle_accent(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::CycleAccent);
        }

        #[unsafe(method(toggleNightMode:))]
        fn toggle_night_mode(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::ToggleNightMode);
        }

        #[unsafe(method(cycleOpacity:))]
        fn cycle_opacity(&self, _sender: Option<&AnyObject>) {
            self.ivars().panel.orderFrontRegardless();
            self.ivars().view.perform_action(Action::CycleOpacity);
        }

        #[unsafe(method(resetPosition:))]
        fn reset_position(&self, _sender: Option<&AnyObject>) {
            let mtm = MainThreadMarker::from(self);
            self.ivars().view.reset_position_top_right(mtm);
        }

        #[unsafe(method(quitApp:))]
        fn quit_app(&self, _sender: Option<&AnyObject>) {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            app.terminate(None);
        }
    }
);

impl MenuHandler {
    fn new(
        mtm: MainThreadMarker,
        panel: Retained<StandByPanel>,
        view: Retained<StandByView>,
    ) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(MenuHandlerIvars { panel, view });
        unsafe { msg_send![super(this), init] }
    }
}

fn default_top_right_origin(mtm: MainThreadMarker, w: f64, h: f64) -> CGPoint {
    if let Some(screen) = NSScreen::mainScreen(mtm) {
        let vis = screen.visibleFrame();
        CGPoint::new(
            vis.origin.x + vis.size.width - w - 24.0,
            vis.origin.y + vis.size.height - h - 24.0,
        )
    } else {
        CGPoint::new(760.0, 580.0)
    }
}

fn add_menu_item(
    mtm: MainThreadMarker,
    menu: &NSMenu,
    title: &str,
    action: objc2::runtime::Sel,
    target: &MenuHandler,
) {
    let item = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc::<NSMenuItem>(),
            &NSString::from_str(title),
            Some(action),
            &NSString::from_str(""),
        )
    };
    unsafe {
        item.setTarget(Some(target));
    }
    menu.addItem(&item);
}

fn setup_global_hotkeys(queue: HotkeyQueue) -> Option<GlobalHotKeyManager> {
    let manager = GlobalHotKeyManager::new().ok()?;
    let mods = Modifiers::SUPER | Modifiers::SHIFT;

    let hk_capture = HotKey::new(Some(mods), Code::KeyN);
    let hk_ghost = HotKey::new(Some(mods), Code::KeyG);
    let hk_pill = HotKey::new(Some(mods), Code::KeyK);

    let capture_id = hk_capture.id();
    let ghost_id = hk_ghost.id();
    let pill_id = hk_pill.id();

    let _ = manager.register(hk_capture);
    let _ = manager.register(hk_ghost);
    let _ = manager.register(hk_pill);

    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state != HotKeyState::Pressed {
            return;
        }
        let act = if event.id == capture_id {
            Some(Action::StartCapture)
        } else if event.id == ghost_id {
            Some(Action::ToggleClickThrough)
        } else if event.id == pill_id {
            Some(Action::TogglePill)
        } else {
            None
        };
        if let Some(a) = act {
            if let Ok(mut q) = queue.lock() {
                q.push_back(a);
            }
        }
    }));

    Some(manager)
}

pub fn run_app() {
    let mtm = MainThreadMarker::new().expect("StandBy Kanban must run on the main thread");
    let app = NSApplication::sharedApplication(mtm);

    // Accessory policy: hides completely from the Dock, living purely in the macOS Menu Bar + floating overlay
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let state = AppState::new();
    let (w, h) = state.config.size_preset.dimensions();
    let radius = state.config.size_preset.corner_radius();
    let origin = match (state.config.window_x, state.config.window_y) {
        (Some(x), Some(y)) => CGPoint::new(x, y),
        _ => default_top_right_origin(mtm, w, h),
    };
    let frame = CGRect::new(origin, CGSize::new(w, h));

    let panel = StandByPanel::new(mtm, frame);

    // Transparent root container holds NSVisualEffectView (hidden in Ghost Read-Through mode
    // so text behind stays razor-sharp!) underneath StandByView.
    let bounds = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h));
    let root = NSView::initWithFrame(mtm.alloc::<NSView>(), bounds);
    root.setWantsLayer(true);

    let vfx = NSVisualEffectView::initWithFrame(mtm.alloc::<NSVisualEffectView>(), bounds);
    vfx.setAutoresizingMask(
        objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable
            | objc2_app_kit::NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    vfx.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    vfx.setMaterial(NSVisualEffectMaterial::HUDWindow);
    vfx.setState(NSVisualEffectState::Active);
    vfx.setWantsLayer(true);

    if let Some(dark_app) = unsafe { NSAppearance::appearanceNamed(NSAppearanceNameVibrantDark) } {
        vfx.setAppearance(Some(&dark_app));
    }

    if let Some(layer) = vfx.layer() {
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true);
        let curve = NSString::from_str("continuous");
        unsafe {
            let _: () = msg_send![&*layer, setCornerCurve: &*curve];
        }
        let mask = StandByView::make_rounded_mask_image(w, h, radius);
        vfx.setMaskImage(Some(&mask));
    }
    vfx.setHidden(state.config.opacity < 0.35);

    let hotkey_queue: HotkeyQueue = Arc::new(Mutex::new(VecDeque::new()));
    let _hotkeys = setup_global_hotkeys(Arc::clone(&hotkey_queue));

    let standby_view = StandByView::new(mtm, bounds, state, vfx.clone(), hotkey_queue);
    root.addSubview(&vfx);
    root.addSubview(&standby_view);
    panel.setContentView(Some(&root));
    panel.invalidateShadow();

    // Native macOS Menu Bar status item up in the screen header (ZERO Dock icon!)
    let status_bar = NSStatusBar::systemStatusBar();
    let status_item: Retained<NSStatusItem> = status_bar.statusItemWithLength(-1.0);
    if let Some(btn) = status_item.button(mtm) {
        btn.setTitle(&NSString::from_str("Kanban"));
    }

    let handler = MenuHandler::new(mtm, panel.clone(), standby_view.clone());
    let menu = NSMenu::new(mtm);
    add_menu_item(mtm, &menu, "Show / Hide Kanban", sel!(toggleShow:), &handler);
    add_menu_item(mtm, &menu, "Quick Capture  ⌘⇧N", sel!(quickCapture:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_menu_item(mtm, &menu, "Board View", sel!(showBoard:), &handler);
    add_menu_item(mtm, &menu, "Focus View", sel!(showFocus:), &handler);
    add_menu_item(mtm, &menu, "Daily Archive Log", sel!(showLog:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_menu_item(mtm, &menu, "Toggle Mini Pill  ⌘⇧K", sel!(togglePill:), &handler);
    add_menu_item(
        mtm,
        &menu,
        "Toggle Click-Through Ghost  ⌘⇧G",
        sel!(toggleClickThrough:),
        &handler,
    );
    add_menu_item(mtm, &menu, "Cycle StandBy Color", sel!(cycleAccent:), &handler);
    add_menu_item(mtm, &menu, "Toggle Night Mode", sel!(toggleNightMode:), &handler);
    add_menu_item(mtm, &menu, "Cycle Glass Opacity", sel!(cycleOpacity:), &handler);
    add_menu_item(mtm, &menu, "Reset Position", sel!(resetPosition:), &handler);
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add_menu_item(mtm, &menu, "Quit Kanban", sel!(quitApp:), &handler);
    status_item.setMenu(Some(&menu));

    // Lightweight 15 Hz animation/hotkey check — does ZERO redrawing when idle!
    let timer = unsafe {
        NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
            0.066,
            &standby_view,
            sel!(onTick:),
            None,
            true,
        )
    };
    let run_loop = NSRunLoop::currentRunLoop();
    unsafe {
        run_loop.addTimer_forMode(&timer, NSDefaultRunLoopMode);
        run_loop.addTimer_forMode(&timer, NSRunLoopCommonModes);
    }

    let _keep_alive = (status_item, handler, timer, panel.clone(), _hotkeys);

    panel.orderFrontRegardless();
    app.run();
}

/// Renders 2x Retina PNG screenshots of every StandBy Kanban mode for direct visual inspection.
pub fn render_previews(out_dir: &str) {
    use crate::state::AccentTheme;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColorSpaceName, NSGraphicsContext,
    };
    use objc2_foundation::NSDictionary;

    let mtm = MainThreadMarker::new().expect("Must run on main thread");
    let _app = NSApplication::sharedApplication(mtm);
    let _ = std::fs::create_dir_all(out_dir);

    let seed_tasks = |s: &mut AppState| {
        let t1 = s.db.add_task("Ship v0.2 DMG").unwrap();
        let t2 = s.db.add_task("Review PR #42").unwrap();
        let t3 = s.db.add_task("Finish StandBy UI").unwrap();
        let t4 = s.db.add_task("Set up SQLite WAL").unwrap();
        let t5 = s.db.add_task("Verify AppKit glass").unwrap();
        let _ = s.db.move_task(t3.id, TaskStatus::Doing);
        let _ = s.db.move_task(t4.id, TaskStatus::Done);
        let _ = s.db.move_task(t5.id, TaskStatus::Done);
        let _ = (t1, t2);
        s.reload_lists();
    };

    let scenarios: Vec<(&str, SizePreset, Box<dyn Fn(&mut AppState)>)> = vec![
        (
            "board-default",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Board;
                s.config.accent = AccentTheme::Gold;
                s.config.night_mode = false;
                s.config.opacity = 0.94;
                s.hover_alpha = 0.0;
            }),
        ),
        (
            "board-hover",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Board;
                s.config.accent = AccentTheme::Gold;
                s.config.night_mode = false;
                s.config.opacity = 0.94;
                s.hover_alpha = 1.0;
                // Hover over first To Do card so delete 'x' & hover pill show
                s.cursor_x = 90.0;
                s.cursor_y = 84.0;
            }),
        ),
        (
            "board-capture",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Board;
                s.config.accent = AccentTheme::Gold;
                s.config.opacity = 0.94;
                s.hover_alpha = 1.0;
                s.capturing = true;
                s.draft = "Test Ghost mode".to_string();
            }),
        ),
        (
            "board-ghost",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Board;
                s.config.accent = AccentTheme::Gold;
                s.config.opacity = 0.18;
                s.click_through = true;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "focus-standby",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Focus;
                s.config.accent = AccentTheme::Gold;
                s.config.opacity = 0.94;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "log-daily",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Log;
                s.config.accent = AccentTheme::Gold;
                s.config.opacity = 0.94;
                s.hover_alpha = 1.0;
            }),
        ),
        (
            "mini-pill",
            SizePreset::Pill,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.size_preset = SizePreset::Pill;
                s.config.accent = AccentTheme::Gold;
                s.config.opacity = 0.94;
            }),
        ),
        (
            "night-mode",
            SizePreset::Standard,
            Box::new(move |s| {
                seed_tasks(s);
                s.config.view_mode = ViewMode::Board;
                s.config.night_mode = true;
                s.config.opacity = 0.94;
                s.hover_alpha = 1.0;
            }),
        ),
    ];

    let scale = 2.0f64;

    for (name, preset, setup) in scenarios {
        let (w, h) = preset.dimensions();
        let pw = (w * scale) as isize;
        let ph = (h * scale) as isize;

        let mut st = AppState::new_preview();
        st.config.size_preset = preset;
        setup(&mut st);

        let color_space: &NSColorSpaceName = unsafe { objc2_app_kit::NSCalibratedRGBColorSpace };
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                pw,
                ph,
                8,
                4,
                true,
                false,
                color_space,
                0,
                0,
            )
        }
        .expect("bitmap rep");
        rep.setSize(CGSize::new(w, h));

        if let Some(base_ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
            let cg = base_ctx.CGContext();
            let flipped_ctx = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, true);
            flipped_ctx.saveGraphicsState();
            NSGraphicsContext::setCurrentContext(Some(&flipped_ctx));

            objc2_core_graphics::CGContext::translate_ctm(Some(&cg), 0.0, h);
            objc2_core_graphics::CGContext::scale_ctm(Some(&cg), 1.0, -1.0);

            render_standby(&mut st, w, h);

            flipped_ctx.restoreGraphicsState();
            NSGraphicsContext::setCurrentContext(None);
        }

        let props: Retained<NSDictionary<objc2_app_kit::NSBitmapImageRepPropertyKey, AnyObject>> =
            NSDictionary::new();
        if let Some(png) =
            unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props) }
        {
            let path = format!("{}/{}.png", out_dir, name);
            let bytes = unsafe { png.as_bytes_unchecked() };
            let _ = std::fs::write(&path, bytes);
        }
    }
}

/// Renders a 1024x1024 Apple StandBy Gold Kanban macOS app icon PNG for bundling into AppIcon.icns.
pub fn render_app_icon(out_path: &str) {
    use crate::icons::*;
    use crate::theme::Rgba;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColorSpaceName, NSGraphicsContext,
    };
    use objc2_foundation::NSDictionary;

    let mtm = MainThreadMarker::new().expect("Must run on main thread");
    let _app = NSApplication::sharedApplication(mtm);

    let sz = 1024.0f64;
    let color_space: &NSColorSpaceName = unsafe { objc2_app_kit::NSCalibratedRGBColorSpace };
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            sz as isize,
            sz as isize,
            8,
            4,
            true,
            false,
            color_space,
            0,
            0,
        )
    }
    .expect("icon bitmap rep");
    rep.setSize(CGSize::new(sz, sz));

    if let Some(base_ctx) = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep) {
        let cg = base_ctx.CGContext();
        let ctx = NSGraphicsContext::graphicsContextWithCGContext_flipped(&cg, true);
        ctx.saveGraphicsState();
        NSGraphicsContext::setCurrentContext(Some(&ctx));
        objc2_core_graphics::CGContext::translate_ctm(Some(&cg), 0.0, sz);
        objc2_core_graphics::CGContext::scale_ctm(Some(&cg), 1.0, -1.0);

        let pad = 100.0;
        let box_sz = sz - pad * 2.0;
        let r = 186.0;
        fill_rounded_rect(pad, pad, box_sz, box_sz, r, Rgba::new(0.032, 0.032, 0.038, 1.0));
        stroke_rounded_rect(
            pad + 3.0,
            pad + 3.0,
            box_sz - 6.0,
            box_sz - 6.0,
            r - 2.0,
            5.0,
            Rgba::new(1.0, 1.0, 1.0, 0.14),
        );

        let gold = Rgba::new(198.0 / 255.0, 154.0 / 255.0, 52.0 / 255.0, 1.0);
        let gold_dim = Rgba::new(198.0 / 255.0, 154.0 / 255.0, 52.0 / 255.0, 0.25);
        let col_bg = Rgba::new(0.09, 0.092, 0.102, 1.0);
        let card = Rgba::new(0.18, 0.184, 0.20, 1.0);

        let cols = [(172.0, 386.0), (405.0, 619.0), (638.0, 852.0)];
        for (i, (x0, x1)) in cols.iter().enumerate() {
            let cw = x1 - x0;
            fill_rounded_rect(*x0, 224.0, cw, 576.0, 44.0, col_bg);
            // Gold header bar
            fill_rounded_rect(x0 + 26.0, 260.0, cw - 52.0, 46.0, 20.0, gold);
            if i == 1 {
                // Single active Doing card highlighted in StandBy Gold
                fill_rounded_rect(x0 + 26.0, 344.0, cw - 52.0, 148.0, 26.0, gold_dim);
                stroke_rounded_rect(x0 + 26.0, 344.0, cw - 52.0, 148.0, 26.0, 10.0, gold);
            } else {
                let count = if i == 0 { 3 } else { 2 };
                for c in 0..count {
                    let cy = 344.0 + (c as f64) * 142.0;
                    fill_rounded_rect(x0 + 26.0, cy, cw - 52.0, 114.0, 24.0, card);
                }
            }
        }

        ctx.restoreGraphicsState();
        NSGraphicsContext::setCurrentContext(None);
    }

    let props: Retained<NSDictionary<objc2_app_kit::NSBitmapImageRepPropertyKey, AnyObject>> =
        NSDictionary::new();
    if let Some(png) =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props) }
    {
        let bytes = unsafe { png.as_bytes_unchecked() };
        let _ = std::fs::write(out_path, bytes);
    }
}
