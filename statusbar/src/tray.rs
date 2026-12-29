//! System tray for QML; the D-Bus work is in `traybus.rs`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Tray = super::TrayRust;

        /// JSON array: id, title, icon (url, may be empty), hasMenu, menuOnly.
        #[qinvokable]
        fn items(self: &Tray) -> QString;

        #[qinvokable]
        fn activate(self: &Tray, id: &QString) -> bool;

        /// JSON array: id, depth, label, enabled, checked, separator, submenu.
        #[qinvokable]
        fn menu(self: &Tray, id: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "menuClick"]
        fn menu_click(self: &Tray, id: &QString, entry: i32);
    }
}

use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex};

use cxx_qt_lib::QString;
use serde_json::json;

use crate::traybus::{self, Item};

#[derive(Default)]
pub struct TrayRust;

fn icon_url(item: &Item) -> String {
    if !item.icon_file.is_empty() {
        return format!("file://{}", item.icon_file);
    }
    let name = &item.icon_name;
    // apps that ship their own icons point at a directory
    if !item.icon_theme_path.is_empty() && !name.contains('/') {
        let base = &item.icon_theme_path;
        for sub in ["", "hicolor/scalable/apps", "hicolor/48x48/apps", "hicolor/22x22/apps", "hicolor/scalable/status", "hicolor/48x48/status", "hicolor/22x22/status"] {
            for ext in ["svg", "png"] {
                let path = format!("{base}/{sub}/{name}.{ext}");
                if std::path::Path::new(&path).exists() {
                    return format!("file://{path}");
                }
            }
        }
    }
    let found = crate::applist::resolve_icon(name);
    if !found.is_empty() {
        return found;
    }
    themed_anywhere(name).map(|path| format!("file://{path}")).unwrap_or_default()
}

/// Tray icons are often status icons, outside the `apps` folders: search every
/// theme, hicolor first. Cached, as the popup asks once a second.
fn themed_anywhere(name: &str) -> Option<String> {
    static CACHE: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Default::default);
    if name.is_empty() || name.contains('/') {
        return None;
    }
    CACHE
        .lock()
        .unwrap()
        .entry(name.to_string())
        .or_insert_with(|| {
            let files = [format!("{name}.svg"), format!("{name}.png"), format!("{name}-symbolic.svg")];
            ["hicolor", "Adwaita", "breeze", "Papirus", ""]
                .iter()
                .find_map(|theme| search(&Path::new("/usr/share/icons").join(theme), &files, 4))
        })
        .clone()
}

fn search(dir: &Path, files: &[String], depth: u32) -> Option<String> {
    for file in files {
        let path = dir.join(file);
        if path.is_file() {
            return Some(path.to_string_lossy().into_owned());
        }
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .find_map(|e| search(&e.path(), files, depth - 1))
}

impl qobject::Tray {
    pub fn items(&self) -> QString {
        let list: Vec<_> = traybus::items()
            .iter()
            .map(|i| json!({"id": i.id, "title": i.title, "icon": icon_url(i), "hasMenu": !i.menu.is_empty(), "menuOnly": i.menu_only}))
            .collect();
        QString::from(serde_json::Value::from(list).to_string().as_str())
    }

    pub fn activate(&self, id: &QString) -> bool {
        traybus::activate(&id.to_string())
    }

    pub fn menu(&self, id: &QString) -> QString {
        let list: Vec<_> = traybus::menu(&id.to_string())
            .iter()
            .map(|e| json!({"id": e.id, "depth": e.depth, "label": e.label, "enabled": e.enabled, "checked": e.checked, "separator": e.separator, "submenu": e.submenu}))
            .collect();
        QString::from(serde_json::Value::from(list).to_string().as_str())
    }

    pub fn menu_click(&self, id: &QString, entry: i32) {
        traybus::menu_click(&id.to_string(), entry);
    }
}
