//! XWayland: X11 applications run as ordinary windows.
//!
//! Smithay spawns the `Xwayland` server and talks to it as the X window manager (`X11Wm`).
//! Every other module in the compositor was written around xdg toplevels, so this file also
//! holds the small facade (`is_managed`, `title`, `configure`, ...) that lets the shared code
//! (placement, focus, tiling, titlebars, taskbar) treat both kinds of window the same way.
//!
//! * Managed X11 windows live in `State::space` like xdg windows, with the same `WindowData`.
//! * Override-redirect windows (menus, tooltips, drop-downs) position themselves: they are
//!   mapped at the geometry they ask for and never touched by the layout.
//! * The compositor's coordinates are the X screen's coordinates, so a managed window's X
//!   position is kept equal to its place in the space (`State::sync_x11`).
//! * Panels, desktop windows, notifications, tooltips and menus (by `_NET_WM_WINDOW_TYPE`) place
//!   themselves like override-redirect windows. Dialogs (`WM_TRANSIENT_FOR`) open centered over
//!   their parent and stay above it; `_NET_WM_STATE_ABOVE` windows stay on top.
//! * Scale: X clients see the logical screen size, so sizes and pointer input match at any
//!   `display.scale`; they are drawn upscaled (this Xwayland has no native HiDPI mode).
//! * Clipboard and primary selection are bridged both ways.
//!
//! `ALTHYN_NO_XWAYLAND=1` turns it off.

use std::{os::fd::OwnedFd, process::Stdio};

use smithay::{
    desktop::Window,
    input::pointer::Focus,
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Size},
    wayland::{
        selection::{
            SelectionTarget,
            data_device::{
                clear_data_device_selection, current_data_device_selection_userdata,
                request_data_device_client_selection, set_data_device_selection,
            },
            primary_selection::{
                clear_primary_selection, current_primary_selection_userdata,
                request_primary_client_selection, set_primary_selection,
            },
        },
        seat::WaylandFocus,
        shell::xdg::XdgToplevelSurfaceData,
        xwayland_shell::{XWaylandShellHandler, XWaylandShellState},
    },
    xwayland::{
        X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler,
        xwm::{Reorder, ResizeEdge as X11Edge, WmWindowProperty, WmWindowType, X11Window, XwmId},
    },
};
use tracing::{info, warn};

use crate::{
    grabs::{MoveSurfaceGrab, ResizeSurfaceGrab, resize_grab::ResizeEdge},
    shell::{current_workspace, window_data},
    state::State,
};

// ---------------------------------------------------------------------------------------------
// Facade: one API for xdg and X11 windows
// ---------------------------------------------------------------------------------------------

/// X11 coordinates are 16 bit; parked (off-screen) windows are left where they were.
fn on_screen(loc: Point<i32, Logical>) -> bool {
    loc.x > -20000 && loc.y > -20000
}

/// Windows that place themselves: override-redirect ones (menus, tooltips) and the X11 window
/// types that are not application windows (panels, desktop, notifications, tooltips, menus).
/// They are drawn where they ask to be, with no titlebar, layout, focus or taskbar entry.
fn unmanaged_type(x: &X11Surface) -> bool {
    x.is_override_redirect()
        || matches!(
            x.window_type(),
            Some(
                WmWindowType::Dock
                    | WmWindowType::Desktop
                    | WmWindowType::Dnd
                    | WmWindowType::Notification
                    | WmWindowType::Tooltip
                    | WmWindowType::Combo
                    | WmWindowType::Menu
                    | WmWindowType::PopupMenu
                    | WmWindowType::DropdownMenu
            )
        )
}

pub fn is_unmanaged(w: &Window) -> bool {
    w.x11_surface().is_some_and(unmanaged_type)
}

/// A window the layout, focus and taskbar deal with (xdg toplevel or a regular X11 window).
pub fn is_managed(w: &Window) -> bool {
    w.toplevel().is_some() || w.x11_surface().is_some_and(|x| !unmanaged_type(x))
}

/// The surface that receives pointer and keyboard input for this window.
pub fn wl_surface(w: &Window) -> Option<WlSurface> {
    w.wl_surface().map(|s| s.into_owned())
}

