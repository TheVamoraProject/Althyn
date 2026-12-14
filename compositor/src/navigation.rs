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
            surface::WaylandSurfaceRenderElement,
        },
        gles::{GlesError, GlesFrame, GlesRenderer},
        utils::{CommitCounter, DamageSet, OpaqueRegions},
    },
    desktop::Window,
    reexports::wayland_server::{
        Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
        protocol::wl_surface::WlSurface,
    },
    utils::{Buffer as BufferCoords, Logical, Physical, Point, Rectangle, Scale},
};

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
pub const BAR_H: i32 = 24;
const HANDLE: (i32, i32) = (96, 4);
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
        self.layout_mode == crate::config::WmMode::Monocle && !self.overview.open && !crate::render::fullscreen_on_top(&self.space)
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
        if self.nav_hit(pos) {
            self.navigation.drag = Some((pos, slot));
            self.navigation.last = pos;
            return true;
        }
        false
    }

    pub fn nav_motion(&mut self, pos: Point<f64, Logical>, slot: Option<u32>) {
        if self.navigation.drag.is_some_and(|(_, s)| s == slot) {
            self.navigation.last = pos;
        }
    }

    /// End of a drag started on the bar; true if there was one. Up = home, sideways = back.
    pub fn nav_release(&mut self, slot: Option<u32>) -> bool {
        let Some((from, _)) = self.navigation.drag.filter(|(_, s)| *s == slot) else { return false };
        self.navigation.drag = None;
        let (dx, dy) = (self.navigation.last.x - from.x, self.navigation.last.y - from.y);
        if -dy >= SWIPE && -dy > dx.abs() {
            self.nav_home();
        } else if dx.abs() >= SWIPE {
            self.nav_back();
        }
        true
    }

    /// Swipe up: the app goes back to its icon like a closing one, but stays open
    /// (the dock brings it back).
    pub fn nav_home(&mut self) {
        if let Some(window) = self.nav_top() {
            self.minimize_to_icon(&window);
        }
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
}

impl StripElement {
    pub fn new(inner: WaylandSurfaceRenderElement<GlesRenderer>, geo: Rectangle<i32, Physical>) -> Self {
        Self { inner, id: Id::new(), geo }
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
        let s = self.inner.src();
        Rectangle::new((s.loc.x, s.loc.y + s.size.h - 1.0).into(), (s.size.w, 1.0).into())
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
        RenderElement::<GlesRenderer>::draw(&self.inner, frame, src, dst, damage, opaque_regions, cache)
    }
    fn underlying_storage(&self, _: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// Handle rectangle (logical, global) centred in `bar`.
pub fn handle_rect(bar: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    Rectangle::new(
        (bar.loc.x + (bar.size.w - HANDLE.0) / 2, bar.loc.y + (bar.size.h - HANDLE.1) / 2 + 2).into(),
        HANDLE.into(),
    )
}
