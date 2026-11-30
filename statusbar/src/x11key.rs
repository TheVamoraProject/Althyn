//! X11 twin of the compositor's start-menu key (VamoraSys
//! `keyboard.startmenu_key`, see compositor/src/shortcut.rs for the values):
//! watches raw key events, no key grabs, so other shortcuts keep working.

use std::collections::HashSet;
use std::process::Command;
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
    let out = Command::new("vamorasys").args(["settings", "get", "keyboard.startmenu_key"]).output();
    parse(&out.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_lowercase()).unwrap_or_default())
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
        }
    }
}
