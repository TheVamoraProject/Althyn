#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type AppList = super::AppListRust;

        /// Returns a JSON array of {appName, iconPath, execStr, desktopPath} objects.
        #[qinvokable]
        #[cxx_name = "getAppsJson"]
        fn get_apps_json(self: &AppList) -> QString;

        /// Launches an application given its Exec string.
        #[qinvokable]
        #[cxx_name = "launchApp"]
        fn launch_app(self: &AppList, exec: &QString);
        /// Reports the launched icon's rectangle (output coordinates) and corner
        /// radius to the compositor for the open animation.
        #[qinvokable]
        #[cxx_name = "noteLaunchOrigin"]
        fn note_launch_origin(self: &AppList, x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &QString);

        /// Where the shell saves a snapshot of the launched icon (PNG).
        #[qinvokable]
        #[cxx_name = "launchIconFile"]
        fn launch_icon_file(self: &AppList) -> QString;


        /// Copies a .desktop file to ~/Desktop/.
        #[qinvokable]
        #[cxx_name = "copyToDesktop"]
        fn copy_to_desktop(self: &AppList, desktop_file_path: &QString);

        /// Pins a .desktop file to the dock (~/.VamoraSys/althyn/dock/contents/).
        #[qinvokable]
        #[cxx_name = "copyToDock"]
        fn copy_to_dock(self: &AppList, desktop_file_path: &QString);

        /// Copies a .desktop file to ~/Desktop/.favorites/.
        #[qinvokable]
        #[cxx_name = "copyToFavorites"]
        fn copy_to_favorites(self: &AppList, desktop_file_path: &QString);

        /// Returns a JSON array of apps from ~/Desktop/.favorites/.
        #[qinvokable]
        #[cxx_name = "getFavoritesJson"]
        fn get_favorites_json(self: &AppList) -> QString;

        /// Loads the user's persisted control-center layout.
        #[qinvokable]
        #[cxx_name = "getQuickSettingsLayout"]
        fn get_quick_settings_layout(self: &AppList) -> QString;

        /// Persists the user's control-center layout.
        #[qinvokable]
        #[cxx_name = "saveQuickSettingsLayout"]
        fn save_quick_settings_layout(self: &AppList, layout: &QString);

        /// Reads `icons.corner_radius` (1-100 %, 100 = full circle) from
        /// VamoraSys once at startup, same as the launcher and
        /// homescreen.
        /// `startmenu.animation`: 1-7 pick a look (see the start menu's `anim`), others fall back to 1.
        #[qinvokable]
        #[cxx_name = "getStartMenuAnimation"]
        fn get_start_menu_animation(self: &AppList) -> i32;

        #[qinvokable]
        #[cxx_name = "getHomescreenGrid"]
        fn get_homescreen_grid(self: &AppList) -> QString;

        #[qinvokable]
        #[cxx_name = "getIconCornerRadius"]
        fn get_icon_corner_radius(self: &AppList) -> QString;
    }
}

use cxx_qt_lib::QString;
use std::path::PathBuf;

#[derive(Default)]
pub struct AppListRust;

impl qobject::AppList {
    pub fn get_apps_json(&self) -> QString {
        let apps = scan_desktop_files();
        QString::from(apps_to_json(&apps).as_str())
    }

    pub fn note_launch_origin(&self, x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &QString) { write_launch_origin(x, y, w, h, radius, has_icon, &bg.to_string()); }
    pub fn launch_icon_file(&self) -> QString { QString::from(launch_dir().join("vamora-launch.png").to_string_lossy().as_ref()) }

    pub fn launch_app(&self, exec: &QString) {
        let raw = format!("{}", exec);
        if raw.is_empty() {
            return;
        }
        let cleaned = clean_exec(&raw);
        let mut parts = cleaned.split_whitespace();
        if let Some(bin) = parts.next() {
            let args: Vec<&str> = parts.collect();
            let _ = std::process::Command::new(bin).args(&args).env_remove("QT_WAYLAND_SHELL_INTEGRATION").spawn();
        }
    }

    pub fn copy_to_desktop(&self, desktop_file_path: &QString) {
        let src = format!("{}", desktop_file_path);
        if src.is_empty() {
            return;
        }
        let src_path = PathBuf::from(&src);
        if !src_path.exists() {
            return;
        }
        let home = std::env::var("HOME").unwrap_or_default();
        if home.is_empty() {
            return;
        }
        let dest_dir = PathBuf::from(format!("{}/Desktop", home));
        let _ = std::fs::create_dir_all(&dest_dir);
        if let Some(file_name) = src_path.file_name() {
            let dest = dest_dir.join(file_name);
            let _ = std::fs::copy(&src_path, &dest);
        }
    }

