//! Thumbnails and rich previews.
//!
//! Generation order for a file:
//!   1. built-ins: ffmpeg (video frame / audio cover art), pdftoppm (PDF page),
//!      embedded thumbnails inside OpenDocument / OOXML zips
//!   2. any installed freedesktop `.thumbnailer` entry matching the MIME type
//! Results are cached in `$XDG_CACHE_HOME/althyn-files/thumbs`, keyed by
//! path + mtime + size + page, so edits invalidate automatically. A `.none`
//! marker records "can't thumbnail this" so we don't retry every time.
//! Every external tool is optional: a missing one just means no thumbnail.

use crate::fsops;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant, SystemTime};

// ───────────────────────── cache ─────────────────────────

fn cache_dir() -> PathBuf {
    let base = match std::env::var_os("XDG_CACHE_HOME") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => fsops::home().join(".cache"),
    };
    base.join("althyn-files").join("thumbs")
}

fn key_for(path: &str, size: u32, page: u32) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let s = format!("{path}\0{mtime}\0{}\0{size}\0{page}", meta.len());
    Some(format!("{:x}", md5::compute(s.as_bytes())))
}

/// "" = not generated yet, "none" = can't be thumbnailed, otherwise the cache file.
pub fn cached(path: &str, size: u32, page: u32) -> String {
    let Some(key) = key_for(path, size, page) else {
        return "none".into();
    };
    let dir = cache_dir();
    for ext in ["png", "jpg"] {
        let p = dir.join(format!("{key}.{ext}"));
        if p.exists() {
            return p.to_string_lossy().to_string();
        }
    }
    if dir.join(format!("{key}.none")).exists() {
        return "none".into();
    }
    String::new()
}

fn prune_old_cache() {
    let dir = cache_dir();
    let Ok(rd) = fs::read_dir(&dir) else { return };
    let cutoff = SystemTime::now() - Duration::from_secs(90 * 24 * 3600);
    for e in rd.flatten() {
        if let Ok(m) = e.metadata() {
            if m.modified().map(|t| t < cutoff).unwrap_or(false) {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

// ───────────────────────── process helpers ─────────────────────────

fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return if p.exists() { Some(p) } else { None };
    }
    let path = std::env::var_os("PATH")?;
    for d in std::env::split_paths(&path) {
        let c = d.join(name);
        if c.is_file() {
            return Some(c);
        }
    }
    None
}

/// Run quietly; kill after `secs`. True on exit status 0.
fn run_ok(cmd: &mut Command, secs: u64) -> bool {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else { return false };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => return st.success(),
            Ok(None) => {
                if start.elapsed() > Duration::from_secs(secs) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => return false,
        }
    }
}

fn non_empty(p: &Path) -> bool {
    fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false)
}

// ───────────────────────── built-in generators ─────────────────────────

fn probe_duration(path: &str) -> f64 {
    Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok())
        .unwrap_or(0.0)
}

fn ffmpeg_frame(path: &str, out: &Path, size: u32, seek: f64) -> bool {
    let scale = format!("scale='if(gt(iw,ih),min({size},iw),-2)':'if(gt(iw,ih),-2,min({size},ih))'");
    run_ok(
        Command::new("ffmpeg").args([
            "-v", "error", "-y", "-ss", &format!("{seek:.2}"), "-i", path, "-frames:v", "1", "-vf",
            &scale,
        ]).arg(out),
        20,
    ) && non_empty(out)
}

fn ffmpeg_video(path: &str, out: &Path, size: u32) -> bool {
    let dur = probe_duration(path);
    let seek = if dur > 4.0 { (dur * 0.1).min(30.0) } else { 0.0 };
    ffmpeg_frame(path, out, size, seek) || (seek > 0.0 && ffmpeg_frame(path, out, size, 0.0))
}

fn ffmpeg_cover(path: &str, out: &Path, size: u32) -> bool {
    let scale = format!("scale='if(gt(iw,ih),min({size},iw),-2)':'if(gt(iw,ih),-2,min({size},ih))'");
    run_ok(
        Command::new("ffmpeg").args([
            "-v", "error", "-y", "-i", path, "-an", "-frames:v", "1", "-vf", &scale,
        ]).arg(out),
        15,
    ) && non_empty(out)
}

