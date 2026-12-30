//! X11 / Openbox: mark our windows as the desktop layer (below everything,
//! sticky, out of taskbar/pager). Same approach as althyn-home's x11below.

use std::collections::HashSet;
use std::{thread, time::Duration};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, PropMode, StackMode};
use x11rb::wrapper::ConnectionExt as _;

const ADD: u32 = 1;

pub fn pin_desktop(title_prefix: &'static str, bypass: bool) {
    thread::spawn(move || {
        if let Err(e) = run(title_prefix, bypass) {
            eprintln!("althyn-wp: could not pin wallpaper to the desktop layer ({e})");
        }
    });
}

fn run(prefix: &str, bypass: bool) -> Result<(), Box<dyn std::error::Error>> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let atom = |n: &[u8]| -> Result<u32, Box<dyn std::error::Error>> { Ok(conn.intern_atom(false, n)?.reply()?.atom) };
    let client_list = atom(b"_NET_CLIENT_LIST")?;
    let wm_pid = atom(b"_NET_WM_PID")?;
    let wm_name = atom(b"_NET_WM_NAME")?;
    let utf8 = atom(b"UTF8_STRING")?;
    let wtype = atom(b"_NET_WM_WINDOW_TYPE")?;
    let desktop = atom(b"_NET_WM_WINDOW_TYPE_DESKTOP")?;
    let state = atom(b"_NET_WM_STATE")?;
    let below = atom(b"_NET_WM_STATE_BELOW")?;
    let sticky = atom(b"_NET_WM_STATE_STICKY")?;
    let skip_tb = atom(b"_NET_WM_STATE_SKIP_TASKBAR")?;
    let skip_pg = atom(b"_NET_WM_STATE_SKIP_PAGER")?;
    let wm_desktop = atom(b"_NET_WM_DESKTOP")?;
    let pid = std::process::id();
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;

    let mut done: HashSet<u32> = HashSet::new();
    let mut pass = 0u32;
    loop {
        // Managed windows are in _NET_CLIENT_LIST; with --bypass-wm (override-redirect) they are plain children of the root.
        let wins: Vec<u32> = if bypass {
            conn.query_tree(root)?.reply()?.children
        } else {
            let list = conn.get_property(false, root, client_list, AtomEnum::WINDOW, 0, 8192)?.reply()?;
            list.value32().map(|v| v.collect()).unwrap_or_default()
        };
        for w in wins {
            if done.contains(&w) && !bypass {
                continue;
            }
            let wpid = conn
                .get_property(false, w, wm_pid, AtomEnum::CARDINAL, 0, 1).ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.value32().and_then(|mut v| v.next()));
            if wpid != Some(pid) {
                continue;
            }
            let name = conn
                .get_property(false, w, wm_name, utf8, 0, 256).ok()
                .and_then(|c| c.reply().ok())
                .map(|r| String::from_utf8_lossy(&r.value).into_owned())
                .unwrap_or_default();
            if !name.starts_with(prefix) {
                continue;
            }
            if bypass {
                // unmanaged: no WM to ask, so just keep it at the bottom of the stack
                conn.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::BELOW))?;
                conn.flush()?;
                done.insert(w);
                continue;
            }
            conn.change_property32(PropMode::REPLACE, w, wtype, AtomEnum::ATOM, &[desktop])?;
            conn.change_property32(PropMode::REPLACE, w, wm_desktop, AtomEnum::CARDINAL, &[0xFFFF_FFFF])?;   // all workspaces
            for data in [[ADD, below, sticky, 1, 0], [ADD, skip_tb, skip_pg, 1, 0]] {
                conn.send_event(false, root, mask, ClientMessageEvent::new(32, w, state, data))?;
            }
            conn.flush()?;
            done.insert(w);
        }
        pass += 1;
        // Fast while windows are appearing, then a slow watch for hot-plugged monitors.
        thread::sleep(Duration::from_millis(if pass < 40 { 250 } else { 3000 }));
    }
}
