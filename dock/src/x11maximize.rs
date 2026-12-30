//! X11/EWMH integration for the dock.
//!
//! This module deliberately does nothing when the dock is running without an
//! X11 display. Wayland window tracking needs compositor-specific protocols,
//! so the dock keeps its existing Wayland behavior and only uses this code
//! when an X11 connection is available.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type DockAutoHide = super::DockAutoHideRust;

        /// True if the dock should be hidden right now.
        #[qinvokable]
        #[cxx_name = "shouldHide"]
        fn should_hide(self: &DockAutoHide) -> bool;

        /// True when any visible window overlaps this rectangle (screen px).
        #[qinvokable]
        #[cxx_name = "shouldHideFor"]
        fn should_hide_for(self: &DockAutoHide, x: f64, y: f64, w: f64, h: f64) -> bool;
    }
}

use std::path::Path;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt, EventMask,
};

/// Window title/class substring that exempts a maximized window from
/// triggering auto-hide.
const EXCLUDED_WINDOW: &str = "althyn-home";
const NET_ACTIVE_WINDOW_SOURCE: u32 = 2; // 2 = pager / user action (1 = app, which window managers may ignore)

#[derive(Default)]
pub struct DockAutoHideRust;

/// The stable identity information available from a pinned desktop entry.
/// `StartupWMClass` is the most reliable match when it is supplied; the
/// process executable is the fallback used by most simple desktop entries.
pub struct WindowMatch {
    pub key: String,
    pub app_name: String,
    pub startup_wm_class: String,
    pub exec_binary: String,
}

pub struct WindowState {
    pub key: String,
    pub window_count: usize,
    pub focused_index: isize,
}

impl qobject::DockAutoHide {
    pub fn should_hide_for(&self, x: f64, y: f64, w: f64, h: f64) -> bool {
        hidden_by_overlap((x as i32, y as i32, w as i32, h as i32))
    }

    pub fn should_hide(&self) -> bool {
        active_window_is_maximized_and_not_excluded().unwrap_or(false)
    }
}

/// Finds all managed X11 windows belonging to each pinned app.
///
/// EWMH defines `_NET_CLIENT_LIST` and `_NET_CLIENT_LIST_STACKING` as the
/// window-manager-owned lists of managed windows. We use stacking order for
/// the indicator order, and `_NET_ACTIVE_WINDOW` for the focused indicator.
pub fn window_states_for_apps(apps: &[WindowMatch]) -> Vec<WindowState> {
    let mut states = apps
        .iter()
        .map(|app| WindowState {
            key: app.key.clone(),
            window_count: 0,
            focused_index: -1,
        })
        .collect::<Vec<_>>();
    for c in collect() {
        let Some(app_index) = best_match(&c.info, apps) else { continue };
        let state = &mut states[app_index];
        if c.focused {
            state.focused_index = state.window_count as isize;
        }
        state.window_count += 1;
    }
    states
}

/// Windows that belong to no pinned app, grouped by app (class / app id).
pub struct RunningGroup {
    pub id: String,
    pub title: String,
    pub window_count: usize,
    pub focused_index: isize,
}

pub fn unpinned_windows(apps: &[WindowMatch]) -> Vec<RunningGroup> {
    let mut groups: Vec<RunningGroup> = Vec::new();
    for c in collect() {
        if best_match(&c.info, apps).is_some() {
            continue;
        }
        let id = group_id(&c.info);
        if id.is_empty() {
            continue;
        }
        let pos = match groups.iter().position(|g| g.id == id) {
            Some(p) => p,
            None => {
                groups.push(RunningGroup { id, title: c.info.title.clone(), window_count: 0, focused_index: -1 });
                groups.len() - 1
            }
        };
        let g = &mut groups[pos];
        if c.focused {
            g.focused_index = g.window_count as isize;
        }
        g.window_count += 1;
    }
    groups
}