fn pdftoppm(path: &str, base: &Path, size: u32, page: u32) -> bool {
    let p = page.max(1).to_string();
    run_ok(
        Command::new("pdftoppm")
            .args(["-png", "-f", &p, "-l", &p, "-singlefile", "-scale-to", &size.to_string(), path])
            .arg(base),
        25,
    )
}

fn zip_thumb(path: &str, base: &Path) -> Option<PathBuf> {
    let f = fs::File::open(path).ok()?;
    let mut z = zip::ZipArchive::new(f).ok()?;
    for name in [
        "Thumbnails/thumbnail.png",
        "docProps/thumbnail.jpeg",
        "docProps/thumbnail.jpg",
        "docProps/thumbnail.png",
    ] {
        if let Ok(mut e) = z.by_name(name) {
            let mut buf = Vec::new();
            if e.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                let ext = if name.ends_with("png") { "png" } else { "jpg" };
                let out = base.with_extension(ext);
                if fs::write(&out, &buf).is_ok() {
                    return Some(out);
                }
            }
        }
    }
    None
}

// ───────────────────────── system thumbnailers ─────────────────────────

struct Thumbnailer {
    try_exec: Option<String>,
    exec: String,
    mimes: Vec<String>,
}

fn data_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    match std::env::var_os("XDG_DATA_HOME") {
        Some(p) if !p.is_empty() => v.push(PathBuf::from(p)),
        _ => v.push(fsops::home().join(".local/share")),
    }
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let dirs = if dirs.is_empty() { "/usr/local/share:/usr/share".to_string() } else { dirs };
    for d in dirs.split(':').filter(|d| !d.is_empty()) {
        v.push(PathBuf::from(d));
    }
    v
}

fn thumbnailers() -> &'static Vec<Thumbnailer> {
    static T: OnceLock<Vec<Thumbnailer>> = OnceLock::new();
    T.get_or_init(|| {
        let mut out = Vec::new();
        for d in data_dirs() {
            let Ok(rd) = fs::read_dir(d.join("thumbnailers")) else { continue };
            for e in rd.flatten() {
                if e.path().extension().map(|x| x != "thumbnailer").unwrap_or(true) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(e.path()) else { continue };
                let (mut try_exec, mut exec, mut mimes) = (None, String::new(), Vec::new());
                for line in text.lines() {
                    let line = line.trim();
                    if let Some(v) = line.strip_prefix("TryExec=") {
                        try_exec = Some(v.trim().to_string());
                    } else if let Some(v) = line.strip_prefix("Exec=") {
                        exec = v.trim().to_string();
                    } else if let Some(v) = line.strip_prefix("MimeType=") {
                        mimes = v.split(';').filter(|m| !m.is_empty()).map(|m| m.to_string()).collect();
                    }
                }
                if !exec.is_empty() && !mimes.is_empty() {
                    out.push(Thumbnailer { try_exec, exec, mimes });
                }
            }
        }
        out
    })
}

fn mime_map() -> &'static HashMap<String, String> {
    static M: OnceLock<HashMap<String, String>> = OnceLock::new();
    M.get_or_init(|| {
        let mut m = HashMap::new();
        for (e, mt) in [
            ("pdf", "application/pdf"), ("epub", "application/epub+zip"), ("doc", "application/msword"),
            ("rtf", "application/rtf"), ("ttf", "font/ttf"), ("otf", "font/otf"),
        ] {
            m.insert(e.to_string(), mt.to_string());
        }
        for d in data_dirs() {
            let Ok(text) = fs::read_to_string(d.join("mime/globs2")) else { continue };
            for line in text.lines() {
                if line.starts_with('#') {
                    continue;
                }
                let parts: Vec<&str> = line.splitn(3, ':').collect();
                if parts.len() < 3 {
                    continue;
                }
                if let Some(ext) = parts[2].strip_prefix("*.") {
                    if !ext.contains(|c| c == '*' || c == '?' || c == '[' || c == '.') {
                        m.entry(ext.to_lowercase()).or_insert_with(|| parts[1].to_string());
                    }
                }
            }
        }
        m
    })
}

