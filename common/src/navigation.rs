//! Client of `althyn_navigation_v1` (compositor/protocols/althyn-navigation-v1.xml).
//!
//! `start()` tells the compositor that this process draws under the navigation bar
//! and keeps `inset()` (logical px the bar covers at the bottom) up to date. An app pads
//! the bottom of its scrolling content by that much, so the last item rests above the bar
//! while everything else scrolls under it. No Wayland (X11) or no protocol: `inset()` stays 0.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Once;

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::WlRegistry,
};

#[allow(clippy::all, unused)]
mod proto {
    use wayland_client;
    use wayland_client::protocol::*;
    pub mod __interfaces {
        use wayland_client::backend as wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("../compositor/protocols/althyn-navigation-v1.xml");
    }
    use self::__interfaces::*;
    wayland_scanner::generate_client_code!("../compositor/protocols/althyn-navigation-v1.xml");
}
use proto::{
    althyn_navigation_manager_v1::AlthynNavigationManagerV1,
    althyn_navigation_v1::{self, AlthynNavigationV1},
};

static INSET: AtomicU32 = AtomicU32::new(0);
static START: Once = Once::new();

/// Logical pixels at the bottom of the window that the navigation bar covers (0 = none).
pub fn inset() -> u32 {
    INSET.load(Ordering::Relaxed)
}

struct Nav;

impl Dispatch<WlRegistry, GlobalListContents> for Nav {
    fn event(_: &mut Self, _: &WlRegistry, _: wayland_client::protocol::wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<AlthynNavigationManagerV1, ()> for Nav {
    fn event(_: &mut Self, _: &AlthynNavigationManagerV1, _: proto::althyn_navigation_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<AlthynNavigationV1, ()> for Nav {
    fn event(_: &mut Self, _: &AlthynNavigationV1, event: althyn_navigation_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let althyn_navigation_v1::Event::Insets { bottom } = event {
            INSET.store(bottom, Ordering::Relaxed);
        }
    }
}

/// Opts this process in (once; safe to call again).
pub fn start() {
    START.call_once(|| {
        std::thread::spawn(|| {
            let Ok(conn) = Connection::connect_to_env() else { return };
            let Ok((globals, mut queue)) = registry_queue_init::<Nav>(&conn) else { return };
            let qh = queue.handle();
            let Ok(manager) = globals.bind::<AlthynNavigationManagerV1, _, _>(&qh, 1..=1, ()) else { return };
            let nav = manager.get_process_navigation(&qh, ());
            nav.set_overlay(1);
            let mut nav_state = Nav;
            while queue.blocking_dispatch(&mut nav_state).is_ok() {}
        });
    });
}
