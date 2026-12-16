//! Who is asking to see the screen, as a person would name it.
//!
//! A direct client (wf-recorder, ...) is identified from its own process. Screen
//! sharing is different: the Wayland client is always xdg-desktop-portal-wlr, so
//! the real app (OBS, Discord, ...) is whoever last called `Start` on the
//! ScreenCast portal. A monitor connection on the session bus watches for that.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use smithay::reexports::wayland_server::{Client, DisplayHandle};
use tracing::warn;

#[derive(Clone, Debug)]
pub struct App {
    pub name: String,
    pub icon: Option<PathBuf>,
}

static PORTAL_CALLER: Mutex<Option<App>> = Mutex::new(None);

fn exe_name(pid: i32) -> Option<String> {
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(path.file_name()?.to_string_lossy().trim_end_matches(" (deleted)").to_string())
}

pub fn exe_of(client: &Client, dh: &DisplayHandle) -> Option<String> {
    exe_name(client.get_credentials(dh).ok()?.pid)
}

pub fn of_client(client: Option<&Client>, dh: &DisplayHandle) -> App {
    let Some(pid) = client.and_then(|c| c.get_credentials(dh).ok()).map(|c| c.pid) else {
        return App { name: "An app".into(), icon: None };
    };
    if exe_name(pid).is_some_and(|e| e.starts_with("xdg-desktop-portal")) {
        return PORTAL_CALLER
            .lock()
            .unwrap()
            .clone()
            .unwrap_or(App { name: "Screen sharing".into(), icon: None });
    }
    of_pid(pid)
}

fn of_pid(pid: i32) -> App {
    let exe = exe_name(pid).unwrap_or_default();
    let cgroup = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).unwrap_or_default();
    let flatpak = cgroup
        .split("app-flatpak-")
        .nth(1)
        .and_then(|rest| rest.rsplit_once('-'))
        .map(|(id, _)| id.replace("\\x2d", "-"));
    if let Some(app) = find_desktop(&desktop_dirs(), &exe, flatpak.as_deref()) {
        return app;
    }
    App { name: crate::capture::pretty_app(&exe), icon: None }
}

fn desktop_dirs() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var("HOME").unwrap_or_default());
    vec![
        home.join(".local/share/applications"),
        "/usr/local/share/applications".into(),
        "/usr/share/applications".into(),
        "/var/lib/flatpak/exports/share/applications".into(),
        home.join(".local/share/flatpak/exports/share/applications"),
        "/var/lib/snapd/desktop/applications".into(),
    ]
}

fn find_desktop(dirs: &[PathBuf], exe: &str, flatpak: Option<&str>) -> Option<App> {
    if exe.is_empty() && flatpak.is_none() {
        return None;
    }
    let same = |a: &str| !exe.is_empty() && a.eq_ignore_ascii_case(exe);
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().is_none_or(|e| e != "desktop") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let get = |key: &str| {
                text.lines()
                    .skip_while(|l| l.trim() != "[Desktop Entry]")
                    .skip(1)
                    .take_while(|l| !l.starts_with('['))
                    .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
                    .map(|v| v.trim().to_string())
            };
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let hit = match flatpak {
                Some(id) => stem == id,
                None => {
                    let exec = get("Exec").unwrap_or_default();
                    let bin = exec.split_whitespace().next().unwrap_or("").trim_matches('"');
                    let bin = Path::new(bin).file_name().map(|b| b.to_string_lossy().to_string());
                    bin.is_some_and(|b| same(&b))
                        || same(&stem)
                        || get("StartupWMClass").is_some_and(|c| same(&c))
                }
            };
            if hit
                && get("NoDisplay").as_deref() != Some("true")
                && let Some(name) = get("Name").filter(|n| !n.is_empty())
            {
                let icon = get("Icon").and_then(|i| crate::notify_icons::resolve_icon(&i));
                return Some(App { name, icon });
            }
        }
    }
    None
}

/// Starts watching the session bus for screen-share requests.
pub fn watch_portal() {
    std::thread::Builder::new()
        .name("portal-watch".into())
        .spawn(|| {
            if let Err(err) = watch() {
                warn!("cannot tell which app is screen sharing: {err}");
            }
        })
        .ok();
}

fn watch() -> zbus::Result<()> {
    use zbus::blocking::{Connection, MessageIterator, fdo};

    // A monitor connection can't make calls of its own, so pids are asked on a second one.
    let lookup = Connection::session()?;
    let dbus = fdo::DBusProxy::new(&lookup)?;
    let monitor = Connection::session()?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::MethodCall)
        .interface("org.freedesktop.portal.ScreenCast")?
        .member("Start")?
        .build();
    fdo::MonitoringProxy::new(&monitor)?.become_monitor(&[rule], 0)?;
    for msg in MessageIterator::from(monitor) {
        let msg = msg?;
        let header = msg.header();
        if header.member().map(|m| m.as_str()) != Some("Start") {
            continue;
        }
        let Some(sender) = header.sender() else { continue };
        let app = dbus
            .get_connection_unix_process_id(sender.clone().into())
            .ok()
            .map(|pid| of_pid(pid as i32));
        *PORTAL_CALLER.lock().unwrap() = app;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_apps_by_binary_and_by_flatpak_id() {
        let dir = std::env::temp_dir().join(format!("althyn-appid-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("com.obsproject.Studio.desktop"), "[Desktop Entry]\nName=OBS Studio\nExec=obs\n").unwrap();
        std::fs::write(dir.join("discord.desktop"), "[Desktop Entry]\nName=Discord\nExec=/usr/share/discord/Discord %U\n").unwrap();
        let dirs = vec![dir.clone()];
        assert_eq!(find_desktop(&dirs, "obs", None).unwrap().name, "OBS Studio");
        assert_eq!(find_desktop(&dirs, "Discord", None).unwrap().name, "Discord");
        assert_eq!(find_desktop(&dirs, "bwrap", Some("com.obsproject.Studio")).unwrap().name, "OBS Studio");
        assert!(find_desktop(&dirs, "nope", None).is_none());
        std::fs::remove_dir_all(dir).ok();
    }
}