fn subst(arg: &str, path: &str, out: &Path, size: u32) -> String {
    let mut r = String::new();
    let mut it = arg.chars().peekable();
    while let Some(c) = it.next() {
        if c != '%' {
            r.push(c);
            continue;
        }
        match it.next() {
            Some('i') => r.push_str(path),
            Some('u') => r.push_str(&format!("file://{path}")),
            Some('o') => r.push_str(&out.to_string_lossy()),
            Some('s') => r.push_str(&size.to_string()),
            Some('%') => r.push('%'),
            Some(o) => {
                r.push('%');
                r.push(o);
            }
            None => r.push('%'),
        }
    }
    r
}

fn system_thumbnail(path: &str, ext: &str, out: &Path, size: u32) -> bool {
    let Some(mime) = mime_map().get(ext) else { return false };
    for t in thumbnailers() {
        if !t.mimes.iter().any(|m| m == mime) {
            continue;
        }
        if let Some(te) = &t.try_exec {
            if which(te).is_none() {
                continue;
            }
        }
        let toks: Vec<&str> = t.exec.split_whitespace().collect();
        if toks.is_empty() {
            continue;
        }
        let prog = subst(toks[0], path, out, size);
        if which(&prog).is_none() {
            continue;
        }
        let args: Vec<String> = toks[1..].iter().map(|a| subst(a, path, out, size)).collect();
        if run_ok(Command::new(prog).args(args), 20) && non_empty(out) {
            return true;
        }
    }
    false
}

// ───────────────────────── generation + worker pool ─────────────────────────

fn generate(path: &str, size: u32, page: u32, base: &Path) -> Option<PathBuf> {
    let name = Path::new(path).file_name()?.to_string_lossy().to_string();
    let kind = fsops::kind_of(&name, false);
    let ext = fsops::ext_of(&name);
    let png = base.with_extension("png");

    if kind == "video" && ffmpeg_video(path, &png, size) {
        return Some(png);
    }
    if kind == "audio" && ffmpeg_cover(path, &png, size) {
        return Some(png);
    }
    if ext == "pdf" && pdftoppm(path, base, size, page) && non_empty(&png) {
        return Some(png);
    }
    if matches!(ext.as_str(), "odt" | "ods" | "odp" | "odg" | "docx" | "xlsx" | "pptx") {
        if let Some(p) = zip_thumb(path, base) {
            return Some(p);
        }
    }
    if system_thumbnail(path, &ext, &png, size) {
        return Some(png);
    }
    None
}

fn process(path: &str, size: u32, page: u32) -> String {
    let c = cached(path, size, page);
    if !c.is_empty() {
        return if c == "none" { String::new() } else { c };
    }
    let Some(key) = key_for(path, size, page) else { return String::new() };
    let dir = cache_dir();
    let _ = fs::create_dir_all(&dir);
    let base = dir.join(&key);
    match generate(path, size, page, &base) {
        Some(p) => p.to_string_lossy().to_string(),
        None => {
            let _ = fs::write(dir.join(format!("{key}.none")), b"");
            String::new()
        }
    }
}

struct Job {
    path: String,
    size: u32,
    page: u32,
    done: Box<dyn FnOnce(String) + Send>,
}

static TX: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
static INFLIGHT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

/// Queue a thumbnail/page render; `done` gets the cache file ("" = none).
pub fn submit(path: String, size: u32, page: u32, done: impl FnOnce(String) + Send + 'static) {
    let inflight = INFLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    let tag = format!("{path}\0{size}\0{page}");
    {
        let mut g = inflight.lock().unwrap();
        if !g.insert(tag) {
            return; // already queued; its signal reaches every listener
        }
    }
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..3 {
            let rx = rx.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let g = rx.lock().unwrap();
                    g.recv()
                };
                let Ok(job) = job else { break };
                let out = process(&job.path, job.size, job.page);
                if let Some(m) = INFLIGHT.get() {
                    m.lock().unwrap().remove(&format!("{}\0{}\0{}", job.path, job.size, job.page));
                }
                (job.done)(out);
            });
        }
        std::thread::spawn(prune_old_cache);
        Mutex::new(tx)
    });
    let _ = tx.lock().unwrap().send(Job { path, size, page, done: Box::new(done) });
}

// ───────────────────────── metadata for previews ─────────────────────────

fn tag(v: &Value, key: &str) -> Option<String> {
    let tags = v.get("tags")?.as_object()?;
    tags.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .and_then(|(_, val)| val.as_str())
        .map(|s| s.to_string())
}

