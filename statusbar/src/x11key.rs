//! X11 twin of the compositor's start-menu key (VamoraSys
//! `keyboard.startmenu_key`, see compositor/src/shortcut.rs for the values):
//! watches raw key events, no key grabs, so other shortcuts keep working.

use std::collections::HashSet;
use std::thread;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _, XIEventMask};
use x11rb::protocol::xproto::ConnectionExt as _;

const CTRL: [u32; 2] = [0xffe3, 0xffe4];
const ALT: [u32; 2] = [0xffe9, 0xffea];
const SUPER: [u32; 2] = [0xffeb, 0xffec];
const SPACE: u32 = 0x20;

/// X11 keycode of the physical P key (evdev KEY_P = 25, X11 adds 8).
const X11_KEY_P: u32 = 33;
/// X11 keycode of the Copilot key (evdev KEY_F23 = 193, X11 adds 8).
const X11_KEY_COPILOT: u32 = 201;

/// Media/function keys handled by the shared `althyn-hotkey` helper.
fn media_action(sym: u32, code: u32, super_down: bool, ctrl_down: bool, alt_down: bool) -> Option<&'static str> {
    Some(match sym {
        0x1008_ff13 => "volume-up",
        0x1008_ff11 => "volume-down",
        0x1008_ff12 => "volume-mute",
        0x1008_ffb2 => "mic-mute",
        0x1008_ff02 => "brightness-up",
        0x1008_ff03 => "brightness-down",
        0xff61 | 0xff15 => "screenshot", // Print / Sys_Req
        0x1008_ff1d => "calculator",
        0x1008_ff59 | 0x1008_11af | 0x1008_10f5 => "screen-cast", // XF86Display / DisplayToggle / DisplayOff
        // Copilot is a physical key (Super+Shift+F23), so match its keycode.
        _ if code == X11_KEY_COPILOT => "copilot",
        // Dell Fn+F8 arrives as Super+P (Windows' display-switch shortcut).
        _ if (code == X11_KEY_P || matches!(sym, 0x70 | 0x50)) && super_down && !ctrl_down && !alt_down => "screen-cast",
        _ => return None,
    })
}

/// Keys where holding the button repeats the action.
fn repeats(action: &str) -> bool {
    matches!(action, "volume-up" | "volume-down" | "brightness-up" | "brightness-down")
}

fn run_helper(action: &'static str) {
    thread::spawn(move || {
        let _ = std::process::Command::new("althyn-hotkey")
            .arg(action)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
}

/// By keysym, or by keycode when the keysym depends on the keymap.
enum Key {
    Sym(u32),
    Code(u32),
}

enum Binding {
    Tap(&'static [u32]),
    Press(Key),
    Chord { ctrl: bool },
    Off,
}

fn parse(value: &str) -> Binding {
    match value {
        "none" => Binding::Off,
        "ctrl" => Binding::Tap(&CTRL),
        "alt" => Binding::Tap(&ALT),
        "alt+space" => Binding::Chord { ctrl: false },
        "ctrl+space" => Binding::Chord { ctrl: true },
        "copilot" => Binding::Press(Key::Code(201)),
        "menu" => Binding::Press(Key::Sym(0xff67)),
        "pause" => Binding::Press(Key::Sym(0xff13)),
        "scrolllock" => Binding::Press(Key::Sym(0xff14)),
        other => other
            .strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (13..=24).contains(n))
            .map(|n| Binding::Press(Key::Code(178 + n)))
            .or_else(|| {
                other.strip_prefix("launch").and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=9).contains(n))
                    .map(|n| Binding::Press(Key::Sym(0x1008_ff40 + n)))
            })
            .unwrap_or(Binding::Tap(&SUPER)),
    }
}

fn read_binding() -> Binding {
    parse(&althyn_common::shell::setting("keyboard.startmenu_key").to_lowercase())
}