/// Sends the pending state to the client (xdg only: X11 state is applied immediately).
pub fn flush(w: &Window) {
    if let Some(t) = w.toplevel() {
        t.send_pending_configure();
    }
}

pub fn is_fullscreen(w: &Window) -> bool {
    match (w.toplevel(), w.x11_surface()) {
        (Some(t), _) => t.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Fullscreen)),
        (_, Some(x)) => x.is_fullscreen(),
        _ => false,
    }
}

pub fn is_maximized(w: &Window) -> bool {
    match (w.toplevel(), w.x11_surface()) {
        (Some(t), _) => t.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Maximized)),
        (_, Some(x)) => x.is_maximized(),
        _ => false,
    }
}

pub fn is_activated(w: &Window) -> bool {
    match (w.toplevel(), w.x11_surface()) {
        (Some(t), _) => t.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Activated)),
        (_, Some(x)) => x.is_activated(),
        _ => false,
    }
}

/// Dialogs and other windows that belong to another window.
pub fn is_child(w: &Window) -> bool {
    match (w.toplevel(), w.x11_surface()) {
        (Some(t), _) => t.parent().is_some(),
        (_, Some(x)) => x.is_transient_for().is_some(),
        _ => false,
    }
}

/// Application id: the xdg app id, or the X11 class (`WM_CLASS`), the same string a
/// `.desktop` file's `StartupWMClass` uses.
pub fn app_id(w: &Window) -> String {
    if let Some(x) = w.x11_surface() {
        let class = x.class();
        return if class.is_empty() { x.instance() } else { class };
    }
    w.toplevel()
        .and_then(|t| {
            smithay::wayland::compositor::with_states(t.wl_surface(), |states| {
                states.data_map.get::<XdgToplevelSurfaceData>().and_then(|d| d.lock().unwrap().app_id.clone())
            })
        })
        .unwrap_or_default()
}

/// Gives the window this outer position and size (xdg: pending configure; X11: ConfigureWindow).
pub fn configure(w: &Window, loc: Point<i32, Logical>, size: Size<i32, Logical>) {
    if let Some(t) = w.toplevel() {
        t.with_pending_state(|s| s.size = Some(size));
        if t.is_initial_configure_sent() {
            t.send_pending_configure();
        }
    } else if let Some(x) = w.x11_surface() {
        if on_screen(loc) {
            let _ = x.configure(Rectangle::new(loc, size));
        }
    }
}

/// Maximized / fullscreen on or off (the size is only used by xdg; X11 gets it from `apply`).
pub fn set_mode(w: &Window, mode: xdg_toplevel::State, on: bool, size: Option<Size<i32, Logical>>) {
    if let Some(t) = w.toplevel() {
        t.with_pending_state(|s| {
            if on {
                s.states.set(mode);
            } else {
                s.states.unset(mode);
            }
            s.size = size;
        });
    } else if let Some(x) = w.x11_surface() {
        match mode {
            xdg_toplevel::State::Maximized => {
                let _ = x.set_maximized(on);
            }
            xdg_toplevel::State::Fullscreen => {
                let _ = x.set_fullscreen(on);
            }
            _ => {}
        }
    }
}

/// After `set_mode` and mapping the window at `loc`: tell the client.
pub fn apply(w: &Window, loc: Point<i32, Logical>, size: Option<Size<i32, Logical>>) {
    if let Some(t) = w.toplevel() {
        if t.is_initial_configure_sent() {
            t.send_pending_configure();
        }
    } else if let (Some(x), Some(size)) = (w.x11_surface(), size) {
        if on_screen(loc) {
            let _ = x.configure(Rectangle::new(loc, size));
        }
    }
}

/// Asks the window to close (it may refuse, e.g. to ask about unsaved work).
pub fn close(w: &Window) {
    if let Some(t) = w.toplevel() {
        t.send_close();
    } else if let Some(x) = w.x11_surface() {
        let _ = x.close();
    }
}

fn edges(e: X11Edge) -> ResizeEdge {
    match e {
        X11Edge::Top => ResizeEdge::TOP,
        X11Edge::Bottom => ResizeEdge::BOTTOM,
        X11Edge::Left => ResizeEdge::LEFT,
        X11Edge::TopLeft => ResizeEdge::TOP_LEFT,
        X11Edge::BottomLeft => ResizeEdge::BOTTOM_LEFT,
        X11Edge::Right => ResizeEdge::RIGHT,
        X11Edge::TopRight => ResizeEdge::TOP_RIGHT,
        X11Edge::BottomRight => ResizeEdge::BOTTOM_RIGHT,
    }
}