    pub fn copy_to_dock(&self, desktop_file_path: &QString) {
        let src_path = PathBuf::from(format!("{}", desktop_file_path));
        if !src_path.is_file() {
            return;
        }
        let Ok(home) = std::env::var("HOME") else { return };
        let dir = PathBuf::from(home).join(".VamoraSys/althyn/dock/contents");
        let _ = std::fs::create_dir_all(&dir);
        let Some(name) = src_path.file_name() else { return };
        // Already pinned (same file name, or another entry with the same Exec): nothing to do.
        let exec = |p: &PathBuf| {
            std::fs::read_to_string(p)
                .ok()
                .and_then(|c| c.lines().find_map(|l| l.strip_prefix("Exec=").map(|e| e.trim().to_string())))
        };
        let src_exec = exec(&src_path);
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.file_name() == name || (src_exec.is_some() && exec(&e.path()) == src_exec) {
                    return;
                }
            }
        }
        let _ = std::fs::copy(&src_path, dir.join(name));
    }

    pub fn get_favorites_json(&self) -> QString {
        let home = std::env::var("HOME").unwrap_or_default();
        if home.is_empty() {
            return QString::from("[]");
        }
        let dir = PathBuf::from(format!("{}/Desktop/.favorites", home));
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return QString::from("[]");
        };
        let mut apps: Vec<App> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            if let Some(app) = parse_desktop_file(&path) {
                apps.push(app);
            }
        }
        apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        QString::from(apps_to_json(&apps).as_str())
    }

    pub fn get_quick_settings_layout(&self) -> QString {
        let path = quick_settings_layout_path();
        QString::from(
            &std::fs::read_to_string(path)
                .unwrap_or_default(),
        )
    }

    pub fn save_quick_settings_layout(&self, layout: &QString) {
        let path = quick_settings_layout_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, format!("{}", layout));
    }

    pub fn get_start_menu_animation(&self) -> i32 {
        althyn_common::shell::setting_int("startmenu.animation", 1).max(1)
    }

    /// `homescreen.grid` ("COLSxROWS") from VamoraSys, default "4x6".
    pub fn get_homescreen_grid(&self) -> QString {
        let raw = althyn_common::shell::setting("homescreen.grid");
        let valid = raw.split_once('x').is_some_and(|(c, r)| c.parse::<u32>().is_ok() && r.parse::<u32>().is_ok());
        QString::from(if valid { raw.as_str() } else { "4x6" })
    }

    pub fn get_icon_corner_radius(&self) -> QString {
        let radius = althyn_common::sys::get("icons.corner_radius")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(1.0, 100.0))
            .unwrap_or(25.0);
        QString::from(radius.to_string().as_str())
    }

    pub fn copy_to_favorites(&self, desktop_file_path: &QString) {
        let src = format!("{}", desktop_file_path);
        if src.is_empty() {
            return;
        }
        let src_path = PathBuf::from(&src);
        if !src_path.exists() {
            return;
        }
        let home = std::env::var("HOME").unwrap_or_default();
        if home.is_empty() {
            return;
        }
        let dest_dir = PathBuf::from(format!("{}/Desktop/.favorites", home));
        let _ = std::fs::create_dir_all(&dest_dir);
        if let Some(file_name) = src_path.file_name() {
            let dest = dest_dir.join(file_name);
            let _ = std::fs::copy(&src_path, &dest);
        }
    }
}

// ---------------------------------------------------------------------------
// Internal types
// ---------------------------------------------------------------------------

struct App {
    name: String,
    icon_path: String,
    exec: String,
    desktop_path: String,
    // True for Vamora's own icons and for apps whose .desktop file
    // declares VamoraPackage=<anything> — a known-good, full-bleed
    // square icon that's safe to round directly. Same convention as
    // the homescreen and launcher.
    direct_round: bool,
    // BGColor=#RRGGBB from the .desktop file, if any.
    bg_color: String,
}

// ---------------------------------------------------------------------------
// Desktop file scanning
// ---------------------------------------------------------------------------

fn scan_desktop_files() -> Vec<App> {
    // Make sure every Android (Waydroid) app has a launcher entry before looking.
    crate::waydroid::sync();
    let mut dirs = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(format!("{}/.local/share/applications", home)));
    }

    let mut apps: Vec<App> = Vec::new();
    for dir in &dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            if let Some(app) = parse_desktop_file(&path) {
                apps.push(app);
            }
        }
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    // Same name twice = same app found in two folders; an Android app may share a name with a Linux one.
    apps.dedup_by(|a, b| a.name == b.name && is_android(&a.exec) == is_android(&b.exec));
    apps
}

