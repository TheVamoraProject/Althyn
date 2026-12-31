//! Filesystem engine for Vamora Files. Pure Rust — no Qt types in here.
//!
//! Every public function returns `Result<Value, String>`; the bridge wraps
//! that into `{"ok":true,...}` / `{"ok":false,"error":"..."}` for QML.

use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const SEARCH_SCAN_CAP: usize = 200_000;
const SIZE_SCAN_CAP: usize = 50_000;

// ───────────────────────── result plumbing ─────────────────────────

pub fn wrap(r: Result<Value, String>) -> String {
    match r {
        Ok(Value::Object(mut m)) => {
            m.insert("ok".into(), Value::Bool(true));
            Value::Object(m).to_string()
        }
        Ok(v) => json!({ "ok": true, "value": v }).to_string(),
        Err(e) => json!({ "ok": false, "error": e }).to_string(),
    }
}

fn io_err(path: &Path, e: io::Error) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    let reason = match e.kind() {
        io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        io::ErrorKind::NotFound => "No such file or directory".to_string(),
        io::ErrorKind::AlreadyExists => "Already exists".to_string(),
        _ => e.to_string(),
    };
    format!("{name}: {reason}")
}

// ───────────────────────── basic paths ─────────────────────────

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn data_home() -> PathBuf {
    match std::env::var_os("XDG_DATA_HOME") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => home().join(".local/share"),
    }
}

fn config_home() -> PathBuf {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => home().join(".config"),
    }
}

pub fn trash_root() -> PathBuf {
    data_home().join("Trash")
}
pub fn trash_files() -> PathBuf {
    trash_root().join("files")
}
fn trash_info() -> PathBuf {
    trash_root().join("info")
}

fn ensure_trash() -> Result<(), String> {
    fs::create_dir_all(trash_files()).map_err(|e| io_err(&trash_files(), e))?;
    fs::create_dir_all(trash_info()).map_err(|e| io_err(&trash_info(), e))?;
    Ok(())
}

pub fn parent_dir(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".to_string())
}

/// Expand `~`, resolve `.`/`..` and symlinks. Returns None when the result is
/// not an existing directory.
pub fn normalize_dir(input: &str) -> Option<String> {
    let t = input.trim();
    if t.is_empty() {
        return None;
    }
    let expanded: PathBuf = if t == "~" {
        home()
    } else if let Some(rest) = t.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(t)
    };
    let canon = fs::canonicalize(&expanded).ok()?;
    if canon.is_dir() {
        Some(canon.to_string_lossy().to_string())
    } else {
        None
    }
}

// ───────────────────────── kinds ─────────────────────────

pub fn ext_of(name: &str) -> String {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => name[i + 1..].to_lowercase(),
        _ => String::new(),
    }
}

pub fn kind_of(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "folder";
    }
    match ext_of(name).as_str() {
        "png" | "apng" | "jpg" | "jpeg" | "jpe" | "jfif" | "gif" | "webp" | "bmp" | "dib"
        | "svg" | "svgz" | "ico" | "cur" | "icns" | "tif" | "tiff" | "tga" | "wbmp"
        | "ppm" | "pgm" | "pbm" | "pnm" | "xbm" | "xpm" | "avif" | "heic" | "heif" | "jp2"
        | "jxl" => "image",
        "mp3" | "wav" | "flac" | "ogg" | "oga" | "m4a" | "aac" | "opus" | "wma" => "audio",
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "m4v" | "wmv" | "flv" => "video",
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "epub" => "document",
        "txt" | "md" | "log" | "rst" | "ini" | "conf" | "cfg" => "text",
        "rs" | "py" | "js" | "ts" | "jsx" | "tsx" | "qml" | "c" | "h" | "cpp" | "hpp" | "cc"
        | "java" | "go" | "json" | "toml" | "yaml" | "yml" | "sh" | "bash" | "html" | "css"
        | "xml" | "lua" | "rb" | "php" | "sql" | "desktop" | "service" => "code",
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" => "archive",
        "csv" | "tsv" | "xls" | "xlsx" | "ods" => "sheet",
        "appimage" | "run" | "deb" | "rpm" | "flatpakref" => "app",
        "ttf" | "otf" | "woff" | "woff2" | "ttc" | "otc" => "font",
        _ => "file",
    }
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    let a = a.to_lowercase();
    let b = b.to_lowercase();
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                if x.is_ascii_digit() && y.is_ascii_digit() {
                    let mut na = String::new();
                    while let Some(c) = ai.peek().copied() {
                        if c.is_ascii_digit() {
                            na.push(c);
                            ai.next();
                        } else {
                            break;
                        }
                    }
                    let mut nb = String::new();
                    while let Some(c) = bi.peek().copied() {
                        if c.is_ascii_digit() {
                            nb.push(c);
                            bi.next();
                        } else {
                            break;
                        }
                    }
                    let ta = na.trim_start_matches('0');
                    let tb = nb.trim_start_matches('0');
                    let o = ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb));
                    if o != Ordering::Equal {
                        return o;
                    }
                } else {
                    if x != y {
                        return x.cmp(&y);
                    }
                    ai.next();
                    bi.next();
                }
            }
        }
    }
}

