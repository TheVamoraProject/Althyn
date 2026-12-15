//! Navigation bar (monocle only): a strip at the bottom of the screen with a handle in it.
//!
//! - A normal app ends above the strip, and the strip repeats the app's last row of pixels
//!   (drawn from the same texture, so it costs no readback and follows every frame).
//! - An app that asked for the overlay (`althyn_navigation_v1.set_overlay`) fills the screen
//!   and only the handle is drawn over it.
//! - Dragging sideways on the bar sends `back` to the focused app (universal back gesture).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use smithay::{
    backend::renderer::{
        element::{
            Element, Id, Kind, RenderElement, UnderlyingStorage,
            surface::{WaylandSurfaceRenderElement, WaylandSurfaceTexture},
        },
        gles::{GlesError, GlesFrame, GlesRenderer, GlesTexProgram, Uniform},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    desktop::Window,
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        protocol::wl_surface::WlSurface,
    },
    utils::{Buffer as BufferCoords, Logical, Physical, Point, Rectangle, Scale},
};

use smithay::backend::renderer::Texture;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::state::State;

#[allow(clippy::all, unused)]
mod proto {
    use smithay::reexports::wayland_server;
    use wayland_server::protocol::*;
    pub mod __interfaces {
        use smithay::reexports::wayland_server::backend as wayland_backend;
        use smithay::reexports::wayland_server::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/althyn-navigation-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_server_code!("protocols/althyn-navigation-v1.xml");
}
use proto::{
    althyn_navigation_manager_v1::{self, AlthynNavigationManagerV1},
    althyn_navigation_v1::{self, AlthynNavigationV1},
};

/// Height of the bar and size of its handle, logical px.
// No taller than the dock's bottom margin (10), so the two never overlap.
pub const BAR_H: i32 = 10;
const HANDLE: (i32, i32) = (134, 5); // the iPhone home indicator
/// Sideways travel that counts as the back gesture, logical px.
const SWIPE: f64 = 50.0;

pub struct NavData {
    /// The surface it was made for, or None for a whole process (`pid`).
    surface: Option<WlSurface>,
    pid: Option<i32>,
    overlay: AtomicBool,
    inset: AtomicU32,
}

#[derive(Default)]
pub struct NavigationState {
    objects: Vec<AlthynNavigationV1>,
    /// A drag that started on the bar: where it began (x) and the touch slot (None = pointer).
    drag: Option<(Point<f64, Logical>, Option<u32>)>,
    last: Point<f64, Logical>,
    /// Where and since when the finger has been resting.
    rest: Option<(Point<f64, Logical>, std::time::Instant)>,
    /// A press on the recents view.
    card: Option<(Point<f64, Logical>, Option<u32>)>,
}

/// Holding still this long, lifted this far, opens recents.
const HOLD: std::time::Duration = std::time::Duration::from_millis(300);
const HOLD_LIFT: f64 = 60.0;

/// Where a window is drawn while a swipe has carried it `up` and `dx` sideways.
pub fn lifted(r: Rectangle<i32, Logical>, dx: f64, up: f64) -> Rectangle<i32, Logical> {
    let s = 1.0 - (up / r.size.h.max(1) as f64).min(1.0) * 0.6;
    let (w, h) = ((r.size.w as f64 * s) as i32, (r.size.h as f64 * s) as i32);
    Rectangle::new((r.loc.x + (r.size.w - w) / 2 + dx as i32, r.loc.y + r.size.h - up as i32 - h).into(), (w, h).into())
}

impl NavigationState {
    pub fn new(dh: &DisplayHandle) -> Self {
        dh.create_global::<State, AlthynNavigationManagerV1, ()>(1, ());
        Self::default()
    }
}

impl GlobalDispatch<AlthynNavigationManagerV1, ()> for State {
    fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, resource: New<AlthynNavigationManagerV1>, _: &(), init: &mut DataInit<'_, Self>) {
        init.init(resource, ());
    }
}

impl Dispatch<AlthynNavigationManagerV1, ()> for State {
    fn request(
        state: &mut Self,
        client: &Client,
        _: &AlthynNavigationManagerV1,
        request: althyn_navigation_manager_v1::Request,
        _: &(),
        dh: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let (id, surface, pid) = match request {
            althyn_navigation_manager_v1::Request::GetNavigation { id, surface } => (id, Some(surface), None),
            althyn_navigation_manager_v1::Request::GetProcessNavigation { id } => {
                (id, None, client.get_credentials(dh).ok().map(|c| c.pid))
            }
            _ => return,
        };
        let obj = init.init(id, NavData { surface, pid, overlay: AtomicBool::new(false), inset: AtomicU32::new(0) });
        state.navigation.objects.push(obj);
        state.nav_send_insets();
    }
}

