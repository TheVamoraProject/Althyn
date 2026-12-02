//! "Is an app maximized right now?": the active window is maximized (or, on
//! Wayland, fullscreen) and is not the homescreen. Same rule as the dock's auto-hide.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type BarMaximized = super::BarMaximizedRust;

        #[qinvokable]
        #[cxx_name = "appMaximized"]
        fn app_maximized(self: &BarMaximized) -> bool;
    }
}

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

const EXCLUDED_WINDOW: &str = "althyn-home";

#[derive(Default)]
pub struct BarMaximizedRust;

impl qobject::BarMaximized {
    pub fn app_maximized(&self) -> bool {
        active_window_is_maximized_and_not_excluded().unwrap_or(false)
    }
}

fn active_window_is_maximized_and_not_excluded() -> Result<bool, Box<dyn std::error::Error>> {
    if !althyn_common::session::use_x11() {
        return Ok(crate::wltoplevel::toplevels().iter().any(|info| {
            info.activated
                && (info.maximized || info.fullscreen)
                && !info.app_id.to_lowercase().contains(EXCLUDED_WINDOW)
                && !info.title.to_lowercase().contains(EXCLUDED_WINDOW)
        }));
    }

    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;
    let atom = |name: &[u8]| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(conn.intern_atom(false, name)?.reply()?.atom)
    };

    let active = conn
        .get_property(false, root, atom(b"_NET_ACTIVE_WINDOW")?, AtomEnum::ANY, 0, 1)?
        .reply()?
        .value32()
        .and_then(|mut v| v.next())
        .unwrap_or(0);
    if active == 0 {
        return Ok(false);
    }

    let states: Vec<u32> = conn
        .get_property(false, active, atom(b"_NET_WM_STATE")?, AtomEnum::ATOM, 0, u32::MAX)?
        .reply()?
        .value32()
        .map(|v| v.collect())
        .unwrap_or_default();
    let maximized = states.contains(&atom(b"_NET_WM_STATE_MAXIMIZED_VERT")?)
        && states.contains(&atom(b"_NET_WM_STATE_MAXIMIZED_HORZ")?);
    if !maximized && !states.contains(&atom(b"_NET_WM_STATE_FULLSCREEN")?) {
        return Ok(false);
    }

    let text = |property: u32, ty: u32| -> Result<String, Box<dyn std::error::Error>> {
        let reply = conn.get_property(false, active, property, ty, 0, u32::MAX)?.reply()?;
        Ok(String::from_utf8_lossy(&reply.value).to_lowercase())
    };
    let class = text(AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into())?;
    let name = text(atom(b"_NET_WM_NAME")?, atom(b"UTF8_STRING")?)?;
    Ok(!class.contains(EXCLUDED_WINDOW) && !name.contains(EXCLUDED_WINDOW))
}