// ---------------------------------------------------------------------------------------------
// Starting the server
// ---------------------------------------------------------------------------------------------

/// Spawns Xwayland (it is the window manager's job to start it, apps just see `$DISPLAY`).
/// Returns the X display number so the caller can export `DISPLAY` before launching anything.
pub fn start(state: &mut State) -> Option<u32> {
    if std::env::var_os("ALTHYN_NO_XWAYLAND").is_some_and(|v| v != "0") {
        info!("XWayland disabled (ALTHYN_NO_XWAYLAND)");
        return None;
    }
    let (xwayland, client) = match XWayland::spawn(
        &state.display_handle,
        None,
        std::iter::empty::<(String, String)>(),
        std::iter::empty::<String>(),
        true,
        Stdio::null(),
        Stdio::null(),
        |_| {},
    ) {
        Ok(v) => v,
        Err(err) => {
            warn!("could not start XWayland (is the `xwayland` package installed?): {err}");
            return None;
        }
    };
    let display = xwayland.display_number();
    state.xdisplay = Some(display);

    let result = state.loop_handle.insert_source(xwayland, move |event, _, state| match event {
        XWaylandEvent::Ready { x11_socket, display_number } => {
            match X11Wm::start_wm(
                state.loop_handle.clone(),
                &state.display_handle,
                x11_socket,
                client.clone(),
            ) {
                Ok(wm) => {
                    state.xwm = Some(wm);
                    info!(display = display_number, "XWayland ready");
                }
                Err(err) => warn!("could not start the X11 window manager: {err}"),
            }
        }
        XWaylandEvent::Error => {
            warn!("XWayland exited during startup");
            state.xwm = None;
        }
    });
    if let Err(err) = result {
        warn!("could not watch XWayland: {err}");
        return None;
    }
    Some(display)
}

// ---------------------------------------------------------------------------------------------
// Window management
// ---------------------------------------------------------------------------------------------

impl State {
    pub fn x11_window(&self, surface: &X11Surface) -> Option<Window> {
        self.space.elements().find(|w| w.x11_surface().is_some_and(|x| x == surface)).cloned()
    }

    /// Keeps every managed X11 window's X position equal to its place in the space
    /// (menus and tooltips use absolute coordinates, and ICCCM wants the client told).
    pub fn sync_x11(&mut self) {
        let moves: Vec<(X11Surface, Point<i32, Logical>)> = self
            .space
            .elements()
            .filter_map(|w| {
                let x = w.x11_surface()?;
                if unmanaged_type(x) {
                    return None;
                }
                let loc = self.space.element_location(w)?;
                on_screen(loc).then(|| (x.clone(), loc))
            })
            .collect();
        for (x, loc) in moves {
            let geo = x.last_configure();
            if geo.loc != loc {
                let _ = x.configure(Rectangle::new(loc, geo.size));
            }
        }
    }

    /// First placement of a window once it has a size (shared by commits and X11 association).
    pub fn place_if_ready(&mut self, window: &Window) {
        let (placed, sized) = {
            let data = window_data(window).borrow();
            (data.placed, window.geometry().size.w > 0 && window.geometry().size.h > 0)
        };
        if !placed && sized {
            self.place_window(window);
            if self.layout_floats() {
                self.center_on_parent(window);
            }
            if !self.focus_exclusive_layer() {
                self.focus_window(Some(window));
            }
            self.sync_x11();
        }
    }

