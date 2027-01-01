//! Start-menu key: VamoraSys `keyboard.startmenu_key`. Opening goes through the
//! bar's D-Bus API, so the compositor only has to spot the key.
//!
//! Values: `super`, `ctrl`, `alt` (tapped alone), `alt+space`, `ctrl+space`,
//! `copilot` (the Copilot key sends Super+Shift+F23, matched by keycode), `menu`, `pause`,
//! `scrolllock`, `f13`..`f24`, `launch1`..`launch9`, or `none`.

use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use smithay::input::keyboard::xkb::keysyms;

/// Matched by keysym, or by physical keycode for keys whose keysym depends on
/// the keymap (F13-F24 become XF86 keys with the evdev rules).
#[derive(Clone, PartialEq)]
enum Key {
    Sym(u32),
    Code(u32),
}

#[derive(Clone, PartialEq)]
enum Binding {
    /// A modifier tapped on its own; opens on release.
    Tap(Vec<u32>),
    /// A plain key; opens on press.
    Press(Key),
    Chord { ctrl: bool },
    Off,
}

fn parse(value: &str) -> Binding {
    let sym = |sym| Binding::Press(Key::Sym(sym));
    match value {
        "none" => Binding::Off,
        "ctrl" => Binding::Tap(vec![keysyms::KEY_Control_L, keysyms::KEY_Control_R]),
        "alt" => Binding::Tap(vec![keysyms::KEY_Alt_L, keysyms::KEY_Alt_R]),
        "alt+space" => Binding::Chord { ctrl: false },
        "ctrl+space" => Binding::Chord { ctrl: true },
        "copilot" => Binding::Press(Key::Code(201)),
        "menu" => sym(keysyms::KEY_Menu),
        "pause" => sym(keysyms::KEY_Pause),
        "scrolllock" => sym(keysyms::KEY_Scroll_Lock),
        other => other
            .strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (13..=24).contains(n))
            .map(|n| Binding::Press(Key::Code(178 + n)))
            .or_else(|| {
                other.strip_prefix("launch").and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=9).contains(n))
                    .map(|n| sym(keysyms::KEY_XF86Launch0 + n))
            })
            .unwrap_or_else(|| Binding::Tap(vec![keysyms::KEY_Super_L, keysyms::KEY_Super_R])),
    }
}

static CACHE: Mutex<Option<(Instant, Binding)>> = Mutex::new(None);
static TAP_ALONE: AtomicBool = AtomicBool::new(false);

fn default_binding() -> Binding {
    parse("super")
}

fn read_binding() -> Binding {
    parse(&crate::sys::get("keyboard.startmenu_key").map(|v| v.trim().to_lowercase()).unwrap_or_default())
}

/// The configured key, re-read in the background at most every 5 seconds.
fn binding() -> Binding {
    let mut cache = CACHE.lock().unwrap();
    if cache.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(5)) {
        let current = cache.as_ref().map_or_else(default_binding, |(_, b)| b.clone());
        *cache = Some((Instant::now(), current));
        std::thread::spawn(|| {
            let fresh = read_binding();
            *CACHE.lock().unwrap() = Some((Instant::now(), fresh));
        });
    }
    cache.as_ref().map_or_else(default_binding, |(_, b)| b.clone())
}

fn open_start_menu() {
    std::thread::spawn(|| {
        let _ = Command::new("althyn-startmenu")
            .args(["toggle", "popup"])
            .stdin(Stdio::null())
            .status();
    });
}

/// Super+Space: opens the launcher, or closes it when it is already open.
pub fn toggle_launcher() {
    std::thread::spawn(|| {
        let _ = Command::new("sh")
            .args(["-c", "pkill -x althyn-launcher || exec althyn-launcher"])
            .stdin(Stdio::null())
            .status();
    });
}

/// The compositor used the held modifier for its own shortcut, so letting go
/// of it must not count as a tap (which would open the start menu).
pub fn cancel_tap() {
    TAP_ALONE.store(false, Ordering::Relaxed);
}

/// Feeds one key event; returns true when the key was the start-menu shortcut
/// and must not reach the focused client.
pub fn on_key(sym: u32, code: u32, pressed: bool, ctrl: bool, alt: bool) -> bool {
    match (binding(), pressed) {
        // Modifier taps open on release, and only if nothing else was pressed meanwhile.
        (Binding::Tap(syms), true) => {
            TAP_ALONE.store(syms.contains(&sym), Ordering::Relaxed);
            false
        }
        (Binding::Tap(syms), false) => {
            if syms.contains(&sym) && TAP_ALONE.swap(false, Ordering::Relaxed) {
                open_start_menu();
            }
            false
        }
        (Binding::Press(key), pressed) if key == Key::Sym(sym) || key == Key::Code(code) => {
            if pressed {
                open_start_menu();
            }
            true
        }
        (Binding::Chord { ctrl: wants_ctrl }, true)
            if sym == keysyms::KEY_space && (if wants_ctrl { ctrl && !alt } else { alt && !ctrl }) =>
        {
            open_start_menu();
            true
        }
        _ => false,
    }
}

/// Modifiers of the desktop-switch shortcut (`keyboard.desktop_shortcut`: `ctrl+alt` (default),
/// `ctrl+super`, `alt+super`, `super`, `none`) as (ctrl, alt, logo); None = off.
static DESKTOP_CACHE: Mutex<Option<(Instant, Option<(bool, bool, bool)>)>> = Mutex::new(None);

fn parse_desktop(value: &str) -> Option<(bool, bool, bool)> {
    match value {
        "none" => None,
        "ctrl+super" => Some((true, false, true)),
        "alt+super" => Some((false, true, true)),
        "super" => Some((false, false, true)),
        _ => Some((true, true, false)),
    }
}

pub fn desktop_modifiers() -> Option<(bool, bool, bool)> {
    let mut cache = DESKTOP_CACHE.lock().unwrap();
    if cache.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(5)) {
        let current = cache.as_ref().map_or_else(|| parse_desktop(""), |(_, m)| *m);
        *cache = Some((Instant::now(), current));
        std::thread::spawn(|| {
            let fresh = parse_desktop(&crate::sys::get("keyboard.desktop_shortcut").map(|v| v.trim().to_lowercase()).unwrap_or_default());
            *DESKTOP_CACHE.lock().unwrap() = Some((Instant::now(), fresh));
        });
    }
    cache.as_ref().map_or_else(|| parse_desktop(""), |(_, m)| *m)
}