// ───────────────────────── entries / listing ─────────────────────────

struct Entry {
    name: String,
    path: String,
    dir: String,
    is_dir: bool,
    is_link: bool,
    size: u64,
    modified: i64,
    kind: &'static str,
    ext: String,
    items: i64,
}

impl Entry {
    fn load(path: &Path) -> Option<Entry> {
        let name = path.file_name()?.to_string_lossy().to_string();
        let lmeta = fs::symlink_metadata(path).ok()?;
        let is_link = lmeta.file_type().is_symlink();
        let meta = if is_link {
            fs::metadata(path).unwrap_or(lmeta)
        } else {
            lmeta
        };
        let is_dir = meta.is_dir();
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        Some(Entry {
            kind: kind_of(&name, is_dir),
            ext: ext_of(&name),
            dir: path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: path.to_string_lossy().to_string(),
            is_dir,
            is_link,
            size: if is_dir { 0 } else { meta.len() },
            modified,
            items: -1,
            name,
        })
    }

    fn json(&self) -> Value {
        json!({
            "name": self.name,
            "path": self.path,
            "dir": self.dir,
            "isDir": self.is_dir,
            "isLink": self.is_link,
            "isHidden": self.name.starts_with('.'),
            "size": self.size,
            "modified": self.modified,
            "kind": self.kind,
            "ext": self.ext,
            "items": self.items,
        })
    }
}

fn sort_entries(v: &mut [Entry], sort_by: &str, asc: bool) {
    v.sort_by(|a, b| {
        // Folders always stay on top, whatever the direction.
        if a.is_dir != b.is_dir {
            return if a.is_dir { Ordering::Less } else { Ordering::Greater };
        }
        let o = match sort_by {
            "size" => a.size.cmp(&b.size).then_with(|| natural_cmp(&a.name, &b.name)),
            "modified" => a
                .modified
                .cmp(&b.modified)
                .then_with(|| natural_cmp(&a.name, &b.name)),
            "kind" => a
                .kind
                .cmp(b.kind)
                .then_with(|| a.ext.cmp(&b.ext))
                .then_with(|| natural_cmp(&a.name, &b.name)),
            _ => natural_cmp(&a.name, &b.name),
        };
        if asc { o } else { o.reverse() }
    });
}

pub fn list_dir(path: &str, show_hidden: bool, sort_by: &str, asc: bool) -> Result<Value, String> {
    let p = Path::new(path);
    let rd = fs::read_dir(p).map_err(|e| io_err(p, e))?;
    let mut entries: Vec<Entry> = Vec::new();
    for item in rd.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if let Some(e) = Entry::load(&item.path()) {
            entries.push(e);
        }
    }
    sort_entries(&mut entries, sort_by, asc);
    // Folder child counts ("8 items"); skipped for huge listings to stay fast.
    if entries.len() <= 400 {
        for e in entries.iter_mut().filter(|e| e.is_dir) {
            if let Ok(rd) = fs::read_dir(&e.path) {
                e.items = rd
                    .flatten()
                    .filter(|x| show_hidden || !x.file_name().to_string_lossy().starts_with('.'))
                    .take(10_000)
                    .count() as i64;
            }
        }
    }
    Ok(json!({
        "path": path,
        "entries": entries.iter().map(Entry::json).collect::<Vec<_>>(),
    }))
}

