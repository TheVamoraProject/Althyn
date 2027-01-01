//! Default audio sink state (volume and mute) from PipeWire/WirePlumber.
//!
//! Uses `wpctl`, which is also what the Volume tile provider uses.

use std::collections::HashMap;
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
    try_read().unwrap_or(Volume { level: 100, muted: false })
}

/// `pactl info`: "Default Sink: sink.primary_output"
pub fn parse_pactl_default_sink(info: &str) -> Option<String> {
    info.lines()
        .find_map(|line| line.trim().strip_prefix("Default Sink:"))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

/// `pactl list sinks`: the volume and mute state of the sink called `default`.
/// PulseAudio 14 has no `get-sink-volume`/`get-sink-mute`, so the full list is parsed.
pub fn parse_pactl_sink_state(text: &str, default: &str) -> Option<Volume> {
    for block in text.split("\nSink #") {
        let mut name = String::new();
        let mut muted = false;
        let mut level = None;
        for line in block.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("Name:") {
                name = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Mute:") {
                muted = v.trim().eq_ignore_ascii_case("yes");
            } else if level.is_none()
                && let Some(v) = line.strip_prefix("Volume:")
                && let Some(before) = v.split('%').next()
                && let Some(num) = before.rsplit(|c: char| !c.is_ascii_digit()).next()
                && let Ok(pct) = num.parse::<i32>()
            {
                level = Some(pct.clamp(0, 100));
            }
        }
        if !name.is_empty() && name == default {
            return level.map(|level| Volume { level, muted });
        }
    }
    None
}

fn pactl_default_sink() -> Option<String> {
    run("pactl", &["info"]).and_then(|s| parse_pactl_default_sink(&s))
}

fn pactl_sink_state() -> Option<Volume> {
    let default = pactl_default_sink()?;
    let sinks = run("pactl", &["list", "sinks"])?;
    parse_pactl_sink_state(&sinks, &default)
}

/// `None` when neither PipeWire/WirePlumber nor PulseAudio can be read (a caller that already
/// has a value should keep it instead of jumping to a made-up one).
pub fn try_read() -> Option<Volume> {
    if let Ok(out) = Command::new("timeout")
        .args(["1", "wpctl", "get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        && out.status.success()
        && let Some(volume) = parse_get_volume(&String::from_utf8_lossy(&out.stdout))
    {
        return Some(volume);
    }
    pactl_sink_state()
}


/// What the default sound output is, for the volume indicator's icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    /// The device's own speakers (phone / laptop): plain volume icon.
    Speaker,
    Headphones,
    Bluetooth,
    /// HDMI / DisplayPort (a monitor or TV).
    Hdmi,
    Usb,
}

impl Output {
    pub fn name(self) -> &'static str {
        match self {
            Self::Speaker => "speaker",
            Self::Headphones => "headphones",
            Self::Bluetooth => "bluetooth",
            Self::Hdmi => "hdmi",
            Self::Usb => "usb",
        }
    }
}

/// Decides the output kind from a sink's properties (keys lowercase, `-` written as `_`),
/// its active port (`analog-output-headphones`, `hdmi-output-0`, ...) and node name.
pub fn classify(props: &HashMap<String, String>, port: &str, name: &str) -> Output {
    let get = |k: &str| props.get(k).map_or("", String::as_str).to_lowercase();
    let (port, name) = (port.to_lowercase(), name.to_lowercase());
    let (bus, api, form, icon) = (get("device.bus"), get("device.api"), get("device.form_factor"), get("device.icon_name"));
    if name.starts_with("bluez") || bus == "bluetooth" || api == "bluez5" || icon.contains("bluetooth") {
        Output::Bluetooth
    } else if ["hdmi", "displayport"].iter().any(|k| port.contains(k) || name.contains(k)) {
        Output::Hdmi
    } else if ["headphone", "headset", "earphone"].iter().any(|k| port.contains(k) || icon.contains(k))
        || matches!(form.as_str(), "headphone" | "headset" | "hands-free" | "handset")
    {
        Output::Headphones
    } else if bus == "usb" {
        Output::Usb
    } else {
        Output::Speaker
    }
}

fn unquote(v: &str) -> String {
    v.trim().trim_matches('"').to_string()
}

