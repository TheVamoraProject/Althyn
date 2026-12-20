//! Every installed app as one list, whatever installed it. Each source is asked for its own
//! package list, the way a package manager does it, so no .desktop file is involved:
//!   - deb:     dpkg's database (`dpkg-query`), only what the user installed (`apt-mark showmanual`),
//!              without libraries, headers, docs, kernels and other non-apps
//!   - flatpak: `flatpak list --app`
//!   - vpk:     Mosaic's registry (`mosaic --json list app`)
//!   - android: Waydroid (`waydroid app list`, needs the Waydroid session to be running)
//!
//! Icons are looked up by package name in the icon folders; an app without one gets none and
//! the page shows a placeholder.
//!
//! The scan runs on its own thread (`start` / `result`) so the Settings window never freezes.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    /// deb package, Flatpak app id, Mosaic package id or Android package name.
    pub package: String,
    /// "deb", "flatpak", "android" or "vpk".
    pub kind: &'static str,
    /// file:// URL of the icon, "" when none was found.
    pub icon: String,
    /// Full-bleed square icon that the shell rounds itself (Mosaic apps).
    pub round: bool,
    /// Tile colour (#RRGGBB) from the app's `BGColor=`, "" for the default (white).
    pub bg: String,
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("timeout")
        .arg("10")
        .arg(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

// ── parsers (pure, unit-tested) ─────────────────────────────────────────────

/// `dpkg-query -W -f '${Package}\t${Section}\t${Status}\n'` -> installed packages that are apps.
pub fn parse_dpkg(text: &str, manual: &HashSet<String>) -> Vec<String> {
    const NOT_APPS: [&str; 9] = ["libs", "oldlibs", "libdevel", "doc", "debug", "kernel", "metapackages", "localization", "admin"];
    const NOT_APP_NAMES: [&str; 6] = ["linux-image", "linux-headers", "linux-modules", "firmware-", "task-", "build-essential"];
    text.lines()
        .filter_map(|l| {
            let mut c = l.split('\t');
            let (pkg, section, status) = (c.next()?.trim(), c.next()?.trim(), c.next()?.trim());
            let section = section.rsplit('/').next().unwrap_or(section); // "contrib/games" -> "games"
            let bad = pkg.is_empty()
                || !status.ends_with("installed")
                || status.contains("not-installed")
                || NOT_APPS.contains(&section)
                || pkg.starts_with("lib")
                || pkg.ends_with("-dev")
                || pkg.ends_with("-dbg")
                || pkg.ends_with("-doc")
                || pkg.ends_with("-data")
                || NOT_APP_NAMES.iter().any(|p| pkg.starts_with(p))
                || (!manual.is_empty() && !manual.contains(pkg));
            (!bad).then(|| pkg.to_string())
        })
        .collect()
}

/// `flatpak list --app --columns=application,name` -> (app id, name).
pub fn parse_flatpak(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (id, name) = l.split_once('\t')?;
            let (id, name) = (id.trim(), name.trim());
            (!id.is_empty() && id != "Application ID" && id.contains('.')).then(|| (id.to_string(), name.to_string()))
        })
        .collect()
}

/// `waydroid app list`:  "Name: Maps\npackageName: com.x.maps\ncategories:\n\t..." -> (package, name).
pub fn parse_waydroid(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut name = String::new();
    for l in text.lines() {
        if let Some(n) = l.strip_prefix("Name:") {
            name = n.trim().to_string();
        } else if let Some(p) = l.strip_prefix("packageName:") {
            let p = p.trim();
            if !p.is_empty() {
                out.push((p.to_string(), if name.is_empty() { p.to_string() } else { name.clone() }));
            }
            name.clear();
        }
    }
    out
}

fn json_unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some(o) => out.push(o), // \" \\ \/
            None => {}
        }
    }
    out
}

/// The string value of a `"key": "value"` line of pretty-printed JSON; None for `null`.
fn json_line_value(line: &str, key: &str) -> Option<String> {
    let rest = line.trim().strip_prefix(&format!("\"{key}\":"))?.trim();
    let rest = rest.strip_prefix('"')?;
    let end = rest.trim_end_matches(',').strip_suffix('"')?;
    Some(json_unescape(end))
}