pub fn media_info(path: &str) -> Result<Value, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams", path])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| "ffprobe isn't installed".to_string())?;
    if !out.status.success() {
        return Err("Can't read this media file".into());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let fmt = v.get("format").cloned().unwrap_or(Value::Null);
    let duration = fmt
        .get("duration")
        .and_then(|d| d.as_str())
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(0.0);
    let streams = v.get("streams").and_then(|s| s.as_array()).cloned().unwrap_or_default();
    let (mut width, mut height, mut vcodec, mut acodec, mut has_video) = (0u64, 0u64, String::new(), String::new(), false);
    let (mut channels, mut rate) = (0u64, String::new());
    for s in &streams {
        let kind = s.get("codec_type").and_then(|k| k.as_str()).unwrap_or("");
        let cover = s.pointer("/disposition/attached_pic").and_then(|a| a.as_i64()) == Some(1);
        if kind == "video" && !cover && !has_video {
            has_video = true;
            width = s.get("width").and_then(|x| x.as_u64()).unwrap_or(0);
            height = s.get("height").and_then(|x| x.as_u64()).unwrap_or(0);
            vcodec = s.get("codec_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
        } else if kind == "audio" && acodec.is_empty() {
            acodec = s.get("codec_name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            channels = s.get("channels").and_then(|x| x.as_u64()).unwrap_or(0);
            rate = s.get("sample_rate").and_then(|x| x.as_str()).unwrap_or("").to_string();
        }
    }
    Ok(json!({
        "duration": duration,
        "hasVideo": has_video,
        "width": width, "height": height,
        "vcodec": vcodec, "acodec": acodec,
        "channels": channels, "sampleRate": rate,
        "title": tag(&fmt, "title"), "artist": tag(&fmt, "artist"),
        "album": tag(&fmt, "album"), "year": tag(&fmt, "date"),
    }))
}

pub fn pdf_pages(path: &str) -> Result<Value, String> {
    if let Ok(o) = Command::new("pdfinfo").arg(path).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        for line in String::from_utf8_lossy(&o.stdout).lines() {
            if let Some(n) = line.strip_prefix("Pages:") {
                if let Ok(n) = n.trim().parse::<u32>() {
                    return Ok(json!({ "pages": n.max(1) }));
                }
            }
        }
    }
    // crude fallback: count page objects
    let mut buf = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(60 * 1024 * 1024).read_to_end(&mut buf))
        .map_err(|e| e.to_string())?;
    let (mut n, mut i) = (0u32, 0usize);
    for needle in [&b"/Type /Page"[..], &b"/Type/Page"[..]] {
        i = 0;
        while let Some(pos) = buf[i..].windows(needle.len()).position(|w| w == needle) {
            let end = i + pos + needle.len();
            if buf.get(end) != Some(&b's') {
                n += 1;
            }
            i = end;
        }
        if n > 0 {
            break;
        }
    }
    let _ = i;
    Ok(json!({ "pages": n.max(1) }))
}

pub fn archive_list(path: &str) -> Result<Value, String> {
    const MAX: usize = 300;
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut entries: Vec<Value> = Vec::new();
    let mut total = 0usize;
    if matches!(ext.as_str(), "zip" | "jar" | "apk") {
        let f = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(f).map_err(|_| "Can't read this archive".to_string())?;
        total = z.len();
        for i in 0..z.len().min(MAX) {
            if let Ok(e) = z.by_index(i) {
                entries.push(json!({ "name": e.name(), "size": e.size(), "isDir": e.is_dir() }));
            }
        }
    } else if matches!(ext.as_str(), "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst") {
        let out = Command::new("tar")
            .args(["-tvf", path])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|_| "tar isn't installed".to_string())?;
        if !out.status.success() {
            return Err("Can't list this archive".into());
        }
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            total += 1;
            if entries.len() >= MAX {
                continue;
            }
            let rest: Vec<&str> = line.split_whitespace().collect();
            if rest.len() >= 6 {
                let name = rest[5..].join(" ");
                let size = rest[2].parse::<u64>().unwrap_or(0);
                let is_dir = rest[0].starts_with('d');
                entries.push(json!({ "name": name, "size": size, "isDir": is_dir }));
            }
        }
    } else {
        return Err("Listing this archive type isn't supported".into());
    }
    Ok(json!({ "entries": entries, "total": total, "truncated": total > entries.len() }))
}