pub fn watch() {
    thread::spawn(|| {
        if let Err(err) = run() {
            eprintln!("althyn-bar: start-menu key unavailable on X11 ({err})");
        }
    });
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen_num].root;
    conn.xinput_xi_query_version(2, 0)?.reply()?;
    let mask = xinput::EventMask {
        deviceid: 1, // all master devices
        mask: vec![XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE],
    };
    conn.xinput_xi_select_events(root, &[mask])?;
    conn.flush()?;

    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per = map.keysyms_per_keycode as usize;
    let sym_of = |code: u32| -> u32 {
        let i = (code as usize).saturating_sub(min as usize) * per;
        map.keysyms.get(i).copied().unwrap_or(0)
    };

    let mut held: HashSet<u32> = HashSet::new();
    let mut tap_alone = false;
    let mut binding = read_binding();
    let mut read_at = Instant::now();

    loop {
        let Some(event) = conn.poll_for_event()? else {
            thread::sleep(Duration::from_millis(15));
            if read_at.elapsed() > Duration::from_secs(5) {
                binding = read_binding();
                read_at = Instant::now();
            }
            continue;
        };
        let (pressed, code) = match event {
            Event::XinputRawKeyPress(e) => (true, e.detail),
            Event::XinputRawKeyRelease(e) => (false, e.detail),
            _ => continue,
        };
        let sym = sym_of(code);
        let fresh = if pressed { held.insert(code) } else { held.remove(&code) && false };
        let holding = |syms: &[u32]| held.iter().any(|c| syms.contains(&sym_of(*c)));
        let open = match &binding {
            Binding::Tap(syms) if pressed => {
                tap_alone = syms.contains(&sym);
                false
            }
            Binding::Tap(syms) => syms.contains(&sym) && std::mem::take(&mut tap_alone),
            Binding::Press(key) => pressed && fresh && match key { Key::Sym(s) => sym == *s, Key::Code(c) => code == *c },
            Binding::Chord { ctrl } => {
                pressed && fresh && sym == SPACE && if *ctrl { holding(&CTRL) && !holding(&ALT) } else { holding(&ALT) && !holding(&CTRL) }
            }
            Binding::Off => false,
        };
        if open {
            crate::menuapi::request_toggle();
            continue;
        }
        if pressed
            && let Some(action) = media_action(sym, code, holding(&SUPER), holding(&CTRL), holding(&ALT))
            && (fresh || repeats(action))
        {
            run_helper(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_keys_map_to_helper_actions() {
        assert_eq!(media_action(0x1008_ff13, 0, false, false, false), Some("volume-up"));
        assert_eq!(media_action(0x1008_ff11, 0, false, false, false), Some("volume-down"));
        assert_eq!(media_action(0x1008_ff12, 0, false, false, false), Some("volume-mute"));
        assert_eq!(media_action(0x1008_ffb2, 0, false, false, false), Some("mic-mute"));
        assert_eq!(media_action(0x1008_ff02, 0, false, false, false), Some("brightness-up"));
        assert_eq!(media_action(0x1008_ff03, 0, false, false, false), Some("brightness-down"));
        assert_eq!(media_action(0xff61, 107, false, false, false), Some("screenshot"));
        assert_eq!(media_action(0xff15, 107, false, false, false), Some("screenshot"));
        assert_eq!(media_action(0x1008_ff1d, 0, false, false, false), Some("calculator"));
        assert_eq!(media_action(0x1008_ff59, 0, false, false, false), Some("screen-cast"));
        assert_eq!(media_action(0xffd5, X11_KEY_COPILOT, true, false, false), Some("copilot"));
    }

    #[test]
    fn display_key_chord_is_super_p_only() {
        assert_eq!(media_action(0x70, X11_KEY_P, false, false, false), None);
        assert_eq!(media_action(0x70, X11_KEY_P, true, false, false), Some("screen-cast"));
        assert_eq!(media_action(0x70, X11_KEY_P, true, true, false), None);
        assert_eq!(media_action(0x70, X11_KEY_P, true, false, true), None);
        // Works regardless of which symbol the active layout gives the P key.
        assert_eq!(media_action(0x72, X11_KEY_P, true, false, false), Some("screen-cast"));
    }
}