/// `mosaic --json list app` (pretty-printed: one key per line) -> (package id, name).
pub fn parse_mosaic(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut cur: Option<(String, String)> = None;
    for l in text.lines() {
        if let Some(p) = json_line_value(l, "package") {
            if let Some(done) = cur.take() {
                out.push(done);
            }
            cur = Some((p, String::new()));
        } else if let Some(n) = json_line_value(l, "name") {
            if let Some(c) = cur.as_mut() {
                c.1 = n;
            }
        }
    }
    out.extend(cur);
    for e in out.iter_mut() {
        if e.1.is_empty() {
            e.1 = e.0.rsplit('.').next().unwrap_or(&e.0).to_string();
        }
    }
    out
}

/// "firefox-esr" -> "Firefox esr": Debian has no display name, so this is the best we have.
pub fn pretty_deb_name(pkg: &str) -> String {
    let spaced = pkg.replace(['-', '_'], " ");
    let mut c = spaced.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ── customisation through .desktop files ───────────────────────────────────
//
// Which apps exist comes from the package managers. A .desktop file is only read for what the
// user may have edited in it: `BGColor=` (tile colour) and `Icon=` (icon override).

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Custom {
    pub icon: String,
    pub bg: String,
}

fn valid_color(c: &str) -> bool {
    let h = c.strip_prefix('#').unwrap_or("");
    (h.len() == 6 || h.len() == 3) && h.chars().all(|x| x.is_ascii_hexdigit())
}

/// (keys this file answers to, what it customises). Keys: the file name without ".desktop",
/// `VamoraPackage=`, `X-Flatpak=`, and the program in `Exec=` (e.g. "waydroid app launch <pkg>"
/// answers to <pkg>).
pub fn parse_custom(stem: &str, text: &str) -> (Vec<String>, Custom) {
    let mut keys = vec![stem.to_string()];
    let mut c = Custom::default();
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line == "[Desktop Entry]" {
            inside = true;
            continue;
        }
        if line.starts_with('[') && inside {
            break;
        }
        if !inside || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim();
        match k.trim() {
            "Icon" if c.icon.is_empty() => c.icon = v.to_string(),
            "BGColor" if c.bg.is_empty() && valid_color(v) => c.bg = v.to_string(),
            "VamoraPackage" | "X-Flatpak" if !v.is_empty() => keys.push(v.to_string()),
            "Exec" => {
                if let Some(p) = waydroid_package(v) {
                    keys.push(p);
                } else if let Some(bin) = v.split_whitespace().next() {
                    keys.push(bin.rsplit('/').next().unwrap_or(bin).trim_matches('"').to_string());
                }
            }
            _ => {}
        }
    }
    (keys, c)
}

/// "waydroid app launch com.example.app" -> "com.example.app"
pub fn waydroid_package(exec: &str) -> Option<String> {
    let words: Vec<&str> = exec.split_whitespace().collect();
    let at = words.windows(3).position(|w| {
        w[0].rsplit('/').next() == Some("waydroid") && w[1] == "app" && w[2] == "launch"
    })?;
    words.get(at + 3).map(|p| p.trim_matches('"').to_string()).filter(|p| !p.is_empty())
}

/// package / app id -> customisation, from every applications folder (the user's own wins).
fn custom_index(dirs: &[PathBuf]) -> std::collections::HashMap<String, Custom> {
    let mut map = std::collections::HashMap::new();
    for base in dirs {
        let Ok(rd) = fs::read_dir(base.join("applications")) else { continue };
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("desktop")).collect();
        files.sort();
        for p in files {
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let Ok(text) = fs::read_to_string(&p) else { continue };
            let (keys, c) = parse_custom(&stem, &text);
            for k in keys {
                map.entry(k).or_insert_with(|| c.clone());
            }
            // Waydroid names its entries "waydroid.<package>.desktop".
            if let Some(pkg) = stem.strip_prefix("waydroid.") {
                map.entry(pkg.to_string()).or_insert(c.clone());
            }
        }
    }
    map
}

