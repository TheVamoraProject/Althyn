//! What to show: a wallpaper path (image, `.qml` scene, `.awp` package, or a folder
//! with a `wallpaper.json`) resolved into a `Config`.

use serde::Deserialize;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// `--fit` / `fit` command override; wins over the manifest.
pub static FIT_OVERRIDE: Mutex<Option<String>> = Mutex::new(None);

pub const FITS: &[&str] = &["fill", "fit", "stretch", "center", "tile"];
pub const FORMAT: u32 = 1;
const BUILTIN_SCENES: &[(&str, &str)] = &[("edgeon", "qrc:/wp/EdgeonScene.qml")];
pub const BUILTIN_PARAMS: &str = include_str!("edgeon_params.json");
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif", "svg", "tif", "tiff"];

#[derive(Clone, Debug, Default)]
pub struct Variant {
    pub rgb: (u8, u8, u8),
    /// Art for portrait screens (same as dark/light when not shipped).
    pub dark_mobile: String,
    pub light_mobile: String,
    pub dark: String,
    pub light: String,
}

/// All image/scene fields are URLs ready for QML.
#[derive(Clone, Debug)]
pub struct Config {
    pub kind: String, // static | adaptive | dynamic
    pub name: String,
    pub dark: String,
    pub light: String,
    pub scene: String,
    pub fit: String,
    /// Optional colour shade over images: accent at `shade`, plus black at
    /// `dark_shade` in dark mode. 0 = exact image (default).
    pub shade: f64,
    pub dark_shade: f64,
    /// Parameter definitions (JSON array text) for dynamic wallpapers.
    pub params: String,
    /// (param id, value): the accent colour only changes the picture when that param has that value.
    /// None = the accent always matters (default for third-party scenes).
    pub accent_rule: Option<(String, String)>,
    pub variants: Vec<Variant>,
    /// Flat (landscape, portrait) art that gets tinted with a custom colour.
    pub custom: Option<(String, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            kind: "static".into(),
            name: String::new(),
            dark: String::new(),
            light: String::new(),
            scene: String::new(),
            fit: "fill".into(),
            shade: 0.0,
            dark_shade: 0.0,
            params: "[]".into(),
            accent_rule: None,
            variants: Vec::new(),
            custom: None,
        }
    }
}

#[derive(Deserialize)]
struct Manifest {
    format: Option<u32>,
    #[serde(rename = "type")]
    kind: Option<String>,
    name: Option<String>,
    image: Option<String>,
    dark: Option<String>,
    light: Option<String>,
    scene: Option<String>,
    fit: Option<String>,
    shade: Option<ManifestShade>,
    params: Option<serde_json::Value>,
    accent_param: Option<ManifestAccentParam>,
    #[serde(default)]
    accent_variants: Vec<ManifestVariant>,
    custom: Option<ManifestCustom>,
}

#[derive(Deserialize)]
struct ManifestAccentParam {
    id: String,
    value: String,
}

#[derive(Deserialize)]
struct ManifestShade {
    accent: Option<f64>,
    dark_black: Option<f64>,
}

#[derive(Deserialize)]
struct ManifestVariant {
    accent: String,
    image: Option<String>,
    dark: Option<String>,
    light: Option<String>,
    dark_mobile: Option<String>,
    light_mobile: Option<String>,
}

#[derive(Deserialize)]
struct ManifestCustom {
    image: String,
    image_mobile: Option<String>,
}

impl Config {
    /// The accent to tint the flat art with, when no shipped variant is close to it.
    pub fn tint<'a>(&self, accent: &'a str) -> Option<&'a str> {
        let rgb = parse_hex(accent)?;
        (self.custom.is_some() && !self.variants.iter().any(|v| dist(v.rgb, rgb) <= 2000)).then_some(accent)
    }

    /// Image URL for the current mode/accent (nearest accent variant wins).
    pub fn pick(&self, dark: bool, accent: &str, portrait: bool) -> String {
        if let (Some(_), Some((wide, tall))) = (self.tint(accent), &self.custom) {
            return if portrait { tall.clone() } else { wide.clone() };
        }
        let base = if dark { &self.dark } else { &self.light };
        let Some(rgb) = parse_hex(accent) else { return base.clone() };
        self.variants
            .iter()
            .min_by_key(|v| dist(v.rgb, rgb))
            .map(|v| match (portrait, dark) {
                (false, false) => v.light.clone(),
                (false, true) => v.dark.clone(),
                (true, false) => v.light_mobile.clone(),
                (true, true) => v.dark_mobile.clone(),
            })
            .unwrap_or_else(|| base.clone())
    }
}

fn dist(a: (u8, u8, u8), b: (u8, u8, u8)) -> i32 {
    let d = |x: u8, y: u8| (x as i32 - y as i32).pow(2);
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim().strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

pub fn expand(arg: &str) -> PathBuf {
    if let Some(rest) = arg.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(arg)
}

/// Absolute path string when it exists, else the argument unchanged (built-in names).
pub fn absolute(arg: &str) -> String {
    expand(arg)
        .canonicalize()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| arg.to_string())
}

