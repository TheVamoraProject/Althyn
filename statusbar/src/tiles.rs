#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        type TileBackend = super::TileBackendRust;

        /// Tile provider files (`*.json`) found in the provider folders, joined by
        /// U+001E. Later folders override earlier ones with the same file name.
        #[qinvokable]
        fn providers(self: &TileBackend) -> QString;

        /// Runs `cmd` with `sh -c`, detached. Never blocks the UI.
        #[qinvokable]
        fn run(self: &TileBackend, cmd: &QString);

        /// Runs `cmd` on a worker thread; read the answer later with `result(id)`.
        /// A request for an `id` that is still running is ignored.
        #[qinvokable]
        fn request(self: &TileBackend, id: &QString, cmd: &QString);

        /// Latest finished output of `request(id, ..)` (trimmed), or "" if none yet.
        #[qinvokable]
        fn result(self: &TileBackend, id: &QString) -> QString;

        /// Now-playing info from any MPRIS player (Spotify, Firefox, VLC, mpv, ...):
        /// `status<US>title<US>artist<US>artPath`, or "" when no player is running.
        #[qinvokable]
        fn media(self: &TileBackend) -> QString;

        /// `previous`, `play` (play/pause) or `next` on the player shown by `media()`.
        #[qinvokable]
        #[cxx_name = "mediaCommand"]
        fn media_command(self: &TileBackend, which: &QString);
    }
}

use cxx_qt_lib::QString;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{LazyLock, Mutex};

static RESULTS: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default);
static RUNNING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

#[derive(Default)]
pub struct TileBackendRust;

/// Lowest priority first: system, user, then `$VAMORA_TILES_DIR` (development).
fn provider_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from("/etc/VamoraSys/althyn/statusbar/controlcenter/tiles")];
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        dirs.push(PathBuf::from(home).join(".VamoraSys/althyn/statusbar/controlcenter/tiles"));
    }
    if let Some(extra) = std::env::var_os("VAMORA_TILES_DIR").filter(|d| !d.is_empty()) {
        dirs.push(PathBuf::from(extra));
    }
    dirs
}

fn shell(cmd: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", cmd]).stdin(Stdio::null()).stderr(Stdio::null());
    command
}

impl qobject::TileBackend {
    pub fn providers(&self) -> QString {
        let mut by_name: std::collections::BTreeMap<String, String> = Default::default();
        for dir in provider_dirs() {
            let Ok(entries) = std::fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "json") {
                    if let (Some(name), Ok(text)) = (path.file_name(), std::fs::read_to_string(&path)) {
                        by_name.insert(name.to_string_lossy().into_owned(), text);
                    }
                }
            }
        }
        QString::from(by_name.into_values().collect::<Vec<_>>().join("\u{1e}").as_str())
    }

    pub fn run(&self, cmd: &QString) {
        let cmd = cmd.to_string();
        std::thread::spawn(move || {
            let _ = shell(&cmd).stdout(Stdio::null()).status();
        });
    }

    pub fn request(&self, id: &QString, cmd: &QString) {
        let (id, cmd) = (id.to_string(), cmd.to_string());
        if !RUNNING.lock().unwrap().insert(id.clone()) {
            return;
        }
        std::thread::spawn(move || {
            let out = shell(&cmd).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            RESULTS.lock().unwrap().insert(id.clone(), out.unwrap_or_default());
            RUNNING.lock().unwrap().remove(&id);
        });
    }

    pub fn result(&self, id: &QString) -> QString {
        let results = RESULTS.lock().unwrap();
        QString::from(results.get(&id.to_string()).map(String::as_str).unwrap_or(""))
    }
}

const MPRIS: &str = "org.mpris.MediaPlayer2.";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

#[derive(Default, Clone)]
struct Now {
    bus: String,
    status: String,
    title: String,
    artist: String,
    art: String,
}

static NOW: LazyLock<Mutex<Now>> = LazyLock::new(Default::default);
static POLLER: std::sync::Once = std::sync::Once::new();

