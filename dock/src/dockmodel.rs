//! Dock entries: `.desktop` files dropped into
//! ~/.VamoraSys/althyn/dock/contents/. If that directory has nothing
//! (or doesn't exist yet), the dock falls back to a single Settings
//! entry so it's never empty.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type DockModel = super::DockModelRust;

        /// Returns a JSON array of {appName, iconPath, execStr,
        /// directRound, bgColor} entries scanned from
        /// ~/.VamoraSys/althyn/dock/contents/*.desktop, falling back to
        /// a single Settings entry if there's nothing there.
        /// Height of the monocle navigation bar (0 when there is none).
        #[qinvokable]
        #[cxx_name = "navInset"]
        fn nav_inset(self: &DockModel) -> i32;

        #[qinvokable]
        #[cxx_name = "getAppsJson"]
        fn get_apps_json(self: &DockModel) -> QString;

        /// Returns JSON window counts for the applications currently pinned
        /// in the dock. On X11 this is derived from EWMH client-list data;
        /// on Wayland it is intentionally empty until a compositor-side
        /// protocol is available.
        #[qinvokable]
        #[cxx_name = "getWindowStatesJson"]
        fn get_window_states_json(self: &DockModel) -> QString;

        /// Apps that have a window open but are not pinned: JSON array with the
        /// same fields as getAppsJson plus runId, windowCount, focusedIndex.
        #[qinvokable]
        #[cxx_name = "getRunningAppsJson"]
        fn get_running_apps_json(self: &DockModel) -> QString;

        /// Click on a running app: restore / focus its window, or minimize it
        /// when it is already focused.
        #[qinvokable]
        #[cxx_name = "activateRunning"]
        fn activate_running(self: &DockModel, run_id: &QString) -> bool;

        /// Phone or tablet: swiping up on the dock opens the start menu.
        #[qinvokable]
        #[cxx_name = "isTouchDevice"]
        fn is_touch_device(self: &DockModel) -> bool;

        #[qinvokable]
        #[cxx_name = "openStartMenu"]
        fn open_start_menu(self: &DockModel, mode: &QString);

        /// Motion of `homescreen.unlock_animation` as JSON (the dock plays it at start).
        #[qinvokable]
        #[cxx_name = "unlockSpec"]
        fn unlock_spec(self: &DockModel) -> QString;
        /// ALTHYN_ANIM_SLOW (1 = normal speed): animation time stretch for testing.
        #[qinvokable]
        #[cxx_name = "animSlow"]
        fn anim_slow(self: &DockModel) -> f64;
        /// The lock screen is up.
        #[qinvokable]
        #[cxx_name = "screenLocked"]
        fn screen_locked(self: &DockModel) -> bool;

        /// Launches a dock entry's Exec string.
        #[qinvokable]
        #[cxx_name = "launchApp"]
        fn launch_app(self: &DockModel, exec: &QString);
        /// Right-click menu "Exit": closes every window of the app (`run_id` is
        /// set for running, unpinned entries).
        #[qinvokable]
        #[cxx_name = "exitApp"]
        fn exit_app(self: &DockModel, exec: &QString, run_id: &QString) -> bool;
        /// Right-click menu: unpins a dock entry (deletes its file from the dock folder).
        #[qinvokable]
        #[cxx_name = "removePinned"]
        fn remove_pinned(self: &DockModel, desktop_path: &QString) -> bool;
        /// Reports the launched icon's rectangle (output coordinates) and corner
        /// radius to the compositor for the open animation.
        #[qinvokable]
        #[cxx_name = "noteLaunchOrigin"]
        fn note_launch_origin(self: &DockModel, x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &QString);

        /// Where the shell saves a snapshot of the launched icon (PNG).
        #[qinvokable]
        #[cxx_name = "launchIconFile"]
        fn launch_icon_file(self: &DockModel) -> QString;


        /// Reads `icons.corner_radius` (1-100 %, 100 = full circle) from
        /// VamoraSys once at startup, same as the launcher, homescreen
        /// and start menu.
        #[qinvokable]
        #[cxx_name = "getIconCornerRadius"]
        fn get_icon_corner_radius(self: &DockModel) -> QString;

        /// Reorders the dock: moves the pinned entry `desktop_path` to slot `to`
        /// (0-based, among the pinned entries) and saves the order to
        /// `dock/contents/.order`. Returns false if it is not a pinned entry.
        #[qinvokable]
        #[cxx_name = "movePinned"]
        fn move_pinned(self: &DockModel, desktop_path: &QString, to: i32) -> bool;

        /// Same as `addDropped`, then places the newly pinned entries at slot `at`
        /// (0-based gap, 0 = before the first icon) instead of at the end.
        #[qinvokable]
        #[cxx_name = "addDroppedAt"]
        fn add_dropped_at(self: &DockModel, uris: &QString, move_files: bool, at: i32) -> i32;

        /// Phone/tablet in monocle (`wm.mode`): the dock shows only the first 4 pinned
        /// apps and no running-only apps.
        #[qinvokable]
        #[cxx_name = "isCompactDock"]
        fn is_compact_dock(self: &DockModel) -> bool;

        /// Pins dropped `.desktop` files (newline-separated file URIs):
        /// moved into the dock's contents directory when `move_files`
        /// (the drag came from the homescreen or a Move drop), copied
        /// otherwise. Returns how many entries were handled.
        #[qinvokable]
        #[cxx_name = "addDropped"]
        fn add_dropped(self: &DockModel, uris: &QString, move_files: bool) -> i32;
    }
}