pub fn search(root: &str, query: &str, show_hidden: bool, max: usize) -> Result<Value, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(json!({ "entries": [], "truncated": false }));
    }
    let root_path = Path::new(root);
    fs::read_dir(root_path).map_err(|e| io_err(root_path, e))?;

    let mut results: Vec<Entry> = Vec::new();
    let mut queue: std::collections::VecDeque<PathBuf> = std::collections::VecDeque::new();
    queue.push_back(root_path.to_path_buf());
    let mut scanned = 0usize;
    let mut truncated = false;

    'outer: while let Some(dir) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            scanned += 1;
            if scanned > SEARCH_SCAN_CAP {
                truncated = true;
                break 'outer;
            }
            let name = item.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            let path = item.path();
            let is_real_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if name.to_lowercase().contains(&q) {
                if let Some(e) = Entry::load(&path) {
                    results.push(e);
                    if results.len() >= max {
                        truncated = true;
                        break 'outer;
                    }
                }
            }
            if is_real_dir {
                queue.push_back(path);
            }
        }
    }
    Ok(json!({
        "entries": results.iter().map(Entry::json).collect::<Vec<_>>(),
        "truncated": truncated,
        "scanned": scanned,
    }))
}

// ───────────────────────── file-type categories ─────────────────────────

const CATEGORY_SCAN_CAP: usize = 100_000;

fn group_kinds(group: &str) -> &'static [&'static str] {
    match group {
        "images" => &["image"],
        "videos" => &["video"],
        "audio" => &["audio"],
        "documents" => &["document", "text", "sheet"],
        "archives" => &["archive"],
        "apps" => &["app"],
        _ => &[],
    }
}

fn group_of(kind: &str) -> Option<&'static str> {
    ["images", "videos", "audio", "documents", "archives", "apps"]
        .into_iter()
        .find(|g| group_kinds(g).contains(&kind))
}

/// Walk `root` (skipping dot-folders and symlinked dirs) and call `f` per file.
fn walk_files(root: &Path, mut f: impl FnMut(&Path, &str) -> bool) -> (usize, bool) {
    let mut stack = vec![root.to_path_buf()];
    let mut scanned = 0usize;
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            scanned += 1;
            if scanned > CATEGORY_SCAN_CAP {
                return (scanned, true);
            }
            let Ok(ft) = item.file_type() else { continue };
            if ft.is_dir() {
                stack.push(item.path());
            } else if ft.is_file() && !f(&item.path(), &name) {
                return (scanned, true);
            }
        }
    }
    (scanned, false)
}

pub fn category_counts(root: &str) -> Result<Value, String> {
    let mut counts: std::collections::HashMap<&'static str, u64> = std::collections::HashMap::new();
    let (scanned, truncated) = walk_files(Path::new(root), |_, name| {
        if let Some(g) = group_of(kind_of(name, false)) {
            *counts.entry(g).or_insert(0) += 1;
        }
        true
    });
    Ok(json!({ "counts": counts, "scanned": scanned, "truncated": truncated }))
}

pub fn list_kind(root: &str, group: &str, max: usize) -> Result<Value, String> {
    let kinds = group_kinds(group);
    if kinds.is_empty() {
        return Err("Unknown category".into());
    }
    let mut found: Vec<Entry> = Vec::new();
    let (_, truncated) = walk_files(Path::new(root), |p, name| {
        if kinds.contains(&kind_of(name, false)) {
            if let Some(e) = Entry::load(p) {
                found.push(e);
            }
        }
        found.len() < max
    });
    found.sort_by(|a, b| b.modified.cmp(&a.modified)); // newest first
    Ok(json!({
        "entries": found.iter().map(Entry::json).collect::<Vec<_>>(),
        "truncated": truncated,
    }))
}

// ───────────────────────── places / storage ─────────────────────────

fn xdg_user_dir(key: &str, default_rel: &str) -> PathBuf {
    let h = home();
    let file = config_home().join("user-dirs.dirs");
    if let Ok(text) = fs::read_to_string(file) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix(key) {
                if let Some(val) = rest.trim_start().strip_prefix('=') {
                    let val = val.trim().trim_matches('"');
                    let resolved = val.replace("$HOME", &h.to_string_lossy());
                    if !resolved.is_empty() {
                        return PathBuf::from(resolved);
                    }
                }
            }
        }
    }
    h.join(default_rel)
}