/// Click on a running app: bring its window back (also from minimized), or
/// minimize it when it is already the focused one.
pub fn activate_group(id: &str) -> bool {
    activate_window(WindowMatch {
        key: id.to_string(),
        app_name: String::new(),
        startup_wm_class: id.to_string(),
        exec_binary: id.to_string(),
    })
}

fn group_id(info: &WindowInfo) -> String {
    info.class_values
        .last()
        .cloned()
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| info.process_name.clone())
}

fn best_match(info: &WindowInfo, apps: &[WindowMatch]) -> Option<usize> {
    apps.iter()
        .enumerate()
        .filter_map(|(i, app)| {
            let score = match_score(info, app);
            (score > 0).then_some((i, score))
        })
        .max_by_key(|(_, score)| *score)
        .map(|(i, _)| i)
}

struct Collected {
    info: WindowInfo,
    focused: bool,
    minimized: bool,
    /// Screen rectangle (x, y, w, h) of the window, when the session can tell.
    rect: Option<(i32, i32, i32, i32)>,
}

/// Every normal application window of the session (X11 EWMH or Wayland
/// foreign-toplevel), without the shell's own windows.
fn collect() -> Vec<Collected> {
    if !althyn_common::session::use_x11() {
        let needle = EXCLUDED_WINDOW.to_lowercase();
        return crate::wltoplevel::toplevels()
            .iter()
            .filter(|i| !i.app_id.to_lowercase().contains(&needle) && !i.title.to_lowercase().contains(&needle))
            .map(|i| Collected { info: wayland_window_info(i), focused: i.activated, minimized: i.minimized, rect: None })
            .collect();
    }
    let Ok((conn, screen_num)) = x11rb::connect(None) else { return vec![] };
    let root = conn.setup().roots[screen_num].root;
    let Ok(atoms) = Atoms::intern(&conn) else { return vec![] };
    let Ok(windows) = client_windows(&conn, root, atoms.net_client_list_stacking, atoms.net_client_list) else {
        return vec![];
    };
    let active = read_window_property(&conn, root, atoms.net_active_window).ok().flatten().unwrap_or(0);
    let mut out = Vec::new();
    for window in windows {
        let Ok(Some(info)) = inspect_window(&conn, window, &atoms) else { continue };
        if window_matches_excluded(&conn, window, &atoms, EXCLUDED_WINDOW).unwrap_or(false) {
            continue;
        }
        let rect = conn
            .get_geometry(window)
            .ok()
            .and_then(|c| c.reply().ok())
            .and_then(|g| {
                let t = conn.translate_coordinates(window, root, 0, 0).ok()?.reply().ok()?;
                Some((t.dst_x as i32, t.dst_y as i32, g.width as i32, g.height as i32))
            });
        out.push(Collected { focused: window == active, minimized: info.minimized, rect, info });
    }
    out
}

fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// The dock hides while any visible window is under it. Our compositor
/// publishes window rectangles (the wlr protocol has none); other Wayland
/// compositors fall back to "the active window is maximized".
fn hidden_by_overlap(dock: (i32, i32, i32, i32)) -> bool {
    if !althyn_common::session::use_x11() {
        let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
        return match std::fs::read_to_string(Path::new(&dir).join("vamora-windows")) {
            Ok(text) => text.lines().any(|line| {
                let v: Vec<i32> = line.split_whitespace().filter_map(|n| n.parse().ok()).collect();
                v.len() == 4 && intersects((v[0], v[1], v[2], v[3]), dock)
            }),
            Err(_) => active_window_is_maximized_and_not_excluded().unwrap_or(false),
        };
    }
    collect().iter().any(|c| !c.minimized && c.rect.is_some_and(|r| intersects(r, dock)))
}