use cxx_qt_lib::QString;
use crate::x11maximize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Default)]
pub struct DockModelRust;

struct App {
    name: String,
    icon_path: String,
    exec: String,
    direct_round: bool,
    bg_color: String,
    startup_wm_class: String,
    /// The .desktop file this entry came from (what a drag out of the dock carries).
    desktop_path: String,
}

impl qobject::DockModel {
    pub fn nav_inset(&self) -> i32 {
        althyn_common::navigation::start();
        althyn_common::navigation::inset() as i32
    }

    pub fn is_touch_device(&self) -> bool {
        althyn_common::shell::is_touch_form()
    }

    pub fn open_start_menu(&self, mode: &QString) {
        althyn_common::shell::open_start_menu(&mode.to_string());
    }

    pub fn get_apps_json(&self) -> QString {
        let mut apps = scan_dock_contents();
        if apps.is_empty() && fallback_enabled() {
            apps.push(fallback_settings_app());
        }
        QString::from(apps_to_json(&apps).as_str())
    }

    pub fn get_running_apps_json(&self) -> QString {
        let mut o = String::from("[");
        for (i, g) in x11maximize::unpinned_windows(&pinned_matches()).iter().enumerate() {
            if i > 0 { o.push(',') }
            let found = desktop_entry_for_class(&g.id);
            let (name, icon, exec, round, bg) = match &found {
                Some(a) => (a.name.clone(), a.icon_path.clone(), a.exec.clone(), a.direct_round, a.bg_color.clone()),
                None => (display_name(&g.id, &g.title), String::new(), g.id.clone(), true, String::new()),
            };
            o.push_str(&format!(
                r#"{{"appName":"{}","iconPath":"{}","execStr":"{}","directRound":{},"bgColor":"{}","runId":"{}","running":true,"windowCount":{},"focusedIndex":{}}}"#,
                json_escape(&name), json_escape(&icon), json_escape(&exec), round, json_escape(&bg),
                json_escape(&g.id), g.window_count, g.focused_index
            ));
        }
        o.push(']');
        QString::from(o.as_str())
    }

    pub fn activate_running(&self, run_id: &QString) -> bool {
        x11maximize::activate_group(&run_id.to_string())
    }