fn tilde(p: &Path) -> String {
    let h = home();
    match p.strip_prefix(&h) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.to_string_lossy()),
        Err(_) => p.to_string_lossy().to_string(),
    }
}

pub fn places() -> Result<Value, String> {
    let h = home();
    let mut v: Vec<Value> = vec![json!({
        "id": "home", "name": "Home", "path": h.to_string_lossy(),
        "subtitle": tilde(&h), "icon": "home",
    })];
    let candidates: [(&str, &str, PathBuf, &str); 6] = [
        ("desktop", "Desktop", xdg_user_dir("XDG_DESKTOP_DIR", "Desktop"), "monitor"),
        ("documents", "Documents", xdg_user_dir("XDG_DOCUMENTS_DIR", "Documents"), "file-text"),
        ("downloads", "Downloads", xdg_user_dir("XDG_DOWNLOAD_DIR", "Downloads"), "download"),
        ("pictures", "Pictures", xdg_user_dir("XDG_PICTURES_DIR", "Pictures"), "image"),
        ("music", "Music", xdg_user_dir("XDG_MUSIC_DIR", "Music"), "music"),
        ("videos", "Videos", xdg_user_dir("XDG_VIDEOS_DIR", "Videos"), "video"),
    ];
    for (id, name, path, icon) in candidates {
        if path.is_dir() && path != h {
            v.push(json!({
                "id": id, "name": name, "path": path.to_string_lossy(),
                "subtitle": tilde(&path), "icon": icon,
            }));
        }
    }
    let _ = ensure_trash();
    let trash_count = fs::read_dir(trash_files()).map(|r| r.count()).unwrap_or(0);
    v.push(json!({
        "id": "trash", "name": "Trash", "path": trash_files().to_string_lossy(),
        "subtitle": match trash_count { 0 => "Empty".to_string(), 1 => "1 item".to_string(), n => format!("{n} items") },
        "icon": "trash-2",
    }));
    v.push(json!({
        "id": "root", "name": "Computer", "path": "/",
        "subtitle": "File system", "icon": "hard-drive",
    }));
    Ok(json!({ "places": v, "trashPath": trash_files().to_string_lossy() }))
}

pub fn storage_info(path: &str) -> Result<Value, String> {
    let c = std::ffi::CString::new(path.as_bytes()).map_err(|_| "Invalid path".to_string())?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut s) };
    if rc != 0 {
        return Err(io::Error::last_os_error().to_string());
    }
    let frsize = s.f_frsize as u64;
    Ok(json!({
        "total": (s.f_blocks as u64).saturating_mul(frsize),
        "free": (s.f_bavail as u64).saturating_mul(frsize),
    }))
}

// ───────────────────────── naming helpers ─────────────────────────

fn valid_name(name: &str) -> Result<(), String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Name can't be empty".into());
    }
    if n == "." || n == ".." {
        return Err("That name isn't allowed".into());
    }
    if n.contains('/') || n.contains('\0') {
        return Err("Name can't contain “/”".into());
    }
    if n.len() > 255 {
        return Err("Name is too long".into());
    }
    Ok(())
}