impl Dispatch<AlthynNavigationV1, NavData> for State {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &AlthynNavigationV1,
        request: althyn_navigation_v1::Request,
        data: &NavData,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let althyn_navigation_v1::Request::SetOverlay { overlay } = request {
            data.overlay.store(overlay != 0, Ordering::Relaxed);
            state.relayout();
        }
    }
}

impl State {
    /// The bar is up in monocle (not while the overview shows).
    pub fn nav_bar_active(&self) -> bool {
        self.layout_mode == crate::config::WmMode::Monocle && (!self.overview.open || self.overview.recents) && !crate::render::fullscreen_on_top(&self.space)
    }

    fn nav_of(&self, surface: &WlSurface) -> Option<&AlthynNavigationV1> {
        let pid = surface.client().and_then(|c| c.get_credentials(&self.display_handle).ok()).map(|c| c.pid);
        self.navigation.objects.iter().find(|o| {
            o.is_alive() && o.data::<NavData>().is_some_and(|d| d.surface.as_ref() == Some(surface) || (d.pid.is_some() && d.pid == pid))
        })
    }

    /// Does this window draw under the bar?
    pub fn nav_overlay(&self, window: &Window) -> bool {
        window.toplevel().and_then(|t| self.nav_of(t.wl_surface())).and_then(|o| o.data::<NavData>()).is_some_and(|d| d.overlay.load(Ordering::Relaxed))
    }

    /// Tells every app how much of its bottom the bar covers (only what changed).
    pub fn nav_send_insets(&mut self) {
        let inset = if self.nav_bar_active() { BAR_H as u32 } else { 0 };
        self.navigation.objects.retain(|o| o.is_alive());
        for o in &self.navigation.objects {
            if let Some(d) = o.data::<NavData>()
                && d.inset.swap(inset, Ordering::Relaxed) != inset
            {
                o.insets(inset);
            }
        }
    }

    /// The bar's rectangle (logical, global) on the active output.
    pub fn nav_rect(&self) -> Option<Rectangle<i32, Logical>> {
        let geo = self.space.output_geometry(&self.active_output()?)?;
        Some(Rectangle::new((geo.loc.x, geo.loc.y + geo.size.h - BAR_H).into(), (geo.size.w, BAR_H).into()))
    }

    /// The topmost window of the layout (the one the bar belongs to).
    fn nav_top(&self) -> Option<Window> {
        self.layout_windows().into_iter().max_by_key(|w| crate::shell::window_data(w).borrow().focus_seq)
    }

    /// The bar takes every press on its strip while an app is up; on the home screen only the
    /// handle area, so the dock stays usable.
    fn nav_hit(&self, pos: Point<f64, Logical>) -> bool {
        let Some(bar) = self.nav_rect().filter(|_| self.nav_bar_active()) else { return false };
        if !bar.to_f64().contains(pos) {
            return false;
        }
        self.nav_top().is_some() || (pos.x - (bar.loc.x + bar.size.w / 2) as f64).abs() <= HANDLE.0 as f64
    }

    /// A press at `pos` (pointer: slot None). True = the bar took it.
    pub fn nav_press(&mut self, pos: Point<f64, Logical>, slot: Option<u32>) -> bool {
        if self.overview.open && self.overview.recents {
            self.navigation.card = Some((pos, slot));
            self.navigation.last = pos;
            return true;
        }
        if self.nav_hit(pos) {
            self.navigation.drag = Some((pos, slot));
            self.navigation.last = pos;
            self.navigation.rest = Some((pos, std::time::Instant::now()));
            let _ = self.loop_handle.insert_source(Timer::from_duration(HOLD / 6), |_, _, state| {
                if state.nav_hold() { TimeoutAction::ToDuration(HOLD / 6) } else { TimeoutAction::Drop }
            });
            return true;
        }
        false
    }