/// `pactl list sinks`: the block of the sink called `default`.
pub fn parse_pactl_sinks(text: &str, default: &str) -> Option<Output> {
    for block in text.split("\nSink #") {
        let mut name = String::new();
        let mut port = String::new();
        let mut props = HashMap::new();
        for line in block.lines() {
            let line = line.trim();
            if let Some(v) = line.strip_prefix("Name:") {
                name = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("Active Port:") {
                port = v.trim().to_string();
            } else if let Some((k, v)) = line.split_once(" = ") {
                props.insert(k.trim().to_lowercase().replace('-', "_"), unquote(v));
            }
        }
        if !name.is_empty() && name == default {
            return Some(classify(&props, &port, &name));
        }
    }
    None
}

/// `wpctl inspect @DEFAULT_AUDIO_SINK@` (fallback when `pactl` is missing).
pub fn parse_wpctl_inspect(text: &str) -> Output {
    let mut props = HashMap::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('*').trim();
        if let Some((k, v)) = line.split_once(" = ") {
            props.insert(k.trim().to_lowercase().replace('-', "_"), unquote(v));
        }
    }
    let name = props.get("node.name").cloned().unwrap_or_default();
    classify(&props, "", &name)
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("timeout").arg("1").arg(cmd).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The default sink's kind, or `None` when nothing can be read.
pub fn try_read_output() -> Option<Output> {
    let default = run("pactl", &["get-default-sink"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(pactl_default_sink);
    if let (Some(default), Some(sinks)) = (default, run("pactl", &["list", "sinks"])) {
        if let Some(kind) = parse_pactl_sinks(&sinks, &default) {
            return Some(kind);
        }
    }
    run("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"]).map(|t| parse_wpctl_inspect(&t))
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
    fn reads_pulseaudio_sink_state() {
        let info = "Server Name: pulseaudio\nDefault Sink: sink.primary_output\nDefault Source: source.primary_input\n";
        assert_eq!(parse_pactl_default_sink(info).as_deref(), Some("sink.primary_output"));
        assert_eq!(parse_pactl_default_sink("Server Name: pulseaudio\n"), None);
        let sinks = "Sink #0
\tState: RUNNING
\tName: sink.primary_output
\tMute: yes
\tVolume: front-left: 3276 /   5% / -78.07 dB,   front-right: 3276 /   5% / -78.07 dB
\t        balance 0.00
\tBase Volume: 65536 / 100% / 0.00 dB
\tMonitor Source: sink.primary_output.monitor

Sink #1
\tName: other
\tMute: no
\tVolume: mono: 65536 / 100% / 0.00 dB
";
        assert_eq!(parse_pactl_sink_state(sinks, "sink.primary_output"), Some(Volume { level: 5, muted: true }));
        assert_eq!(parse_pactl_sink_state(sinks, "other"), Some(Volume { level: 100, muted: false }));
        assert_eq!(parse_pactl_sink_state(sinks, "missing"), None);
    }

    #[test]
    fn rejects_bad_output() {
        assert_eq!(parse_get_volume(""), None);
        assert_eq!(parse_get_volume("Volume: nope"), None);
        assert_eq!(parse_get_volume("Not a sink"), None);
    }

    const SINKS: &str = "Sink #47
\tState: RUNNING
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo
\tActive Port: analog-output-headphones
\tProperties:
\t\tdevice.bus = \"pci\"
\t\tdevice.form_factor = \"internal\"

Sink #52
\tName: bluez_output.AA_BB.1
\tActive Port: headset-output
\tProperties:
\t\tdevice.api = \"bluez5\"
\t\tdevice.form_factor = \"headset\"

Sink #60
\tName: alsa_output.pci-0000_01_00.1.hdmi-stereo
\tActive Port: hdmi-output-0
\tProperties:
\t\tdevice.bus = \"pci\"

Sink #61
\tName: alsa_output.usb-DAC.analog-stereo
\tActive Port: analog-output
\tProperties:
\t\tdevice.bus = \"usb\"

Sink #62
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo.2
\tActive Port: analog-output-speaker
\tProperties:
\t\tdevice.form_factor = \"internal\"
";

    #[test]
    fn classifies_pactl_sinks() {
        assert_eq!(parse_pactl_sinks(SINKS, "alsa_output.pci-0000_00_1f.3.analog-stereo"), Some(Output::Headphones));
        assert_eq!(parse_pactl_sinks(SINKS, "bluez_output.AA_BB.1"), Some(Output::Bluetooth));
        assert_eq!(parse_pactl_sinks(SINKS, "alsa_output.pci-0000_01_00.1.hdmi-stereo"), Some(Output::Hdmi));
        assert_eq!(parse_pactl_sinks(SINKS, "alsa_output.usb-DAC.analog-stereo"), Some(Output::Usb));
        assert_eq!(parse_pactl_sinks(SINKS, "alsa_output.pci-0000_00_1f.3.analog-stereo.2"), Some(Output::Speaker));
        assert_eq!(parse_pactl_sinks(SINKS, "nope"), None);
    }

    #[test]
    fn classifies_wpctl_inspect() {
        let speaker = "id 50, type PipeWire:Interface:Node\n  * node.name = \"alsa_output.pci.analog-stereo\"\n    device.form-factor = \"internal\"\n    device.bus = \"pci\"\n";
        let headset = "  * node.name = \"alsa_output.usb-x\"\n    device.form-factor = \"headset\"\n    device.bus = \"usb\"\n";
        assert_eq!(parse_wpctl_inspect(speaker), Output::Speaker);
        assert_eq!(parse_wpctl_inspect(headset), Output::Headphones);
        assert_eq!(parse_wpctl_inspect(""), Output::Speaker);
    }
}
