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
        #[qinvokable]
        #[cxx_name = "getAppsJson"]
        fn get_apps_json(self: &AppList) -> QString;
        #[qinvokable]
        #[cxx_name = "getGrid"]
        fn get_grid(self: &AppList) -> QString;
        /// `statusbar.size` in px (minimum 29, no maximum).
        #[qinvokable]
        #[cxx_name = "statusbarSize"]
        fn statusbar_size(self: &AppList) -> i32;
        /// Phone or tablet: swiping up opens the start menu.
        #[qinvokable]
        #[cxx_name = "isTouchDevice"]
        fn is_touch_device(self: &AppList) -> bool;
        #[qinvokable]
        #[cxx_name = "openStartMenu"]
        fn open_start_menu(self: &AppList, mode: &QString);
        /// `homescreen.unlock_animation` (1 or higher).
        #[qinvokable]
        #[cxx_name = "unlockAnimation"]
        fn unlock_animation(self: &AppList) -> i32;
        /// Motion of that animation as JSON (see althyn_common::shell::unlock).
        #[qinvokable]
        #[cxx_name = "unlockSpec"]
        fn unlock_spec(self: &AppList) -> QString;
        /// ALTHYN_ANIM_SLOW (1 = normal speed): animation time stretch for testing.
        #[qinvokable]
        #[cxx_name = "animSlow"]
        fn anim_slow(self: &AppList) -> f64;

        /// `accessibility.reduce_motion`: skip entrance and unlock motion.
        #[qinvokable]
        #[cxx_name = "reduceMotion"]
        fn reduce_motion(self: &AppList) -> bool;

        /// `accessibility.high_contrast`: stronger labels and surfaces.
        #[qinvokable]
        #[cxx_name = "highContrast"]
        fn high_contrast(self: &AppList) -> bool;

        /// `accessibility.large_text`: interface text scale factor.
        #[qinvokable]
        #[cxx_name = "textScale"]
        fn text_scale(self: &AppList) -> f64;
        /// The lock screen is up.
        #[qinvokable]
        #[cxx_name = "screenLocked"]
        fn screen_locked(self: &AppList) -> bool;
        #[qinvokable]
        #[cxx_name = "loadLayout"]
        fn load_layout(self: &AppList) -> QString;
        #[qinvokable]
        #[cxx_name = "saveLayout"]
        fn save_layout(self: &AppList, json: &QString);
        #[qinvokable]
        #[cxx_name = "launchApp"]
        fn launch_app(self: &AppList, exec: &QString);
        /// Reports the launched icon's rectangle (output coordinates) and corner
        /// radius to the compositor for the open animation.
        #[qinvokable]
        #[cxx_name = "noteLaunchOrigin"]
        fn note_launch_origin(self: &AppList, x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &QString);

        /// Tells the compositor which page is showing, so a closing app only
        /// flies back to its icon when that icon is still visible.
        #[qinvokable]
        #[cxx_name = "notePage"]
        fn note_page(self: &AppList, page: i32);

        /// Where the shell saves a snapshot of the launched icon (PNG).
        #[qinvokable]
        #[cxx_name = "launchIconFile"]
        fn launch_icon_file(self: &AppList) -> QString;

        #[qinvokable]
        #[cxx_name = "removeApp"]
        fn remove_app(self: &AppList, desktop_path: &QString);
        #[qinvokable]
        #[cxx_name = "shutdown"]
        fn shutdown(self: &AppList);
        /// Reads `icons.corner_radius` (1-100 %, 100 = full circle) from
        /// VamoraSys once at startup, same as the launcher and start menu.
        #[qinvokable]
        #[cxx_name = "getIconCornerRadius"]
        fn get_icon_corner_radius(self: &AppList) -> QString;
        /// `appearance.theme` is dark (the default when unset).
        #[qinvokable]
        #[cxx_name = "isDarkTheme"]
        fn is_dark_theme(self: &AppList) -> bool;
        /// Scans ~/Desktop for `.widget` manifests (the widget equivalent
        /// of `.desktop` files) and resolves each one's actual QML file
        /// under ~/.VamoraSys/althyn/homescreen/widgets/<Package>/<Source>.
        #[qinvokable]
        #[cxx_name = "getWidgetsJson"]
        fn get_widgets_json(self: &AppList) -> QString;
        /// Takes dropped files (newline-separated file URIs) into the
        /// homescreen: `.desktop` apps and `.widget` manifests are moved
        /// (`move_files`) or copied into ~/Desktop, folders are referenced in
        /// place. Returns a JSON array of what was accepted:
        /// {kind:"app",id}, {kind:"widget",package}, {kind:"folder",path,name}.
        #[qinvokable]
        #[cxx_name = "importDropped"]
        fn import_dropped(self: &AppList, uris: &QString, move_files: bool) -> QString;
        /// Opens a folder in the default file manager.
        #[qinvokable]
        #[cxx_name = "openPath"]
        fn open_path(self: &AppList, path: &QString);
        /// Emitted on the GUI thread the moment VamoraSys reports a setting change.
        #[qsignal]
        #[cxx_name = "settingsChanged"]
        fn settings_changed(self: Pin<&mut AppList>);

        /// Starts pushing settingsChanged(); call once from QML onCompleted.
        #[qinvokable]
        #[cxx_name = "watchSettings"]
        fn watch_settings(self: Pin<&mut AppList>);

    }

    impl cxx_qt::Threading for AppList {}
}