    /// A dialog (`WM_TRANSIENT_FOR`) opens centered over the window it belongs to.
    fn center_on_parent(&mut self, window: &Window) {
        let Some(parent_id) = window.x11_surface().and_then(|x| x.is_transient_for()) else { return };
        let Some(parent) = self
            .space
            .elements()
            .find(|w| w.x11_surface().is_some_and(|p| p.window_id() == parent_id))
            .cloned()
        else {
            return;
        };
        let (Some(ploc), Some(zone)) = (
            self.space.element_location(&parent),
            self.active_output().and_then(|o| self.usable_zone(&o)),
        ) else {
            return;
        };
        let tb = if crate::titlebar::is_ssd(window) { crate::titlebar::HEIGHT } else { 0 };
        let (psize, size) = (parent.geometry().size, window.geometry().size);
        let x = (ploc.x + (psize.w - size.w) / 2).clamp(zone.loc.x, (zone.loc.x + zone.size.w - size.w).max(zone.loc.x));
        let y = (ploc.y + (psize.h - size.h) / 2)
            .clamp(zone.loc.y + tb, (zone.loc.y + zone.size.h - size.h).max(zone.loc.y + tb));
        self.space.map_element(window.clone(), (x, y), false);
    }

    /// Dialogs stay above the window they belong to: whenever a window is raised, the windows
    /// that are transient for it (and theirs, in turn) go back on top of it.
    pub fn raise_transients_of(&mut self, window: &Window) {
        let Some(id) = window.x11_surface().map(|x| x.window_id()) else { return };
        let children: Vec<Window> = self
            .space
            .elements()
            .filter(|w| {
                w.x11_surface().is_some_and(|x| x.is_transient_for() == Some(id))
                    && !crate::shell::is_minimized(w)
                    && window_data(w).borrow().placed
            })
            .cloned()
            .collect();
        for child in children {
            self.space.raise_element(&child, false);
            self.raise_transients_of(&child);
        }
    }

    /// "Always on top" windows (`_NET_WM_STATE_ABOVE`) stay above the normal ones.
    pub fn raise_above_windows(&mut self) {
        let above: Vec<Window> = self
            .space
            .elements()
            .filter(|w| {
                w.x11_surface().is_some_and(|x| x.is_above() && !unmanaged_type(x))
                    && !crate::shell::is_minimized(w)
                    && window_data(w).borrow().placed
            })
            .cloned()
            .collect();
        for w in above {
            self.space.raise_element(&w, false);
        }
    }

    /// Maps a window that positions itself (override-redirect or a panel / menu / tooltip type).
    fn map_unmanaged(&mut self, window: &X11Surface) {
        let win = Window::new_x11_window(window.clone());
        {
            let mut d = window_data(&win).borrow_mut();
            d.placed = true;
            d.workspace = current_workspace();
        }
        let loc = self
            .xwin_or_geometry
            .get(&window.window_id())
            .map_or_else(|| window.last_configure().loc, |g| g.loc);
        self.space.map_element(win, loc, false);
    }

    /// X11 windows also need the X input focus (SetInputFocus / WM_TAKE_FOCUS). Smithay does
    /// that in `X11Surface`'s `KeyboardTarget::enter`, but the keyboard focus here is a plain
    /// `WlSurface`, so it is called by hand after the seat has focused the surface (the surface
    /// then sees a second, harmless `wl_keyboard.enter`).
    pub fn x11_focus(&mut self, window: &Window) {
        use smithay::input::keyboard::KeyboardTarget;
        let Some(x) = window.x11_surface().cloned() else { return };
        let seat = self.seat.clone();
        KeyboardTarget::enter(&x, &seat, self, Vec::new(), SERIAL_COUNTER.next_serial());
    }

    fn drop_x11_window(&mut self, x: &X11Surface) {
        self.xwin_or_geometry.remove(&x.window_id());
        let Some(window) = self.x11_window(x) else { return };
        if is_unmanaged(&window) {
            self.space.unmap_elem(&window);
            return;
        }
        let had_focus = self
            .seat
            .get_keyboard()
            .and_then(|k| k.current_focus())
            .zip(wl_surface(&window))
            .is_some_and(|(f, s)| f == s);
        if let Some(handle) = window_data(&window).borrow_mut().foreign.take() {
            handle.send_closed();
        }
        self.animate_away(&window);
        self.space.unmap_elem(&window);
        self.relayout();
        if had_focus && !self.focus_exclusive_layer() {
            self.focus_top_window();
        }
    }

    fn forward_x11_info(&mut self, x: &X11Surface) {
        let Some(window) = self.x11_window(x) else { return };
        let id = if x.class().is_empty() { x.instance() } else { x.class() };
        if let Some(handle) = window_data(&window).borrow().foreign.as_ref() {
            handle.send_title(&x.title());
            handle.send_app_id(&id);
            handle.send_done();
        }
    }
}