fn parse_desktop_file(path: &PathBuf) -> Option<App> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut in_entry = false;
    let mut name = String::new();
    let mut icon = String::new();
    let mut exec = String::new();
    let mut app_type = String::new();
    let mut no_display = false;
    let mut direct_round = false;
    let mut bg_color = String::new();
    let mut android = false;

    for line in content.lines() {
        let line = line.trim();
        if line == "[Desktop Entry]" {
            in_entry = true;
            continue;
        }
        if line.starts_with('[') && in_entry {
            break; // left the Desktop Entry section
        }
        if !in_entry {
            continue;
        }
        if let Some(v) = line.strip_prefix("Name=") {
            if name.is_empty() {
                name = v.to_string();
            }
        } else if let Some(v) = line.strip_prefix("Icon=") {
            if icon.is_empty() {
                icon = v.to_string();
            }
        } else if let Some(v) = line.strip_prefix("Exec=") {
            if exec.is_empty() {
                exec = v.to_string();
            }
        } else if let Some(v) = line.strip_prefix("Type=") {
            app_type = v.to_string();
        } else if line == "NoDisplay=true" || line == "Hidden=true" {
            no_display = true;
        } else if let Some(v) = line.strip_prefix("VamoraPackage=") {
            if !v.trim().is_empty() {
                direct_round = true;
            }
        } else if let Some(v) = line.strip_prefix("Categories=") {
            // Android icons are made to be masked by the system: full-bleed, drawn directly rounded.
            if v.split(';').any(|c| c == "X-WayDroid-App") {
                android = true;
            }
        } else if let Some(v) = line.strip_prefix("BGColor=") {
            if v.trim().starts_with('#') {
                bg_color = v.trim().to_string();
            }
        }
    }

    if app_type != "Application" || no_display || name.is_empty() || exec.is_empty() {
        return None;
    }

    let icon_path = resolve_icon(&icon);
    let direct_round = direct_round || android || is_android(&exec) || pack_is_vamora(&icon_path);
    Some(App {
        name,
        icon_path,
        exec: clean_exec(&exec),
        desktop_path: path.to_string_lossy().to_string(),
        direct_round,
        bg_color,
    })
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn is_android(exec: &str) -> bool {
    let mut w = exec.split_whitespace();
    w.next().is_some_and(|b| b.rsplit('/').next() == Some("waydroid")) && w.next() == Some("app")
}

/// Remove %x field codes from an Exec string (e.g. %u, %f, %i, %c).
fn clean_exec(exec: &str) -> String {
    let mut result = String::with_capacity(exec.len());
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            chars.next(); // drop the next char (%u, %f, etc.)
        } else {
            result.push(c);
        }
    }
    // collapse extra whitespace
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn quick_settings_layout_path() -> PathBuf {
    std::env::var("HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .map(|home| {
            PathBuf::from(home)
                .join(".VamoraSys")
                .join("althyn")
                .join("statusbar")
                .join("controlcenter")
                .join("layout.json")
        })
        .unwrap_or_else(|| PathBuf::from("layout.json"))
}

/// Try to resolve an icon name or path to a file:// URL QML can load.
pub(crate) fn resolve_icon(icon: &str) -> String {
    if icon.is_empty() {
        return String::new();
    }
    // Absolute path given directly
    if icon.starts_with('/') {
        if PathBuf::from(icon).exists() {
            return format!("file://{}", icon);
        }
        return String::new();
    }
    if let Some(p) = find_themed_icon(icon) { return format!("file://{}", p) }
    // Search standard XDG / hicolor locations
    let candidates = [
        format!("/usr/share/icons/hicolor/48x48/apps/{}.png", icon),
        format!("/usr/share/icons/hicolor/scalable/apps/{}.svg", icon),
        format!("/usr/share/icons/hicolor/256x256/apps/{}.png", icon),
        format!("/usr/share/icons/hicolor/128x128/apps/{}.png", icon),
        format!("/usr/share/icons/hicolor/64x64/apps/{}.png", icon),
        format!("/usr/share/icons/hicolor/32x32/apps/{}.png", icon),
        format!("/usr/share/icons/Adwaita/48x48/apps/{}.png", icon),
        format!("/usr/share/icons/Adwaita/scalable/apps/{}.svg", icon),
        format!("/usr/share/pixmaps/{}.png", icon),
        format!("/usr/share/pixmaps/{}.svg", icon),
        format!("/usr/share/pixmaps/{}", icon),
    ];
    for p in &candidates {
        if PathBuf::from(p).exists() {
            return format!("file://{}", p);
        }
    }
    String::new()
}

/// Minimal JSON string escaping.
fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn apps_to_json(apps: &[App]) -> String {
    let mut out = String::from("[");
    for (i, app) in apps.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            r#"{{"appName":"{}","iconPath":"{}","execStr":"{}","desktopPath":"{}","directRound":{},"bgColor":"{}"}}"#,
            json_escape(&app.name),
            json_escape(&app.icon_path),
            json_escape(&app.exec),
            json_escape(&app.desktop_path),
            app.direct_round,
            json_escape(&app.bg_color),
        ));
    }
    out.push(']');
    out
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
    let mut parts = bg.split_whitespace();
    let color: String = parts.next().unwrap_or("").trim_start_matches('#').chars().filter(char::is_ascii_hexdigit).collect();
    let tail = if parts.next() == Some("fade") { " fade" } else { "" };
    let _ = std::fs::write(launch_dir().join("vamora-launch"), format!("{} {} {} {} {} {} {}{}\n", x.round(), y.round(), w.round(), h.round(), radius, has_icon as u8, color, tail));
}
