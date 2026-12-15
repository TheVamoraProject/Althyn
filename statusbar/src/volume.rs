//! Default audio sink state (volume and mute) from PipeWire/WirePlumber.
//!
//! Uses `wpctl`, which is also what the Volume tile provider uses.

use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume {
    /// 0–100, clamped for the indicator.
    pub level: i32,
    pub muted: bool,
}

/// Parse `wpctl get-volume @DEFAULT_AUDIO_SINK@`:
/// `Volume: 0.24` or `Volume: 0.24 [MUTED]`.
pub fn parse_get_volume(text: &str) -> Option<Volume> {
    let rest = text.trim().strip_prefix("Volume:")?.trim();
    let raw: f32 = rest.split_whitespace().next()?.parse().ok()?;
    if !raw.is_finite() {
        return None;
    }
    Some(Volume {
        level: (raw * 100.0).round().clamp(0.0, 100.0) as i32,
        muted: rest.contains("[MUTED]"),
    })
}

pub fn read() -> Volume {
    let fallback = Volume { level: 100, muted: false };
    let out = Command::new("timeout")
        .args(["1", "wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output();
    let Ok(out) = out else { return fallback };
    if !out.status.success() {
        return fallback;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_get_volume(&text).unwrap_or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_unmuted_levels() {
        assert_eq!(parse_get_volume("Volume: 0.24\n"), Some(Volume { level: 24, muted: false }));
        assert_eq!(parse_get_volume("Volume: 1.00"), Some(Volume { level: 100, muted: false }));
        assert_eq!(parse_get_volume("Volume: 0.00"), Some(Volume { level: 0, muted: false }));
    }

    #[test]
    fn parses_muted_and_clamps() {
        assert_eq!(parse_get_volume("Volume: 0.65 [MUTED]"), Some(Volume { level: 65, muted: true }));
        assert_eq!(parse_get_volume("Volume: 1.50"), Some(Volume { level: 100, muted: false }));
        assert_eq!(parse_get_volume("Volume: 0.005"), Some(Volume { level: 1, muted: false }));
    }

    #[test]
    fn rejects_bad_output() {
        assert_eq!(parse_get_volume(""), None);
        assert_eq!(parse_get_volume("Volume: nope"), None);
        assert_eq!(parse_get_volume("Not a sink"), None);
    }
}
