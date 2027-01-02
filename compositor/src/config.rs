//! Compositor settings, read from VamoraSys.
//!
//! The compositor never parses VamoraSys' own storage. It does exactly what
//! every other Althyn component does: shell out to
//! `vamorasys settings get <key>` and treat stdout as the value. Keys and
//! value formats mirror what the Settings app (Vamify page) reads and writes:
//!
//! | key                  | values            | default |
//! |----------------------|-------------------|---------|
//! | `notifications.position` | `top-right` / `top-left` / `top-center` | top-right |
//! | `wm.focus_mode`      | `click` / `hover` | click   |
//! | `wm.animations`      | `true` / `false`  | true    |
//! | `wm.transparency`    | `true` / `false`  | false   |
//! | `wm.window_effects`  | `true` / `false`  | true    |
//! | `wm.mode`            | `monocle` / `master-stack` / `stacking` / `tiling` / `overview` | stacking |
//! | `wm.corner_radius` (window and outline) | px, >= 0 | 12 |
//! | `wm.button_minimize` / `_maximize` / `_close` | `true` / `false` | true |
//! | `wm.stroke`          | `0` / `1`         | 0       |
//! | `wm.stroke_color`    | `#RRGGBB[AA]` (also `#RGB[A]`) | #7dd3fc |
//! | `wm.stroke_size`     | px, >= 0          | 1       |
//! | `appearance.theme`   | `dark` = dark window frame | light |
//! | `keyboard.layout`    | xkb layout        | us      |
//! | `keyboard.layouts`   | comma separated   | us      |
//! | `keyboard.model`     | xkb model         | pc105   |
//! | `keyboard.variant`   | xkb variant       | (empty) |
//! | `keyboard.options`   | xkb options       | (empty) |
//!
//! A missing `vamorasys`, a failing command or an unparsable value always
//! falls back to the default; the compositor must never fail to start because
//! of settings.
//!
//! VamoraSys has no change notification that the compositor knows about, so
//! a small watcher thread re-reads the keys every [`POLL_INTERVAL`] and only
//! notifies the compositor when something actually changed.

use std::{

    sync::mpsc,
    thread,
    time::Duration,
};

use crate::notify_anim::Position;
use smithay::reexports::calloop::channel::Sender;
use tracing::{debug, info, warn};

pub const POLL_INTERVAL: Duration = Duration::from_secs(2);
/// How long startup waits for the first read before using defaults.
const INITIAL_READ_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusMode {
    /// Focus changes when a window is clicked.
    Click,
    /// Focus follows the pointer.
    Hover,
}

/// How windows are arranged (`wm.mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WmMode {
    /// Every window fills the usable area; the focused one is on top.
    Monocle,
    /// One master window on the left, the rest stacked on the right.
    MasterStack,
    /// Free floating windows (the classic desktop).
    Stacking,
    /// Windows split the area between them (dwindle).
    Tiling,
    /// All windows shown as thumbnails; picking one returns to the previous mode.
    Overview,
    /// App switcher: a row of cards, newest in the middle (a view, like the overview).
    Recents,
}

impl WmMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Monocle => "monocle",
            Self::MasterStack => "master-stack",
            Self::Stacking => "stacking",
            Self::Tiling => "tiling",
            Self::Overview => "overview",
            Self::Recents => "recents",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "monocle" => Self::Monocle,
            "master-stack" => Self::MasterStack,
            "stacking" => Self::Stacking,
            "tiling" => Self::Tiling,
            "overview" => Self::Overview,
            "recents" => Self::Recents,
            _ => return None,
        })
    }
}

