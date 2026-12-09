//! Client side of the background-blur API: ask the compositor to blur what is
//! behind (part of) a window.
//!
//! * Wayland: `org_kde_kwin_blur` (KDE's protocol, also spoken by KWin and
//!   Althyn's compositor) or, if that is missing, `ext-background-effect-v1`.
//!   The requests are made on the toolkit's own connection (`wl_display*` and
//!   `wl_surface*` come from Qt), through a private event queue.
//! * X11: the `_KDE_NET_WM_BLUR_BEHIND_REGION` window property, which KWin and
//!   picom (with blur enabled) honour.
//!
//! The call is the same on both: a window and a list of rectangles in window
//! coordinates (build rounded shapes out of a few strips). Whether anything is
//! actually blurred is up to the compositor, so callers keep a fallback look.

use std::{
    collections::HashMap,
    ffi::c_void,
    sync::{Mutex, OnceLock},
};

use wayland_backend::client::Backend;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry, wl_surface::WlSurface},
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};
use wayland_protocols_plasma::blur::client::{
    org_kde_kwin_blur::OrgKdeKwinBlur,
    org_kde_kwin_blur_manager::OrgKdeKwinBlurManager,
};

/// `(x, y, width, height)` in window coordinates.
pub type Rect = (i32, i32, i32, i32);

enum Effect {
    Kde(OrgKdeKwinBlur),
    Ext(ExtBackgroundEffectSurfaceV1),
}

struct Ignore;

struct Wl {
    conn: Connection,
    queue: wayland_client::EventQueue<Ignore>,
    compositor: WlCompositor,
    kde: Option<OrgKdeKwinBlurManager>,
    ext: Option<ExtBackgroundEffectManagerV1>,
    effects: HashMap<usize, Effect>,
}

// All objects here are used from the GUI thread only, behind the mutex.
unsafe impl Send for Wl {}

static WL: OnceLock<Mutex<Option<Wl>>> = OnceLock::new();