    pub fn get_window_states_json(&self) -> QString {
        let matches = pinned_matches();
        let states = x11maximize::window_states_for_apps(&matches);

        let mut json = String::from("[");
        for (index, state) in states.iter().enumerate() {
            if index > 0 {
                json.push(',');
            }
            json.push_str(&format!(
                r#"{{"execStr":"{}","windowCount":{},"focusedIndex":{}}}"#,
                json_escape(&state.key),
                state.window_count,
                state.focused_index
            ));
        }
        json.push(']');
        QString::from(json.as_str())
    }

    pub fn note_launch_origin(&self, x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &QString) { write_launch_origin(x, y, w, h, radius, has_icon, &bg.to_string()); }
    pub fn launch_icon_file(&self) -> QString { QString::from(launch_dir().join("vamora-launch.png").to_string_lossy().as_ref()) }
    pub fn unlock_spec(&self) -> QString { QString::from(althyn_common::shell::unlock_setting_json().as_str()) }
    pub fn anim_slow(&self) -> f64 { althyn_common::shell::anim_slow() }
    pub fn screen_locked(&self) -> bool { althyn_common::shell::screen_locked() }

    pub fn launch_app(&self, exec: &QString) {
        let cleaned = clean_exec(&format!("{}", exec));
        // Matched like the window dots (StartupWMClass first): Exec alone misses apps
        // such as Brave (`brave-browser-stable` runs as `brave-browser`).
        if let Some(app) = pinned_matches().into_iter().find(|m| m.key == cleaned)
            && x11maximize::activate_window(app)
        {
            return;
        }
        let mut parts = cleaned.split_whitespace();
        if let Some(bin) = parts.next() {
            let _ = Command::new(bin).args(parts).env_remove("QT_WAYLAND_SHELL_INTEGRATION").spawn();
        }
    }

    pub fn exit_app(&self, exec: &QString, run_id: &QString) -> bool {
        let run_id = run_id.to_string();
        let pinned = pinned_matches();
        if run_id.is_empty() {
            x11maximize::close_windows(&pinned, Some(&clean_exec(&exec.to_string())), "")
        } else {
            x11maximize::close_windows(&pinned, None, &run_id)
        }
    }

    pub fn remove_pinned(&self, desktop_path: &QString) -> bool {
        let path = PathBuf::from(desktop_path.to_string());
        if path.as_os_str().is_empty() {
            // the built-in Settings fallback has no file: remember that it was removed
            return dock_contents_dir().is_some_and(|d| {
                std::fs::create_dir_all(&d).is_ok() && std::fs::write(d.join(".no-fallback"), "").is_ok()
            });
        }
        // only ever delete inside the dock's own folder
        dock_contents_dir().is_some_and(|d| path.parent() == Some(d.as_path())) && std::fs::remove_file(path).is_ok()
    }

    pub fn move_pinned(&self, desktop_path: &QString, to: i32) -> bool {
        let Some(dir) = dock_contents_dir() else { return false };
        let path = PathBuf::from(desktop_path.to_string());
        if path.parent() != Some(dir.as_path()) { return false }
        let Some(name) = file_name_of(&path) else { return false };
        let mut names: Vec<String> = scan_dock_contents().iter().filter_map(|a| file_name_of(Path::new(&a.desktop_path))).collect();
        let Some(from) = names.iter().position(|n| *n == name) else { return false };
        names.remove(from);
        let to = (to.max(0) as usize).min(names.len());
        names.insert(to, name);
        std::fs::write(dir.join(".order"), names.join("\n") + "\n").is_ok()
    }

    pub fn is_compact_dock(&self) -> bool {
        althyn_common::shell::is_touch_form()
            && althyn_common::shell::setting("wm.mode").trim().eq_ignore_ascii_case("monocle")
    }

    pub fn add_dropped(&self, uris: &QString, move_files: bool) -> i32 {
        self.add_dropped_names(uris, move_files).0
    }