/// Right-click menu "Exit": asks every window of the app to close (an app may
/// still ask to save). `exec` picks a pinned entry, otherwise `group` is the id
/// of a running, unpinned one. Matched exactly like the dock's window dots.
pub fn close_windows(pinned: &[WindowMatch], exec: Option<&str>, group: &str) -> bool {
    let mine = |info: &WindowInfo| match exec {
        Some(e) => best_match(info, pinned).is_some_and(|i| pinned[i].key == e),
        None => best_match(info, pinned).is_none() && group_id(info) == group,
    };
    let mut any = false;
    if !althyn_common::session::use_x11() {
        let needle = EXCLUDED_WINDOW.to_lowercase();
        for (index, i) in crate::wltoplevel::toplevels().iter().enumerate() {
            if i.app_id.to_lowercase().contains(&needle) || i.title.to_lowercase().contains(&needle) {
                continue;
            }
            if mine(&wayland_window_info(i)) {
                any |= crate::wltoplevel::close(index);
            }
        }
        return any;
    }
    let Ok((conn, screen_num)) = x11rb::connect(None) else { return false };
    let root = conn.setup().roots[screen_num].root;
    let Ok(atoms) = Atoms::intern(&conn) else { return false };
    let Ok(close) = intern(&conn, b"_NET_CLOSE_WINDOW") else { return false };
    let Ok(windows) = client_windows(&conn, root, atoms.net_client_list_stacking, atoms.net_client_list) else {
        return false;
    };
    for window in windows {
        let Ok(Some(info)) = inspect_window(&conn, window, &atoms) else { continue };
        if window_matches_excluded(&conn, window, &atoms, EXCLUDED_WINDOW).unwrap_or(false) || !mine(&info) {
            continue;
        }
        let event = ClientMessageEvent::new(32, window, close, [0, NET_ACTIVE_WINDOW_SOURCE, 0, 0, 0]);
        any |= conn
            .send_event(false, root, EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT, event)
            .is_ok();
    }
    any && conn.flush().is_ok()
}

/// Brings the topmost matching window forward, or minimizes it when it already is.
/// Returns false when the app has no window, so the caller can start it.
pub fn activate_window(app: WindowMatch) -> bool {
    if !althyn_common::session::use_x11() {
        // Wayland: topmost matching window, toggling minimize on the active one.
        let windows = crate::wltoplevel::toplevels();
        let Some((index, info)) = windows
            .iter()
            .enumerate()
            .rev()
            .find(|(_, info)| match_score(&wayland_window_info(info), &app) > 0)
        else {
            return false;
        };
        return if info.activated {
            crate::wltoplevel::minimize(index)
        } else {
            crate::wltoplevel::activate(index)
        };
    }

    let Ok((conn, screen_num)) = x11rb::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen_num].root;
    let Ok(atoms) = Atoms::intern(&conn) else {
        return false;
    };
    let Ok(windows) = client_windows(&conn, root, atoms.net_client_list_stacking, atoms.net_client_list)
    else {
        return false;
    };

    let active = read_window_property(&conn, root, atoms.net_active_window)
        .ok()
        .flatten()
        .unwrap_or(0);

    // Topmost window that is on screen; while the pointer is over the dock the
    // window manager focuses the dock, so "focused" means "frontmost" then.
    let top_visible = windows
        .iter()
        .rev()
        .find(|w| inspect_window(&conn, **w, &atoms).ok().flatten().is_some_and(|i| !i.minimized))
        .copied();
    let shell_has_focus = inspect_window(&conn, active, &atoms).ok().flatten().is_none();

    let Some(window) = windows.into_iter().rev().find(|window| {
        inspect_window(&conn, *window, &atoms)
            .ok()
            .flatten()
            .is_some_and(|info| match_score(&info, &app) > 0)
    }) else {
        return false;
    };

    // Clicking the icon of the already-focused app toggles that app
    // minimized instead of pointlessly activating the same window again.
    if window == active || (shell_has_focus && Some(window) == top_visible) {
        let event = ClientMessageEvent::new(
            32,
            window,
            atoms.wm_change_state,
            [3, 0, 0, 0, 0], // IconicState
        );
        if conn
            .send_event(
                false,
                root,
                EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
                event,
            )
            .is_err()
        {
            return false;
        }
        return conn.flush().is_ok();
    }

    let event = ClientMessageEvent::new(
        32,
        window,
        atoms.net_active_window,
        [NET_ACTIVE_WINDOW_SOURCE, 0, 0, 0, 0],
    );
    if conn
        .send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
            event,
        )
        .is_err()
    {
        return false;
    }
    conn.flush().is_ok()
}

