//! Fallback desktop menu, drawn by the compositor itself.
//!
//! Right-click on an empty desktop (nothing under the pointer: no window, no
//! layer surface) opens it. It exists for the day the shell components do not
//! start: the session stays usable and can always be left.

use std::{
    process::{Command, Stdio},
    sync::Mutex,
};

use smithay::{
    backend::renderer::element::memory::MemoryRenderBuffer,
    utils::{Logical, Point},
};
use tracing::{info, warn};

use crate::state::State;

pub const W: i32 = 236;
const ITEM_H: i32 = 36;
const PAD: i32 = 6;
/// Extra gap above the last item (Exit).
const SEP: i32 = 10;
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;

#[derive(Clone, Copy)]
pub enum Action {
    Run(&'static str),
    Exit,
}

const TERMINAL: &str = "althyn-terminal || vamora-terminal || x-terminal-emulator || foot || kitty || alacritty || xterm";
const SHELL: &str = "(althyn-bar &) ; (althyn-dock &) ; (althyn-home &)";

pub const ITEMS: &[(&str, Action)] = &[
    ("Launcher", Action::Run("althyn-launcher")),
    ("Terminal", Action::Run(TERMINAL)),
    ("Settings", Action::Run("vamora-settings")),
    ("Start shell (bar, dock, home)", Action::Run(SHELL)),
    ("Power menu", Action::Run("althyn-power")),
    ("Exit Althyn", Action::Exit),
];

pub struct RootMenu {
    /// Top-left, global logical coordinates.
    pub pos: Point<i32, Logical>,
    pub hover: Option<usize>,
    /// Rasterized menu for (hover, dark, scale).
    pub buf: Option<((Option<usize>, bool, i32), MemoryRenderBuffer)>,
}

pub static MENU: Mutex<Option<RootMenu>> = Mutex::new(None);

pub fn is_open() -> bool {
    MENU.lock().map(|m| m.is_some()).unwrap_or(false)
}

pub fn close() {
    if let Ok(mut m) = MENU.lock() {
        *m = None;
    }
}

pub fn size() -> (i32, i32) {
    (W, PAD * 2 + ITEMS.len() as i32 * ITEM_H + SEP)
}

fn item_y(i: usize) -> i32 {
    PAD + i as i32 * ITEM_H + if i + 1 == ITEMS.len() { SEP } else { 0 }
}

fn item_at(menu: Point<i32, Logical>, pos: Point<f64, Logical>) -> Option<usize> {
    let (x, y) = (pos.x - menu.x as f64, pos.y - menu.y as f64);
    if x < PAD as f64 || x >= (W - PAD) as f64 {
        return None;
    }
    (0..ITEMS.len()).find(|&i| y >= item_y(i) as f64 && y < (item_y(i) + ITEM_H) as f64)
}

/// Pointer moved: highlight the item under it.
pub fn hover(pos: Point<f64, Logical>) {
    if let Ok(mut guard) = MENU.lock()
        && let Some(m) = guard.as_mut()
    {
        m.hover = item_at(m.pos, pos);
    }
}

pub fn rasterize(hover: Option<usize>, dark: bool, scale: i32) -> Vec<u8> {
    use crate::titlebar::{Canvas, draw_text};
    let (w, h) = size();
    let s = scale as f32;
    let mut c = Canvas::new(w * scale, h * scale);
    let fg: [f32; 3] = if dark { [0.957, 0.957, 0.965] } else { [0.094, 0.094, 0.106] };
    let muted: [f32; 3] = if dark { [0.631, 0.631, 0.667] } else { [0.322, 0.322, 0.357] };
    let danger: [f32; 3] = [0.937, 0.267, 0.267];
    let last = ITEMS.len() - 1;

    // divider above Exit
    c.rounded_rect(
        (PAD + 10) * scale,
        (item_y(last) - SEP / 2) * scale,
        (W - 2 * PAD - 20) * scale,
        scale.max(1),
        0.0,
        muted,
        0.25,
    );
    for (i, (label, action)) in ITEMS.iter().enumerate() {
        let y = item_y(i);
        let color = if matches!(action, Action::Exit) { danger } else { fg };
        if hover == Some(i) {
            c.rounded_rect(PAD * scale, y * scale, (W - 2 * PAD) * scale, ITEM_H * scale, 9.0 * s, color, 0.14);
        }
        draw_text(
            &mut c,
            label,
            (PAD + 12) as f32 * s,
            (y + ITEM_H / 2 + 5) as f32 * s,
            14.0 * s,
            color,
            1.0,
            (W - PAD - 8) as f32 * s,
        );
    }
    c.into_argb()
}

impl State {
    /// A pointer press while no shell is under the pointer. Returns true when
    /// the menu used it up (opened, closed, or ran an item).
    pub fn root_menu_press(&mut self, button: u32, pos: Point<f64, Logical>) -> bool {
        let open_at = MENU.lock().ok().and_then(|m| m.as_ref().map(|m| m.pos));
        if let Some(menu_pos) = open_at {
            let hit = item_at(menu_pos, pos);
            close();
            if button == BTN_LEFT
                && let Some(i) = hit
            {
                self.root_menu_run(ITEMS[i].1);
            }
            return true;
        }
        if button != BTN_RIGHT
            || !matches!(self.window_hit(pos), crate::shell::WindowHit::None)
            || self.surface_under(pos).is_some()
        {
            return false;
        }
        let geo = self
            .active_output()
            .and_then(|o| self.space.output_geometry(&o))
            .unwrap_or_default();
        let (w, h) = size();
        let x = (pos.x as i32).min(geo.loc.x + geo.size.w - w - 6).max(geo.loc.x + 6);
        let y = (pos.y as i32).min(geo.loc.y + geo.size.h - h - 6).max(geo.loc.y + 6);
        if let Ok(mut m) = MENU.lock() {
            *m = Some(RootMenu { pos: (x, y).into(), hover: item_at((x, y).into(), pos), buf: None });
        }
        true
    }

    fn root_menu_run(&mut self, action: Action) {
        match action {
            Action::Exit => {
                info!("leaving Althyn from the fallback menu");
                self.loop_signal.stop();
            }
            Action::Run(cmd) => match Command::new("sh").arg("-c").arg(cmd).stdin(Stdio::null()).spawn() {
                Ok(_) => info!(%cmd, "started from the fallback menu"),
                Err(err) => warn!(%cmd, "could not start from the fallback menu: {err}"),
            },
        }
    }
}