/// `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA` to RGBA bytes.
pub fn parse_hex_color(value: &str) -> Option<[u8; 4]> {
    let hex = value.strip_prefix('#')?;
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let nib = |i: usize| u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|n| n * 17);
    match hex.len() {
        3 => Some([nib(0)?, nib(1)?, nib(2)?, 255]),
        4 => Some([nib(0)?, nib(1)?, nib(2)?, nib(3)?]),
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyboardConfig {
    /// Comma separated xkb layout list. The primary layout (`keyboard.layout`)
    /// is always first.
    pub layouts: String,
    pub model: String,
    pub variant: String,
    pub options: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub focus_mode: FocusMode,
    /// Window open animation.
    pub animations: bool,
    /// `display.scale` in 120ths (the unit of fractional-scale-v1): 120 = 100%, 180 = 150%.
    pub display_scale_120: u32,
    /// Stored for the render path; no transparency effects in the base yet.
    pub transparency: bool,
    /// Stored for the render path; no window effects in the base yet.
    pub window_effects: bool,
    /// `wm.mode`.
    pub wm_mode: WmMode,
    /// Corner radii in logical px: top-left, top-right, bottom-left, bottom-right.
    pub corner_radii: [u32; 4],
    /// `icons.corner_radius` as a fraction (1.0 = full circle): recents cards use it.
    pub icon_radius: u32,
    /// `wm.stroke` / `wm.stroke_color` / `wm.stroke_size`: window outline.
    pub stroke: bool,
    /// `wm.button_*`: minimize, maximize, close shown in the titlebar.
    pub buttons: [bool; 3],
    pub stroke_color: [u8; 4],
    pub stroke_size: u32,
    /// `appearance.theme == "dark"`: the window frame turns dark.
    pub dark_theme: bool,
    /// `notifications.position`: where toasts appear.
    pub toast_position: Position,
    pub keyboard: KeyboardConfig,
    /// `lockscreen.idle_seconds` and `lockscreen.screen_off_seconds` (0 = never).
    pub lock_idle: u64,
    pub lock_screen_off: u64,
    /// `appearance.cursor_theme` and `accessibility.cursor_size` (in pixels).
    pub cursor_theme: String,
    pub cursor_size: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            focus_mode: FocusMode::Click,
            lock_idle: 300,
            lock_screen_off: 30,
            cursor_theme: "breeze_cursors".into(),
            cursor_size: 24,
            animations: true,
            display_scale_120: 120,
            transparency: false,
            window_effects: true,
            wm_mode: WmMode::Stacking,
            corner_radii: [12; 4],
            icon_radius: 25,
            stroke: false,
            buttons: [true; 3],
            stroke_color: [0x7d, 0xd3, 0xfc, 0xff],
            stroke_size: 1,
            dark_theme: false,
            toast_position: Position::Right,
            keyboard: KeyboardConfig {
                layouts: "us".into(),
                model: "pc105".into(),
                variant: String::new(),
                options: String::new(),
            },
        }
    }
}

/// `vamorasys settings get <key>`; `None` on any failure or empty output.
pub(crate) fn get_setting(key: &str) -> Option<String> {
    let value = crate::sys::get(key)?.trim().to_string();
    // Settings treats a leading "error:" as a failed read; do the same.
    if value.is_empty() || value.starts_with("error:") {
        return None;
    }
    Some(value)
}

/// Same rule as Settings' `toBool`: exactly "true" / "false", else fallback.
fn parse_bool(value: Option<String>, fallback: bool) -> bool {
    match value.as_deref() {
        Some("true") => true,
        Some("false") => false,
        _ => fallback,
    }
}