fn active_window_is_maximized_and_not_excluded() -> Result<bool, Box<dyn std::error::Error>> {
    if !althyn_common::session::use_x11() {
        // Wayland: the active window, maximized or fullscreen, and not the
        // home screen (which is a layer surface there, so this is a safeguard).
        let needle = EXCLUDED_WINDOW.to_lowercase();
        return Ok(crate::wltoplevel::toplevels().iter().any(|info| {
            info.activated
                && (info.maximized || info.fullscreen)
                && !info.app_id.to_lowercase().contains(&needle)
                && !info.title.to_lowercase().contains(&needle)
        }));
    }

    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;
    let atoms = Atoms::intern(&conn)?;

    let Some(active) = read_window_property(&conn, root, atoms.net_active_window)? else {
        return Ok(false);
    };
    if active == 0 {
        return Ok(false);
    }

    let states = read_atom_property(&conn, active, atoms.net_wm_state)?;
    let is_maximized = (states.contains(&atoms.net_wm_state_maximized_vert)
        && states.contains(&atoms.net_wm_state_maximized_horz))
        || states.contains(&atoms.net_wm_state_fullscreen);
    if !is_maximized {
        return Ok(false);
    }

    if window_matches_excluded(&conn, active, &atoms, EXCLUDED_WINDOW)? {
        return Ok(false);
    }

    Ok(true)
}

struct Atoms {
    net_client_list: u32,
    net_client_list_stacking: u32,
    net_active_window: u32,
    wm_change_state: u32,
    net_wm_state: u32,
    net_wm_state_maximized_vert: u32,
    net_wm_state_maximized_horz: u32,
    net_wm_state_fullscreen: u32,
    net_wm_state_skip_taskbar: u32,
    net_wm_state_hidden: u32,
    net_wm_window_type: u32,
    net_wm_window_type_dock: u32,
    net_wm_window_type_desktop: u32,
    net_wm_window_type_notification: u32,
    net_wm_window_type_splash: u32,
    net_wm_window_type_tooltip: u32,
    net_wm_window_type_menu: u32,
    net_wm_window_type_popup_menu: u32,
    net_wm_window_type_dropdown_menu: u32,
    net_wm_window_type_combo: u32,
    net_wm_window_type_dnd: u32,
    net_wm_pid: u32,
    wm_class: u32,
    net_wm_name: u32,
    utf8_string: u32,
}

impl Atoms {
    fn intern(conn: &impl Connection) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            net_client_list: intern(conn, b"_NET_CLIENT_LIST")?,
            net_client_list_stacking: intern(conn, b"_NET_CLIENT_LIST_STACKING")?,
            net_active_window: intern(conn, b"_NET_ACTIVE_WINDOW")?,
            wm_change_state: intern(conn, b"WM_CHANGE_STATE")?,
            net_wm_state: intern(conn, b"_NET_WM_STATE")?,
            net_wm_state_maximized_vert: intern(conn, b"_NET_WM_STATE_MAXIMIZED_VERT")?,
            net_wm_state_maximized_horz: intern(conn, b"_NET_WM_STATE_MAXIMIZED_HORZ")?,
            net_wm_state_fullscreen: intern(conn, b"_NET_WM_STATE_FULLSCREEN")?,
            net_wm_state_skip_taskbar: intern(conn, b"_NET_WM_STATE_SKIP_TASKBAR")?,
            net_wm_state_hidden: intern(conn, b"_NET_WM_STATE_HIDDEN")?,
            net_wm_window_type: intern(conn, b"_NET_WM_WINDOW_TYPE")?,
            net_wm_window_type_dock: intern(conn, b"_NET_WM_WINDOW_TYPE_DOCK")?,
            net_wm_window_type_desktop: intern(conn, b"_NET_WM_WINDOW_TYPE_DESKTOP")?,
            net_wm_window_type_notification: intern(conn, b"_NET_WM_WINDOW_TYPE_NOTIFICATION")?,
            net_wm_window_type_splash: intern(conn, b"_NET_WM_WINDOW_TYPE_SPLASH")?,
            net_wm_window_type_tooltip: intern(conn, b"_NET_WM_WINDOW_TYPE_TOOLTIP")?,
            net_wm_window_type_menu: intern(conn, b"_NET_WM_WINDOW_TYPE_MENU")?,
            net_wm_window_type_popup_menu: intern(conn, b"_NET_WM_WINDOW_TYPE_POPUP_MENU")?,
            net_wm_window_type_dropdown_menu: intern(conn, b"_NET_WM_WINDOW_TYPE_DROPDOWN_MENU")?,
            net_wm_window_type_combo: intern(conn, b"_NET_WM_WINDOW_TYPE_COMBO")?,
            net_wm_window_type_dnd: intern(conn, b"_NET_WM_WINDOW_TYPE_DND")?,
            net_wm_pid: intern(conn, b"_NET_WM_PID")?,
            wm_class: intern(conn, b"WM_CLASS")?,
            net_wm_name: intern(conn, b"_NET_WM_NAME")?,
            utf8_string: intern(conn, b"UTF8_STRING")?,
        })
    }
}