impl XWaylandShellHandler for State {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.xwayland_shell_state
    }

    fn surface_associated(&mut self, _xwm: XwmId, _wl_surface: WlSurface, surface: X11Surface) {
        if let Some(window) = self.x11_window(&surface) {
            self.place_if_ready(&window);
        }
    }
}

impl XwmHandler for State {
    fn xwm_state(&mut self, _xwm: XwmId) -> &mut X11Wm {
        self.xwm.as_mut().expect("XWM callback without a window manager")
    }

    fn new_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn new_override_redirect_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn map_window_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Err(err) = window.set_mapped(true) {
            warn!("could not map an X11 window: {err}");
            return;
        }
        if unmanaged_type(&window) {
            self.map_unmanaged(&window);
            return;
        }
        let win = Window::new_x11_window(window.clone());
        let id = if window.class().is_empty() { window.instance() } else { window.class() };
        let handle = self.foreign_toplevel_list.new_toplevel::<State>(&window.title(), &id);
        window_data(&win).borrow_mut().foreign = Some(handle);

        // Like xdg toplevels: mapped at the corner of the usable area (nothing is drawn
        // before it has a size) and moved to its real place by `place_if_ready`.
        let zone = self.active_output().and_then(|o| self.usable_zone(&o));
        let loc = zone.map(|z| z.loc).unwrap_or_default();
        self.space.map_element(win.clone(), loc, false);
        self.place_if_ready(&win);
    }

    fn mapped_override_redirect_window(&mut self, _xwm: XwmId, window: X11Surface) {
        self.map_unmanaged(&window);
    }

    fn unmapped_window(&mut self, _xwm: XwmId, window: X11Surface) {
        self.drop_x11_window(&window);
        if !window.is_override_redirect() {
            let _ = window.set_mapped(false);
        }
    }

    fn destroyed_window(&mut self, _xwm: XwmId, window: X11Surface) {
        self.drop_x11_window(&window);
    }

    fn configure_request(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        x: Option<i32>,
        y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
        _reorder: Option<Reorder>,
    ) {
        let mut geo = self.xwin_or_geometry.get(&window.window_id()).copied().unwrap_or_else(|| window.last_configure());
        if unmanaged_type(&window) {
            if let Some(x) = x {
                geo.loc.x = x;
            }
            if let Some(y) = y {
                geo.loc.y = y;
            }
            if let Some(w) = w {
                geo.size.w = w as i32;
            }
            if let Some(h) = h {
                geo.size.h = h as i32;
            }
            self.xwin_or_geometry.insert(window.window_id(), geo);
            let _ = window.configure(geo);
            if let Some(win) = self.x11_window(&window) {
                self.space.map_element(win, geo.loc, false);
            }
            return;
        }
        let mut geo = window.geometry();
        let mapped = self.x11_window(&window).filter(is_managed);
        if let Some(win) = mapped {
            // A mapped window keeps the place the compositor gave it; floating windows may
            // change size (tiled and maximized ones are sized by the layout).
            if let Some(loc) = self.space.element_location(&win).filter(|l| on_screen(*l)) {
                geo.loc = loc;
            }
            if self.layout_floats() && !crate::render::is_expanded(&win) {
                if let Some(w) = w {
                    geo.size.w = w as i32;
                }
                if let Some(h) = h {
                    geo.size.h = h as i32;
                }
            }
        } else {
            if let Some(x) = x {
                geo.loc.x = x;
            }
            if let Some(y) = y {
                geo.loc.y = y;
            }
            if let Some(w) = w {
                geo.size.w = w as i32;
            }
            if let Some(h) = h {
                geo.size.h = h as i32;
            }
        }
        let _ = window.configure(geo);
    }

    fn configure_notify(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        geometry: Rectangle<i32, Logical>,
        _above: Option<X11Window>,
    ) {
        // Override-redirect windows move and resize themselves.
        if unmanaged_type(&window) {
            self.xwin_or_geometry.insert(window.window_id(), geometry);
        }
        if let Some(win) = self.x11_window(&window).filter(is_unmanaged) {
            self.space.map_element(win, geometry.loc, false);
        }
    }

    fn property_notify(&mut self, _xwm: XwmId, window: X11Surface, property: WmWindowProperty) {
        if matches!(property, WmWindowProperty::Title | WmWindowProperty::Class) {
            self.forward_x11_info(&window);
        }
    }

    fn maximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            self.set_expanded(&win, xdg_toplevel::State::Maximized, None);
        }
    }

    fn unmaximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            self.restore(&win, xdg_toplevel::State::Maximized);
        }
    }

    fn fullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            self.set_expanded(&win, xdg_toplevel::State::Fullscreen, None);
        }
    }

    fn unfullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            self.restore(&win, xdg_toplevel::State::Fullscreen);
        }
    }

    fn minimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            self.minimize_to_icon(&win);
        }
    }

    fn unminimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            self.unminimize_from_icon(&win);
            self.focus_window(Some(&win));
        }
    }

    fn active_window_request(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        _timestamp: u32,
        _currently_active: Option<X11Surface>,
    ) {
        if let Some(win) = self.x11_window(&window).filter(is_managed) {
            if !self.focus_exclusive_layer() {
                self.focus_window(Some(&win));
            }
        }
    }

    fn move_request(&mut self, _xwm: XwmId, window: X11Surface, _button: u32) {
        if !self.layout_floats() {
            return;
        }
        let Some(win) = self.x11_window(&window).filter(is_managed) else { return };
        let (Some(pointer), Some(initial)) = (self.seat.get_pointer(), self.space.element_location(&win)) else {
            return;
        };
        let Some(start_data) = pointer.grab_start_data() else { return };
        let grab = MoveSurfaceGrab { start_data, window: win, initial_window_location: initial };
        pointer.set_grab(self, grab, SERIAL_COUNTER.next_serial(), Focus::Clear);
    }

    fn resize_request(&mut self, _xwm: XwmId, window: X11Surface, _button: u32, edge: X11Edge) {
        if !self.layout_floats() {
            return;
        }
        let Some(win) = self.x11_window(&window).filter(is_managed) else { return };
        let (Some(pointer), Some(loc)) = (self.seat.get_pointer(), self.space.element_location(&win)) else {
            return;
        };
        let Some(start_data) = pointer.grab_start_data() else { return };
        let size = win.geometry().size;
        let grab = ResizeSurfaceGrab::start(start_data, win, edges(edge), Rectangle::new(loc, size));
        pointer.set_grab(self, grab, SERIAL_COUNTER.next_serial(), Focus::Clear);
    }

    // --- clipboard bridge: X client -> Wayland ---

    fn allow_selection_access(&mut self, _xwm: XwmId, _selection: SelectionTarget) -> bool {
        true
    }

    fn new_selection(&mut self, _xwm: XwmId, selection: SelectionTarget, mime_types: Vec<String>) {
        match selection {
            SelectionTarget::Clipboard => set_data_device_selection(&self.display_handle, &self.seat, mime_types, ()),
            SelectionTarget::Primary => set_primary_selection(&self.display_handle, &self.seat, mime_types, ()),
        }
    }

    fn cleared_selection(&mut self, _xwm: XwmId, selection: SelectionTarget) {
        match selection {
            SelectionTarget::Clipboard => {
                if current_data_device_selection_userdata(&self.seat).is_some() {
                    clear_data_device_selection(&self.display_handle, &self.seat);
                }
            }
            SelectionTarget::Primary => {
                if current_primary_selection_userdata(&self.seat).is_some() {
                    clear_primary_selection(&self.display_handle, &self.seat);
                }
            }
        }
    }

    /// An X client reads a selection a Wayland client owns.
    fn send_selection(&mut self, _xwm: XwmId, selection: SelectionTarget, mime_type: String, fd: OwnedFd) {
        let result = match selection {
            SelectionTarget::Clipboard => {
                request_data_device_client_selection(&self.seat, mime_type, fd).map_err(|e| format!("{e:?}"))
            }
            SelectionTarget::Primary => {
                request_primary_client_selection(&self.seat, mime_type, fd).map_err(|e| format!("{e:?}"))
            }
        };
        if let Err(err) = result {
            warn!("could not hand the selection to an X11 client: {err}");
        }
    }

    fn disconnected(&mut self, _xwm: XwmId) {
        warn!("lost the connection to XWayland");
        self.xwm = None;
    }
}