pub fn file_url(p: &Path) -> String {
    let mut s = String::from("file://");
    for ch in p.to_string_lossy().chars() {
        match ch {
            ' ' => s.push_str("%20"),
            '%' => s.push_str("%25"),
            '#' => s.push_str("%23"),
            '?' => s.push_str("%3F"),
            c => s.push(c),
        }
    }
    s
}

pub fn load(arg: &str) -> Result<Config, String> {
    let path = expand(arg);
    if !path.exists() {
        // "shapes" was this wallpaper's working name
        let arg = if arg == "shapes" { "edgeon" } else { arg };
        if let Some((name, url)) = BUILTIN_SCENES.iter().find(|(n, _)| *n == arg) {
            return Ok(Config {
                kind: "dynamic".into(),
                name: "Edgeon".into(),
                scene: (*url).into(),
                params: BUILTIN_PARAMS.into(),
                accent_rule: Some(("palette".into(), "system".into())),
                ..Config::default()
            });
        }
        if let Some(e) = crate::library::resolve(arg) {
            return load(&e.path);
        }
        return Err(format!("not found: {arg} (not a file, built-in, or installed wallpaper id)"));
    }
    let path = path.canonicalize().map_err(|e| format!("{arg}: {e}"))?;
    if path.is_dir() {
        return load_manifest(&path.join("wallpaper.json"));
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "awp" => {
            let dir = unpack(&path)?;
            load_manifest(&package_root(&dir)?.join("wallpaper.json"))
        }
        "qml" => Ok(Config {
            kind: "dynamic".into(),
            name: file_stem(&path),
            scene: file_url(&path),
            ..Config::default()
        }),
        "json" => load_manifest(&path),
        e if IMAGE_EXTS.contains(&e) => {
            let url = file_url(&path);
            Ok(Config { name: file_stem(&path), dark: url.clone(), light: url, ..Config::default() })
        }
        _ => Err(format!("unsupported file type: {}", path.display())),
    }
}

fn file_stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

fn rel(dir: &Path, s: &str) -> Result<String, String> {
    let p = dir.join(s);
    if !p.is_file() {
        return Err(format!("missing file: {}", p.display()));
    }
    Ok(file_url(&p))
}

fn opt_rel(dir: &Path, s: &Option<String>) -> Result<Option<String>, String> {
    s.as_deref().map(|s| rel(dir, s)).transpose()
}