fn session() -> Option<zbus::blocking::Connection> {
    static CONN: std::sync::OnceLock<Option<zbus::blocking::Connection>> = std::sync::OnceLock::new();
    CONN.get_or_init(|| zbus::blocking::Connection::session().ok()).clone()
}

fn player_props(conn: &zbus::blocking::Connection, bus: &str) -> Option<HashMap<String, zbus::zvariant::OwnedValue>> {
    let proxy = zbus::blocking::Proxy::new(conn, bus.to_owned(), "/org/mpris/MediaPlayer2", "org.freedesktop.DBus.Properties").ok()?;
    proxy.call("GetAll", &(PLAYER,)).ok()
}

/// Local path for an MPRIS `mpris:artUrl` (file:// as is; http(s) cached once).
fn art_path(url: &str) -> String {
    if let Some(path) = url.strip_prefix("file://") {
        return path.replace("%20", " ");
    }
    if !url.starts_with("http") {
        return String::new();
    }
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut hasher);
    let dir = PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("vamora-art");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("{:x}", hasher.finish()));
    if !file.exists() {
        let part = file.with_extension("part");
        let ok = Command::new("curl")
            .args(["-sfL", "--max-time", "6", "-o"]).arg(&part).arg(url)
            .stdin(Stdio::null()).status().is_ok_and(|s| s.success());
        if !ok || std::fs::rename(&part, &file).is_err() {
            let _ = std::fs::remove_file(&part);
            return String::new();
        }
    }
    file.to_string_lossy().into_owned()
}

/// Picks the playing player, else the one used last, else any.
fn poll_media() -> Now {
    let Some(conn) = session() else { return Now::default() };
    let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&conn) else { return Now::default() };
    let Ok(names) = dbus.list_names() else { return Now::default() };
    let last = NOW.lock().unwrap().bus.clone();
    let mut best: Option<(u8, Now)> = None;
    for name in names.iter().map(|n| n.to_string()).filter(|n| n.starts_with(MPRIS)) {
        let Some(props) = player_props(&conn, &name) else { continue };
        let get = |k: &str| props.get(k).and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
        let status = get("PlaybackStatus");
        let meta: HashMap<String, zbus::zvariant::OwnedValue> = props
            .get("Metadata").and_then(|v| v.try_clone().ok()).and_then(|v| v.try_into().ok()).unwrap_or_default();
        let text = |k: &str| meta.get(k).and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
        let artist = meta.get("xesam:artist")
            .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
            .map(|a| a.join(", ")).unwrap_or_default();
        let rank = match (status.as_str(), name == last) { ("Playing", _) => 3, (_, true) => 2, _ => 1 };
        if best.as_ref().is_some_and(|(r, _)| *r >= rank) {
            continue;
        }
        let url = text("mpris:artUrl");
        best = Some((rank, Now { bus: name, status, title: text("xesam:title"), artist, art: url }));
    }
    let Some((_, mut now)) = best else { return Now::default() };
    now.art = art_path(&now.art);
    now
}

fn start_poller() {
    POLLER.call_once(|| {
        std::thread::spawn(|| loop {
            let now = poll_media();
            *NOW.lock().unwrap() = now;
            std::thread::sleep(std::time::Duration::from_millis(700));
        });
    });
}

impl qobject::TileBackend {
    pub fn media(&self) -> QString {
        start_poller();
        let n = NOW.lock().unwrap();
        if n.bus.is_empty() {
            return QString::default();
        }
        QString::from(format!("{}\u{1f}{}\u{1f}{}\u{1f}{}", n.status, n.title, n.artist, n.art).as_str())
    }

    pub fn media_command(&self, which: &QString) {
        let method = match which.to_string().as_str() {
            "prev" => "Previous",
            "play" => "PlayPause",
            "next" => "Next",
            _ => return,
        };
        let bus = NOW.lock().unwrap().bus.clone();
        if bus.is_empty() {
            return;
        }
        std::thread::spawn(move || {
            if let Some(conn) = session() {
                if let Ok(p) = zbus::blocking::Proxy::new(&conn, bus, "/org/mpris/MediaPlayer2", PLAYER) {
                    let _ = p.call_method(method, &());
                }
            }
        });
    }
}
