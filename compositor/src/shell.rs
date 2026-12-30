//! Window management policy: placement, focus, hit testing.
//!
//! Althyn's base is a plain floating window manager. Layer-shell surfaces
//! (wallpaper, status bar, dock, launcher, ...) are laid out by Smithay's
//! `LayerMap`; normal windows live in the `Space` and are kept inside the
//! "non-exclusive zone", i.e. the output minus whatever the layer surfaces
//! reserved with their exclusive zones.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use smithay::{
    desktop::{Window, WindowSurfaceType, layer_map_for_output},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Size},
    wayland::{
        foreign_toplevel_list::ForeignToplevelHandle,
        shell::wlr_layer::{KeyboardInteractivity, Layer},
    },
};

use crate::state::State;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

/// Compositor-side bookkeeping attached to every toplevel [`Window`].
#[derive(Default)]
pub struct WindowData {
    /// The window has been given its initial position.
    pub placed: bool,
    /// When the window first appeared (drives the open animation).
    pub opened_at: Option<std::time::Instant>,
    /// Icon this window was launched from (output coordinates) and its corner
    /// radius in logical px: the open animation grows the window out of it.
    pub open_from: Option<crate::launch::Hint>,
    /// Last drawn rectangle (titlebar included), kept for the close animation.
    pub last_rect: Option<Rectangle<i32, Logical>>,
    /// Minimized: parked far off-screen (still in the space, so every lookup
    /// keeps working) and not drawn, hit-tested or focused.
    /// Shown as a monocle window (square, no decoration).
    pub monocle: bool,
    /// Closed by swiping its recents card away: it has already left the screen, so no
    /// fold-into-the-icon animation.
    pub skip_close_anim: bool,
    /// The Vamora AI mini window: closes without the app close animation.
    pub ai_mini: bool,
    pub minimized: bool,
    /// Where the window was before it was minimized.
    pub unminimized_loc: Option<Point<i32, Logical>>,
    /// Desktop (0-based) the window lives on.
    pub workspace: usize,
    /// Where the window was before its desktop was left.
    pub ws_loc: Option<Point<i32, Logical>>,
    /// Geometry to return to when leaving maximized / fullscreen.
    pub restore: Option<Rectangle<i32, Logical>>,
    /// Handle announced through ext-foreign-toplevel-list.
    pub foreign: Option<ForeignToplevelHandle>,
    /// Order in which windows appeared (tiling order is stable, whatever the focus does).
    pub seq: u64,
    /// Last focus change (see `State::focus_counter`).
    pub focus_seq: u64,
    /// Master-stack: shown as a small preview at `view` instead of at its own place.
    pub preview: bool,
    /// Outer rectangle the window is shown in after the last layout pass.
    pub view: Option<Rectangle<i32, Logical>>,
    /// Floating geometry saved while a tiling mode holds the window, restored by `stacking`.
    pub float_rect: Option<Rectangle<i32, Logical>>,
    /// Outer rectangle the window is moving away from (layout animation) and when it started.
    pub move_from: Option<(Rectangle<i32, Logical>, Instant)>,
    /// Cached titlebar raster (compositor-drawn decorations).
    pub title: Option<(crate::titlebar::Key, smithay::backend::renderer::element::memory::MemoryRenderBuffer)>,
    /// Cached resize handle raster (bottom-right, outside the frame).
    pub handle: Option<(crate::titlebar::HandleKey, smithay::backend::renderer::element::memory::MemoryRenderBuffer)>,
}

/// How long windows take to glide to their new place when the layout changes.
pub const LAYOUT_ANIMATION: Duration = Duration::from_millis(280);
/// Overview open / close.
pub const OVERVIEW_ANIMATION: Duration = Duration::from_millis(320);

/// The overview is a view: it is opened by `wm.mode = overview` and closed by picking a window,
/// a click on empty space or Escape, without touching the stored setting.
#[derive(Default)]
pub struct Overview {
    pub open: bool,
    pub since: Option<Instant>,
    /// Show it as recents (cards in a row) instead of a grid.
    pub recents: bool,
    /// Cards scrolled towards older apps.
    pub scroll: usize,
    /// Recents was opened from the home screen, so leaving it goes back there.
    pub from_home: bool,
    /// Finger travel of a swipe-up in progress: sideways, up.
    pub lift: Option<(f64, f64)>,
    /// Recents: sideways offset of the whole row, px. Follows the finger; after a release it
    /// eases back to 0 while `scroll` has already moved to the card it settles on.
    pub pan: f64,
    pub pan_anim: Option<(f64, Instant)>,
    /// Recents: a card dragged up (finger) or flying off / springing back.
    pub card: Option<CardMove>,
}

/// One recents card moved up off the row. `seq` is the window's `focus_seq`.
#[derive(Clone, Copy)]
pub struct CardMove {
    pub seq: u64,
    pub from: f64,
    pub to: f64,
    /// None while the finger holds it.
    pub since: Option<Instant>,
}

pub const CARD_ANIMATION: Duration = Duration::from_millis(240);

