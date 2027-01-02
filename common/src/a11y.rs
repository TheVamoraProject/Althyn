//! Accessibility preferences shared by the Althyn programs.
//!
//! Values live in VamoraSys under the `accessibility.*` table (see
//! `VamoraSys/src/database.rs`). Reads go through `crate::sys::get`, which is
//! answered from the daemon's in-memory cache, so QML can poll them without
//! spawning `vamorasys`.

use crate::sys;

fn flag(key: &str) -> bool {
    sys::get(key).is_some_and(|v| v.trim().eq_ignore_ascii_case("true"))
}

/// `accessibility.reduce_motion`: limit animations and transitions.
pub fn reduce_motion() -> bool {
    flag("accessibility.reduce_motion")
}

/// `accessibility.high_contrast`: raise contrast of text, borders and controls.
pub fn high_contrast() -> bool {
    flag("accessibility.high_contrast")
}

/// `accessibility.large_text`: scale interface text up.
pub fn large_text() -> bool {
    flag("accessibility.large_text")
}

/// Text scale factor for QML `font.pixelSize` values. 1.15 with Large Text on,
/// 1.0 otherwise. Kept small enough that existing fixed-height rows still fit.
pub fn text_scale() -> f64 {
    if large_text() { 1.15 } else { 1.0 }
}
