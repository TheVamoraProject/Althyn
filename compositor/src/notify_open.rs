//! Clicking a notification: go to what sent it.
//!
//! The app gets `ActionInvoked(id, "default")` (that is how a browser opens the
//! right tab), and its window comes forward. With no window and nobody left to
//! answer, the app is started.

use std::{
    collections::HashMap,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
};

use tracing::warn;

use crate::state::State;

/// What a notification's sender told us, by notification id.
#[derive(Clone, Default)]
pub struct Origin {
    /// Unique bus name, to tell whether it is still running.
    pub sender: String,
    /// It offered a "default" action.
    pub action: bool,
    /// The `desktop-entry` hint.
    pub entry: String,
}

pub static ORIGINS: LazyLock<Mutex<HashMap<u32, Origin>>> = LazyLock::new(Default::default);

/// An installed app, as far as finding its window or starting it goes.
#[derive(Default, Debug)]
struct Desktop {
    stem: String,
    name: String,
    class: String,
    exec: String,
}

fn parse(stem: &str, text: &str) -> Desktop {
    let mut d = Desktop { stem: stem.into(), ..Default::default() };
    let mut inside = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";
        } else if inside {
            if let Some(v) = line.strip_prefix("Name=") {
                d.name = v.into();
            } else if let Some(v) = line.strip_prefix("StartupWMClass=") {
                d.class = v.into();
            } else if let Some(v) = line.strip_prefix("Exec=") {
                // drop the %u style field codes
                d.exec = v.split_whitespace().filter(|p| !p.starts_with('%')).collect::<Vec<_>>().join(" ");
            }
        }
    }
    d
}

fn installed() -> Vec<Desktop> {
    let home = std::env::var("HOME").unwrap_or_default();
    [
        PathBuf::from(&home).join(".local/share/applications"),
        "/usr/local/share/applications".into(),
        "/usr/share/applications".into(),
        "/var/lib/flatpak/exports/share/applications".into(),
        PathBuf::from(&home).join(".local/share/flatpak/exports/share/applications"),
    ]
    .iter()
    .filter_map(|dir| std::fs::read_dir(dir).ok())
    .flat_map(|entries| entries.flatten())
    .filter_map(|e| {
        let path = e.path();
        if path.extension()? != "desktop" {
            return None;
        }
        Some(parse(path.file_stem()?.to_str()?, &std::fs::read_to_string(&path).ok()?))
    })
    .collect()
}

/// The `desktop-entry` hint wins; otherwise the name the app sent, exactly, then
/// as the first word(s) of a longer one ("Brave" is "Brave Web Browser").
fn find<'a>(apps: &'a [Desktop], entry: &str, app: &str) -> Option<&'a Desktop> {
    let entry = entry.trim_end_matches(".desktop");
    let same = |a: &str, b: &str| !b.is_empty() && a.eq_ignore_ascii_case(b);
    apps.iter()
        .find(|d| same(&d.stem, entry))
        .or_else(|| apps.iter().find(|d| same(&d.name, app) || same(&d.class, app) || same(&d.stem, &app.replace(' ', "-"))))
        .or_else(|| {
            let prefix = format!("{} ", app.to_lowercase());
            apps.iter().find(|d| !app.is_empty() && d.name.to_lowercase().starts_with(&prefix))
        })
}

fn names(desktop: Option<&Desktop>, entry: &str, app: &str) -> Vec<String> {
    let binary = desktop.and_then(|d| d.exec.split_whitespace().next()).and_then(|p| p.rsplit('/').next());
    [Some(entry.trim_end_matches(".desktop")), Some(app), desktop.map(|d| d.stem.as_str()), desktop.map(|d| d.class.as_str()), binary]
        .into_iter()
        .flatten()
        .filter(|n| !n.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn matches(app_id: &str, names: &[String]) -> bool {
    let id = app_id.to_lowercase();
    let last = id.rsplit('.').next().unwrap_or_default();
    !id.is_empty() && names.iter().any(|n| *n == id || n == last)
}

impl State {
    /// A notification was clicked. While locked it is only remembered, and
    /// happens after the password is accepted (`0` forgets it).
    pub fn open_notification(&mut self, id: u32) {
        if self.lock.locked {
            self.lock.open_after = (id != 0).then_some(id);
            return;
        }
        let app = crate::notify::take(id);
        let origin = ORIGINS.lock().unwrap().remove(&id).unwrap_or_default();
        // our own toasts (keys, lock screen) have nowhere to go
        if let Some(app) = app
            && !(app == "Althyn" && origin.sender.is_empty())
        {
            let answered = origin.action && crate::notify::invoke_default(id, &origin.sender);
            let apps = installed();
            let desktop = find(&apps, &origin.entry, &app);
            let names = names(desktop, &origin.entry, &app);
            let window = self
                .space
                .elements()
                .filter(|w| crate::xwin::is_managed(w) && matches(&crate::xwin::app_id(w), &names))
                .max_by_key(|w| crate::shell::window_data(w).borrow().focus_seq)
                .cloned();
            if let Some(window) = window {
                self.unminimize_from_icon(&window);
                self.focus_window(Some(&window));
            } else if !answered
                && let Some(d) = desktop.filter(|d| !d.exec.is_empty())
                && let Err(err) = Command::new("sh").arg("-c").arg(&d.exec).stdin(Stdio::null()).spawn()
            {
                warn!("could not start {}: {err}", d.stem);
            }
        }
        crate::notify::close(id, crate::notify::REASON_DISMISSED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brave_is_found_from_its_notification_name() {
        let apps = [parse("brave-browser", "[Desktop Entry]\nName=Brave Web Browser\nExec=/usr/bin/brave-browser-stable %U\n[Desktop Action x]\nExec=nope")];
        let d = find(&apps, "", "Brave");
        assert_eq!(d.unwrap().exec, "/usr/bin/brave-browser-stable");
        assert!(matches("brave-browser", &names(d, "", "Brave")));
        assert!(!matches("org.gnome.Nautilus", &names(d, "", "Brave")));
        assert!(find(&apps, "", "").is_none());
    }
}