fn ease_out(now: Instant, since: Instant, dur: Duration) -> f64 {
    let t = (now.saturating_duration_since(since).as_secs_f64() / dur.as_secs_f64()).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

impl CardMove {
    /// Height travelled upwards at `now`, px.
    pub fn dy(&self, now: Instant) -> f64 {
        match self.since {
            None => self.from,
            Some(s) => self.from + (self.to - self.from) * ease_out(now, s, CARD_ANIMATION),
        }
    }
}

impl Overview {
    /// The row's sideways offset at `now`.
    pub fn pan_at(&self, now: Instant) -> f64 {
        match self.pan_anim {
            None => self.pan,
            Some((from, since)) => from * (1.0 - ease_out(now, since, Duration::from_millis(300))),
        }
    }

    /// Distance between two neighbouring cards for a zone, px.
    pub fn step(zone: Rectangle<i32, Logical>) -> f64 {
        let width = if zone.size.h > zone.size.w { 70 } else { 55 };
        (zone.size.w * width / 100 + 24) as f64
    }

    /// One cell per window, in the order given.
    pub fn cells(&self, zone: Rectangle<i32, Logical>, wins: &[Window]) -> Vec<Rectangle<i32, Logical>> {
        if !self.recents {
            return crate::layout::overview_cells(zone, wins.len());
        }
        let seq = |w: &Window| window_data(w).borrow().focus_seq;
        let pan = self.pan_at(crate::launch::clock()).round() as i32;
        let width = if zone.size.h > zone.size.w { 70 } else { 55 };
        let (w, h) = (zone.size.w * width / 100, zone.size.h * 70 / 100);
        wins.iter()
            .map(|win| {
                let rank = wins.iter().filter(|o| seq(o) > seq(win)).count() as i32 - self.scroll as i32;
                let x = zone.loc.x + (zone.size.w - w) / 2 - rank * (w + 24) + pan;
                Rectangle::new((x, zone.loc.y + (zone.size.h - h) / 2).into(), (w, h).into())
            })
            .collect()
    }

    pub fn set(&mut self, open: bool) {
        if self.open != open {
            self.open = open;
            self.since = Some(crate::launch::clock());
        }
    }

    /// 0 = windows where they are, 1 = all thumbnails.
    pub fn progress(&self, now: Instant, animations: bool) -> f32 {
        let t = if animations { crate::render::progress_over(self.since, now, OVERVIEW_ANIMATION, 3) } else { 1.0 };
        if self.open { t } else { 1.0 - t }
    }
}

/// A window's outer rectangle: client plus compositor titlebar and frame margin.
pub fn outer_rect(window: &Window, loc: Point<i32, Logical>) -> Rectangle<i32, Logical> {
    if crate::titlebar::is_ssd(window) {
        let strip = crate::titlebar::strip_rect(window, loc);
        let m = crate::titlebar::side_margin(window);
        let bottom = if m > 0 { crate::titlebar::MARGIN } else { 0 };
        Rectangle::new(strip.loc, (strip.size.w, strip.size.h + window.geometry().size.h + bottom).into())
    } else {
        Rectangle::new(loc, window.geometry().size)
    }
}

/// Windows a layout mode arranges: mapped, not minimized, not maximized / fullscreen, oldest first.
/// Set by `relayout`: monocle, master-stack and tiling arrange every window themselves, so a
/// maximized window is just a window there (it is never "bigger" than the layout).
/// Set by `relayout`: monocle windows are the screen itself, with no titlebar or frame.
pub static MONOCLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub static TILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn layout_windows(space: &smithay::desktop::Space<Window>) -> Vec<Window> {
    let tiled = TILED.load(std::sync::atomic::Ordering::Relaxed);
    let mut wins: Vec<Window> = space
        .elements()
        .filter(|w| {
            let d = window_data(w).borrow();
            d.placed && !d.minimized && d.workspace == current_workspace() && crate::xwin::is_managed(w)
                && if tiled { !crate::render::is_fullscreen(w) } else { !crate::render::is_expanded(w) }
        })
        .cloned()
        .collect();
    wins.sort_by_key(|w| window_data(w).borrow().seq);
    wins
}

/// Where minimized windows wait: far outside every output.
const PARKED: (i32, i32) = (-30000, -30000);

/// A desktop switch being drawn: the windows of two desktops slide side by side,
/// following the fingers of a 4-finger swipe, then settle.
#[derive(Clone, Copy)]
pub struct WsSwipe {
    /// Offset of the current desktop's windows, logical px (negative = left).
    pub off: f64,
    /// +1: the other desktop waits on the right (next), -1: on the left (previous).
    pub dir: i32,
    /// The desktop sliding in (or, after a committed switch, out).
    pub other: usize,
    /// Output width, logical px.
    pub width: i32,
    /// After release: when it started, the offset it started from, and whether the switch happened.
    pub settle: Option<(Instant, f64, bool)>,
}

static WS_SWIPE: std::sync::Mutex<Option<WsSwipe>> = std::sync::Mutex::new(None);
/// Swipe distance (touchpad units) to logical px: a comfortable swipe crosses the screen.
const WS_GAIN: f64 = 2.5;
const WS_SETTLE: f64 = 0.26;

/// Where both desktops' windows are drawn right now: (current desktop, its
/// offset, other desktop, its offset), logical px. `None` when nothing slides.
pub type WsFrame = Option<(usize, f64, usize, f64)>;

pub fn ws_swipe_frame() -> WsFrame {
    let mut guard = WS_SWIPE.lock().ok()?;
    let s = (*guard)?;
    let dirw = s.dir as f64 * s.width as f64;
    let (cur, other) = match s.settle {
        None => (s.off, s.off + dirw),
        Some((t0, off0, committed)) => {
            let t = (t0.elapsed().as_secs_f64() / WS_SETTLE).min(1.0);
            if t >= 1.0 {
                *guard = None;
                return None;
            }
            let e = 1.0 - (1.0 - t).powi(3);
            if committed {
                ((off0 + dirw) * (1.0 - e), off0 + (-dirw - off0) * e)
            } else {
                let cur = off0 * (1.0 - e);
                (cur, cur + dirw)
            }
        }
    };
    Some((current_workspace(), cur, s.other, other))
}

/// Horizontal shift of this window while desktops slide (windows of other desktops are not shown).
pub fn ws_shift(window: &Window, frame: &WsFrame) -> Option<i32> {
    let (cur, cur_off, other, other_off) = (*frame)?;
    let d = window_data(window).borrow();
    if d.minimized || !crate::xwin::is_managed(window) {
        return None;
    }
    if d.workspace == cur {
        Some(cur_off.round() as i32)
    } else if d.workspace == other {
        Some(other_off.round() as i32)
    } else {
        None
    }
}

/// Number of desktops, and the one on screen.
pub const WORKSPACES: usize = 4;
static WORKSPACE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn current_workspace() -> usize {
    WORKSPACE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Minimized, or on another desktop: either way not shown, hit-tested or focused.
pub fn is_minimized(window: &Window) -> bool {
    let d = window_data(window).borrow();
    d.minimized || d.workspace != current_workspace()
}

pub fn window_data(window: &Window) -> &RefCell<WindowData> {
    window
        .user_data()
        .get_or_insert(|| RefCell::new(WindowData::default()))
}

/// Offset between cascaded windows.
const CASCADE_STEP: i32 = 28;
const CASCADE_STEPS: i32 = 8;

impl State {
    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<Window> {
        self.space
            .elements()
            .find(|w| crate::xwin::wl_surface(w).as_ref() == Some(surface))
            .cloned()
    }

    /// The output the pointer is on, else the first output.
    pub fn active_output(&self) -> Option<Output> {
        let pos = self.seat.get_pointer()?.current_location();
        self.space
            .output_under(pos)
            .next()
            .or_else(|| self.space.outputs().next())
            .cloned()
    }

    /// Output rectangle minus layer-shell exclusive zones, in global
    /// coordinates. Windows are placed and maximized inside this.
    pub fn usable_zone(&self, output: &Output) -> Option<Rectangle<i32, Logical>> {
        let geo = self.space.output_geometry(output)?;
        let zone = layer_map_for_output(output).non_exclusive_zone();
        Some(Rectangle::new(geo.loc + zone.loc, zone.size))
    }

    /// Gives a window its first position once its size is known: centred in
    /// the usable zone, cascaded so consecutive windows do not stack exactly.
    pub fn place_window(&mut self, window: &Window) {
        let Some(output) = self.active_output() else {
            return;
        };
        let Some(zone) = self.usable_zone(&output) else {
            return;
        };

        let size = window.geometry().size;
        // A compositor-drawn titlebar sits above the client: keep it in the zone.
        let tb = if crate::titlebar::is_ssd(window) { crate::titlebar::HEIGHT } else { 0 };
        let free: Size<i32, Logical> =
            Size::from(((zone.size.w - size.w).max(0), (zone.size.h - size.h - tb).max(0)));
        let step = (self.cascade % CASCADE_STEPS) * CASCADE_STEP;
        self.cascade += 1;
        let x = (free.w / 2 + step).min(free.w);
        let y = (free.h / 2 + step).min(free.h);

        self.space
            .map_element(window.clone(), zone.loc + Point::from((x, y + tb)), false);
        let ai_mini = self.is_ai_mini(window);
        {
            let mut data = window_data(window).borrow_mut();
            data.ai_mini = ai_mini;
            data.placed = true;
            data.workspace = current_workspace();
            data.seq = self.next_seq;
            self.next_seq += 1;
            data.opened_at = Some(crate::launch::clock());
            data.open_from = crate::launch::take_hint();
            tracing::info!(hint = data.open_from.is_some(), icon = data.open_from.as_ref().is_some_and(|h| h.icon.is_some()), "window placed");
        }
        self.relayout();
    }

    /// `vamora-ai --mini`, told by its command line (or its parent's, for a
    /// wrapper), else by an app id / title naming it. Asked while the process
    /// is still alive, not at close time.
    fn is_ai_mini(&self, window: &Window) -> bool {
        use smithay::reexports::wayland_server::Resource;
        let pid = crate::xwin::wl_surface(window)
            .and_then(|s| s.client())
            .and_then(|c| c.get_credentials(&self.display_handle).ok())
            .map(|c| c.pid);
        let parent = |pid: i32| {
            std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()
                .and_then(|s| s.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse::<i32>().ok())
        };
        let by_cmdline = pid.into_iter().chain(pid.and_then(parent)).any(|pid| {
            std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| is_mini_cmdline(&c))
        });
        let label = format!("{} {}", crate::render::app_id(window), crate::titlebar::title_of(window))
            .to_lowercase()
            .replace([' ', '_', '.'], "-");
        by_cmdline || (label.contains("vamora-ai") && label.contains("mini"))
    }

    /// Windows a layout mode arranges: mapped, not minimized, not maximized / fullscreen, oldest first.
    pub fn layout_windows(&self) -> Vec<Window> {
        layout_windows(&self.space)
    }

    /// Master-stack previews on the left: the windows and where they are shown.
    pub fn stage_previews(&self) -> Vec<(Window, Rectangle<i32, Logical>)> {
        if self.layout_mode != crate::config::WmMode::MasterStack {
            return Vec::new();
        }
        layout_windows(&self.space)
            .into_iter()
            .filter_map(|w| {
                let d = window_data(&w).borrow();
                d.preview.then_some(d.view).flatten().map(|v| (w.clone(), v))
            })
            .collect()
    }

    /// True when `pos` is over the master-stack main window (a window bigger than its
    /// stage, e.g. a client minimum size, can overlap the previews: it keeps the click).
    pub fn over_stage_main(&self, pos: Point<f64, Logical>) -> bool {
        layout_windows(&self.space).iter().any(|w| {
            if window_data(w).borrow().preview {
                return false;
            }
            let Some(mut r) = self.space.element_geometry(w) else { return false };
            if crate::titlebar::is_ssd(w) {
                r.loc.y -= crate::titlebar::HEIGHT as i32;
                r.size.h += crate::titlebar::HEIGHT as i32;
            }
            r.to_f64().contains(pos)
        })
    }

    /// Thumbnail cells of the overview, one per layout window.
    pub fn overview_cells(&self) -> Vec<(Window, Rectangle<i32, Logical>)> {
        let Some(zone) = self.active_output().and_then(|o| self.usable_zone(&o)) else {
            return Vec::new();
        };
        let wins = self.layout_windows();
        let cells = self.overview.cells(zone, &wins);
        wins.into_iter().zip(cells).collect()
    }

    /// Puts every window where the current mode wants it. Stacking gives tiled windows
    /// their floating geometry back. Windows glide there (`move_from`) unless animations are off.
    pub fn relayout(&mut self) {
        let Some(output) = self.active_output() else { return };
        let Some(zone) = self.usable_zone(&output) else { return };
        let mode = self.layout_mode;
        let tiled = matches!(mode, crate::config::WmMode::Monocle | crate::config::WmMode::MasterStack | crate::config::WmMode::Tiling);
        TILED.store(tiled, std::sync::atomic::Ordering::Relaxed);
        MONOCLE.store(mode == crate::config::WmMode::Monocle, std::sync::atomic::Ordering::Relaxed);
        if tiled {
            // no maximized windows while the layout places them (monocle already fills the area)
            for w in self.space.elements() {
                if let Some(t) = w.toplevel()
                    && t.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Maximized))
                {
                    t.with_pending_state(|s| {
                        s.states.unset(xdg_toplevel::State::Maximized);
                    });
                    window_data(w).borrow_mut().restore = None;
                }
                if let Some(x) = w.x11_surface()
                    && x.is_maximized()
                {
                    let _ = x.set_maximized(false);
                    window_data(w).borrow_mut().restore = None;
                }
            }
        }
        let wins = self.layout_windows();
        let mut rects = crate::layout::arrange(mode, zone, wins.len());
        // monocle: the navigation bar takes the bottom strip, except where an app draws under it
        if let Some(bar) = self.nav_rect().filter(|_| self.nav_bar_active()) {
            for (r, w) in rects.iter_mut().zip(&wins) {
                if !self.nav_overlay(w) {
                    r.size.h = (bar.loc.y - r.loc.y).min(r.size.h).max(1);
                }
            }
        }
        self.nav_send_insets();
        // tiled on every side makes apps drop their own rounded corners and shadows
        let monocle = mode == crate::config::WmMode::Monocle;
        for w in &wins {
            window_data(w).borrow_mut().monocle = monocle;
            if let Some(t) = w.toplevel() {
                t.with_pending_state(|s| {
                    for side in [
                        xdg_toplevel::State::TiledLeft,
                        xdg_toplevel::State::TiledRight,
                        xdg_toplevel::State::TiledTop,
                        xdg_toplevel::State::TiledBottom,
                    ] {
                        if monocle { s.states.set(side); } else { s.states.unset(side); }
                    }
                });
                if t.is_initial_configure_sent() {
                    t.send_pending_configure();
                }
            }
        }
        // master-stack: every window but the most recently focused one is a preview on the left
        let mut recent: Vec<&Window> = wins.iter().collect();
        recent.sort_by_key(|w| std::cmp::Reverse(window_data(w).borrow().focus_seq));
        let cells = if mode == crate::config::WmMode::MasterStack {
            crate::layout::stage_cells(zone, wins.len().saturating_sub(1))
        } else {
            Vec::new()
        };
        let cell_of = |w: &Window| recent.iter().skip(1).position(|r| *r == w).and_then(|i| cells.get(i).copied());
        let now = crate::launch::clock();
        let animate = self.config.animations;

        // A window that left the layout (maximized / fullscreen) must not keep a stale
        // preview cell or glide: it would be drawn small while its real, full-size
        // rectangle still catches the pointer, so every window behind it looked stuck.
        for window in self.space.elements() {
            if !wins.contains(window) {
                let mut d = window_data(window).borrow_mut();
                d.preview = false;
                d.view = None;
                d.move_from = None;
            }
        }

        for (i, window) in wins.iter().enumerate() {
            let Some(loc) = self.space.element_location(window) else { continue };
            let before = outer_rect(window, loc);
            let ssd = crate::titlebar::is_ssd(window);
            let cell = cell_of(window);
            window_data(window).borrow_mut().preview = cell.is_some();

            // target: (client location, client size)
            let target = if let Some(outer) = rects.get(i) {
                {
                    let mut d = window_data(window).borrow_mut();
                    if d.float_rect.is_none() {
                        d.float_rect = Some(Rectangle::new(loc, window.geometry().size));
                    }
                }
                if ssd {
                    let m = crate::titlebar::MARGIN;
                    let tb = crate::titlebar::HEIGHT;
                    Some((
                        Point::from((outer.loc.x + m, outer.loc.y + tb)),
                        Size::from(((outer.size.w - 2 * m).max(1), (outer.size.h - tb - m).max(1))),
                    ))
                } else {
                    Some((outer.loc, outer.size))
                }
            } else {
                window_data(window).borrow_mut().float_rect.take().map(|r| (r.loc, r.size))
            };
            let Some((new_loc, new_size)) = target else { continue };

            crate::xwin::configure(window, new_loc, new_size);
            self.space.map_element(window.clone(), new_loc, false);

            let after = Rectangle::new(new_loc, new_size);
            let after_outer = if ssd {
                let m = crate::titlebar::MARGIN;
                Rectangle::new(
                    (new_loc.x - m, new_loc.y - crate::titlebar::HEIGHT).into(),
                    (new_size.w + 2 * m, new_size.h + crate::titlebar::HEIGHT + m).into(),
                )
            } else {
                after
            };
            let shown = cell.map_or(after_outer, |c| crate::layout::fit(after_outer, c).0);
            let mut d = window_data(window).borrow_mut();
            let old = d.view.unwrap_or(before);
            if animate && old != shown && old.size.w > 40 && old.size.h > 40 {
                d.move_from = Some((old, now));
            }
            d.view = Some(shown);
        }
    }

    /// A bar or dock changed the free area: arrange again, once per change.
    pub fn relayout_if_zone_changed(&mut self) {
        let zone = self.active_output().and_then(|o| self.usable_zone(&o));
        if zone != self.layout_zone {
            self.layout_zone = zone;
            self.relayout();
        }
    }

    /// Free windows: stacking mode, where moving and resizing by hand is allowed.
    pub fn layout_floats(&self) -> bool {
        self.layout_mode == crate::config::WmMode::Stacking && !self.overview.open
    }

    /// Monocle: the newly focused window eases in over the others.
    fn pulse_if_monocle(&mut self, window: &Window) {
        if self.layout_mode == crate::config::WmMode::Monocle && self.config.animations {
            let mut d = window_data(window).borrow_mut();
            if d.open_from.is_none() && d.placed {
                d.opened_at = Some(crate::launch::clock());
            }
        }
    }

    /// Focuses (and raises) `window`; `None` clears window focus.
    pub fn focus_window(&mut self, window: Option<&Window>) {
        let serial = SERIAL_COUNTER.next_serial();
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };

        match window {
            Some(window) => {
                // Raising with `activate` also deactivates every other window.
                let changed = self
                    .seat
                    .get_keyboard()
                    .and_then(|k| k.current_focus())
                    .is_none_or(|f| crate::xwin::wl_surface(window).is_none_or(|s| s != f));
                self.space.raise_element(window, true);
                self.focus_counter += 1;
                window_data(window).borrow_mut().focus_seq = self.focus_counter;
                if changed {
                    self.unmaximize_others(window); // tiling: focusing another window ends the maximize
                    self.pulse_if_monocle(window);
                    if self.layout_mode == crate::config::WmMode::MasterStack {
                        self.relayout(); // the focused window becomes the main one
                    }
                }
                let surface = crate::xwin::wl_surface(window);
                keyboard.set_focus(self, surface, serial);
                self.x11_focus(window);
                self.raise_transients_of(window);
                self.raise_above_windows();
            }
            None => {
                self.space.elements().for_each(|w| {
                    w.set_activated(false);
                });
                keyboard.set_focus(self, Option::<WlSurface>::None, serial);
            }
        }
        for w in self.space.elements() {
            crate::xwin::flush(w);
        }
        self.refresh_pointer_focus();
    }

    /// Focus the top-most window that is not minimized, used after a window or
    /// layer goes away.
    pub fn focus_top_window(&mut self) {
        let top = self.space.elements().rev().find(|w| !is_minimized(w)).cloned();
        self.focus_window(top.as_ref());
    }

    /// Hides a window like a normal desktop does: it leaves the screen and the
    /// focus, and stays alive until the dock (or anything else) brings it back.
    pub fn minimize_window(&mut self, window: &Window) {
        if is_minimized(window) {
            return;
        }
        let loc = self.space.element_location(window).unwrap_or_default();
        {
            let mut d = window_data(window).borrow_mut();
            d.minimized = true;
            d.unminimized_loc = Some(loc);
        }
        self.space.map_element(window.clone(), PARKED, false);
        window.set_activated(false);
        crate::xwin::flush(window);
        self.relayout();
        self.focus_top_window();
    }

    /// The focused window goes back to its icon (3-finger swipe down).
    pub fn minimize_focused(&mut self) {
        let focused = self.seat.get_keyboard().and_then(|k| k.current_focus()).and_then(|s| self.window_for_surface(&s));
        if let Some(window) = focused.filter(crate::xwin::is_managed) {
            self.minimize_to_icon(&window);
        }
    }

    /// Layers above the windows; the top one (status bar, dock) hides under a fullscreen window.
    pub fn front_layers(&self) -> &'static [Layer] {
        if crate::render::fullscreen_on_top(&self.space) { &[Layer::Overlay] } else { &[Layer::Overlay, Layer::Top] }
    }

    /// Where a window without a usable icon animates to and from: the dock's spot.
    fn dock_hint(&self) -> Option<crate::launch::Hint> {
        let geo = self.space.output_geometry(&self.active_output()?)?;
        Some(crate::launch::Hint {
            rect: Rectangle::new((geo.loc.x + geo.size.w / 2 - 26, geo.loc.y + geo.size.h - 72).into(), (52, 52).into()),
            radius: 13.0,
            fade: false,
            page: None,
            icon: None,
            icon_px: (0.0, 0.0),
            bg: [0.15, 0.15, 0.17],
        })
    }

    /// Plays the fold-into-the-icon animation for a window that is leaving the
    /// screen (exit or minimize).
    pub fn animate_away(&self, window: &Window) {
        if is_minimized(window) {
            return;
        }
        let id = crate::render::app_id(window);
        if crate::render::hides_dock(&id) || crate::xwin::is_child(window) {
            return;
        }
        // Helper windows that were never really on screen leave without the animation: an
        // input-method / keyboard window (Waydroid opens and closes one each time a text field
        // is submitted) and anything that lived under a second. Without this, pressing Enter
        // in an Android app played a close animation for a window nobody saw.
        let title = crate::titlebar::title_of(window);
        let lived = window_data(window).borrow().opened_at.map(|o| o.elapsed());
        tracing::info!(app_id = %id, %title, ?lived, "window leaving, checking whether to animate");
        let label = format!("{id} {title}").to_lowercase();
        let helper = label.contains("keyboard")
            || label.contains("inputmethod")
            || label.contains("input method")
            || label.split(|c: char| !c.is_alphanumeric()).any(|w| w == "ime");
        if helper || lived.is_some_and(|l| l < Duration::from_secs(1)) {
            return;
        }
        let (hint, rect) = {
            let d = window_data(window).borrow();
            if !d.placed {
                return;
            }
            (d.open_from.clone(), d.last_rect)
        };
        if window_data(window).borrow().skip_close_anim || window_data(window).borrow().ai_mini {
            return;
        }
        let hint = hint
            .filter(|h| !h.fade && h.page.is_none_or(|p| crate::launch::home_page() == Some(p)))
            .or_else(|| self.dock_hint());
        let (Some(hint), Some(rect)) = (hint, rect) else { return };
        let (expanded, monocle) = (crate::render::is_expanded(window), window_data(window).borrow().monocle);
        let corner = if crate::render::is_self_decorated(&id) { 0.0 } else { 12.0 };
        crate::launch::CLOSING.with(|c| {
            c.borrow_mut().push(crate::launch::Closing { rect, corner, expanded: expanded || monocle, hint, at: crate::launch::clock() })
        });
    }

    pub fn minimize_to_icon(&mut self, window: &Window) {
        self.animate_away(window);
        self.minimize_window(window);
    }

    /// Un-minimize with the open animation, growing out of the icon.
    pub fn unminimize_from_icon(&mut self, window: &Window) {
        let (was, ws) = {
            let d = window_data(window).borrow();
            (d.minimized, d.workspace)
        };
        // an app on another desktop: slide there instead of jumping
        self.slide_to_workspace(ws, ws > current_workspace());
        self.unminimize_window(window);
        if !was {
            return;
        }
        let fallback = self.dock_hint();
        let mut d = window_data(window).borrow_mut();
        if d.open_from.as_ref().is_none_or(|h| h.fade || h.page.is_some_and(|p| crate::launch::home_page() != Some(p))) {
            d.open_from = fallback;
        }
        d.opened_at = Some(crate::launch::clock());
    }

    /// Shows desktop `n`: windows of the others are parked off-screen, its own come back.
    pub fn switch_workspace(&mut self, n: usize) {
        let n = n % WORKSPACES;
        if n == current_workspace() {
            return;
        }
        WORKSPACE.store(n, std::sync::atomic::Ordering::Relaxed);
        let windows: Vec<Window> = self.space.elements().filter(|w| crate::xwin::is_managed(w)).cloned().collect();
        for w in windows {
            let (here, minimized) = {
                let d = window_data(&w).borrow();
                (d.workspace == n, d.minimized)
            };
            if minimized {
                continue;
            }
            if here {
                let loc = window_data(&w).borrow_mut().ws_loc.take();
                if let Some(loc) = loc {
                    self.space.map_element(w.clone(), loc, false);
                }
            } else if let Some(loc) = self.space.element_location(&w).filter(|l| *l != PARKED.into()) {
                window_data(&w).borrow_mut().ws_loc = Some(loc);
                self.space.map_element(w.clone(), PARKED, false);
                w.set_activated(false);
                crate::xwin::flush(&w);
            }
        }
        self.relayout();
        self.focus_top_window();
    }

    /// A 4-finger swipe moved by `dx` in total: the desktops follow the fingers.
    pub fn ws_swipe_update(&mut self, dx: f64) {
        let Some(width) = self.active_output().and_then(|o| self.space.output_geometry(&o)).map(|g| g.size.w) else {
            return;
        };
        let off = (dx * WS_GAIN).clamp(-(width as f64), width as f64);
        if off == 0.0 {
            return;
        }
        let dir = if off < 0.0 { 1 } else { -1 };
        let other = (current_workspace() as isize + dir as isize).rem_euclid(WORKSPACES as isize) as usize;
        if other == current_workspace() {
            return;
        }
        *WS_SWIPE.lock().unwrap() = Some(WsSwipe { off, dir, other, width, settle: None });
    }

    /// The fingers lifted: switch if the swipe went far enough, else spring back.
    pub fn ws_swipe_end(&mut self, dx: f64, cancelled: bool) {
        let Some(mut s) = *WS_SWIPE.lock().unwrap() else { return };
        let commit = !cancelled && dx.abs() > 60.0;
        if commit {
            let old = current_workspace();
            self.switch_workspace(s.other);
            s.other = old;
        }
        s.settle = Some((Instant::now(), s.off, commit));
        *WS_SWIPE.lock().unwrap() = Some(s);
    }

    /// Starts the desktop switch animation towards `n` (like a finished swipe), unless
    /// one is running. The caller then switches.
    fn slide_to_workspace(&mut self, n: usize, forward: bool) {
        if n == current_workspace() || !self.config.animations || WS_SWIPE.lock().unwrap().is_some() {
            return;
        }
        let width = self.active_output().and_then(|o| self.space.output_geometry(&o)).map_or(0, |g| g.size.w);
        if width > 0 {
            let dir = if forward { 1 } else { -1 };
            let old = current_workspace();
            *WS_SWIPE.lock().unwrap() = Some(WsSwipe { off: 0.0, dir, other: old, width, settle: Some((Instant::now(), 0.0, true)) });
        }
    }

    /// `delta` desktops further (wraps); with `carry` the focused window comes along.
    pub fn step_workspace(&mut self, delta: isize, carry: bool) {
        let n = (current_workspace() as isize + delta).rem_euclid(WORKSPACES as isize) as usize;
        self.slide_to_workspace(n, delta > 0);
        if carry {
            let focused = self.seat.get_keyboard().and_then(|k| k.current_focus()).and_then(|s| self.window_for_surface(&s));
            if let Some(w) = focused {
                window_data(&w).borrow_mut().workspace = n;
            }
        }
        self.switch_workspace(n);
    }

    /// Brings a minimized window back where it was (no-op for other windows).
    pub fn unminimize_window(&mut self, window: &Window) {
        let ws = window_data(window).borrow().workspace;
        self.switch_workspace(ws);
        let loc = {
            let mut d = window_data(window).borrow_mut();
            if !d.minimized {
                return;
            }
            d.minimized = false;
            d.unminimized_loc.take()
        };
        self.space.map_element(window.clone(), loc.unwrap_or((60, 60).into()), true);
        self.relayout();
    }

    /// A Top/Overlay layer surface asking for exclusive keyboard focus (for
    /// example the launcher) takes it. Returns whether one was found.
    pub fn focus_exclusive_layer(&mut self) -> bool {
        let serial = SERIAL_COUNTER.next_serial();
        let Some(keyboard) = self.seat.get_keyboard() else {
            return false;
        };

        let exclusive = self.layer_shell_state.layer_surfaces().rev().find(|layer| {
            layer.with_cached_state(|data| {
                data.keyboard_interactivity == KeyboardInteractivity::Exclusive
                    && matches!(data.layer, Layer::Top | Layer::Overlay)
            })
        });
        match exclusive {
            Some(layer) => {
                keyboard.set_focus(self, Some(layer.wl_surface().clone()), serial);
                true
            }
            None => false,
        }
    }

    /// Topmost surface under `pos` (global coordinates) and its origin.
    ///
    /// Stacking order, top to bottom: overlay layer, top layer, windows,
    /// bottom layer, background layer.
    pub fn surface_under(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        if self.lock.locked {
            return self.lock_surface_under(pos);
        }
        let output = self.space.outputs().find(|o| {
            self.space
                .output_geometry(o)
                .is_some_and(|g| g.contains(pos.to_i32_round()))
        })?;
        let geo = self.space.output_geometry(output)?;
        let rel = pos - geo.loc.to_f64();
        let map = layer_map_for_output(output);

        let layer_hit = |layers: &[Layer]| {
            layers
                .iter()
                .find_map(|l| map.layer_under(*l, rel))
                .and_then(|layer| {
                    let loc = map.layer_geometry(layer)?.loc;
                    layer
                        .surface_under(rel - loc.to_f64(), WindowSurfaceType::ALL)
                        .map(|(s, p)| (s, (p + loc).to_f64() + geo.loc.to_f64()))
                })
        };

        if let Some(hit) = layer_hit(self.front_layers()) {
            return Some(hit);
        }
        match self.window_hit(pos) {
            WindowHit::Surface(s, p) => return Some((s, p)),
            // A compositor titlebar is not a client surface, and it hides
            // whatever is behind it.
            WindowHit::Titlebar(..) | WindowHit::Edge(..) => return None,
            WindowHit::None => {}
        }
        layer_hit(&[Layer::Bottom, Layer::Background])
    }

    /// Topmost window part under `pos`: client surface, or compositor titlebar.
    pub fn window_hit(&self, pos: Point<f64, Logical>) -> WindowHit {
        for window in self.space.elements().rev() {
            // A master-stack preview is drawn small at the side; its real (full stage)
            // rectangle must not catch the pointer or clicks on the main window go to it.
            if window_data(window).borrow().preview {
                continue;
            }
            let Some(loc) = self.space.element_location(window) else { continue };
            // The resize handle outside the bottom-right corner is on every floating window,
            // whoever draws its titlebar.
            if self.layout_floats()
                && !crate::render::is_expanded(window)
                && let Some(edge) = crate::titlebar::handle_edge_at(window, loc, pos)
            {
                return WindowHit::Edge(window.clone(), edge);
            }
            // Frame edges of a floating, compositor-decorated window: resize.
            if crate::titlebar::is_ssd(window)
                && self.layout_floats()
                && let Some(edge) = crate::titlebar::resize_edge_at(window, loc, pos)
            {
                return WindowHit::Edge(window.clone(), edge);
            }
            if crate::titlebar::is_ssd(window)
                && let Some(part) = crate::titlebar::part_at(window, loc, pos)
            {
                return WindowHit::Titlebar(window.clone(), part);
            }
            // `loc` is where the window's geometry starts; the surface starts
            // `geometry().loc` earlier (client-side shadows: GTK, Firefox, Tilix).
            // Without this shift their pointer position is off by the shadow width.
            let origin = (loc - window.geometry().loc).to_f64();
            if let Some((s, p)) = window.surface_under(pos - origin, WindowSurfaceType::ALL) {
                return WindowHit::Surface(s, p.to_f64() + origin);
            }
        }
        WindowHit::None
    }

    /// Topmost window whose visible surface or titlebar is under `pos` (previews excluded).
    pub fn window_at(&self, pos: Point<f64, Logical>) -> Option<Window> {
        self.space
            .elements()
            .rev()
            .filter(|w| !window_data(w).borrow().preview)
            .find(|w| {
                let Some(loc) = self.space.element_location(w) else { return false };
                (crate::titlebar::is_ssd(w) && crate::titlebar::part_at(w, loc, pos).is_some())
                    || w.surface_under(pos - (loc - w.geometry().loc).to_f64(), WindowSurfaceType::ALL).is_some()
            })
            .cloned()
    }

    /// A press on the frame of a compositor-decorated window: resize from that edge.
    pub fn edge_press(
        &mut self,
        window: Window,
        edge: crate::grabs::resize_grab::ResizeEdge,
        pos: Point<f64, Logical>,
        serial: smithay::utils::Serial,
    ) {
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

        self.focus_window(Some(&window));
        if !self.layout_floats() || crate::titlebar::is_maximized(&window) {
            return;
        }
        let (Some(pointer), Some(loc)) = (self.seat.get_pointer(), self.space.element_location(&window)) else {
            return;
        };
        if !crate::xwin::is_managed(&window) {
            return;
        }
        let size = window.geometry().size;
        if let Some(toplevel) = window.toplevel() {
            toplevel.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Resizing);
            });
            toplevel.send_pending_configure();
        }
        let grab = crate::grabs::ResizeSurfaceGrab::start(
            smithay::input::pointer::GrabStartData { focus: None, button: 0x110, location: pos },
            window,
            edge,
            Rectangle::new(loc, size),
        );
        pointer.set_grab(self, grab, serial, smithay::input::pointer::Focus::Clear);
    }

    /// A press on a compositor titlebar: buttons, move, double-click maximize.
    pub fn titlebar_press(
        &mut self,
        window: Window,
        part: crate::titlebar::Part,
        pos: Point<f64, Logical>,
        serial: smithay::utils::Serial,
    ) {
        use crate::titlebar::Part;
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

        self.focus_window(Some(&window));
        if !crate::xwin::is_managed(&window) {
            return;
        }
        let toggle_max = |state: &mut State| {
            if crate::titlebar::is_maximized(&window) {
                state.restore(&window, xdg_toplevel::State::Maximized);
            } else {
                state.set_expanded(&window, xdg_toplevel::State::Maximized, None);
            }
        };
        match part {
            Part::Close => crate::xwin::close(&window),
            Part::Minimize => self.minimize_to_icon(&window),
            Part::Maximize => toggle_max(self),
            Part::Bar => {
                let now = Instant::now();
                let double = self
                    .last_title_click
                    .take()
                    .is_some_and(|(t, w)| w == window && now.duration_since(t) < Duration::from_millis(400));
                if double {
                    toggle_max(self);
                    return;
                }
                self.last_title_click = Some((now, window.clone()));
                if crate::titlebar::is_maximized(&window) || !self.layout_floats() {
                    return;
                }
                let (Some(pointer), Some(initial)) =
                    (self.seat.get_pointer(), self.space.element_location(&window))
                else {
                    return;
                };
                let grab = crate::grabs::move_grab::MoveSurfaceGrab {
                    start_data: smithay::input::pointer::GrabStartData {
                        focus: None,
                        button: 0x110,
                        location: pos,
                    },
                    window,
                    initial_window_location: initial,
                };
                pointer.set_grab(self, grab, serial, smithay::input::pointer::Focus::Clear);
            }
        }
    }
}

pub enum WindowHit {
    Surface(WlSurface, Point<f64, Logical>),
    Titlebar(Window, crate::titlebar::Part),
    /// Frame edge or corner of a compositor-decorated window (resize).
    Edge(Window, crate::grabs::resize_grab::ResizeEdge),
    None,
}

fn is_mini_cmdline(cmdline: &[u8]) -> bool {
    let args: Vec<_> = cmdline.split(|b| *b == 0).map(String::from_utf8_lossy).collect();
    args.iter().any(|a| a.contains("vamora-ai")) && args.iter().any(|a| a == "--mini")
}

#[cfg(test)]
mod ai_mini_tests {
    use super::is_mini_cmdline;

    #[test]
    fn only_the_mini_window_matches() {
        assert!(is_mini_cmdline(b"/usr/bin/vamora-ai\0--mini\0"));
        assert!(is_mini_cmdline(b"python3\0/usr/bin/vamora-ai\0--mini\0"));
        assert!(!is_mini_cmdline(b"/usr/bin/vamora-ai\0"));
        assert!(!is_mini_cmdline(b"other\0--mini\0"));
    }
}