pub(crate) fn load_manifest(file: &Path) -> Result<Config, String> {
    let dir = file.parent().ok_or("bad manifest path")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let m: Manifest = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;

    if m.format.unwrap_or(FORMAT) > FORMAT {
        return Err(format!("wallpaper format {} is newer than this althyn-wp ({FORMAT})", m.format.unwrap_or(0)));
    }
    let base = opt_rel(dir, &m.image)?;
    let dark = opt_rel(dir, &m.dark)?.or(base.clone());
    let light = opt_rel(dir, &m.light)?.or(base);
    let scene = opt_rel(dir, &m.scene)?;
    let (dark, light) = match (dark, light) {
        (Some(d), Some(l)) => (d, l),
        (Some(d), None) => (d.clone(), d),
        (None, Some(l)) => (l.clone(), l),
        (None, None) => (String::new(), String::new()),
    };

    let mut variants = Vec::new();
    for v in &m.accent_variants {
        let rgb = parse_hex(&v.accent).ok_or(format!("bad accent in variants: {}", v.accent))?;
        let any = opt_rel(dir, &v.image)?;
        let d = opt_rel(dir, &v.dark)?.or(any.clone()).unwrap_or(dark.clone());
        let l = opt_rel(dir, &v.light)?.or(any).unwrap_or(light.clone());
        variants.push(Variant {
            rgb,
            dark_mobile: opt_rel(dir, &v.dark_mobile)?.unwrap_or(d.clone()),
            light_mobile: opt_rel(dir, &v.light_mobile)?.unwrap_or(l.clone()),
            dark: d,
            light: l,
        });
    }

    let kind = match m.kind.as_deref() {
        Some(k @ ("static" | "adaptive" | "dynamic")) => k.to_string(),
        Some(other) => return Err(format!("unknown wallpaper type: {other}")),
        None if scene.is_some() => "dynamic".into(),
        None if m.dark.is_some() || m.light.is_some() || !variants.is_empty() => "adaptive".into(),
        None => "static".into(),
    };
    let scene_is_builtin = scene.is_none();
    let scene = match (kind.as_str(), scene) {
        ("dynamic", None) => "qrc:/wp/EdgeonScene.qml".to_string(),
        (_, s) => s.unwrap_or_default(),
    };
    if kind != "dynamic" && dark.is_empty() {
        return Err("manifest has no image".into());
    }
    let fit = m.fit.unwrap_or_else(|| "fill".into());
    if !FITS.contains(&fit.as_str()) {
        return Err(format!("bad fit: {fit}"));
    }
    let params = match m.params {
        Some(v) if v.is_array() => v.to_string(),
        Some(_) => return Err("params must be an array".into()),
        None if kind == "dynamic" && scene_is_builtin => BUILTIN_PARAMS.to_string(),
        None => "[]".into(),
    };
    Ok(Config {
        kind,
        name: m.name.unwrap_or_else(|| file_stem(dir)),
        dark,
        light,
        scene,
        fit,
        shade: m.shade.as_ref().and_then(|s| s.accent).unwrap_or(0.0).clamp(0.0, 1.0),
        dark_shade: m.shade.as_ref().and_then(|s| s.dark_black).unwrap_or(0.0).clamp(0.0, 1.0),
        params,
        accent_rule: m.accent_param.map(|a| (a.id, a.value)),
        variants,
        custom: match &m.custom {
            Some(c) => {
                let wide = rel(dir, &c.image)?;
                let tall = opt_rel(dir, &c.image_mobile)?.unwrap_or(wide.clone());
                Some((wide, tall))
            }
            None => None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex() {
        assert_eq!(parse_hex("#2563eb"), Some((0x25, 0x63, 0xeb)));
        assert_eq!(parse_hex("2563eb"), None);
        assert_eq!(parse_hex("#fff"), None);
    }

    #[test]
    fn nearest_variant() {
        let c = Config {
            dark: "d".into(),
            light: "l".into(),
            variants: vec![
                Variant { dark_mobile: String::new(), light_mobile: String::new(), rgb: (255, 0, 0), dark: "red-d".into(), light: "red-l".into() },
                Variant { dark_mobile: String::new(), light_mobile: String::new(), rgb: (0, 0, 255), dark: "blue-d".into(), light: "blue-l".into() },
            ],
            ..Config::default()
        };
        assert_eq!(c.pick(true, "#ee1111", false), "red-d");
        assert_eq!(c.pick(false, "#2563eb", false), "blue-l");
        assert_eq!(c.pick(true, "garbage", false), "d");
    }

    #[test]
    fn builtin() {
        assert_eq!(load("edgeon").unwrap().kind, "dynamic");
        assert!(load("edgeon").unwrap().params.contains("palette"));
        assert!(load("/no/such/file.png").is_err());
    }
}

// ---- .awp packages: a zip with wallpaper.json at its root --------------------

const MAX_FILES: usize = 2000;
const MAX_BYTES: u64 = 256 * 1024 * 1024;

pub(crate) fn cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(|| "/tmp".into())
        .join("althyn-wp")
}

/// Extracts a `.awp` into the cache (once per file version) and returns the folder.
pub(crate) fn unpack(file: &Path) -> Result<PathBuf, String> {
    let meta = fs::metadata(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    file.hash(&mut h);
    meta.len().hash(&mut h);
    meta.modified().ok().hash(&mut h);
    let dir = cache_dir().join(format!("{:016x}", h.finish()));
    if dir.join(".done").exists() {
        return Ok(dir);
    }
    let _ = fs::remove_dir_all(&dir);
    let mut zip = zip::ZipArchive::new(fs::File::open(file).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: not a valid .awp ({e})", file.display()))?;
    if zip.len() > MAX_FILES {
        return Err("package has too many files".into());
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let rel = f.enclosed_name().ok_or("package contains an unsafe path")?;
        let out = dir.join(rel);
        if f.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        total += f.size();
        if total > MAX_BYTES {
            return Err("package is too large (256 MB limit)".into());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut dst = fs::File::create(&out).map_err(|e| e.to_string())?;
        io::copy(&mut f.by_ref().take(MAX_BYTES), &mut dst).map_err(|e| e.to_string())?;
    }
    fs::write(dir.join(".done"), b"").map_err(|e| e.to_string())?;
    Ok(dir)
}

/// The folder holding wallpaper.json: the root, or the single top-level folder
/// (people often zip the folder itself).
fn package_root(dir: &Path) -> Result<PathBuf, String> {
    if dir.join("wallpaper.json").is_file() {
        return Ok(dir.to_path_buf());
    }
    let subs: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join("wallpaper.json").is_file())
        .collect();
    match subs.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err("package has no wallpaper.json (if this is a wallpaper pack, install it: althyn-wp install <file>)".into()),
    }
}

/// `althyn-wp pack <folder> [out.awp]`: validates the folder, then zips it.
pub fn pack(folder: &str, out: Option<&str>) -> Result<PathBuf, String> {
    let dir = expand(folder).canonicalize().map_err(|e| format!("{folder}: {e}"))?;
    if !dir.is_dir() {
        return Err(format!("{folder} is not a folder"));
    }
    let cfg = load_manifest(&dir.join("wallpaper.json"))?;
    let out = match out {
        Some(o) => expand(o),
        None => dir.with_extension("awp"),
    };
    let mut files = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() { stack.push(p) } else { files.push(p) }
        }
    }
    files.sort();
    let mut w = zip::ZipWriter::new(fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for p in files {
        let name = p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/");
        w.start_file(name, opt).map_err(|e| e.to_string())?;
        io::copy(&mut fs::File::open(&p).map_err(|e| e.to_string())?, &mut w).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?;
    println!("packed {} ({}, \"{}\")", out.display(), cfg.kind, cfg.name);
    Ok(out)
}
