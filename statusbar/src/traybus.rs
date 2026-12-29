//! The system tray's D-Bus side: `org.kde.StatusNotifierWatcher` (where apps
//! register), the items' properties and their `com.canonical.dbusmenu` menus.
//! A background thread keeps a snapshot, so a hung app cannot freeze the bar.
//! XEmbed tray icons (old X11 apps) are not handled.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use zbus::blocking::{Connection, Proxy, connection, fdo::DBusProxy};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";

#[derive(Clone, Default)]
pub struct Item {
    /// `bus.name/object/path`
    pub id: String,
    pub title: String,
    pub icon_name: String,
    pub icon_theme_path: String,
    /// PNG made from `IconPixmap`, when the app sends pixels.
    pub icon_file: String,
    pub menu: String,
    /// A click should open the menu rather than activate.
    pub menu_only: bool,
}

pub struct Entry {
    pub id: i32,
    pub depth: u32,
    pub label: String,
    pub enabled: bool,
    pub checked: bool,
    pub separator: bool,
    pub submenu: bool,
}

static REGISTERED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());
static BUS: LazyLock<Option<Connection>> = LazyLock::new(connect);

pub fn items() -> Vec<Item> {
    ITEMS.lock().unwrap().clone()
}

struct Watcher;

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        // libappindicator passes an object path, others a bus name
        let id = if service.starts_with('/') {
            format!("{sender}{service}")
        } else {
            format!("{service}/StatusNotifierItem")
        };
        {
            let mut list = REGISTERED.lock().unwrap();
            if !list.contains(&id) {
                list.push(id.clone());
            }
        }
        let _ = Self::status_notifier_item_registered(&emitter, &id).await;
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        REGISTERED.lock().unwrap().clone()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, id: &str) -> zbus::Result<()>;
}

fn connect() -> Option<Connection> {
    let build = || {
        connection::Builder::session()?
            .serve_at(WATCHER_PATH, Watcher)?
            .method_timeout(Duration::from_secs(2))
            .build()
    };
    let conn: zbus::Result<Connection> = build();
    conn.map_err(|err| eprintln!("tray: no session bus: {err}")).ok()
}

