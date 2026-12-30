//! Small VamoraSys reads and shell actions shared by the Althyn programs.

use std::process::{Command, Stdio};

/// `vamorasys settings get <key>` (trimmed), or "" when unset or unavailable.
pub fn setting(key: &str) -> String {
    crate::sys::get(key).unwrap_or_default()
}

/// A whole-number setting, or `default` when unset or not a number.
pub fn setting_int(key: &str, default: i32) -> i32 {
    setting(key).parse().unwrap_or(default)
}

/// Asks VamoraSys (never reads /etc/VamoraSys/device.vmf directly). Never run via sudo.
pub fn form_factor() -> String {
    crate::sys::get("device.form_factor").map(|f| f.to_lowercase()).filter(|f| !f.is_empty()).unwrap_or_else(|| "desktop".into())
}

pub fn is_touch_form() -> bool {
    matches!(form_factor().as_str(), "phone" | "flip-phone" | "foldable-phone" | "tablet" | "foldable-tablet")
}

/// `statusbar.size` in px (VamoraSys enforces the 29 px minimum, there is no maximum).
pub fn statusbar_size() -> i32 {
    // Phones get a slightly taller default for the notch / camera cut-out.
    let default = if matches!(form_factor().as_str(), "phone" | "flip-phone" | "foldable-phone") { 40 } else { 30 };
    setting_int("statusbar.size", default).max(29)
}

/// Opens the start menu through the bar's D-Bus API (`runner/althyn-startmenu`).
pub fn open_start_menu(mode: &str) {
    let mode = mode.to_owned();
    std::thread::spawn(move || {
        let _ = Command::new("althyn-startmenu").args(["open", &mode]).stdin(Stdio::null()).status();
    });
}

/// Motion of one `homescreen.unlock_animation` number, shared by the Homescreen
/// (icons) and the Dock so both play the same thing. Numbers are measured from
/// reference recordings (see docs/ANIMATIONS.md): every animation scales the
/// items about the screen centre from `scale` to 1 (plus a rise of `rise` x
/// screen height), fading in over `fade_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unlock {
    pub id: i32,
    pub name: &'static str,
    /// Icons start at this scale (about the screen centre) and settle to 1.
    pub scale: f32,
    /// Icons start this far below their place (fraction of screen height).
    pub rise: f32,
    /// Settle time of one icon.
    pub ms: u32,
    /// 0 = ease-out cubic, 1 = ease-out with overshoot.
    pub back: bool,
    pub overshoot: f32,
    pub fade_ms: u32,
    /// Extra delay per grid cell away from the centre (centre icons first).
    pub stagger_ms: u32,
    /// Icons wait this long before starting.
    pub delay_ms: u32,
    /// The dock: start scale, rise (fraction of screen height), start delay.
    pub dock_scale: f32,
    pub dock_rise: f32,
    pub dock_delay_ms: u32,
    /// Stagger sweeps diagonally from the top-left (column + half a row) instead of out from the centre.
    pub wave: bool,
}

/// 1 Default, 2 Bouncy, 3 Slow, 4 MIUI, 5 Zoom Out, 6 Vamora Wave. Any other number plays Default.
pub fn unlock(n: i32) -> Unlock {
    let default = Unlock { id: 1, name: "Default", scale: 1.7, rise: 0.0, ms: 180, back: false, overshoot: 0.0,
        fade_ms: 130, stagger_ms: 20, delay_ms: 100, dock_scale: 1.0, dock_rise: 0.031, dock_delay_ms: 0, wave: false };
    match n {
        2 => Unlock { id: 2, name: "Bouncy", ms: 290, back: true, overshoot: 0.7, stagger_ms: 45, delay_ms: 0, dock_rise: 0.03, dock_delay_ms: 200, ..default },
        3 => Unlock { id: 3, name: "Slow", ms: 340, fade_ms: 200, stagger_ms: 40, delay_ms: 0, dock_rise: 0.035, dock_delay_ms: 230, ..default },
        4 => Unlock { id: 4, name: "MIUI", scale: 1.33, rise: 0.09, ms: 300, back: true, overshoot: 1.2, fade_ms: 80, stagger_ms: 0, delay_ms: 0, dock_rise: 0.02, dock_delay_ms: 100, ..default },
        5 => Unlock { id: 5, name: "Zoom Out", scale: 0.85, ms: 170, fade_ms: 60, stagger_ms: 0, delay_ms: 0, dock_scale: 0.85, dock_rise: 0.0, dock_delay_ms: 0, ..default },
        // The dock's own entrance (rise + fade) applied to the icons, rippling in from the top-left.
        6 => Unlock { id: 6, name: "Vamora Wave", scale: 1.0, rise: 0.05, ms: 420, fade_ms: 260, stagger_ms: 45, delay_ms: 0, dock_rise: 0.05, dock_delay_ms: 350, wave: true, ..default },
        _ => default,
    }
}

/// `unlock(n)` as JSON for the QML side.
pub fn unlock_json(n: i32) -> String {
    let u = unlock(n);
    format!(
        "{{\"id\":{},\"name\":\"{}\",\"scale\":{},\"rise\":{},\"ms\":{},\"back\":{},\"overshoot\":{},\"fadeMs\":{},\"staggerMs\":{},\"delayMs\":{},\"dockScale\":{},\"dockRise\":{},\"dockDelayMs\":{},\"wave\":{}}}",
        u.id, u.name, u.scale, u.rise, u.ms, u.back, u.overshoot, u.fade_ms, u.stagger_ms, u.delay_ms, u.dock_scale, u.dock_rise, u.dock_delay_ms, u.wave
    )
}

/// `homescreen.unlock_animation` as JSON (`unlock_json`).
pub fn unlock_setting_json() -> String {
    unlock_json(setting_int("homescreen.unlock_animation", 1))
}

/// ALTHYN_ANIM_SLOW=<n> (>= 1) stretches the shell's animations n times, for
/// stepping through them when testing; the compositor reads the same variable.
pub fn anim_slow() -> f64 {
    std::env::var("ALTHYN_ANIM_SLOW").ok().and_then(|v| v.parse::<f64>().ok()).filter(|v| *v >= 1.0).unwrap_or(1.0)
}

#[cfg(test)]
mod unlock_tests {
    use super::*;

    #[test]
    fn numbers_pick_their_animation() {
        for (n, name) in [(1, "Default"), (2, "Bouncy"), (3, "Slow"), (4, "MIUI"), (5, "Zoom Out"), (6, "Vamora Wave")] {
            assert_eq!(unlock(n).name, name);
            assert_eq!(unlock(n).id, n);
        }
    }

    #[test]
    fn unknown_numbers_play_default() {
        for n in [-3, 0, 7, 99] {
            assert_eq!(unlock(n).id, 1);
        }
    }

    #[test]
    fn json_has_every_field() {
        let j = unlock_json(2);
        for key in ["id", "name", "scale", "rise", "ms", "back", "overshoot", "fadeMs", "staggerMs", "delayMs", "dockScale", "dockRise", "dockDelayMs", "wave"] {
            assert!(j.contains(&format!("\"{key}\":")), "{key} missing in {j}");
        }
        assert!(j.contains("\"name\":\"Bouncy\"") && j.contains("\"back\":true"));
    }
}

/// Whether the Althyn compositor has the screen locked (see its `lock::publish`).
/// Always false outside a Wayland session.
pub fn screen_locked() -> bool {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else { return false };
    std::fs::read_to_string(std::path::Path::new(&dir).join("vamora-locked")).is_ok_and(|s| s.trim() == "1")
}