    pub fn nav_motion(&mut self, pos: Point<f64, Logical>, slot: Option<u32>) {
        if self.navigation.card.is_some_and(|(_, s)| s == slot) {
            self.navigation.last = pos;
        }
        let Some((from, _)) = self.navigation.drag.filter(|(_, s)| *s == slot) else { return };
        self.navigation.last = pos;
        if self.navigation.rest.is_none_or(|(p, _)| (p.x - pos.x).hypot(p.y - pos.y) > 6.0) {
            self.navigation.rest = Some((pos, std::time::Instant::now()));
        }
        let up = (from.y - pos.y).max(0.0);
        self.overview.lift = (up > 8.0 && self.nav_top().is_some()).then_some((pos.x - from.x, up));
    }

    /// Timer tick of a drag; false once there is nothing left to watch.
    fn nav_hold(&mut self) -> bool {
        let (Some((from, _)), Some((_, since))) = (self.navigation.drag, self.navigation.rest) else { return false };
        if from.y - self.navigation.last.y < HOLD_LIFT || since.elapsed() < HOLD {
            return true;
        }
        self.navigation.drag = None;
        self.overview.lift = None;
        // apps sent home are part of recents too: bring them back, oldest first
        self.overview.from_home = self.nav_top().is_none();
        for w in self.by_focus(true) {
            self.unminimize_window(&w);
        }
        self.overview.recents = true;
        self.overview.scroll = 0;
        self.overview.set(true);
        std::thread::spawn(|| {
            let _ = std::process::Command::new("vamorasys").args(["settings", "set", "wm.mode", "recents"]).output();
        });
        false
    }

    /// This workspace's apps that are (not) minimized, least recently used first.
    fn by_focus(&self, minimized: bool) -> Vec<Window> {
        let mut wins: Vec<Window> = self.space.elements().filter(|w| {
            let d = crate::shell::window_data(w).borrow();
            d.placed && d.minimized == minimized && w.toplevel().is_some()
        }).cloned().collect();
        wins.sort_by_key(|w| crate::shell::window_data(w).borrow().focus_seq);
        wins
    }

    /// Recents: a tap opens a card, sideways scrolls, a swipe up on a card closes its app.
    fn recents_release(&mut self, from: Point<f64, Logical>) {
        let (dx, dy) = (self.navigation.last.x - from.x, self.navigation.last.y - from.y);
        let on_bar = self.nav_rect().is_some_and(|b| b.to_f64().contains(from));
        if on_bar {
            if -dy >= SWIPE {
                self.close_overview(None);
                self.nav_home();
            }
            return;
        }
        let cells = self.overview_cells();
        let count = cells.len();
        let hit = cells.into_iter().find(|(_, c)| c.to_f64().contains(from)).map(|(w, _)| w);
        if -dy >= SWIPE && -dy > dx.abs() {
            if let Some(t) = hit.as_ref().and_then(|w| w.toplevel()) {
                t.send_close();
                self.overview.scroll = 0;
            }
        } else if dx.abs() >= SWIPE {
            // cards follow the finger: dragging right brings older ones in
            self.overview.scroll = if dx > 0.0 {
                (self.overview.scroll + 1).min(count.saturating_sub(1))
            } else {
                self.overview.scroll.saturating_sub(1)
            };
        } else {
            self.close_overview(hit);
        }
    }

    /// End of a drag started on the bar; true if there was one. Up = home, sideways = back.
    pub fn nav_release(&mut self, slot: Option<u32>) -> bool {
        if let Some((from, _)) = self.navigation.card.filter(|(_, s)| *s == slot) {
            self.navigation.card = None;
            self.recents_release(from);
            return true;
        }
        let Some((from, _)) = self.navigation.drag.filter(|(_, s)| *s == slot) else { return false };
        self.navigation.drag = None;
        // not going home: glide back from where the finger left the app
        let lift = self.overview.lift.take();
        let (dx, dy) = (self.navigation.last.x - from.x, self.navigation.last.y - from.y);
        if -dy >= SWIPE && -dy > dx.abs() {
            self.nav_home();
        } else {
            if let (Some((x, up)), Some(w)) = (lift, self.nav_top())
                && let Some(loc) = self.space.element_location(&w)
            {
                let natural = crate::shell::outer_rect(&w, loc);
                crate::shell::window_data(&w).borrow_mut().move_from =
                    Some((lifted(natural, x, up), crate::launch::clock()));
            }
            if dx.abs() >= SWIPE {
                self.nav_back();
            }
        }
        true
    }

    /// Swipe up: the app goes back to its icon like a closing one, but stays open
    /// (the dock brings it back).
    pub fn nav_home(&mut self) {
        // the home screen, not the previous app: everything goes, the front one last
        let wins = self.by_focus(false);
        let Some((front, rest)) = wins.split_last() else { return };
        for w in rest {
            self.minimize_window(w);
        }
        self.minimize_to_icon(front);
    }