impl Config {
    /// Reads every key once (blocking; spawns one process per key).
    pub fn load() -> Self {
        let d = Config::default();

        let focus_mode = match get_setting("wm.focus_mode").as_deref() {
            Some("click") => FocusMode::Click,
            Some("hover") => FocusMode::Hover,
            Some(other) => {
                warn!("ignoring unknown wm.focus_mode {other:?}");
                d.focus_mode
            }
            None => d.focus_mode,
        };

        // `keyboard.layout` is the primary layout, `keyboard.layouts` the full
        // list. Build one xkb list with the primary layout first.
        let primary = get_setting("keyboard.layout");
        let list = get_setting("keyboard.layouts");
        let mut layouts: Vec<String> = list
            .as_deref()
            .unwrap_or("")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(primary) = primary.filter(|p| !p.trim().is_empty()) {
            let primary = primary.trim().to_string();
            layouts.retain(|l| *l != primary);
            layouts.insert(0, primary);
        }
        let layouts = if layouts.is_empty() {
            d.keyboard.layouts.clone()
        } else {
            layouts.join(",")
        };

        Config {
            lock_idle: get_setting("lockscreen.idle_seconds").and_then(|v| v.parse().ok()).unwrap_or(d.lock_idle),
            lock_screen_off: get_setting("lockscreen.screen_off_seconds").and_then(|v| v.parse().ok()).unwrap_or(d.lock_screen_off),
            cursor_theme: get_setting("appearance.cursor_theme")
                .filter(|v| !v.is_empty() && !v.contains('/'))
                .unwrap_or(d.cursor_theme.clone()),
            // sizes 1 to 4, as `vamorasys cursor size`
            cursor_size: get_setting("accessibility.cursor_size")
                .and_then(|v| v.parse::<usize>().ok())
                .map_or(d.cursor_size, |step| [24, 32, 48, 64][step.clamp(1, 4) - 1]),
            focus_mode,
            animations: parse_bool(get_setting("wm.animations"), d.animations),
            display_scale_120: get_setting("display.scale")
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .map_or(d.display_scale_120, |v| (v.clamp(0.75, 3.0) * 120.0).round() as u32),
            transparency: parse_bool(get_setting("wm.transparency"), d.transparency),
            window_effects: parse_bool(get_setting("wm.window_effects"), d.window_effects),
            wm_mode: match get_setting("wm.mode") {
                Some(v) => WmMode::parse(&v).unwrap_or_else(|| {
                    warn!("ignoring unknown wm.mode {v:?}");
                    d.wm_mode
                }),
                None => d.wm_mode,
            },
            icon_radius: get_setting("icons.corner_radius")
                .and_then(|v| v.parse::<u32>().ok())
                .map_or(d.icon_radius, |v| v.clamp(1, 100)),
            // One radius for the window and its outline (the outline is concentric with it).
            corner_radii: [get_setting("wm.corner_radius")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(d.corner_radii[0]); 4],
            buttons: ["minimize", "maximize", "close"]
                .map(|b| parse_bool(get_setting(&format!("wm.button_{b}")), true)),
            stroke: get_setting("wm.stroke").as_deref() == Some("1"),
            stroke_color: get_setting("wm.stroke_color")
                .and_then(|v| parse_hex_color(&v))
                .unwrap_or(d.stroke_color),
            stroke_size: get_setting("wm.stroke_size")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(d.stroke_size),
            dark_theme: get_setting("appearance.theme").is_some_and(|t| t.eq_ignore_ascii_case("dark")),
            toast_position: get_setting("notifications.position").map_or(d.toast_position, |v| Position::parse(&v)),
            keyboard: KeyboardConfig {
                layouts,
                model: get_setting("keyboard.model").unwrap_or(d.keyboard.model),
                variant: get_setting("keyboard.variant").unwrap_or(d.keyboard.variant),
                options: get_setting("keyboard.options").unwrap_or(d.keyboard.options),
            },
        }
    }

    /// Initial config for startup: never blocks longer than
    /// [`INITIAL_READ_TIMEOUT`].
    pub fn load_initial() -> Self {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(Config::load());
        });
        match rx.recv_timeout(INITIAL_READ_TIMEOUT) {
            Ok(config) => {
                info!(?config, "loaded VamoraSys settings");
                config
            }
            Err(_) => {
                warn!("reading VamoraSys settings timed out, using defaults");
                Config::default()
            }
        }
    }
}

/// Re-reads the settings in the background and sends the new [`Config`] to the
/// compositor whenever it differs from the previous one.
pub fn spawn_watcher(initial: Config, sender: Sender<Config>) {
    let spawned = thread::Builder::new()
        .name("vamorasys-watch".into())
        .spawn(move || {
            let mut last = initial;
            loop {
                thread::sleep(POLL_INTERVAL);
                let current = Config::load();
                if current != last {
                    debug!(?current, "VamoraSys settings changed");
                    if sender.send(current.clone()).is_err() {
                        return; // compositor is gone
                    }
                    last = current;
                }
            }
        });
    if let Err(err) = spawned {
        warn!("could not start settings watcher: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_parse_lowercase_only() {
        for (v, m) in [
            ("monocle", WmMode::Monocle),
            ("master-stack", WmMode::MasterStack),
            ("stacking", WmMode::Stacking),
            ("tiling", WmMode::Tiling),
            ("overview", WmMode::Overview),
        ] {
            assert_eq!(WmMode::parse(v), Some(m));
        }
        assert_eq!(WmMode::parse("Tiling"), None);
        assert_eq!(WmMode::parse("floating"), None);
    }

    #[test]
    fn hex_colors() {
        assert_eq!(parse_hex_color("#7dd3fc"), Some([0x7d, 0xd3, 0xfc, 255]));
        assert_eq!(parse_hex_color("#7dd3fc80"), Some([0x7d, 0xd3, 0xfc, 0x80]));
        assert_eq!(parse_hex_color("#fff"), Some([255, 255, 255, 255]));
        assert_eq!(parse_hex_color("#f008"), Some([255, 0, 0, 0x88]));
        assert_eq!(parse_hex_color("7dd3fc"), None);
        assert_eq!(parse_hex_color("#12345"), None);
        assert_eq!(parse_hex_color("#gggggg"), None);
    }
}
