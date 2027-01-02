//! Notifications: the `org.freedesktop.Notifications` service, so anything
//! that calls `notify-send` / libnotify shows up as a toast drawn by the
//! compositor (top right of the usable area, themed with `appearance.theme`).
//!
//! The D-Bus side runs on its own thread and hands messages to the event loop
//! through a calloop channel; the list of toasts lives in [`TOASTS`] so the
//! renderers, the input code and the expiry timer can all reach it.

use std::{
    collections::HashMap,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU8, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use smithay::{
    backend::renderer::element::memory::MemoryRenderBuffer,
    reexports::calloop::channel::Sender,
    utils::{Logical, Point, Rectangle},
};
use tracing::{info, warn};

use crate::{
    notify_anim::{self, Position},
    notify_icons,
    titlebar::{Canvas, draw_text, text_width},
};
use std::path::PathBuf;

pub const TOAST_W: i32 = 344;
pub const TOAST_H: i32 = 84;
pub const TOAST_GAP: i32 = 10;
pub const TOAST_MARGIN: i32 = 16;
/// Most toasts on screen at once; older ones are dropped.
pub const MAX_TOASTS: usize = 5;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(6);

pub const REASON_EXPIRED: u32 = 1;
pub const REASON_DISMISSED: u32 = 2;
pub const REASON_CLOSED: u32 = 3;

#[derive(Clone, Debug)]
pub struct Notification {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    /// `None`: stays until dismissed.
    pub timeout: Option<Duration>,
    /// App icon and (optional) picture, as files.
    pub icon: Option<PathBuf>,
    pub image: Option<PathBuf>,
}

pub struct Toast {
    pub n: Notification,
    pub shown_at: Instant,
    /// When it appeared (a replaced notification does not animate in again).
    pub born: Instant,
    /// Set once it is on its way out.
    pub closing: Option<Instant>,
    /// Stack offset below the first slot: sliding from `y_from` to `y_to`.
    y_from: f32,
    y_to: f32,
    y_at: Instant,
    /// Text raster cache: (what it shows, buffer).
    pub buf: Option<(TextKey, MemoryRenderBuffer)>,
}

#[derive(Clone, PartialEq)]
pub struct TextKey {
    pub app: String,
    pub summary: String,
    pub body: String,
    pub icon: Option<PathBuf>,
    pub image: Option<PathBuf>,
    pub scale: i32,
    pub dark: bool,
}

impl Toast {
    fn new(n: Notification) -> Self {
        let now = Instant::now();
        Self { n, shown_at: now, born: now, closing: None, y_from: 0.0, y_to: 0.0, y_at: now, buf: None }
    }

    /// Stack offset at `now`.
    fn y(&self, now: Instant) -> f32 {
        let u = now.saturating_duration_since(self.y_at).as_secs_f32() / crate::render::stretch(notify_anim::SHIFT).as_secs_f32();
        self.y_from + (self.y_to - self.y_from) * notify_anim::shift(u)
    }
}

/// Newest toast takes the first slot; older ones slide down to make room.
/// A leaving toast keeps its place.
fn restack(toasts: &mut [Toast]) {
    let now = Instant::now();
    let mut slot = 0;
    for t in toasts.iter_mut().rev().filter(|t| t.closing.is_none()) {
        let y = (slot * (TOAST_H + TOAST_GAP)) as f32;
        if t.y_to != y {
            t.y_from = t.y(now);
            t.y_to = y;
            t.y_at = now;
        }
        slot += 1;
    }
}

/// Where toast `t` is drawn at `now`, and how opaque.
pub fn toast_frame(zone: Rectangle<i32, Logical>, t: &Toast, now: Instant) -> (Rectangle<i32, Logical>, f32) {
    let age = |since: Instant| now.saturating_duration_since(since);
    // ALTHYN_ANIM_SLOW stretches these like every other animation
    let slow = crate::render::stretch(Duration::from_secs(1)).as_secs_f32();
    let pose = match t.closing {
        Some(at) => notify_anim::exit(age(at).div_f32(slow), position()),
        None => notify_anim::enter(age(t.born).div_f32(slow), position()),
    };
    let rest = toast_rect(zone, 0);
    let (w, h) = (TOAST_W as f32, TOAST_H as f32);
    let cx = rest.loc.x as f32 + w * (0.5 + pose.dx);
    let cy = rest.loc.y as f32 + t.y(now) + h * (0.5 + pose.dy);
    let (pw, ph) = (w * pose.sx, h * pose.sy);
    let loc = ((cx - pw * 0.5).round() as i32, (cy - ph * 0.5).round() as i32);
    (Rectangle::new(loc.into(), (pw.round() as i32, ph.round() as i32).into()), pose.alpha)
}

pub static TOASTS: Mutex<Vec<Toast>> = Mutex::new(Vec::new());

/// Everything that was shown, newest first, for the status bar's notification
/// centre (`service.vamora.althyn.notifications`). Closing a toast does not remove it.
#[derive(Clone)]
pub struct Entry {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub body: String,
    pub icon: String,
    pub image: String,
    /// Unix seconds.
    pub time: u64,
}

static HISTORY: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
const MAX_HISTORY: usize = 50;

fn record(n: &Notification) {
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut h = HISTORY.lock().unwrap();
    h.retain(|e| e.id != n.id);
    h.insert(0, Entry { id: n.id, app: n.app.clone(), summary: n.summary.clone(), body: n.body.clone(), icon: path_str(&n.icon), image: path_str(&n.image), time });
    h.truncate(MAX_HISTORY);
}

fn path_str(p: &Option<PathBuf>) -> String {
    p.as_ref().map(|p| p.display().to_string()).unwrap_or_default()
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push(' '),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn history_json() -> String {
    let h = HISTORY.lock().unwrap();
    let items: Vec<String> = h
        .iter()
        .map(|e| {
            format!(
                "{{\"id\":{},\"app\":{},\"summary\":{},\"body\":{},\"icon\":{},\"image\":{},\"time\":{}}}",
                e.id,
                json_str(&e.app),
                json_str(&e.summary),
                json_str(&e.body),
                json_str(&e.icon),
                json_str(&e.image),
                e.time
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

pub enum Msg {
    Notify(Notification),
    Close(u32),
    Open(u32),
}

static POSITION: AtomicU8 = AtomicU8::new(0);

pub fn set_position(p: Position) {
    POSITION.store(p as u8, Ordering::Relaxed);
}

fn position() -> Position {
    match POSITION.load(Ordering::Relaxed) {
        1 => Position::Left,
        2 => Position::Center,
        _ => Position::Right,
    }
}

/// Global rectangle of toast number `index` inside the usable zone.
pub fn toast_rect(zone: Rectangle<i32, Logical>, index: usize) -> Rectangle<i32, Logical> {
    let x = zone.loc.x
        + match position() {
            Position::Right => zone.size.w - TOAST_W - TOAST_MARGIN,
            Position::Left => TOAST_MARGIN,
            Position::Center => (zone.size.w - TOAST_W) / 2,
        };
    let y = zone.loc.y + TOAST_MARGIN / 2 + index as i32 * (TOAST_H + TOAST_GAP);
    Rectangle::new((x, y).into(), (TOAST_W, TOAST_H).into())
}

/// Toasts are suppressed (history still records) while this flag file exists;
/// the control center's Do Not Disturb tile creates and removes it.
fn do_not_disturb() -> bool {
    std::env::var_os("HOME")
        .is_some_and(|h| std::path::Path::new(&h).join(".VamoraSys/althyn/statusbar/dnd").exists())
}

/// Shows a short compositor-originated toast (e.g. hardware-key feedback).
pub fn toast(summary: &str, body: &str) {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    show(Notification {
        id,
        app: "Althyn".into(),
        summary: summary.into(),
        body: body.into(),
        timeout: Some(Duration::from_secs(3)),
        icon: None,
        image: None,
    });
}

/// Adds or replaces a toast (event-loop side).
pub fn show(n: Notification) {
    record(&n);
    if do_not_disturb() {
        return;
    }
    let mut toasts = TOASTS.lock().unwrap();
    if let Some(t) = toasts.iter_mut().find(|t| t.n.id == n.id && t.closing.is_none()) {
        t.n = n;
        t.buf = None;
        t.shown_at = Instant::now();
        return;
    }
    toasts.push(Toast::new(n));
    while toasts.iter().filter(|t| t.closing.is_none()).count() > MAX_TOASTS {
        let Some(old) = toasts.iter_mut().find(|t| t.closing.is_none()) else { break };
        old.closing = Some(Instant::now());
        emit_closed(old.n.id, REASON_EXPIRED);
    }
    restack(&mut toasts);
}

pub fn close(id: u32, reason: u32) {
    let mut toasts = TOASTS.lock().unwrap();
    if let Some(t) = toasts.iter_mut().find(|t| t.n.id == id && t.closing.is_none()) {
        t.closing = Some(Instant::now());
        restack(&mut toasts);
        drop(toasts);
        emit_closed(id, reason);
    }
}

/// Starts the exit of toasts whose time is up and forgets the ones that have
/// left. Called from a timer.
pub fn expire(now: Instant) {
    let mut gone = Vec::new();
    let mut toasts = TOASTS.lock().unwrap();
    toasts.retain(|t| t.closing.is_none_or(|at| now.saturating_duration_since(at) < crate::render::stretch(notify_anim::EXIT)));
    for t in toasts.iter_mut().filter(|t| t.closing.is_none()) {
        if t.n.timeout.is_some_and(|d| now.saturating_duration_since(t.shown_at) >= d) {
            t.closing = Some(now);
            gone.push(t.n.id);
        }
    }
    restack(&mut toasts);
    drop(toasts);
    for id in gone {
        emit_closed(id, REASON_EXPIRED);
    }
}

/// Index of the toast under `pos`, if any.
pub fn toast_at(zone: Rectangle<i32, Logical>, pos: Point<f64, Logical>) -> Option<u32> {
    let toasts = TOASTS.lock().unwrap();
    let now = Instant::now();
    toasts
        .iter()
        .rev()
        .filter(|t| t.closing.is_none())
        .find(|t| toast_frame(zone, t, now).0.contains(pos.to_i32_floor()))
        .map(|t| t.n.id)
}

//
// D-Bus
//

static CONNECTION: OnceLock<zbus::blocking::Connection> = OnceLock::new();
static NEXT_ID: AtomicU32 = AtomicU32::new(1);

fn emit_closed(id: u32, reason: u32) {
    if let Some(conn) = CONNECTION.get()
        && let Err(err) = conn.emit_signal(
            None::<&str>,
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
            "NotificationClosed",
            &(id, reason),
        )
    {
        warn!("could not emit NotificationClosed: {err}");
    }
}

/// Removes a clicked notification from the history and returns its app name.
pub fn take(id: u32) -> Option<String> {
    let mut h = HISTORY.lock().unwrap();
    let at = h.iter().position(|e| e.id == id)?;
    Some(h.remove(at).app)
}

/// Tells the app its notification was clicked. True if it is still there to hear it.
pub fn invoke_default(id: u32, sender: &str) -> bool {
    let Some(conn) = CONNECTION.get() else { return false };
    let alive = zbus::names::BusName::try_from(sender)
        .ok()
        .and_then(|name| zbus::blocking::fdo::DBusProxy::new(conn).ok()?.name_has_owner(name).ok())
        .unwrap_or(false);
    let sent = conn.emit_signal(
        None::<&str>,
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "ActionInvoked",
        &(id, "default"),
    );
    alive && sent.is_ok()
}

struct Server {
    tx: Sender<Msg>,
}

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<String> {
        vec!["body".into(), "actions".into()]
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, zbus::zvariant::OwnedValue>,
        expire_timeout: i32,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> u32 {
        let id = if replaces_id != 0 { replaces_id } else { NEXT_ID.fetch_add(1, Ordering::Relaxed) };
        let critical = hints
            .get("urgency")
            .and_then(|v| u8::try_from(v.clone()).ok())
            .is_some_and(|u| u >= 2);
        let timeout = match expire_timeout {
            0 => None,
            t if t > 0 => Some(Duration::from_millis(t as u64)),
            _ => (!critical).then_some(DEFAULT_TIMEOUT),
        };
        let icon = notify_icons::resolve_icon(&app_icon)
            .or_else(|| notify_icons::hint_icon(&hints))
            .or_else(|| notify_icons::icon_for_app(&app_name));
        let image = notify_icons::hint_image(&hints, id);
        // (key, label) pairs
        let origin = crate::notify_open::Origin {
            sender: header.sender().map(ToString::to_string).unwrap_or_default(),
            action: actions.iter().step_by(2).any(|key| key == "default"),
            entry: hints.get("desktop-entry").and_then(|v| v.downcast_ref::<String>().ok()).unwrap_or_default(),
        };
        {
            let mut origins = crate::notify_open::ORIGINS.lock().unwrap();
            origins.retain(|old, _| old.saturating_add(100) > id);
            origins.insert(id, origin);
        }
        let n = Notification { id, app: app_name, summary, body: strip_markup(&body), timeout, icon, image };
        let _ = self.tx.send(Msg::Notify(n));
        id
    }

    fn close_notification(&self, id: u32) {
        let _ = self.tx.send(Msg::Close(id));
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        ("Althyn".into(), "Vamora".into(), env!("CARGO_PKG_VERSION").into(), "1.2".into())
    }
}

/// The status bar's side: read the history, clear it, drop one entry.
struct VamoraServer {
    tx: Sender<Msg>,
}

#[zbus::interface(name = "service.vamora.althyn.notifications")]
impl VamoraServer {
    fn list(&self) -> String {
        history_json()
    }

    fn open(&self, id: u32) {
        let _ = self.tx.send(Msg::Open(id));
    }

    fn clear(&self) {
        HISTORY.lock().unwrap().clear();
    }

    fn dismiss(&self, id: u32) {
        HISTORY.lock().unwrap().retain(|e| e.id != id);
    }
}

/// The spec allows a little markup in bodies; show it as plain text.
fn strip_markup(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

/// Claims `org.freedesktop.Notifications` on the session bus. If another
/// notification daemon already owns it, this logs and does nothing.
pub fn spawn(tx: Sender<Msg>) {
    std::thread::Builder::new()
        .name("notifications".into())
        .spawn(move || {
            let built = zbus::blocking::connection::Builder::session()
                .and_then(|b| b.name("org.freedesktop.Notifications"))
                .and_then(|b| b.serve_at("/org/freedesktop/Notifications", Server { tx: tx.clone() }))
                .and_then(|b| b.serve_at("/service/vamora/althyn/notifications", VamoraServer { tx }))
                .and_then(|b| b.build());
            match built {
                Ok(conn) => {
                    info!("notification service running on the session bus");
                    let _ = CONNECTION.set(conn);
                    loop {
                        std::thread::park();
                    }
                }
                Err(err) => warn!("notifications disabled: {err}"),
            }
        })
        .ok();
}

//
// Drawing
//

/// ARGB8888 layer for a toast: icon, picture and text (the card behind it is
/// a shader quad).
pub fn rasterize(key: &TextKey) -> Vec<u8> {
    let sc = key.scale as f32;
    let (w, h) = (TOAST_W * key.scale, TOAST_H * key.scale);
    let mut c = Canvas::new(w, h);
    let fg: [f32; 3] = if key.dark { [0.957, 0.957, 0.965] } else { [0.094, 0.094, 0.106] };
    let muted: [f32; 3] = if key.dark { [0.631, 0.631, 0.667] } else { [0.322, 0.322, 0.357] };

    let icon_px = (40 * key.scale).max(1) as u32;
    let avatar_px = (48 * key.scale).max(1) as u32;
    let badge_px = (22 * key.scale).max(1) as u32;
    let image = key.image.as_deref().and_then(|p| notify_icons::load_square(p, avatar_px));
    let app_icon = key.icon.as_deref().and_then(|p| {
        notify_icons::load_square(p, if image.is_some() { badge_px } else { icon_px })
    });

    // Media on the left: the sender/album picture is the main square (like a
    // chat avatar) with the app's icon as a small badge on its corner. Without
    // a picture, the app icon (or coloured initial) takes its place.
    let pad = if let Some(img) = image {
        let ix = (16.0 * sc) as i32;
        let iy = ((TOAST_H as f32 - 48.0) * 0.5 * sc) as i32;
        c.blit(&img, ix, iy, 24.0 * sc);

        let badge = 22.0 * sc;
        let bx = 16.0 * sc + 48.0 * sc - badge + 4.0 * sc;
        let by = ((TOAST_H as f32 - 48.0) * 0.5 + 48.0) * sc - badge + 4.0 * sc;
        let ring = 3.0 * sc;
        // The ring matches the card tint so the badge reads as a crisp cutout.
        let backing = if key.dark { [0.15, 0.15, 0.17] } else { [1.0, 1.0, 1.0] };
        c.rounded_rect(
            (bx - ring).round() as i32,
            (by - ring).round() as i32,
            (badge + 2.0 * ring).round() as i32,
            (badge + 2.0 * ring).round() as i32,
            badge * 0.5 + ring,
            backing,
            1.0,
        );
        match app_icon {
            Some(icon) => c.blit(&icon, bx.round() as i32, by.round() as i32, badge * 0.5),
            None => c.avatar(&key.app, bx.round() as i32, by.round() as i32, badge.round() as i32, key.dark),
        }
        16.0 * sc + 48.0 * sc + 12.0 * sc
    } else {
        let ix = (16.0 * sc) as i32;
        let iy = (22.0 * sc) as i32;
        match app_icon {
            Some(icon) => c.blit(&icon, ix, iy, 11.0 * sc),
            None => c.avatar(&key.app, ix, iy, icon_px as i32, key.dark),
        }
        68.0 * sc
    };

    let right = w as f32 - 16.0 * sc;

    // Body: up to two lines, wrapped on spaces.
    let px = 12.5 * sc;
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in key.body.split_whitespace() {
        let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if text_width(&trial, px) > right - pad && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }

    // Centre the text block vertically based on how many body lines it has.
    let (app_y, sum_y, body_y) = match lines.len() {
        0 => (33.0, 53.0, 0.0),
        1 => (28.0, 48.0, 64.0),
        _ => (24.0, 44.0, 60.0),
    };
    draw_text(&mut c, &key.app.to_uppercase(), pad, app_y * sc, 10.5 * sc, muted, 1.0, right);
    draw_text(&mut c, &key.summary, pad, sum_y * sc, 14.5 * sc, fg, 1.0, right);
    for (i, line) in lines.iter().take(2).enumerate() {
        let more = i == 1 && lines.len() > 2;
        let text = if more { format!("{line}…") } else { line.clone() };
        draw_text(&mut c, &text, pad, (body_y + 15.0 * i as f32) * sc, px, muted, 1.0, right);
    }
    c.into_argb()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_is_stripped() {
        assert_eq!(strip_markup("<b>Hi</b> &amp; bye"), "Hi & bye");
    }

    #[test]
    fn history_json_escapes_and_orders_newest_first() {
        HISTORY.lock().unwrap().clear();
        let mk = |id, summary: &str| Notification {
            id,
            app: "app".into(),
            summary: summary.into(),
            body: "line1\nsay \"hi\"".into(),
            timeout: None,
            icon: None,
            image: None,
        };
        record(&mk(1, "first"));
        record(&mk(2, "second"));
        record(&mk(1, "first again"));
        let j = history_json();
        assert!(j.starts_with("[{\"id\":1,\"app\":\"app\",\"summary\":\"first again\""));
        assert!(j.contains("line1\\nsay \\\"hi\\\""));
        assert_eq!(j.matches("\"id\"").count(), 2);
    }

    #[test]
    fn toasts_stack_downwards() {
        let zone = Rectangle::new((0, 30).into(), (1000, 700).into());
        let a = toast_rect(zone, 0);
        let b = toast_rect(zone, 1);
        assert_eq!(a.loc.x, b.loc.x);
        assert_eq!(b.loc.y - a.loc.y, TOAST_H + TOAST_GAP);
        assert!(a.loc.x + a.size.w <= 1000);
    }

    #[test]
    fn newest_toasts_replace_by_id_and_expire() {
        TOASTS.lock().unwrap().clear();
        let mk = |id, timeout| Notification {
            id,
            app: "a".into(),
            summary: "s".into(),
            body: String::new(),
            timeout,
            icon: None,
            image: None,
        };
        show(mk(1, Some(Duration::from_millis(1))));
        show(mk(1, Some(Duration::from_millis(1))));
        assert_eq!(TOASTS.lock().unwrap().len(), 1);
        show(mk(2, None));
        expire(Instant::now() + Duration::from_secs(1));
        // first it plays its exit, then it is dropped
        assert_eq!(TOASTS.lock().unwrap().len(), 2);
        expire(Instant::now() + Duration::from_secs(2));
        assert_eq!(TOASTS.lock().unwrap().len(), 1);
        let left: Vec<u32> = TOASTS.lock().unwrap().iter().filter(|t| t.closing.is_none()).map(|t| t.n.id).collect();
        assert_eq!(left, vec![2]);
    }
}