use cxx_qt::{CxxQtType, Threading};
use core::pin::Pin;
use cxx_qt_lib::QString;
use std::{path::{Path, PathBuf}, process::Command};

#[derive(Default)]
pub struct AppListRust {
    watching: bool,
}

impl qobject::AppList {
    pub fn get_apps_json(&self) -> QString { QString::from(apps_to_json(&scan_desktop_dir()).as_str()) }
    pub fn statusbar_size(&self) -> i32 { althyn_common::shell::statusbar_size() }
    pub fn is_touch_device(&self) -> bool { althyn_common::shell::is_touch_form() }
    pub fn open_start_menu(&self, mode: &QString) { althyn_common::shell::open_start_menu(&mode.to_string()) }
    pub fn unlock_animation(&self) -> i32 { althyn_common::shell::setting_int("homescreen.unlock_animation", 1).max(1) }
    pub fn unlock_spec(&self) -> QString { QString::from(althyn_common::shell::unlock_setting_json().as_str()) }
    pub fn anim_slow(&self) -> f64 { althyn_common::shell::anim_slow() }
    pub fn reduce_motion(&self) -> bool { althyn_common::a11y::reduce_motion() }
    pub fn high_contrast(&self) -> bool { althyn_common::a11y::high_contrast() }
    pub fn text_scale(&self) -> f64 { althyn_common::a11y::text_scale() }
    pub fn screen_locked(&self) -> bool { althyn_common::shell::screen_locked() }
    pub fn get_grid(&self) -> QString {
        let raw = althyn_common::shell::setting("homescreen.grid");
        let grid = if parse_grid(&raw).is_some() { raw } else { "4x6".to_string() };
        QString::from(grid.as_str())
    }
    pub fn load_layout(&self) -> QString { QString::from(read_layout().as_deref().unwrap_or("") ) }
    pub fn save_layout(&self, json: &QString) { let _ = write_layout(&format!("{}", json)); }
    pub fn note_launch_origin(&self, x: f64, y: f64, w: f64, h: f64, radius: f64, has_icon: bool, bg: &QString) { crate::wallpaper::app_click(x + w / 2.0, y + h / 2.0); write_launch_origin(x, y, w, h, radius, has_icon, &bg.to_string()); }
    pub fn note_page(&self, page: i32) { crate::wallpaper::page(page); let _ = std::fs::write(launch_dir().join("vamora-home-page"), format!("{}\n", page)); }
    pub fn launch_icon_file(&self) -> QString { QString::from(launch_dir().join("vamora-launch.png").to_string_lossy().as_ref()) }

