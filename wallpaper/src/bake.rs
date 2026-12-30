//! Bake cache: dynamic wallpapers are rendered once (idle loops per state + transition clips)
//! per screen shape / mode / params and saved as JPEG frame folders; the wallpaper window then
//! just plays the frames back.

use crate::config::{self, Config};
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

const MAX_DIRS: usize = 16;
const MAX_BYTES: u64 = 400 * 1024 * 1024;

pub fn dir() -> PathBuf {
    config::cache_dir().join("bake")
}

/// Changes whenever the scene (or its params definition) changes, so stale bakes are never reused.
pub fn fingerprint(cfg: &Config) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    cfg.kind.hash(&mut h);
    cfg.name.hash(&mut h);
    cfg.scene.hash(&mut h);
    cfg.params.hash(&mut h);
    env!("CARGO_PKG_VERSION").hash(&mut h);
    if cfg.scene == "qrc:/wp/EdgeonScene.qml" {
        include_str!("qml/EdgeonScene.qml").hash(&mut h);
    } else if let Some(p) = cfg.scene.strip_prefix("file://") {
        if let Ok(m) = fs::metadata(p.replace("%20", " ")) {
            m.len().hash(&mut h);
            m.modified().ok().hash(&mut h);
        }
    }
    format!("{:016x}", h.finish())
}

/// One folder per (wallpaper, reference size, mode, params ...) holding its clips.
pub fn dir_for(name: &str, key: &str) -> PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    dir().join(format!("{slug}-{:016x}", h.finish()))
}

/// Fresh `<clip>.tmp` folder to write frames into.
pub fn begin_clip(dir: &Path, clip: &str) -> bool {
    let tmp = dir.join(format!("{clip}.tmp"));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).is_ok()
}

/// Publishes a finished clip atomically (`<clip>.tmp` -> `<clip>`, with a `done` marker).
pub fn commit_clip(dir: &Path, clip: &str) -> bool {
    let (tmp, dest) = (dir.join(format!("{clip}.tmp")), dir.join(clip));
    let _ = fs::remove_dir_all(&dest);
    let ok = fs::write(tmp.join("done"), b"").is_ok() && fs::rename(&tmp, &dest).is_ok();
    evict(dir);
    ok
}

fn size_of(p: &Path) -> u64 {
    match fs::metadata(p) {
        Ok(m) if m.is_dir() => fs::read_dir(p).map(|rd| rd.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

/// Keep the cache bounded: drop the oldest wallpaper folders beyond 16 folders / 400 MB
/// (never the one in use).
fn evict(keep: &Path) {
    let Ok(rd) = fs::read_dir(dir()) else { return };
    let mut items: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, size_of(&e.path()), e.path())))
        .collect();
    items.sort();
    let mut total: u64 = items.iter().map(|f| f.1).sum();
    let mut count = items.len();
    for (_, len, p) in items {
        if (count <= MAX_DIRS && total <= MAX_BYTES) || p == keep {
            continue;
        }
        let gone = if p.is_dir() { fs::remove_dir_all(&p).is_ok() } else { fs::remove_file(&p).is_ok() };
        if gone {
            total = total.saturating_sub(len);
            count -= 1;
        }
    }
}
