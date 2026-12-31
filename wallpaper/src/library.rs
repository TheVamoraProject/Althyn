//! Installed wallpapers.
//!
//! * user:   `~/.VamoraSys/althyn/wp/`     (installable / removable)
//! * system: `/etc/VamoraSys/althyn/wp/`     (defaults, can't be removed)
//!           `/etc/VamoraSys/wallpapers/`                  (legacy: loose images such as background.jpg)
//!
//! Every installed wallpaper is a folder with a `wallpaper.json`. A folder
//! *without* one that contains more folders is a **pack**: each sub-folder is a
//! wallpaper with the id `<pack>/<name>`.
//! Override the roots with `ALTHYN_WP_USER_DIR` / `ALTHYN_WP_SYSTEM_DIR`.

use crate::config;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub const USER_SUBDIR: &str = ".VamoraSys/althyn/wp";
pub const SYSTEM_DIRS: &[&str] = &["/etc/VamoraSys/althyn/wp"];

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub source: String, // "system" | "user"
    pub pack: Option<String>,
    pub path: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub preview: String,
}

pub struct Roots {
    pub user: PathBuf,
    pub system: Vec<PathBuf>,
}

pub fn roots() -> Roots {
    let user = std::env::var_os("ALTHYN_WP_USER_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(USER_SUBDIR)))
        .unwrap_or_else(|| "/tmp/althyn-wp-installed".into());
    let system = match std::env::var_os("ALTHYN_WP_SYSTEM_DIR") {
        Some(d) => vec![PathBuf::from(d)],
        None => SYSTEM_DIRS.iter().map(PathBuf::from).collect(),
    };
    Roots { user, system }
}

/// Where the "current wallpaper" choice is remembered (inside the user folder).
fn current_file() -> PathBuf {
    roots().user.join("current")
}

pub fn remember(arg: &str) {
    let f = current_file();
    if let Some(dir) = f.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(f, arg);
}

pub fn recall() -> Option<String> {
    fs::read_to_string(current_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn is_hidden(p: &Path) -> bool {
    p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(true)
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(p)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !is_hidden(p)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn name_of(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn entry(path: &Path, id: String, source: &str, pack: Option<String>) -> Option<Entry> {
    let cfg = config::load(&path.to_string_lossy()).ok()?;
    let name = if cfg.name.is_empty() { name_of(path) } else { cfg.name.clone() };
    let meta: serde_json::Value = fs::read_to_string(path.join("wallpaper.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let field = |k: &str| meta[k].as_str().unwrap_or_default().to_string();
    // preview.png if shipped, else the image itself
    let preview = [Some("preview.png".to_string()), Some(field("image")), Some(field("light"))]
        .into_iter()
        .flatten()
        .filter(|f| !f.is_empty())
        .map(|f| path.join(f))
        .find(|p| p.is_file())
        .or_else(|| path.is_file().then(|| path.to_path_buf()).filter(|p| p.extension().is_some_and(|e| e != "awp")))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    Some(Entry { preview, author: field("author"), version: field("version"), description: field("description"), id, name, kind: cfg.kind, source: source.into(), pack, path: path.to_string_lossy().into_owned() })
}

pub fn scan(root: &Path, source: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(root) else { return out };
    let mut kids: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| !is_hidden(p)).collect();
    kids.sort();
    for p in kids {
        let id = name_of(&p);
        if p.is_file() {
            // legacy /etc/VamoraSys/wallpapers/*.jpg and dropped-in .awp files
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if ["png", "jpg", "jpeg", "webp", "awp"].contains(&ext.as_str()) {
                let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                out.extend(entry(&p, stem, source, None));
            }
        } else if p.join("wallpaper.json").is_file() {
            out.extend(entry(&p, id, source, None));
        } else {
            for sub in subdirs(&p) {
                if sub.join("wallpaper.json").is_file() {
                    out.extend(entry(&sub, format!("{id}/{}", name_of(&sub)), source, Some(id.clone())));
                }
            }
        }
    }
    out
}

pub fn all() -> Vec<Entry> {
    let r = roots();
    let mut v = vec![Entry {
        id: "edgeon".into(),
        name: "Edgeon 3D".into(),
        kind: "dynamic".into(),
        source: "system".into(),
        pack: None,
        path: String::new(),
        author: "VamoraOS".into(),
        version: String::new(),
        description: String::new(),
        preview: String::new(),
    }];
    for s in &r.system {
        v.extend(scan(s, "system"));
    }
    v.extend(scan(&r.user, "user"));
    // An installed "edgeon" folder replaces the built-in entry.
    if v.iter().skip(1).any(|e| e.id == "edgeon") {
        v.remove(0);
    }
    v
}

pub fn resolve(id: &str) -> Option<Entry> {
    all().into_iter().rev().find(|e| e.id == id && !e.path.is_empty())
}

// ---- install / uninstall -----------------------------------------------------

fn slug(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    t.trim_matches('-').to_string()
}

enum Kind {
    Single(PathBuf),
    Pack(PathBuf, usize),
}

fn classify(root: &Path) -> Result<Kind, String> {
    if root.join("wallpaper.json").is_file() {
        config::load_manifest(&root.join("wallpaper.json"))?;
        return Ok(Kind::Single(root.to_path_buf()));
    }
    let subs: Vec<PathBuf> = subdirs(root).into_iter().filter(|s| s.join("wallpaper.json").is_file()).collect();
    for s in &subs {
        config::load_manifest(&s.join("wallpaper.json")).map_err(|e| format!("{}: {e}", name_of(s)))?;
    }
    match subs.len() {
        0 => Err("no wallpaper.json found (a wallpaper is a folder with wallpaper.json; a pack is a folder of those)".into()),
        1 if subdirs(root).len() == 1 => Ok(Kind::Single(subs[0].clone())), // a zipped folder
        n => Ok(Kind::Pack(root.to_path_buf(), n)),
    }
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let p = e.path();
        if is_hidden(&p) {
            continue;
        }
        let dst = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &dst)?;
        } else {
            fs::copy(&p, &dst).map_err(|e| format!("{}: {e}", dst.display()))?;
        }
    }
    Ok(())
}

/// Installs a `.awp` or a folder (wallpaper or pack) into `dest_root`.
pub fn install_to(dest_root: &Path, src: &str, force: bool) -> Result<String, String> {
    let p = config::expand(src).canonicalize().map_err(|e| format!("{src}: {e}"))?;
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ["png", "jpg", "jpeg", "webp", "bmp", "gif"].contains(&ext.as_str()) && p.is_file() {
        return install_image(dest_root, &p, &ext, force);
    }
    let (root, name) = if p.is_dir() {
        (p.clone(), slug(&name_of(&p)))
    } else if ext == "awp" {
        (config::unpack(&p)?, slug(&p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()))
    } else {
        return Err("install needs an image, a .awp file or a folder".into());
    };
    if name.is_empty() {
        return Err("cannot derive a name".into());
    }
    let (from, what) = match classify(&root)? {
        Kind::Single(d) => (d, "wallpaper".to_string()),
        Kind::Pack(d, n) => (d, format!("pack of {n} wallpapers")),
    };
    let dest = dest_root.join(&name);
    if dest.exists() {
        if !force {
            return Err(format!("{name} is already installed (use --force to replace it)"));
        }
        fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
    }
    copy_dir(&from, &dest)?;
    Ok(format!("installed {name} ({what}) -> {}", dest.display()))
}

/// A bare picture becomes a static wallpaper folder, so it has metadata like any other.
fn install_image(dest_root: &Path, src: &Path, ext: &str, force: bool) -> Result<String, String> {
    let title = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = slug(&title);
    if name.is_empty() {
        return Err("cannot derive a name".into());
    }
    let dest = dest_root.join(&name);
    if dest.exists() {
        if !force {
            return Err(format!("{name} is already installed (use --force to replace it)"));
        }
        fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
    }
    let file = format!("image.{ext}");
    let meta = serde_json::json!({ "format": 1, "type": "static", "name": title, "image": file });
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    fs::copy(src, dest.join(&file)).map_err(|e| e.to_string())?;
    fs::write(dest.join("wallpaper.json"), meta.to_string()).map_err(|e| e.to_string())?;
    Ok(format!("installed {name} (image) -> {}", dest.display()))
}

/// What to show when nothing was chosen yet: the `.default` file if it names an
/// installed wallpaper, else Lock Sky, else adaptive Edgeon. The built-in 3D
/// Edgeon is only left when none of those is installed.
pub fn default_id() -> String {
    let set = roots().system.iter().find_map(|d| fs::read_to_string(d.join(".default")).ok());
    pick_default(set.as_deref().map(str::trim), |id| resolve(id).is_some())
}

fn pick_default(set: Option<&str>, installed: impl Fn(&str) -> bool) -> String {
    set.into_iter()
        .chain(["lock-sky", "edgeon-static"])
        .find(|id| installed(id))
        .unwrap_or("edgeon")
        .to_string()
}

pub fn install(src: &str, system: bool, force: bool) -> Result<String, String> {
    let r = roots();
    let dest = if system { r.system.first().cloned().ok_or("no system directory")? } else { r.user };
    install_to(&dest, src, force).map_err(|e| {
        if system && e.contains("Permission denied") { format!("{e} (installing defaults needs root)") } else { e }
    })
}

/// Removes a user wallpaper or pack. Defaults (system) are refused.
pub fn uninstall_in(user: &Path, system: &[PathBuf], id: &str) -> Result<String, String> {
    if id.is_empty() || id.starts_with('/') || id.split('/').any(|c| c == ".." || c.is_empty()) {
        return Err(format!("bad id: {id}"));
    }
    let target = user.join(id);
    if !target.is_dir() {
        let is_default = id == "edgeon" || system.iter().any(|s| s.join(id).exists() || scan(s, "system").iter().any(|e| e.id == id));
        return Err(if is_default {
            format!("{id} is a default wallpaper and can't be removed")
        } else {
            format!("{id} is not installed")
        });
    }
    fs::remove_dir_all(&target).map_err(|e| e.to_string())?;
    // a pack left empty goes away too
    if let Some(parent) = target.parent() {
        if parent != user && subdirs(parent).is_empty() {
            let _ = fs::remove_dir(parent);
        }
    }
    Ok(format!("removed {id}"))
}

pub fn uninstall(id: &str) -> Result<String, String> {
    let r = roots();
    uninstall_in(&r.user, &r.system, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("althyn-wp-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn wallpaper(dir: &Path, name: &str) {
        let d = dir.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("wallpaper.json"), r#"{"type":"dynamic","name":"T"}"#).unwrap();
    }

    #[test]
    fn default_order() {
        let all = |_: &str| true;
        assert_eq!(pick_default(Some("waves"), all), "waves");
        assert_eq!(pick_default(None, all), "lock-sky");
        assert_eq!(pick_default(Some("gone"), |id| id != "gone"), "lock-sky");
        assert_eq!(pick_default(None, |id| id != "lock-sky"), "edgeon-static");
        assert_eq!(pick_default(None, |_| false), "edgeon");
    }

    #[test]
    fn packs_and_single() {
        let root = tmp("scan");
        wallpaper(&root, "solo");
        wallpaper(&root.join("mypack"), "a");
        wallpaper(&root.join("mypack"), "b");
        let ids: Vec<String> = scan(&root, "user").into_iter().map(|e| e.id).collect();
        assert_eq!(ids, vec!["mypack/a", "mypack/b", "solo"]);
        assert_eq!(scan(&root, "user")[0].pack.as_deref(), Some("mypack"));
    }

    #[test]
    fn install_uninstall_and_defaults() {
        let src = tmp("src");
        wallpaper(&src, "one");
        wallpaper(&src, "two");
        let user = tmp("user");
        let sys = tmp("sys");
        wallpaper(&sys, "default1");
        let msg = install_to(&user, src.to_str().unwrap(), false).unwrap();
        assert!(msg.contains("pack of 2"), "{msg}");
        assert!(install_to(&user, src.to_str().unwrap(), false).is_err());
        assert!(uninstall_in(&user, &[sys.clone()], "default1").unwrap_err().contains("default"));
        assert!(uninstall_in(&user, &[sys.clone()], "../x").is_err());
        let name = slug(&name_of(&src));
        uninstall_in(&user, &[sys.clone()], &format!("{name}/one")).unwrap();
        uninstall_in(&user, &[sys], &format!("{name}/two")).unwrap();
        assert!(!user.join(&name).exists(), "empty pack should be removed");
    }
}