    pub fn launch_app(&self, exec: &QString) {
        let cleaned = clean_exec(&format!("{}", exec)); let mut parts = cleaned.split_whitespace();
        if let Some(bin) = parts.next() { let _ = Command::new(bin).args(parts).env_remove("QT_WAYLAND_SHELL_INTEGRATION").spawn(); }
    }
    pub fn remove_app(&self, desktop_path: &QString) { let path = format!("{}", desktop_path); if !path.is_empty() { let _ = std::fs::remove_file(path); } }
    pub fn shutdown(&self) { if Command::new("systemctl").arg("poweroff").spawn().is_err() { let _ = Command::new("shutdown").args(["-h", "now"]).spawn(); } }
    pub fn is_dark_theme(&self) -> bool {
        althyn_common::sys::get("appearance.theme").is_none_or(|t| !t.trim().eq_ignore_ascii_case("light"))
    }
    pub fn get_icon_corner_radius(&self) -> QString {
        let radius = althyn_common::sys::get("icons.corner_radius")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(1.0, 100.0))
            .unwrap_or(25.0);
        QString::from(radius.to_string().as_str())
    }
    pub fn get_widgets_json(&self) -> QString { QString::from(widgets_to_json(&scan_widget_files()).as_str()) }
    pub fn open_path(&self, path: &QString) { let p = format!("{}", path); if !p.is_empty() { let _ = Command::new("xdg-open").arg(p).spawn(); } }
    pub fn import_dropped(&self, uris: &QString, move_files: bool) -> QString {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return QString::from("[]") };
        let desktop = home.join("Desktop");
        let _ = std::fs::create_dir_all(&desktop);
        let mut out = String::from("[");
        for uri in format!("{}", uris).lines() {
            let Some(src) = uri_to_path(uri) else { continue };
            let item = if src.is_dir() {
                let name = src.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Folder".into());
                Some(format!(r#"{{"kind":"folder","path":"{}","name":"{}"}}"#, esc(&src.to_string_lossy()), esc(&name)))
            } else {
                match src.extension().and_then(|x| x.to_str()) {
                    Some("desktop") => parse_desktop_file(&src).and_then(|app| {
                        let id = take_into_dir(&src, &desktop, move_files, |p| parse_desktop_file(p).is_some_and(|a| a.exec == app.exec))?;
                        Some(format!(r#"{{"kind":"app","id":"{}"}}"#, esc(&id)))
                    }),
                    Some("widget") => parse_widget_file(&src, &home).and_then(|w| {
                        take_into_dir(&src, &desktop, move_files, |p| parse_widget_file(p, &home).is_some_and(|o| o.package == w.package))?;
                        Some(format!(r#"{{"kind":"widget","package":"{}"}}"#, esc(&w.package)))
                    }),
                    _ => None,
                }
            };
            if let Some(j) = item { if out.len() > 1 { out.push(',') } out.push_str(&j); }
        }
        out.push(']');
        QString::from(out.as_str())
    }

    pub fn watch_settings(mut self: Pin<&mut Self>) {
        if self.rust().watching {
            return;
        }
        self.as_mut().rust_mut().watching = true;
        let qt = self.qt_thread();
        althyn_common::sys::on_change(move || {
            let _ = qt.queue(|mut obj| {
                obj.as_mut().settings_changed();
            });
        });
    }
}

struct App { name: String, icon_path: String, exec: String, desktop_path: String, id: String, direct_round: bool, bg_color: String }
// A widget: a `.widget` manifest sitting in ~/Desktop next to the app
// .desktop files, e.g.:
//   [Widget]
//   Name=Clock
//   Id=clock
//   Package=widget.vamora.clock
//   Version=1.0
//
//   [UI]
//   Type=QML
//   Source=clock.qml
//
//   [Size]
//   Width=2
//   Height=1
//   MinWidth=1
//   MinHeight=1
//   MaxWidth=4
//   MaxHeight=2
// `source` resolves to the actual QML file at
// ~/.VamoraSys/althyn/homescreen/widgets/<Package>/<Source> — that's what
// gets loaded and rounded, not an icon. `vamify` (optional, default true)
// controls whether that rendered content gets rounded corners at all.
struct Widget {
    id: String,
    manifest: String,
    name: String,
    package: String,
    source: String,
    width: i32,
    height: i32,
    min_width: i32,
    min_height: i32,
    max_width: i32,
    max_height: i32,
    vamify: bool,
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

/// Moves/copies `src` into `dir` unless `same(existing)` says an equivalent
/// file is already there (then that one is used). Returns the file name now in `dir`.
fn take_into_dir(src: &Path, dir: &Path, move_files: bool, same: impl Fn(&Path) -> bool) -> Option<String> {
    let name = src.file_name()?;
    if src.parent() == Some(dir) { return Some(name.to_string_lossy().to_string()) }
    let direct = dir.join(name);
    if direct.exists() && same(&direct) {
        if move_files { let _ = std::fs::remove_file(src); }
        return Some(name.to_string_lossy().to_string());
    }
    let dest = unique_dest(dir, name);
    if !move_or_copy(src, &dest, move_files) { return None }
    Some(dest.file_name()?.to_string_lossy().to_string())
}

fn homescreen_dir() -> Option<PathBuf> { std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".VamoraSys/althyn/homescreen")) }
fn layout_path() -> Option<PathBuf> { homescreen_dir().map(|p| p.join("layout.json")) }
fn read_layout() -> Option<String> { std::fs::read_to_string(layout_path()?).ok() }
fn write_layout(json: &str) -> std::io::Result<()> {
    let dir = homescreen_dir().ok_or(std::io::Error::new(std::io::ErrorKind::NotFound, "HOME unset"))?;
    std::fs::create_dir_all(&dir)?;
    let tmp = dir.join("layout.json.tmp"); std::fs::write(&tmp, json)?; std::fs::rename(tmp, dir.join("layout.json"))
}
fn parse_grid(s: &str) -> Option<(i32,i32)> { let mut p=s.trim().split('x'); Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?)) }
fn scan_desktop_dir() -> Vec<App> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return vec![] };
    let dir = home.join("Desktop");
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut apps = vec![];
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) == Some("desktop") {
            if let Some(app) = parse_desktop_file(&path) { apps.push(app); }
        }
    }
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}
fn parse_desktop_file(path: &Path) -> Option<App> {
    let content=std::fs::read_to_string(path).ok()?; let mut active=false; let mut name=String::new(); let mut icon=String::new(); let mut exec=String::new(); let mut typ=String::new(); let mut hidden=false; let mut direct_round=false; let mut bg_color=String::new();
    for line in content.lines().map(str::trim) { if line=="[Desktop Entry]" {active=true;continue} if line.starts_with('[')&&active{break} if !active{continue}
        if let Some(v)=line.strip_prefix("Name="){if name.is_empty(){name=v.into()}} else if let Some(v)=line.strip_prefix("Icon="){if icon.is_empty(){icon=v.into()}} else if let Some(v)=line.strip_prefix("Exec="){if exec.is_empty(){exec=v.into()}} else if let Some(v)=line.strip_prefix("Type="){typ=v.into()} else if line=="NoDisplay=true"||line=="Hidden=true"{hidden=true} else if let Some(v)=line.strip_prefix("VamoraPackage="){if !v.trim().is_empty(){direct_round=true}} else if let Some(v)=line.strip_prefix("BGColor="){if v.trim().starts_with('#'){bg_color=v.trim().to_string()}}
    }
    if typ!="Application"||hidden||name.is_empty()||exec.is_empty(){return None} let id=path.file_name()?.to_string_lossy().to_string(); let icon_path=resolve_icon(&icon); let direct_round=direct_round||pack_is_vamora(&icon_path); Some(App{name,icon_path,exec:clean_exec(&exec),desktop_path:path.to_string_lossy().into(),id,direct_round,bg_color})
}
fn clean_exec(exec:&str)->String { let mut out=String::new(); let mut c=exec.chars().peekable(); while let Some(x)=c.next(){if x=='%' { c.next(); } else { out.push(x); }}; out.split_whitespace().collect::<Vec<_>>().join(" ") }
fn resolve_icon(icon: &str) -> String {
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

fn esc(s:&str)->String{s.replace('\\',"\\\\").replace('"',"\\\"").replace('\n',"\\n").replace('\r',"\\r")}
fn apps_to_json(apps:&[App])->String { let mut o=String::from("["); for (i,a) in apps.iter().enumerate(){if i>0{o.push(',')} o.push_str(&format!(r#"{{"appName":"{}","iconPath":"{}","execStr":"{}","desktopPath":"{}","id":"{}","directRound":{},"bgColor":"{}"}}"#,esc(&a.name),esc(&a.icon_path),esc(&a.exec),esc(&a.desktop_path),esc(&a.id),a.direct_round,esc(&a.bg_color)))} o.push(']');o }

fn scan_widget_files() -> Vec<Widget> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return vec![] };
    let dir = home.join("Desktop");
    let Ok(entries) = std::fs::read_dir(&dir) else { return vec![] };
    let mut widgets = vec![];
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|x| x.to_str()) == Some("widget") {
            if let Some(widget) = parse_widget_file(&path, &home) { widgets.push(widget); }
        }
    }
    widgets.sort_by_key(|w| w.name.to_lowercase());
    widgets
}
fn parse_widget_file(path: &Path, home: &Path) -> Option<Widget> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut section = String::new();
    let mut name = String::new();
    let mut id = String::new();
    let mut package = String::new();
    let mut ui_type = String::new();
    let mut source_file = String::new();
    let (mut width, mut height) = (1i32, 1i32);
    let (mut min_width, mut min_height) = (1i32, 1i32);
    let (mut max_width, mut max_height) = (0i32, 0i32); // resolved after Width/Height are known
    // Missing entirely means "rounded by default" — same convention as an
    // app being direct-round-safe once it has no icon to worry about.
    let mut vamify = true;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim();
        match section.as_str() {
            "Widget" => match key {
                "Name" => name = value.to_string(),
                "Id" => id = value.to_string(),
                "Package" => package = value.to_string(),
                "Vamify" => vamify = !value.eq_ignore_ascii_case("false"),
                _ => {}
            },
            "UI" => match key {
                "Type" => ui_type = value.to_string(),
                "Source" => source_file = value.to_string(),
                _ => {}
            },
            "Size" => match key {
                "Width" => width = value.parse().unwrap_or(1),
                "Height" => height = value.parse().unwrap_or(1),
                "MinWidth" => min_width = value.parse().unwrap_or(1),
                "MinHeight" => min_height = value.parse().unwrap_or(1),
                "MaxWidth" => max_width = value.parse().unwrap_or(0),
                "MaxHeight" => max_height = value.parse().unwrap_or(0),
                _ => {}
            },
            _ => {}
        }
    }

    if name.is_empty() || id.is_empty() || package.is_empty() || source_file.is_empty() {
        return None;
    }
    // Only QML widgets are supported right now.
    if !ui_type.eq_ignore_ascii_case("QML") {
        return None;
    }
    let qml_path = home
        .join(".VamoraSys/althyn/homescreen/widgets")
        .join(&package)
        .join(&source_file);
    if !qml_path.exists() {
        return None;
    }
    if max_width < width { max_width = width; }
    if max_height < height { max_height = height; }

    Some(Widget {
        id,
        manifest: path.to_string_lossy().to_string(),
        name,
        package,
        source: format!("file://{}", qml_path.to_string_lossy()),
        width,
        height,
        min_width,
        min_height,
        max_width,
        max_height,
        vamify,
    })
}
fn widgets_to_json(widgets: &[Widget]) -> String {
    let mut o = String::from("[");
    for (i, w) in widgets.iter().enumerate() {
        if i > 0 { o.push(',') }
        o.push_str(&format!(
            r#"{{"id":"{}","manifest":"{}","name":"{}","package":"{}","source":"{}","width":{},"height":{},"minWidth":{},"minHeight":{},"maxWidth":{},"maxHeight":{},"vamify":{}}}"#,
            esc(&w.id), esc(&w.manifest), esc(&w.name), esc(&w.package), esc(&w.source),
            w.width, w.height, w.min_width, w.min_height, w.max_width, w.max_height, w.vamify
        ));
    }
    o.push(']');
    o
}

#[cfg(test)]
mod tests { use super::*; #[test] fn grid_parses(){assert_eq!(parse_grid("5x7"),Some((5,7)));} #[test] fn exec_codes_removed(){assert_eq!(clean_exec("foo %U --bar"),"foo --bar");}
    #[test] fn uri_decodes(){assert_eq!(uri_to_path("file:///home/a%20b/x.desktop"),Some(PathBuf::from("/home/a b/x.desktop"))); assert_eq!(uri_to_path("https://x"),None);}
    #[test] fn unique_names(){ let d=std::env::temp_dir().join(format!("althyn-home-test-{}",std::process::id())); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("a.desktop"),"x").unwrap(); assert_eq!(unique_dest(&d,std::ffi::OsStr::new("a.desktop")),d.join("a-1.desktop")); let _=std::fs::remove_dir_all(&d); } }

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
    let tail: String = parts.filter(|t| t.starts_with("page=") && t[5..].chars().all(|c| c.is_ascii_digit())).map(|t| format!(" {}", t)).collect();
    let _ = std::fs::write(launch_dir().join("vamora-launch"), format!("{} {} {} {} {} {} {}{}\n", x.round(), y.round(), w.round(), h.round(), radius, has_icon as u8, color, tail));
}