fn exists_any(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn split_name(name: &str, is_dir: bool) -> (String, String) {
    if is_dir {
        return (name.to_string(), String::new());
    }
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => (name[..i].to_string(), name[i..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

/// First free path in `dir` for `name`. `copy_style` gives "name (copy).ext",
/// "name (copy 2).ext"; otherwise "name 2.ext", "name 3.ext".
fn unique_path(dir: &Path, name: &str, is_dir: bool, copy_style: bool) -> PathBuf {
    let first = dir.join(name);
    if !exists_any(&first) {
        return first;
    }
    let (stem, ext) = split_name(name, is_dir);
    let mut n = 1u32;
    loop {
        let candidate = if copy_style {
            if n == 1 {
                format!("{stem} (copy){ext}")
            } else {
                format!("{stem} (copy {n}){ext}")
            }
        } else {
            format!("{stem} {}{ext}", n + 1)
        };
        let p = dir.join(&candidate);
        if !exists_any(&p) {
            return p;
        }
        n += 1;
    }
}

// ───────────────────────── create / rename ─────────────────────────

pub fn create_folder(parent: &str, name: &str) -> Result<Value, String> {
    valid_name(name)?;
    let target = Path::new(parent).join(name.trim());
    if exists_any(&target) {
        return Err(format!("“{}” already exists", name.trim()));
    }
    fs::create_dir(&target).map_err(|e| io_err(&target, e))?;
    Ok(json!({ "path": target.to_string_lossy() }))
}

pub fn create_file(parent: &str, name: &str) -> Result<Value, String> {
    valid_name(name)?;
    let target = Path::new(parent).join(name.trim());
    if exists_any(&target) {
        return Err(format!("“{}” already exists", name.trim()));
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|e| io_err(&target, e))?;
    Ok(json!({ "path": target.to_string_lossy() }))
}

/// A free default name for "New Folder"/"New File" so the dialog can pre-fill it.
pub fn suggest_name(parent: &str, base: &str, is_dir: bool) -> String {
    unique_path(Path::new(parent), base, is_dir, false)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| base.to_string())
}

pub fn rename_item(path: &str, new_name: &str) -> Result<Value, String> {
    valid_name(new_name)?;
    let src = Path::new(path);
    let name = new_name.trim();
    if src.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false) {
        return Ok(json!({ "path": path }));
    }
    let target = src
        .parent()
        .map(|p| p.join(name))
        .ok_or_else(|| "Can't rename this item".to_string())?;
    if exists_any(&target) {
        return Err(format!("“{name}” already exists"));
    }
    fs::rename(src, &target).map_err(|e| io_err(src, e))?;
    Ok(json!({ "path": target.to_string_lossy() }))
}

// ───────────────────────── copy / move / delete ─────────────────────────

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        let target = fs::read_link(src)?;
        std::os::unix::fs::symlink(target, dst)?;
    } else if ft.is_dir() {
        fs::create_dir(dst)?;
        let _ = fs::set_permissions(dst, fs::Permissions::from_mode(meta.mode() & 0o7777));
        for item in fs::read_dir(src)? {
            let item = item?;
            copy_recursive(&item.path(), &dst.join(item.file_name()))?;
        }
    } else if ft.is_file() {
        fs::copy(src, dst)?;
    }
    // sockets, fifos, devices: skipped
    Ok(())
}

fn remove_recursive(p: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(p)?;
    if meta.file_type().is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
            copy_recursive(src, dst)?;
            remove_recursive(src)
        }
        Err(e) => Err(e),
    }
}

fn is_inside(dir: &Path, folder: &Path) -> bool {
    match (fs::canonicalize(dir), fs::canonicalize(folder)) {
        (Ok(d), Ok(f)) => d == f || d.starts_with(&f),
        _ => false,
    }
}

fn summarize(done: usize, errors: Vec<String>, paths: Vec<String>) -> Result<Value, String> {
    if done == 0 && !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(json!({ "done": done, "errors": errors, "paths": paths }))
}

pub fn copy_items(paths: &[String], dest: &str) -> Result<Value, String> {
    let dest_dir = Path::new(dest);
    if !dest_dir.is_dir() {
        return Err("Destination isn't a folder".into());
    }
    let (mut done, mut errors, mut out) = (0usize, Vec::new(), Vec::new());
    for p in paths {
        let src = Path::new(p);
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        let is_dir = fs::symlink_metadata(src).map(|m| m.is_dir()).unwrap_or(false);
        if is_dir && is_inside(dest_dir, src) {
            errors.push(format!("{name}: can't copy a folder into itself"));
            continue;
        }
        let target = unique_path(dest_dir, &name, is_dir, true);
        match copy_recursive(src, &target) {
            Ok(()) => {
                done += 1;
                out.push(target.to_string_lossy().to_string());
            }
            Err(e) => {
                let _ = remove_recursive(&target);
                errors.push(io_err(src, e));
            }
        }
    }
    summarize(done, errors, out)
}