/// Adapts a Wayland toplevel to the window info the matching code expects:
/// the app id plays the role of the X11 class and of the process name.
fn wayland_window_info(info: &crate::wltoplevel::Info) -> WindowInfo {
    let app_id = info.app_id.to_lowercase();
    WindowInfo {
        class_values: vec![app_id.clone()],
        title: info.title.to_lowercase(),
        process_name: app_id,
        minimized: info.minimized,
    }
}

struct WindowInfo {
    class_values: Vec<String>,
    title: String,
    process_name: String,
    minimized: bool,
}

fn client_windows(
    conn: &impl Connection,
    root: u32,
    stacking_atom: u32,
    fallback_atom: u32,
) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let stacking = read_window_list(conn, root, stacking_atom)?;
    if !stacking.is_empty() {
        return Ok(stacking);
    }
    read_window_list(conn, root, fallback_atom)
}

fn inspect_window(
    conn: &impl Connection,
    window: u32,
    atoms: &Atoms,
) -> Result<Option<WindowInfo>, Box<dyn std::error::Error>> {
    let types = read_atom_property(conn, window, atoms.net_wm_window_type)?;
    let ignored_types = [
        atoms.net_wm_window_type_dock,
        atoms.net_wm_window_type_desktop,
        atoms.net_wm_window_type_notification,
        atoms.net_wm_window_type_splash,
        atoms.net_wm_window_type_tooltip,
        atoms.net_wm_window_type_menu,
        atoms.net_wm_window_type_popup_menu,
        atoms.net_wm_window_type_dropdown_menu,
        atoms.net_wm_window_type_combo,
        atoms.net_wm_window_type_dnd,
    ];
    if types.iter().any(|atom| ignored_types.contains(atom)) {
        return Ok(None);
    }

    let states = read_atom_property(conn, window, atoms.net_wm_state)?;
    if states.contains(&atoms.net_wm_state_skip_taskbar) {
        return Ok(None);
    }

    let class_bytes = read_property_bytes(conn, window, atoms.wm_class, AtomEnum::STRING)?;
    let class_values = class_bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).to_lowercase())
        .collect::<Vec<_>>();
    let title = String::from_utf8_lossy(&read_property_bytes(
        conn,
        window,
        atoms.net_wm_name,
        atoms.utf8_string,
    )?)
    .trim_end_matches('\0')
    .to_lowercase();
    let process_name = read_u32_property(conn, window, atoms.net_wm_pid)
        .and_then(process_name_for_pid)
        .unwrap_or_default();

    Ok(Some(WindowInfo {
        class_values,
        title,
        process_name,
        minimized: states.contains(&atoms.net_wm_state_hidden),
    }))
}