    pub fn add_dropped_at(&self, uris: &QString, move_files: bool, at: i32) -> i32 {
        let before: Vec<String> = scan_dock_contents().iter().filter_map(|a| file_name_of(Path::new(&a.desktop_path))).collect();
        let (handled, added) = self.add_dropped_names(uris, move_files);
        if let (Some(dir), false) = (dock_contents_dir(), added.is_empty()) {
            let mut names = before;
            let mut at = (at.max(0) as usize).min(names.len());
            for n in added {
                if !names.contains(&n) { names.insert(at, n); at += 1; }
            }
            let _ = std::fs::write(dir.join(".order"), names.join("\n") + "\n");
        }
        handled
    }

    /// Returns how many entries were handled and the file names newly created in the dock folder.
    fn add_dropped_names(&self, uris: &QString, move_files: bool) -> (i32, Vec<String>) {
        let Some(dir) = dock_contents_dir() else { return (0, vec![]) };
        if std::fs::create_dir_all(&dir).is_err() { return (0, vec![]) }
        let mut handled = 0;
        let mut added: Vec<String> = vec![];
        for uri in format!("{}", uris).lines() {
            let Some(src) = uri_to_path(uri) else { continue };
            if src.extension().and_then(|x| x.to_str()) != Some("desktop") { continue }
            let Some(new_app) = parse_desktop_file(&src) else { continue };
            if src.parent() == Some(dir.as_path()) { continue } // already pinned
            // Same app already pinned under this name: nothing to add, but a
            // move still takes the dropped file away from where it was.
            let same_name = src.file_name().map(|n| dir.join(n));
            if let Some(existing) = same_name.as_ref().filter(|p| p.exists()) {
                if parse_desktop_file(existing).is_some_and(|a| a.exec == new_app.exec) {
                    if move_files { let _ = std::fs::remove_file(&src); }
                    handled += 1;
                    continue;
                }
            }
            let Some(name) = src.file_name() else { continue };
            let dest = unique_dest(&dir, name);
            if move_or_copy(&src, &dest, move_files) {
                handled += 1;
                if let Some(n) = file_name_of(&dest) { added.push(n); }
            }
        }
        (handled, added)
    }

    pub fn get_icon_corner_radius(&self) -> QString {
        let radius = althyn_common::sys::get("icons.corner_radius")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(1.0, 100.0))
            .unwrap_or(25.0);
        QString::from(radius.to_string().as_str())
    }
}


/// `file:///a%20b` (or a plain absolute path) -> `/a b`.
fn uri_to_path(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let u = uri.trim();
    let rest = if let Some(r) = u.strip_prefix("file://") {
        r.strip_prefix("localhost").unwrap_or(r)
    } else if u.starts_with('/') {
        u
    } else {
        return None;
    };
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && b[i + 1].is_ascii_hexdigit() && b[i + 2].is_ascii_hexdigit() {
            out.push(u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).ok()?, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    if out.first() != Some(&b'/') { return None }
    Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
}

/// `dir/name`, or `dir/stem-N.ext` when that name is taken.
fn unique_dest(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() { return first }
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = p.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    for n in 1..1000 {
        let c = dir.join(format!("{stem}-{n}{ext}"));
        if !c.exists() { return c }
    }
    first
}

/// Moves (rename, falling back to copy + delete across filesystems) or copies.
fn move_or_copy(src: &Path, dest: &Path, move_files: bool) -> bool {
    if move_files {
        if std::fs::rename(src, dest).is_ok() { return true }
        if std::fs::copy(src, dest).is_ok() {
            let _ = std::fs::remove_file(src); // may not be allowed (system file): the copy still counts
            return true;
        }
        false
    } else {
        std::fs::copy(src, dest).is_ok()
    }
}

fn dock_contents_dir() -> Option<PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|h| PathBuf::from(h).join(".VamoraSys/althyn/dock/contents"))
}

fn fallback_enabled() -> bool {
    !dock_contents_dir().is_some_and(|d| d.join(".no-fallback").exists())
}