pub fn move_items(paths: &[String], dest: &str) -> Result<Value, String> {
    let dest_dir = Path::new(dest);
    if !dest_dir.is_dir() {
        return Err("Destination isn't a folder".into());
    }
    let (mut done, mut errors, mut out) = (0usize, Vec::new(), Vec::new());
    for p in paths {
        let src = Path::new(p);
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if src.parent() == Some(dest_dir) {
            out.push(p.clone());
            continue; // already there
        }
        let is_dir = fs::symlink_metadata(src).map(|m| m.is_dir()).unwrap_or(false);
        if is_dir && is_inside(dest_dir, src) {
            errors.push(format!("{name}: can't move a folder into itself"));
            continue;
        }
        let target = unique_path(dest_dir, &name, is_dir, true);
        match move_path(src, &target) {
            Ok(()) => {
                done += 1;
                out.push(target.to_string_lossy().to_string());
            }
            Err(e) => errors.push(io_err(src, e)),
        }
    }
    summarize(done, errors, out)
}

pub fn delete_items(paths: &[String]) -> Result<Value, String> {
    let (mut done, mut errors) = (0usize, Vec::new());
    for p in paths {
        let src = Path::new(p);
        match remove_recursive(src) {
            Ok(()) => {
                done += 1;
                // If this lived in the trash, drop its .trashinfo too.
                if src.parent() == Some(trash_files().as_path()) {
                    if let Some(n) = src.file_name() {
                        let _ = fs::remove_file(
                            trash_info().join(format!("{}.trashinfo", n.to_string_lossy())),
                        );
                    }
                }
            }
            Err(e) => errors.push(io_err(src, e)),
        }
    }
    summarize(done, errors, Vec::new())
}

// ───────────────────────── trash (freedesktop spec) ─────────────────────────

fn encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'.' | b'_' | b'~' | b'-' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn decode_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn now_local_iso() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