/// Applies the user's `Icon=` / `BGColor=` to an app, if its .desktop file sets them.
fn customise(a: &mut AppEntry, index: &std::collections::HashMap<String, Custom>, dirs: &[PathBuf]) {
    let Some(c) = index.get(&a.package) else { return };
    a.bg = c.bg.clone();
    if !c.icon.is_empty() {
        let custom = if Path::new(&c.icon).is_absolute() {
            if Path::new(&c.icon).is_file() { format!("file://{}", c.icon) } else { String::new() }
        } else {
            resolve_icon(c.icon.trim_end_matches(".png").trim_end_matches(".svg"), dirs)
        };
        if !custom.is_empty() {
            a.icon = custom;
        }
    }
}

// ── icons ───────────────────────────────────────────────────────────────────

fn data_dirs() -> Vec<PathBuf> {
    let home = env::var("HOME").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = Vec::new();
    match env::var("XDG_DATA_HOME") {
        Ok(d) if !d.is_empty() => dirs.push(d.into()),
        _ if !home.is_empty() => dirs.push(PathBuf::from(&home).join(".local/share")),
        _ => {}
    }
    if !home.is_empty() {
        dirs.push(PathBuf::from(&home).join(".local/share/flatpak/exports/share"));
    }
    dirs.push("/var/lib/flatpak/exports/share".into());
    dirs.push("/usr/local/share".into()); // where Mosaic system installs put their icons
    match env::var("XDG_DATA_DIRS") {
        Ok(d) if !d.is_empty() => dirs.extend(d.split(':').filter(|s| !s.is_empty()).map(PathBuf::from)),
        _ => dirs.push("/usr/share".into()),
    }
    let mut seen = HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

const ICON_SIZES: [&str; 12] = [
    "64x64", "48x48", "128x128", "256x256", "scalable", "96x96", "72x72", "512x512", "32x32", "24x24", "22x22", "16x16",
];

/// Finds an icon file by name in every `<data dir>/icons/<theme>/<size>/apps/` (hicolor first)
/// and `<data dir>/pixmaps`, returned as a file:// URL ("" when there is none).
pub fn resolve_icon(icon: &str, data_dirs: &[PathBuf]) -> String {
    if icon.is_empty() {
        return String::new();
    }
    let url = |p: &Path| format!("file://{}", p.to_string_lossy());
    let names: Vec<String> = ["png", "svg", "xpm"].iter().map(|e| format!("{icon}.{e}")).collect();
    for base in data_dirs {
        let icons = base.join("icons");
        let mut themes = vec!["hicolor".to_string()];
        if let Ok(rd) = fs::read_dir(&icons) {
            let mut others: Vec<String> = rd
                .flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n != "hicolor")
                .collect();
            others.sort();
            themes.extend(others);
        }
        for theme in &themes {
            for size in ICON_SIZES {
                for name in &names {
                    let p = icons.join(theme).join(size).join("apps").join(name);
                    if p.is_file() {
                        return url(&p);
                    }
                }
            }
        }
        for name in &names {
            let p = base.join("pixmaps").join(name);
            if p.is_file() {
                return url(&p);
            }
        }
    }
    String::new()
}

/// Waydroid keeps the icons of its Android apps in its own folder, named after the package.
fn waydroid_icon(pkg: &str) -> String {
    let home = env::var("HOME").unwrap_or_default();
    let base = match env::var("XDG_DATA_HOME") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => PathBuf::from(home).join(".local/share"),
    };
    let p = base.join("waydroid/data/icons").join(format!("{pkg}.png"));
    if p.is_file() { format!("file://{}", p.to_string_lossy()) } else { String::new() }
}

// ── scan ────────────────────────────────────────────────────────────────────