/// Matching info for every pinned dock entry (or the Settings fallback).
fn pinned_matches() -> Vec<x11maximize::WindowMatch> {
    let mut apps = scan_dock_contents();
    if apps.is_empty() && fallback_enabled() {
        apps.push(fallback_settings_app());
    }
    apps.iter()
        .map(|app| x11maximize::WindowMatch {
            key: app.exec.clone(),
            app_name: app.name.clone(),
            // no StartupWMClass: many apps use the .desktop file name as their app id
            startup_wm_class: if app.startup_wm_class.is_empty() {
                Path::new(&app.desktop_path).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string()
            } else {
                app.startup_wm_class.clone()
            },
            exec_binary: command_binary(&app.exec),
        })
        .collect()
}

/// "org.kde.kcalc" -> "Kcalc" when no .desktop file is found.
fn display_name(class: &str, title: &str) -> String {
    let last = class.rsplit('.').next().unwrap_or(class);
    let mut c = last.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => title.to_string(),
    }
}

/// Installed apps, rescanned at most every 15 s.
fn installed_apps() -> std::sync::MutexGuard<'static, (Option<std::time::Instant>, Vec<App>)> {
    static CACHE: std::sync::Mutex<(Option<std::time::Instant>, Vec<App>)> = std::sync::Mutex::new((None, Vec::new()));
    let mut g = CACHE.lock().unwrap();
    if g.0.is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(15)) {
        let mut dirs: Vec<PathBuf> = vec![];
        if let Some(h) = std::env::var_os("HOME") {
            dirs.push(PathBuf::from(&h).join(".local/share/applications"));
            dirs.push(PathBuf::from(&h).join("Desktop"));
        }
        for d in std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into()).split(':') {
            dirs.push(Path::new(d).join("applications"));
        }
        let mut apps = vec![];
        for d in dirs {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("desktop") {
                    if let Some(mut a) = parse_desktop_file(&p) {
                        // remember the file stem: many apps use it as their app id
                        if a.startup_wm_class.is_empty() {
                            a.startup_wm_class = p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
                        }
                        apps.push((p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_lowercase(), a));
                    }
                }
            }
        }
        g.1 = apps.into_iter().map(|(_, a)| a).collect();
        g.0 = Some(std::time::Instant::now());
    }
    g
}

/// The installed app a window class / app id belongs to, if any.
fn desktop_entry_for_class(class: &str) -> Option<App> {
    let class = class.to_lowercase();
    let g = installed_apps();
    let find = |f: &dyn Fn(&App) -> bool| g.1.iter().find(|a| f(a)).map(clone_app);
    find(&|a| a.startup_wm_class.to_lowercase() == class)
        .or_else(|| find(&|a| command_binary(&a.exec) == class))
        .or_else(|| find(&|a| class.ends_with(&format!(".{}", command_binary(&a.exec)))))
        .or_else(|| find(&|a| a.name.to_lowercase() == class))
}

fn clone_app(a: &App) -> App {
    App {
        name: a.name.clone(), icon_path: a.icon_path.clone(), exec: a.exec.clone(),
        direct_round: a.direct_round, bg_color: a.bg_color.clone(), startup_wm_class: a.startup_wm_class.clone(), desktop_path: a.desktop_path.clone(),
    }
}

fn scan_dock_contents() -> Vec<App> {
    let Some(dir) = dock_contents_dir() else { return vec![] };
    let Ok(entries) = std::fs::read_dir(&dir) else { return vec![] };
    let mut apps = vec![];
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) == Some("desktop") {
            if let Some(app) = parse_desktop_file(&path) {
                apps.push(app);
            }
        }
    }
    // Saved order (dock/contents/.order, one file name per line); entries it does
    // not list (newly pinned) go after it, alphabetically.
    let order = read_order();
    let pos = |a: &App| file_name_of(Path::new(&a.desktop_path)).and_then(|n| order.iter().position(|o| *o == n)).unwrap_or(usize::MAX);
    apps.sort_by_key(|a| (pos(a), a.name.to_lowercase()));
    apps
}

fn file_name_of(p: &Path) -> Option<String> {
    p.file_name().and_then(|n| n.to_str()).map(String::from)
}