/// Starts the watcher and the refresh thread. Call once, at startup: apps look
/// for the watcher when they launch.
pub fn start() {
    std::thread::spawn(|| {
        let Some(conn) = BUS.as_ref() else { return };
        // fails when another tray is running; then this only mirrors its list
        let _ = conn.request_name(WATCHER);
        loop {
            refresh(conn);
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

fn split(id: &str) -> (&str, &str) {
    id.find('/').map_or((id, "/StatusNotifierItem"), |i| id.split_at(i))
}

fn proxy<'a>(conn: &Connection, id: &'a str, path: &'a str, interface: &'a str) -> zbus::Result<Proxy<'a>> {
    zbus::blocking::proxy::Builder::new(conn)
        .destination(split(id).0)?
        .path(path)?
        .interface(interface)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
}

fn refresh(conn: &Connection) {
    // another watcher owns the name: copy its list
    let ours = conn.unique_name().map(|n| n.to_string());
    let dbus = DBusProxy::new(conn).ok();
    let owner = dbus.as_ref().and_then(|d| d.get_name_owner(WATCHER.try_into().ok()?).ok()).map(|o| o.to_string());
    if owner.is_some() && owner != ours {
        if let Ok(list) = Proxy::new(conn, WATCHER, WATCHER_PATH, WATCHER)
            .and_then(|p| p.get_property::<Vec<String>>("RegisteredStatusNotifierItems"))
        {
            *REGISTERED.lock().unwrap() = list;
        }
    } else if owner.is_none() {
        let _ = conn.request_name(WATCHER);
    }

    let ids = REGISTERED.lock().unwrap().clone();
    let mut out = Vec::new();
    for id in ids {
        let alive = dbus
            .as_ref()
            .and_then(|d| d.name_has_owner(split(&id).0.try_into().ok()?).ok())
            .unwrap_or(false);
        if !alive {
            REGISTERED.lock().unwrap().retain(|i| *i != id);
            continue;
        }
        if let Some(item) = read_item(conn, &id) {
            out.push(item);
        }
    }
    *ITEMS.lock().unwrap() = out;
}

fn read_item(conn: &Connection, id: &str) -> Option<Item> {
    let p = proxy(conn, id, split(id).1, ITEM).ok()?;
    let text = |name: &str| p.get_property::<String>(name).unwrap_or_default();
    let status = text("Status");
    if status == "Passive" {
        return None;
    }
    let attention = status == "NeedsAttention";
    let mut icon_name = text(if attention { "AttentionIconName" } else { "IconName" });
    if icon_name.is_empty() {
        icon_name = text("IconName");
    }
    let tooltip = p
        .get_property::<(String, Vec<(i32, i32, Vec<u8>)>, String, String)>("ToolTip")
        .map(|t| t.2)
        .unwrap_or_default();
    let title = [text("Title"), tooltip, text("Id")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
    let icon_file = if icon_name.is_empty() {
        p.get_property::<Vec<(i32, i32, Vec<u8>)>>("IconPixmap").ok().and_then(save_pixmap).unwrap_or_default()
    } else {
        String::new()
    };
    let menu = p
        .get_property::<zbus::zvariant::OwnedObjectPath>("Menu")
        .map(|m| m.to_string())
        .unwrap_or_default();
    Some(Item {
        id: id.to_string(),
        title,
        icon_name,
        icon_theme_path: text("IconThemePath"),
        icon_file,
        menu: if menu == "/" || menu == "/NO_DBUSMENU" { String::new() } else { menu },
        menu_only: p.get_property::<bool>("ItemIsMenu").unwrap_or(false),
    })
}

/// Writes the largest pixmap (ARGB, network byte order) as a PNG.
fn save_pixmap(maps: Vec<(i32, i32, Vec<u8>)>) -> Option<String> {
    let (w, h, mut data) = maps
        .into_iter()
        .filter(|(w, h, d)| *w > 0 && *h > 0 && *w <= 512 && *h <= 512 && d.len() == (*w * *h * 4) as usize)
        .max_by_key(|m| m.0)?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    let dir = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("althyn-tray");
    let path = dir.join(format!("{:016x}.png", hasher.finish()));
    if !path.exists() {
        std::fs::create_dir_all(&dir).ok()?;
        for pixel in data.chunks_exact_mut(4) {
            pixel.rotate_left(1); // ARGB to RGBA
        }
        image::RgbaImage::from_raw(w as u32, h as u32, data)?.save(&path).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

/// Left click. False if the app has no such action (show its menu instead).
pub fn activate(id: &str) -> bool {
    let Some(conn) = BUS.as_ref() else { return false };
    proxy(conn, id, split(id).1, ITEM)
        .and_then(|p| p.call_method("Activate", &(0i32, 0i32)))
        .is_ok()
}

fn menu_of(id: &str) -> Option<String> {
    ITEMS.lock().unwrap().iter().find(|i| i.id == id).map(|i| i.menu.clone()).filter(|m| !m.is_empty())
}

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

/// The item's menu, submenus listed under their parent with a larger depth.
pub fn menu(id: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    let (Some(conn), Some(path)) = (BUS.as_ref(), menu_of(id)) else { return out };
    let Ok(p) = proxy(conn, id, &path, MENU) else { return out };
    // lets the app fill the menu in first
    let _ = p.call_method("AboutToShow", &0i32);
    let layout = p.call::<_, _, (u32, Node)>("GetLayout", &(0i32, -1i32, Vec::<&str>::new()));
    match layout {
        Ok((_, (_, _, children))) => walk(&children, 0, &mut out),
        Err(err) => eprintln!("tray: no menu from {id}: {err}"),
    }
    out
}

fn walk(children: &[OwnedValue], depth: u32, out: &mut Vec<Entry>) {
    for child in children {
        let Ok((id, props, grandchildren)) = child.try_clone().and_then(Node::try_from) else { continue };
        let flag = |key: &str, default: bool| props.get(key).and_then(|v| bool::try_from(v).ok()).unwrap_or(default);
        let text = |key: &str| props.get(key).and_then(|v| <&str>::try_from(v).ok()).unwrap_or_default();
        if !flag("visible", true) {
            continue;
        }
        // single underscores mark keyboard mnemonics, double ones are literal
        let label = text("label").replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_");
        out.push(Entry {
            id,
            depth,
            label,
            enabled: flag("enabled", true),
            checked: props.get("toggle-state").and_then(|v| i32::try_from(v).ok()) == Some(1),
            separator: text("type") == "separator",
            submenu: !grandchildren.is_empty(),
        });
        if depth < 3 {
            walk(&grandchildren, depth + 1, out);
        }
    }
}

pub fn menu_click(id: &str, entry: i32) {
    let (Some(conn), Some(path)) = (BUS.as_ref(), menu_of(id)) else { return };
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);
    if let Ok(p) = proxy(conn, id, &path, MENU) {
        let _ = p.call_method("Event", &(entry, "clicked", Value::I32(0), time));
    }
}
