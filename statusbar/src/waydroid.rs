//! Android apps in the start menu.
//!
//! Waydroid only writes launcher entries for some setups, so the start menu asks Waydroid itself
//! (`waydroid app list`: the apps that have a launcher icon, which leaves out Android's hidden
//! system apps) and makes sure each one has a normal .desktop file in ~/.local/share/applications.
//! Those files are then found by the regular scan and can be pinned, copied and edited like any
//! other (BGColor=, Icon=). Files Waydroid wrote itself are never touched.
//!
//! Std only, so it can be unit-tested without Qt.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MARK: &str = "X-Althyn-Generated=waydroid";

/// `waydroid app list`: "Name: Maps\npackageName: com.x.maps\ncategories:\n\t..." -> (package, name).
pub fn parse_list(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut name = String::new();
    for l in text.lines() {
        if let Some(n) = l.strip_prefix("Name:") {
            name = n.trim().to_string();
        } else if let Some(p) = l.strip_prefix("packageName:") {
            let p = p.trim();
            if valid_package(p) {
                let shown = if name.is_empty() { p.to_string() } else { name.clone() };
                out.push((p.to_string(), shown));
            }
            name.clear();
        }
    }
    out
}

/// Android package names: letters, digits, dots, underscores.
pub fn valid_package(p: &str) -> bool {
    !p.is_empty() && p.len() < 200 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
}

pub fn file_name(pkg: &str) -> String {
    format!("waydroid.{pkg}.desktop")
}

/// The .desktop file for one Android app.
pub fn desktop_text(pkg: &str, name: &str, icon: Option<&Path>) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let mut s = format!("[Desktop Entry]\nType=Application\nName={name}\nExec=waydroid app launch {pkg}\n");
    if let Some(i) = icon {
        s.push_str(&format!("Icon={}\n", i.to_string_lossy()));
    }
    s.push_str(&format!("Categories=X-WayDroid-App;\nX-Waydroid-Package={pkg}\n{MARK}\n"));
    s
}

/// Creates missing entries for `apps` in `dir` and removes generated ones whose app is gone.
/// Returns how many files were written.
pub fn sync_dir(dir: &Path, icons: &Path, apps: &[(String, String)]) -> usize {
    let _ = fs::create_dir_all(dir);
    let live: HashSet<String> = apps.iter().map(|(p, _)| file_name(p)).collect();
    let mut written = 0;
    for (pkg, name) in apps {
        let path = dir.join(file_name(pkg));
        if path.exists() {
            continue; // Waydroid's own file, or one the user has edited
        }
        let icon = icons.join(format!("{pkg}.png"));
        let icon = icon.is_file().then_some(icon);
        if fs::write(&path, desktop_text(pkg, name, icon.as_deref())).is_ok() {
            written += 1;
        }
    }
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("waydroid.") && n.ends_with(".desktop") && !live.contains(&n) {
                if fs::read_to_string(e.path()).map(|t| t.lines().any(|l| l.trim() == MARK)).unwrap_or(false) {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
    }
    written
}

fn data_home() -> Option<PathBuf> {
    match std::env::var("XDG_DATA_HOME") {
        Ok(d) if !d.is_empty() => Some(d.into()),
        _ => std::env::var("HOME").ok().filter(|h| !h.is_empty()).map(|h| PathBuf::from(h).join(".local/share")),
    }
}

/// Asks Waydroid for its apps and brings the .desktop files up to date. Does nothing when Waydroid
/// is missing or its session is not running (the command fails), so existing entries stay.
pub fn sync() {
    let Some(base) = data_home() else { return };
    let out = Command::new("timeout")
        .args(["3", "waydroid", "app", "list"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(out) = out else { return };
    if !out.status.success() {
        return;
    }
    let apps = parse_list(&String::from_utf8_lossy(&out.stdout));
    sync_dir(&base.join("applications"), &base.join("waydroid/data/icons"), &apps);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_parsed_and_bad_packages_skipped() {
        let t = "Name: Maps\npackageName: com.google.maps\ncategories:\n\tx\nName: Evil\npackageName: a b;rm\nName: \npackageName: org.x.y\n";
        assert_eq!(parse_list(t), vec![("com.google.maps".to_string(), "Maps".to_string()), ("org.x.y".to_string(), "org.x.y".to_string())]);
    }

    #[test]
    fn entries_are_created_kept_and_cleaned() {
        let root = std::env::temp_dir().join("wd_sync_test");
        let _ = fs::remove_dir_all(&root);
        let (apps_dir, icons) = (root.join("apps"), root.join("icons"));
        fs::create_dir_all(&icons).unwrap();
        fs::write(icons.join("com.a.b.png"), b"x").unwrap();
        let list = vec![("com.a.b".to_string(), "A B".to_string()), ("com.c.d".to_string(), "C D".to_string())];
        assert_eq!(sync_dir(&apps_dir, &icons, &list), 2);
        let t = fs::read_to_string(apps_dir.join("waydroid.com.a.b.desktop")).unwrap();
        assert!(t.contains("Exec=waydroid app launch com.a.b") && t.contains("Icon=") && t.contains("Name=A B"));
        assert!(!fs::read_to_string(apps_dir.join("waydroid.com.c.d.desktop")).unwrap().contains("Icon="));
        // A second sync changes nothing, and a user edit survives.
        fs::write(apps_dir.join("waydroid.com.c.d.desktop"), format!("{}BGColor=#123456\n", t.replace("com.a.b", "com.c.d"))).unwrap();
        assert_eq!(sync_dir(&apps_dir, &icons, &list), 0);
        assert!(fs::read_to_string(apps_dir.join("waydroid.com.c.d.desktop")).unwrap().contains("BGColor=#123456"));
        // Uninstalled app: its generated file goes, a file Waydroid wrote itself stays.
        fs::write(apps_dir.join("waydroid.own.desktop"), "[Desktop Entry]\nName=Own\n").unwrap();
        sync_dir(&apps_dir, &icons, &list[..1]);
        assert!(!apps_dir.join("waydroid.com.c.d.desktop").exists());
        assert!(apps_dir.join("waydroid.own.desktop").exists() && apps_dir.join("waydroid.com.a.b.desktop").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