fn read_order() -> Vec<String> {
    dock_contents_dir()
        .and_then(|d| std::fs::read_to_string(d.join(".order")).ok())
        .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

fn parse_desktop_file(path: &Path) -> Option<App> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut active = false;
    let mut name = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut typ = String::new();
    let mut hidden = false;
    let mut direct_round = false;
    let mut bg_color = String::new();
    let mut startup_wm_class = String::new();
    for line in content.lines().map(str::trim) {
        if line == "[Desktop Entry]" { active = true; continue }
        if line.starts_with('[') && active { break }
        if !active { continue }
        if let Some(v) = line.strip_prefix("Name=") { if name.is_empty() { name = v.into() } }
        else if let Some(v) = line.strip_prefix("Icon=") { if icon.is_empty() { icon = v.into() } }
        else if let Some(v) = line.strip_prefix("Exec=") { if exec.is_empty() { exec = v.into() } }
        else if let Some(v) = line.strip_prefix("Type=") { typ = v.into() }
        else if line == "NoDisplay=true" || line == "Hidden=true" { hidden = true }
        else if let Some(v) = line.strip_prefix("VamoraPackage=") { if !v.trim().is_empty() { direct_round = true } }
        else if let Some(v) = line.strip_prefix("BGColor=") { if v.trim().starts_with('#') { bg_color = v.trim().to_string() } }
        else if let Some(v) = line.strip_prefix("StartupWMClass=") { if startup_wm_class.is_empty() { startup_wm_class = v.trim().to_string() } }
        else if let Some(v) = line.strip_prefix("X-GNOME-WMClass=") { if startup_wm_class.is_empty() { startup_wm_class = v.trim().to_string() } }
    }
    if typ != "Application" || hidden || name.is_empty() || exec.is_empty() { return None }
    let icon_path = resolve_icon(&icon);
    let direct_round = direct_round || pack_is_vamora(&icon_path);
    Some(App {
        name,
        icon_path,
        exec: clean_exec(&exec),
        direct_round,
        bg_color,
        startup_wm_class,
        desktop_path: path.to_string_lossy().to_string(),
    })
}

/// Bundled fallback shown when ~/.VamoraSys/althyn/dock/contents/ has no
/// valid entries, mirroring the Settings .desktop file shipped alongside
/// the dock (VamoraPackage set => direct-round-safe icon).
fn fallback_settings_app() -> App {
    App {
        name: "Settings".to_string(),
        icon_path: resolve_icon("/etc/VamoraSys/alpha-temp/icons/settings.png"),
        exec: "vamora-settings".to_string(),
        direct_round: true,
        bg_color: String::new(),
        startup_wm_class: String::new(),
        desktop_path: String::new(),
    }
}