fn scan_deb(dirs: &[PathBuf]) -> Vec<AppEntry> {
    let Some(all) = run("dpkg-query", &["-W", "-f", "${Package}\t${Section}\t${Status}\n"]) else { return Vec::new() };
    let manual: HashSet<String> = run("apt-mark", &["showmanual"])
        .map(|t| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default();
    parse_dpkg(&all, &manual)
        .into_iter()
        .map(|p| AppEntry { name: pretty_deb_name(&p), icon: resolve_icon(&p, dirs), package: p, kind: "deb", round: false, bg: String::new() })
        .collect()
}

fn scan_flatpak(dirs: &[PathBuf]) -> Vec<AppEntry> {
    let Some(t) = run("flatpak", &["list", "--app", "--columns=application,name"]) else { return Vec::new() };
    parse_flatpak(&t)
        .into_iter()
        .map(|(id, name)| AppEntry { icon: resolve_icon(&id, dirs), name, package: id, kind: "flatpak", round: false, bg: String::new() })
        .collect()
}

fn scan_mosaic(dirs: &[PathBuf]) -> Vec<AppEntry> {
    let Some(t) = run("mosaic", &["--json", "list", "app"]) else { return Vec::new() };
    parse_mosaic(&t)
        .into_iter()
        .map(|(id, name)| AppEntry { icon: resolve_icon(&id, dirs), name, package: id, kind: "vpk", round: true, bg: String::new() })
        .collect()
}

fn scan_waydroid() -> Vec<AppEntry> {
    let Some(t) = run("waydroid", &["app", "list"]) else { return Vec::new() };
    parse_waydroid(&t)
        .into_iter()
        .map(|(pkg, name)| AppEntry { icon: waydroid_icon(&pkg), name, package: pkg, kind: "android", round: true, bg: String::new() })
        .collect()
}

pub fn scan() -> Vec<AppEntry> {
    let dirs = data_dirs();
    // The four package managers are independent, so they are asked at the same time.
    let mut apps: Vec<AppEntry> = std::thread::scope(|s| {
        let jobs = [
            s.spawn(|| scan_deb(&dirs)),
            s.spawn(|| scan_flatpak(&dirs)),
            s.spawn(|| scan_mosaic(&dirs)),
            s.spawn(scan_waydroid),
        ];
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    let index = custom_index(&dirs);
    for a in apps.iter_mut() {
        customise(a, &index, &dirs);
    }
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.package.cmp(&b.package)));
    apps
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn to_json(apps: &[AppEntry]) -> String {
    let items: Vec<String> = apps
        .iter()
        .map(|a| {
            format!(
                "{{\"name\":{},\"package\":{},\"kind\":{},\"icon\":{},\"round\":{},\"bg\":{}}}",
                json_str(&a.name),
                json_str(&a.package),
                json_str(a.kind),
                json_str(&a.icon),
                a.round,
                json_str(&a.bg)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

// ── background scan ─────────────────────────────────────────────────────────

struct State {
    running: bool,
    json: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State { running: false, json: None });

/// Starts a scan on its own thread (does nothing if one is already running).
pub fn start() {
    {
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if s.running {
            return;
        }
        s.running = true;
    }
    std::thread::spawn(|| {
        let json = to_json(&scan());
        let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
        s.json = Some(json);
        s.running = false;
    });
}

/// The finished list as JSON, or "" while the scan is still running.
pub fn result() -> String {
    let s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.running { String::new() } else { s.json.clone().unwrap_or_default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpkg_keeps_only_installed_user_apps() {
        let text = "firefox-esr\tweb\tinstall ok installed\n\
                    libssl3\tlibs\tinstall ok installed\n\
                    gimp\tgraphics\tinstall ok installed\n\
                    gimp-data\tgraphics\tinstall ok installed\n\
                    removed-app\tweb\tdeinstall ok config-files\n\
                    vlc\tvideo\tinstall ok installed\n\
                    linux-image-6.1\tkernel\tinstall ok installed\n\
                    bash\tshells\tinstall ok installed\n";
        let manual: HashSet<String> = ["firefox-esr", "gimp", "removed-app", "linux-image-6.1"].iter().map(|s| s.to_string()).collect();
        assert_eq!(parse_dpkg(text, &manual), vec!["firefox-esr", "gimp"]);
        // No manual list available: everything that looks like an app stays.
        assert_eq!(parse_dpkg(text, &HashSet::new()), vec!["firefox-esr", "gimp", "vlc", "bash"]);
    }

    #[test]
    fn flatpak_list_is_parsed() {
        let t = "Application ID\tName\norg.gimp.GIMP\tGIMP\ncom.valvesoftware.Steam\tSteam\n\nbroken line\n";
        assert_eq!(
            parse_flatpak(t),
            vec![("org.gimp.GIMP".to_string(), "GIMP".to_string()), ("com.valvesoftware.Steam".to_string(), "Steam".to_string())]
        );
    }

    #[test]
    fn waydroid_list_is_parsed() {
        let t = "Name: Maps\npackageName: com.google.android.apps.maps\ncategories:\n\tandroid.intent.category.LAUNCHER\n\
                 Name: Calculator\npackageName: com.android.calculator2\ncategories:\n\tx\n";
        assert_eq!(
            parse_waydroid(t),
            vec![
                ("com.google.android.apps.maps".to_string(), "Maps".to_string()),
                ("com.android.calculator2".to_string(), "Calculator".to_string())
            ]
        );
    }

    #[test]
    fn mosaic_json_is_parsed() {
        let t = "[\n  {\n    \"package\": \"app.vamora.calc\",\n    \"type\": \"app\",\n    \"name\": \"Calc \\\"Pro\\\"\",\n    \"version\": \"1\"\n  },\n\
                 {\n    \"package\": \"app.dev.notes\",\n    \"name\": null,\n    \"scope\": \"user\"\n  }\n]";
        assert_eq!(
            parse_mosaic(t),
            vec![("app.vamora.calc".to_string(), "Calc \"Pro\"".to_string()), ("app.dev.notes".to_string(), "notes".to_string())]
        );
    }

    #[test]
    fn desktop_customisation_is_read() {
        let (keys, c) = parse_custom("waydroid.com.a.b", "[Desktop Entry]\nName=X\nIcon=/tmp/i.png\nBGColor=#1a2b3c\nExec=waydroid app launch com.a.b\n[Desktop Action x]\nBGColor=#000000\n");
        assert!(keys.contains(&"com.a.b".to_string()));
        assert_eq!(c, Custom { icon: "/tmp/i.png".into(), bg: "#1a2b3c".into() });
        // A broken colour is ignored; the package is found through VamoraPackage / X-Flatpak too.
        let (keys, c) = parse_custom("x", "[Desktop Entry]\nBGColor=red\nVamoraPackage=app.v.calc\nX-Flatpak=org.g.G\nExec=/usr/bin/gimp %U\n");
        assert_eq!(c.bg, "");
        assert!(keys.contains(&"app.v.calc".to_string()) && keys.contains(&"org.g.G".to_string()) && keys.contains(&"gimp".to_string()));
    }

    #[test]
    fn deb_names_are_made_readable() {
        assert_eq!(pretty_deb_name("firefox-esr"), "Firefox esr");
        assert_eq!(pretty_deb_name("gimp"), "Gimp");
    }

    #[test]
    fn json_is_escaped() {
        let a = AppEntry { name: "A \"b\"".into(), package: "p".into(), kind: "deb", icon: String::new(), round: false, bg: "#112233".into() };
        assert_eq!(to_json(&[a]), "[{\"name\":\"A \\\"b\\\"\",\"package\":\"p\",\"kind\":\"deb\",\"icon\":\"\",\"round\":false,\"bg\":\"#112233\"}]");
    }

    #[test]
    fn icon_is_found_by_name() {
        let d = std::env::temp_dir().join("apps_icon_test");
        let dir = d.join("icons/hicolor/64x64/apps");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("thing.png"), b"x").unwrap();
        assert_eq!(resolve_icon("thing", &[d.clone()]), format!("file://{}/thing.png", dir.to_string_lossy()));
        assert_eq!(resolve_icon("nope", &[d.clone()]), "");
        let _ = fs::remove_dir_all(d);
    }
}