    /// Sends the back message to the focused app (if it uses the protocol).
    pub fn nav_back(&mut self) {
        let focused = self.seat.get_keyboard().and_then(|k| k.current_focus());
        if let Some(o) = focused.and_then(|f| self.nav_of(&f).cloned()) {
            o.back();
        }
    }
}

/// The last row of a window, stretched over the bar: an app's own colour under the handle.
pub struct StripElement {
    inner: WaylandSurfaceRenderElement<GlesRenderer>,
    id: Id,
    geo: Rectangle<i32, Physical>,
    src: Rectangle<f64, BufferCoords>,
    /// Set for the handle: draws a pill contrasting with the pixels sampled.
    pill: Option<GlesTexProgram>,
}

impl StripElement {
    /// `window` is the app's visible area on screen: a buffer may also hold shadow
    /// margins around it, whose last row is transparent.
    pub fn new(
        inner: WaylandSurfaceRenderElement<GlesRenderer>,
        geo: Rectangle<i32, Physical>,
        window: Rectangle<i32, Physical>,
        scale: Scale<f64>,
    ) -> Self {
        let (all, s) = (inner.geometry(scale), inner.src());
        let kx = s.size.w / all.size.w.max(1) as f64;
        let ky = s.size.h / all.size.h.max(1) as f64;
        let src = Rectangle::new(
            (
                s.loc.x + (window.loc.x - all.loc.x) as f64 * kx,
                s.loc.y + (window.loc.y + window.size.h - 1 - all.loc.y) as f64 * ky,
            )
                .into(),
            (window.size.w as f64 * kx, ky).into(),
        );
        Self { inner, id: Id::new(), geo, src, pill: None }
    }

    /// Samples the middle of the row only, so filtering can't bleed in its neighbours.
    pub fn flat(mut self) -> Self {
        self.src.loc.y += self.src.size.h * 0.5;
        self.src.size.h *= 0.01;
        self
    }

    /// The home indicator over the same row: dark on light apps, light on dark ones.
    pub fn pill(mut self, program: GlesTexProgram) -> Self {
        self.pill = Some(program);
        self
    }
}

impl Element for StripElement {
    fn id(&self) -> &Id {
        &self.id
    }
    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }
    fn location(&self, _: Scale<f64>) -> Point<i32, Physical> {
        self.geo.loc
    }
    fn src(&self) -> Rectangle<f64, BufferCoords> {
        self.src
    }
    fn transform(&self) -> smithay::utils::Transform {
        self.inner.transform()
    }
    fn geometry(&self, _: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geo
    }
    fn damage_since(&self, _: Scale<f64>, commit: Option<CommitCounter>) -> DamageSet<i32, Physical> {
        if commit == Some(self.inner.current_commit()) {
            DamageSet::default()
        } else {
            DamageSet::from_slice(&[Rectangle::from_size(self.geo.size)])
        }
    }
    fn opaque_regions(&self, _: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::default()
    }
    fn alpha(&self) -> f32 {
        1.0
    }
    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for StripElement {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, BufferCoords>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
        cache: Option<&smithay::utils::user_data::UserDataMap>,
    ) -> Result<(), GlesError> {
        let texture = match self.inner.texture() {
            WaylandSurfaceTexture::Texture(t) => Some(t.size()),
            _ => None,
        };
        let (Some(program), Some(t)) = (self.pill.clone(), texture) else {
            if self.pill.is_some() {
                return Ok(());
            }
            return RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache);
        };
        let (w, h) = (t.w as f32, t.h as f32);
        frame.override_default_tex_program(
            program,
            vec![
                Uniform::new("uv", (src.loc.x as f32 / w, src.loc.y as f32 / h, src.size.w as f32 / w, src.size.h as f32 / h)),
                Uniform::new("size", (dst.size.w as f32, dst.size.h as f32)),
            ],
        );
        let result = RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, &[], cache);
        frame.clear_tex_program_override();
        result
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Handle rectangle (logical, global) centred in `bar`.
pub fn handle_rect(bar: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    Rectangle::new(
        (bar.loc.x + (bar.size.w - HANDLE.0) / 2, bar.loc.y + bar.size.h - HANDLE.1 - 3).into(),
        HANDLE.into(),
    )
}