fn clean_exec(exec: &str) -> String {
    let mut out = String::new();
    let mut c = exec.chars().peekable();
    while let Some(x) = c.next() {
        if x == '%' { c.next(); } else { out.push(x); }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn command_binary(exec: &str) -> String {
    exec.split_whitespace()
        .next()
        .and_then(|part| Path::new(part).file_name())
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase()
}

fn resolve_icon(icon: &str) -> String {
    if icon.is_empty() { return String::new() }
    if icon.starts_with('/') && Path::new(icon).exists() { return format!("file://{icon}") }
    find_themed_icon(icon).map(|p| format!("file://{p}")).unwrap_or_default()
}

/// Icon pack chosen in settings (`icons.theme`); falls back to hicolor when unset
/// or unknown to VamoraSys.
fn icon_theme() -> String {
    althyn_common::sys::get("icons.theme")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains(".."))
        .unwrap_or_else(|| "hicolor".to_string())
}

/// Look `icon` up in the chosen icon pack first, then hicolor, then pixmaps.
fn find_themed_icon(icon: &str) -> Option<String> {
    use std::path::Path;
    if icon.is_empty() || icon.contains('/') || icon.contains("..") { return None }
    let theme = icon_theme();
    let mut themes = vec![theme.clone()];
    if theme != "hicolor" { themes.push("hicolor".to_string()) }
    for t in &themes {
        let base = format!("/usr/share/icons/{t}");
        for sub in ["scalable/apps", "64x64/apps", "48x48/apps", "128x128/apps", "256x256/apps", "apps/scalable", "apps/64", "apps/48", "32/apps", "24/apps", "22/apps", "16/apps"] {
            for ext in ["svg", "png"] {
                let p = format!("{base}/{sub}/{icon}.{ext}");
                if Path::new(&p).exists() { return Some(p) }
            }
        }
    }
    for p in [format!("/usr/share/pixmaps/{icon}.png"), format!("/usr/share/pixmaps/{icon}.svg")] {
        if Path::new(&p).exists() { return Some(p) }
    }
    None
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r")
}

fn apps_to_json(apps: &[App]) -> String {
    let mut o = String::from("[");
    for (i, a) in apps.iter().enumerate() {
        if i > 0 { o.push(',') }
        o.push_str(&format!(
            r#"{{"appName":"{}","iconPath":"{}","execStr":"{}","directRound":{},"bgColor":"{}","desktopPath":"{}"}}"#,
            json_escape(&a.name), json_escape(&a.icon_path), json_escape(&a.exec), a.direct_round, json_escape(&a.bg_color), json_escape(&a.desktop_path)
        ));
    }
    o.push(']');
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn exec_codes_removed() { assert_eq!(clean_exec("foo %U --bar"), "foo --bar"); }
    #[test] fn fallback_is_direct_round() { assert!(fallback_settings_app().direct_round); }
    #[test] fn uri_decodes() {
        assert_eq!(uri_to_path("file:///home/a%20b/x.desktop"), Some(PathBuf::from("/home/a b/x.desktop")));
        assert_eq!(uri_to_path("/plain/path"), Some(PathBuf::from("/plain/path")));
        assert_eq!(uri_to_path("https://x"), None);
    }
    #[test] fn file_names() { assert_eq!(file_name_of(Path::new("/a/b.desktop")), Some("b.desktop".to_string())); }
    #[test] fn unique_names() {
        let d = std::env::temp_dir().join(format!("althyn-dock-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.desktop"), "x").unwrap();
        assert_eq!(unique_dest(&d, std::ffi::OsStr::new("a.desktop")), d.join("a-1.desktop"));
        assert_eq!(unique_dest(&d, std::ffi::OsStr::new("b.desktop")), d.join("b.desktop"));
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// An icon pack opts in with `VamoraPackage=true` in its index.theme: its icons
/// are full-bleed and drawn like Vamora icons (rounded by the corner-radius
/// setting, no backing tile). Icons from other packs keep the tile.
fn pack_is_vamora(icon_url: &str) -> bool {
    let path = icon_url.strip_prefix("file://").unwrap_or(icon_url);
    let Some(rest) = path.strip_prefix("/usr/share/icons/") else { return false };
    let Some(theme) = rest.split('/').next() else { return false };
    std::fs::read_to_string(format!("/usr/share/icons/{theme}/index.theme")).map(|s| {
        s.lines().any(|l| { let l = l.trim(); l.eq_ignore_ascii_case("VamoraPackage=true") })
    }).unwrap_or(false)
}

/// Tells the compositor which icon an app is being launched from, so its
/// window can grow out of it. Output coordinates, corner radius in px.
fn launch_dir() -> std::path::PathBuf { std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())) }

fn write_launch_origin(x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &str) {
    if ![x, y, w, h, radius].iter().all(|v| v.is_finite()) { return }
    let _ = std::fs::write(launch_dir().join("vamora-launch"), format!("{} {} {} {} {} {} {}\n", x.round(), y.round(), w.round(), h.round(), radius, has_icon as u8, bg.trim().trim_start_matches('#').chars().filter(char::is_ascii_hexdigit).collect::<String>()));
}