macro_rules! ignore_events {
    ($($ty:ty),* $(,)?) => {$(
        impl Dispatch<$ty, ()> for Ignore {
            fn event(_: &mut Self, _: &$ty, _: <$ty as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
ignore_events!(WlCompositor, WlRegion, OrgKdeKwinBlurManager, OrgKdeKwinBlur, ExtBackgroundEffectManagerV1, ExtBackgroundEffectSurfaceV1);

impl Dispatch<WlRegistry, GlobalListContents> for Ignore {
    fn event(_: &mut Self, _: &WlRegistry, _: wayland_client::protocol::wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

fn connect(display: *mut c_void) -> Option<Wl> {
    if display.is_null() {
        return None;
    }
    // SAFETY: `display` is the toolkit's live wl_display for the whole process.
    let backend = unsafe { Backend::from_foreign_display(display.cast()) };
    let conn = Connection::from_backend(backend);
    let (globals, mut queue) = registry_queue_init::<Ignore>(&conn).ok()?;
    let qh = queue.handle();
    let compositor: WlCompositor = globals.bind(&qh, 1..=4, ()).ok()?;
    let kde = globals.bind::<OrgKdeKwinBlurManager, _, _>(&qh, 1..=1, ()).ok();
    let ext = globals.bind::<ExtBackgroundEffectManagerV1, _, _>(&qh, 1..=1, ()).ok();
    let _ = queue.roundtrip(&mut Ignore);
    Some(Wl { conn, queue, compositor, kde, ext, effects: HashMap::new() })
}

fn with_wl<T>(display: *mut c_void, f: impl FnOnce(&mut Wl) -> T) -> Option<T> {
    let cell = WL.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().ok()?;
    if guard.is_none() {
        *guard = connect(display);
    }
    let wl = guard.as_mut()?;
    let _ = wl.queue.dispatch_pending(&mut Ignore);
    Some(f(wl))
}

/// Does the compositor on this Wayland connection offer any blur protocol?
pub fn wayland_supported(display: *mut c_void) -> bool {
    with_wl(display, |wl| wl.kde.is_some() || wl.ext.is_some()).unwrap_or(false)
}

/// Blur behind `rects` of the window's `wl_surface` (empty = remove the blur).
/// Returns whether a request was sent.
pub fn wayland_set(display: *mut c_void, surface: *mut c_void, rects: &[Rect]) -> bool {
    if surface.is_null() {
        return false;
    }
    with_wl(display, |wl| {
        let qh = wl.queue.handle();
        // SAFETY: `surface` is the live wl_surface of the Qt window.
        let id = unsafe { wayland_backend::sys::client::ObjectId::from_ptr(WlSurface::interface(), surface.cast()) }.ok()?;
        let wl_surface = WlSurface::from_id(&wl.conn, id).ok()?;
        let key = surface as usize;
        if rects.is_empty() {
            match wl.effects.remove(&key) {
                Some(Effect::Kde(blur)) => {
                    if let Some(m) = &wl.kde {
                        m.unset(&wl_surface);
                    }
                    blur.release();
                }
                Some(Effect::Ext(effect)) => {
                    effect.set_blur_region(None);
                    effect.destroy();
                }
                None => {}
            }
            let _ = wl.conn.flush();
            return Some(true);
        }
        let region = wl.compositor.create_region(&qh, ());
        for (x, y, w, h) in rects {
            region.add(*x, *y, *w, *h);
        }
        let sent = if let Some(kde) = &wl.kde {
            let effect = wl.effects.entry(key).or_insert_with(|| Effect::Kde(kde.create(&wl_surface, &qh, ())));
            if let Effect::Kde(blur) = effect {
                blur.set_region(Some(&region));
                blur.commit();
            }
            true
        } else if let Some(ext) = &wl.ext {
            let effect = wl.effects.entry(key).or_insert_with(|| Effect::Ext(ext.get_background_effect(&wl_surface, &qh, ())));
            if let Effect::Ext(e) = effect {
                e.set_blur_region(Some(&region));
            }
            true
        } else {
            false
        };
        region.destroy();
        let _ = wl.conn.flush();
        Some(sent)
    })
    .flatten()
    .unwrap_or(false)
}

// ───────────────────────────── X11 ─────────────────────────────

/// Set (or, with no rectangles, remove) `_KDE_NET_WM_BLUR_BEHIND_REGION` on an X11 window.
pub fn x11_set(window: u32, rects: &[Rect]) -> bool {
    use x11rb::{
        connection::Connection as _,
        protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode},
        wrapper::ConnectionExt as _,
    };
    static CONN: OnceLock<Mutex<Option<(x11rb::rust_connection::RustConnection, u32)>>> = OnceLock::new();
    let cell = CONN.get_or_init(|| Mutex::new(x11rb::connect(None).ok().and_then(|(c, _)| {
        let atom = c.intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION").ok()?.reply().ok()?.atom;
        Some((c, atom))
    })));
    let Ok(guard) = cell.lock() else { return false };
    let Some((conn, atom)) = guard.as_ref() else { return false };
    let result = if rects.is_empty() {
        conn.delete_property(window, *atom).map(|_| ())
    } else {
        let data: Vec<u32> = rects.iter().flat_map(|(x, y, w, h)| [*x as u32, *y as u32, *w as u32, *h as u32]).collect();
        conn.change_property32(PropMode::REPLACE, window, *atom, AtomEnum::CARDINAL, &data).map(|_| ())
    };
    result.is_ok() && conn.flush().is_ok()
}

/// A compositing manager is running on this X11 screen (a prerequisite for any blur).
pub fn x11_compositing() -> bool {
    use x11rb::protocol::xproto::ConnectionExt as _;
    let Ok((conn, screen)) = x11rb::connect(None) else { return false };
    let name = format!("_NET_WM_CM_S{screen}");
    let Ok(atom) = conn.intern_atom(false, name.as_bytes()).map(|c| c.reply()) else { return false };
    let Ok(atom) = atom else { return false };
    conn.get_selection_owner(atom.atom).ok().and_then(|c| c.reply().ok()).is_some_and(|r| r.owner != 0)
}