pub fn trash_items(paths: &[String]) -> Result<Value, String> {
    ensure_trash()?;
    let (files_dir, info_dir) = (trash_files(), trash_info());
    let (mut done, mut errors) = (0usize, Vec::new());
    for p in paths {
        let src = Path::new(p);
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if src.starts_with(&files_dir) {
            errors.push(format!("{name}: already in the Trash"));
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(src) else {
            errors.push(format!("{name}: No such file or directory"));
            continue;
        };
        let abs = if src.is_absolute() {
            src.to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_default().join(src)
        };

        // pick a name that is free in both files/ and info/
        let mut slot = name.clone();
        let mut n = 1u32;
        while exists_any(&files_dir.join(&slot))
            || exists_any(&info_dir.join(format!("{slot}.trashinfo")))
        {
            n += 1;
            let (stem, ext) = split_name(&name, meta.is_dir());
            slot = format!("{stem}.{n}{ext}");
        }
        let info_path = info_dir.join(format!("{slot}.trashinfo"));
        let info = format!(
            "[Trash Info]\nPath={}\nDeletionDate={}\n",
            encode_path(&abs.to_string_lossy()),
            now_local_iso()
        );
        if let Err(e) = fs::File::create(&info_path).and_then(|mut f| f.write_all(info.as_bytes())) {
            errors.push(io_err(src, e));
            continue;
        }
        match move_path(src, &files_dir.join(&slot)) {
            Ok(()) => done += 1,
            Err(e) => {
                let _ = fs::remove_file(&info_path);
                errors.push(io_err(src, e));
            }
        }
    }
    summarize(done, errors, Vec::new())
}

pub fn restore_items(paths: &[String]) -> Result<Value, String> {
    let (files_dir, info_dir) = (trash_files(), trash_info());
    let (mut done, mut errors, mut out) = (0usize, Vec::new(), Vec::new());
    for p in paths {
        let src = Path::new(p);
        let Some(slot) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if src.parent() != Some(files_dir.as_path()) {
            errors.push(format!("{slot}: not in the Trash"));
            continue;
        }
        let info_path = info_dir.join(format!("{slot}.trashinfo"));
        let orig = fs::read_to_string(&info_path).ok().and_then(|t| {
            t.lines()
                .find_map(|l| l.strip_prefix("Path=").map(|v| decode_path(v.trim())))
        });
        let Some(orig) = orig else {
            errors.push(format!("{slot}: original location unknown"));
            continue;
        };
        let orig_path = PathBuf::from(&orig);
        let (Some(parent), Some(fname)) = (
            orig_path.parent().map(|p| p.to_path_buf()),
            orig_path.file_name().map(|n| n.to_string_lossy().to_string()),
        ) else {
            errors.push(format!("{slot}: original location unknown"));
            continue;
        };
        if let Err(e) = fs::create_dir_all(&parent) {
            errors.push(io_err(&parent, e));
            continue;
        }
        let is_dir = fs::symlink_metadata(src).map(|m| m.is_dir()).unwrap_or(false);
        let target = unique_path(&parent, &fname, is_dir, false);
        match move_path(src, &target) {
            Ok(()) => {
                let _ = fs::remove_file(&info_path);
                done += 1;
                out.push(target.to_string_lossy().to_string());
            }
            Err(e) => errors.push(io_err(src, e)),
        }
    }
    summarize(done, errors, out)
}

pub fn empty_trash() -> Result<Value, String> {
    ensure_trash()?;
    let mut done = 0usize;
    let mut errors = Vec::new();
    for dir in [trash_files(), trash_info()] {
        if let Ok(rd) = fs::read_dir(&dir) {
            for item in rd.flatten() {
                match remove_recursive(&item.path()) {
                    Ok(()) => {
                        if dir == trash_files() {
                            done += 1
                        }
                    }
                    Err(e) => errors.push(io_err(&item.path(), e)),
                }
            }
        }
    }
    summarize(done, errors, Vec::new())
}

// ───────────────────────── info / preview / open ─────────────────────────

fn mode_string(mode: u32) -> String {
    let mut s = String::with_capacity(9);
    for shift in [6u32, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

fn tree_size(root: &Path) -> (u64, u64, bool) {
    // (bytes, entries, partial)
    let (mut bytes, mut count) = (0u64, 0u64);
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for item in rd.flatten() {
            count += 1;
            if count as usize > SIZE_SCAN_CAP {
                return (bytes, count, true);
            }
            let Ok(meta) = fs::symlink_metadata(item.path()) else { continue };
            if meta.is_dir() {
                stack.push(item.path());
            } else {
                bytes += meta.len();
            }
        }
    }
    (bytes, count, false)
}

fn ms(t: io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn item_info(path: &str) -> Result<Value, String> {
    let p = Path::new(path);
    let lmeta = fs::symlink_metadata(p).map_err(|e| io_err(p, e))?;
    let is_link = lmeta.file_type().is_symlink();
    let meta = if is_link { fs::metadata(p).unwrap_or_else(|_| lmeta.clone()) } else { lmeta.clone() };
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".to_string());
    let is_dir = meta.is_dir();

    let mut obj = Map::new();
    obj.insert("name".into(), json!(name));
    obj.insert("path".into(), json!(path));
    obj.insert("parent".into(), json!(parent_dir(path)));
    obj.insert("isDir".into(), json!(is_dir));
    obj.insert("kind".into(), json!(kind_of(&name, is_dir)));
    obj.insert("ext".into(), json!(ext_of(&name)));
    obj.insert("modified".into(), json!(ms(meta.modified())));
    obj.insert("accessed".into(), json!(ms(meta.accessed())));
    obj.insert("created".into(), json!(ms(meta.created())));
    obj.insert("mode".into(), json!(mode_string(meta.mode())));
    obj.insert("modeOctal".into(), json!(format!("{:03o}", meta.mode() & 0o777)));
    obj.insert("uid".into(), json!(meta.uid()));
    obj.insert("gid".into(), json!(meta.gid()));
    if is_link {
        obj.insert(
            "linkTarget".into(),
            json!(fs::read_link(p).map(|t| t.to_string_lossy().to_string()).unwrap_or_default()),
        );
    }
    if is_dir {
        let items = fs::read_dir(p).map(|r| r.count()).unwrap_or(0);
        let (bytes, _count, partial) = tree_size(p);
        obj.insert("itemCount".into(), json!(items));
        obj.insert("size".into(), json!(bytes));
        obj.insert("sizePartial".into(), json!(partial));
    } else {
        obj.insert("size".into(), json!(meta.len()));
        obj.insert("sizePartial".into(), json!(false));
    }
    Ok(Value::Object(obj))
}

/// Pixel dimensions read from the file header (no full decode).
pub fn image_size(path: &str) -> Result<Value, String> {
    match imagesize::size(path) {
        Ok(s) => Ok(json!({ "width": s.width, "height": s.height })),
        Err(_) => Err("Unknown image size".into()),
    }
}

pub fn read_text_preview(path: &str, max_bytes: usize) -> Result<Value, String> {
    let p = Path::new(path);
    let f = fs::File::open(p).map_err(|e| io_err(p, e))?;
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut buf = Vec::new();
    f.take(max_bytes as u64)
        .read_to_end(&mut buf)
        .map_err(|e| io_err(p, e))?;
    if buf.contains(&0) {
        return Err("This looks like a binary file".into());
    }
    Ok(json!({
        "text": String::from_utf8_lossy(&buf),
        "truncated": total as usize > max_bytes,
    }))
}

pub fn open_item(path: &str) -> Result<Value, String> {
    use std::process::{Command, Stdio};
    let child = Command::new("xdg-open")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match child {
        Ok(mut c) => {
            // reap it so we don't leave zombies behind
            std::thread::spawn(move || {
                let _ = c.wait();
            });
            Ok(json!({}))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Err("xdg-open isn't installed, so this can't be opened".into())
        }
        Err(e) => Err(e.to_string()),
    }
}

// ───────────────────────── folder artwork ─────────────────────────

/// Returns the SVG source for a folder style. `red` is recoloured by replacing
/// only its `#F03B3B` fills, so the white inner sheet and shading stay intact.
pub fn folder_svg(style: &str, color: &str) -> String {
    match style {
        "red" => {
            let tpl = include_str!("qml/assets/icons/folder-red.svg");
            match normalize_hex(color) {
                Some(c) => tpl.replace("fill=\"#F03B3B\"", &format!("fill=\"{c}\"")),
                None => tpl.to_string(),
            }
        }
        "vamora" => include_str!("qml/assets/icons/folder-vamora.svg").to_string(),
        _ => include_str!("qml/assets/icons/folder-yellow.svg").to_string(),
    }
}

fn normalize_hex(value: &str) -> Option<String> {
    let v = value.trim().to_ascii_lowercase();
    let hex = v.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => Some(format!("#{}{}{}{}{}{}", &hex[0..1], &hex[0..1], &hex[1..2], &hex[1..2], &hex[2..3], &hex[2..3])),
        6 => Some(format!("#{hex}")),
        _ => None,
    }
}

// ───────────────────────── preferences ─────────────────────────

fn prefs_path() -> PathBuf {
    config_home().join("vamora").join("files.json")
}

pub fn load_prefs() -> String {
    fs::read_to_string(prefs_path()).unwrap_or_else(|_| "{}".to_string())
}

pub fn save_prefs(text: &str) -> Result<Value, String> {
    // refuse anything that isn't a JSON object so we never write garbage
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Object(_)) => {}
        _ => return Err("Preferences must be a JSON object".into()),
    }
    let p = prefs_path();
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| io_err(dir, e))?;
    }
    fs::write(&p, text).map_err(|e| io_err(&p, e))?;
    Ok(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(natural_cmp("File", "file"), Ordering::Equal);
        assert_eq!(natural_cmp("a", "b"), Ordering::Less);
    }

    #[test]
    fn path_codec_roundtrip() {
        let p = "/home/a b/ä (1).txt";
        assert_eq!(decode_path(&encode_path(p)), p);
    }

    #[test]
    fn folder_tint_only_replaces_red_fills() {
        let s = folder_svg("red", "#84CC16");
        assert!(s.contains("fill=\"#84cc16\""));
        assert!(!s.contains("#F03B3B"));
        assert!(s.contains("fill=\"white\""));
        assert_eq!(folder_svg("red", "not-a-colour").matches("#F03B3B").count(), 2);
        assert_eq!(normalize_hex("#abc").as_deref(), Some("#aabbcc"));
        assert!(folder_svg("yellow", "").contains("#FED327"));
    }

    #[test]
    fn unique_names() {
        let d = std::env::temp_dir().join(format!("vfiles-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&d);
        fs::write(d.join("a.txt"), "x").unwrap();
        assert_eq!(unique_path(&d, "a.txt", false, true), d.join("a (copy).txt"));
        assert_eq!(unique_path(&d, "a.txt", false, false), d.join("a 2.txt"));
        let _ = fs::remove_dir_all(&d);
    }
}