fn match_score(info: &WindowInfo, app: &WindowMatch) -> u32 {
    let startup = app.startup_wm_class.trim().to_lowercase();
    if !startup.is_empty()
        && (info.class_values.iter().any(|value| value == &startup)
            || info.title == startup)
    {
        return 100;
    }

    let exec = app.exec_binary.trim().to_lowercase();
    if !exec.is_empty() && info.process_name == exec {
        return 80;
    }

    if !exec.is_empty()
        && info
            .class_values
            .iter()
            .any(|value| value == &exec || value.ends_with(&format!(".{exec}")))
    {
        return 60;
    }

    let app_name = app.app_name.trim().to_lowercase();
    if !app_name.is_empty()
        && info
            .class_values
            .iter()
            .any(|value| value == &app_name)
    {
        return 20;
    }

    0
}

fn window_matches_excluded(
    conn: &impl Connection,
    window: u32,
    atoms: &Atoms,
    needle: &str,
) -> Result<bool, Box<dyn std::error::Error>> {
    let needle = needle.to_lowercase();
    let class_bytes = read_property_bytes(conn, window, atoms.wm_class, AtomEnum::STRING)?;
    let class_str = String::from_utf8_lossy(&class_bytes).to_lowercase();
    if class_str.contains(&needle) {
        return Ok(true);
    }

    let name_bytes =
        read_property_bytes(conn, window, atoms.net_wm_name, atoms.utf8_string)?;
    let name_str = String::from_utf8_lossy(&name_bytes).to_lowercase();
    Ok(name_str.contains(&needle))
}

fn read_window_list(
    conn: &impl Connection,
    window: u32,
    property: u32,
) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let reply = conn
        .get_property(false, window, property, AtomEnum::WINDOW, 0, u32::MAX)?
        .reply()?;
    Ok(reply.value32().map(|values| values.collect()).unwrap_or_default())
}

fn read_window_property(
    conn: &impl Connection,
    window: u32,
    property: u32,
) -> Result<Option<u32>, Box<dyn std::error::Error>> {
    Ok(read_u32_property(conn, window, property))
}

fn read_u32_property(conn: &impl Connection, window: u32, property: u32) -> Option<u32> {
    conn.get_property(false, window, property, AtomEnum::ANY, 0, 1)
        .ok()?
        .reply()
        .ok()?
        .value32()
        .and_then(|mut values| values.next())
}

fn read_atom_property(
    conn: &impl Connection,
    window: u32,
    property: u32,
) -> Result<Vec<u32>, Box<dyn std::error::Error>> {
    let reply = conn
        .get_property(false, window, property, AtomEnum::ATOM, 0, u32::MAX)?
        .reply()?;
    Ok(reply.value32().map(|values| values.collect()).unwrap_or_default())
}

fn read_property_bytes<T: Into<u32>>(
    conn: &impl Connection,
    window: u32,
    property: u32,
    property_type: T,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let property_type: u32 = property_type.into();
    let reply = conn
        .get_property(false, window, property, property_type, 0, u32::MAX)?
        .reply()?;
    Ok(reply.value)
}

fn process_name_for_pid(pid: u32) -> Option<String> {
    let bytes = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let command = bytes.split(|byte| *byte == 0).next()?;
    let command = String::from_utf8_lossy(command);
    let command: &str = command.as_ref();
    Path::new(command)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_lowercase)
}

fn intern(conn: &impl Connection, name: &[u8]) -> Result<u32, Box<dyn std::error::Error>> {
    Ok(conn.intern_atom(false, name)?.reply()?.atom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brave_is_found_by_its_window_class_not_its_exec() {
        let info = WindowInfo { class_values: vec!["brave-browser".into()], title: String::new(), process_name: "brave-browser".into(), minimized: true };
        let app = |class: &str| WindowMatch { key: String::new(), app_name: "Brave Web Browser".into(), startup_wm_class: class.into(), exec_binary: "brave-browser-stable".into() };
        assert!(match_score(&info, &app("brave-browser")) > 0);
        assert_eq!(match_score(&info, &app("")), 0);
    }
}
