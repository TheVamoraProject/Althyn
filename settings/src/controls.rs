//! Real controls behind the Connections and Sound pages: Wi-Fi, Bluetooth,
//! Ethernet, airplane mode, volume and vibration.
//!
//! NetworkManager (`nmcli`), BlueZ (`bluetoothctl`), `rfkill`, PipeWire
//! (`wpctl`) / PulseAudio (`pactl`) are asked first; kernel files under /sys
//! are the fallback where that makes sense. Only std is used so the parsing
//! can be unit-tested without Qt.
//!
//! Anything that can take seconds (scanning, connecting, pairing) is started in
//! the background and the page polls for the result, so the UI never blocks.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

// ── process helpers ─────────────────────────────────────────────────────────

/// Runs a command with a short timeout and returns stdout on success.
fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new("timeout")
        .arg("3")
        .arg(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Same, but a failure becomes the command's own error text.
fn run_checked(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("timeout")
        .arg("10")
        .arg(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let text = String::from_utf8_lossy(if out.stderr.is_empty() { &out.stdout } else { &out.stderr })
        .trim()
        .to_string();
    Err(if text.is_empty() { format!("{cmd} failed") } else { text })
}

/// Starts a command in the background; `stdin_text` (a password) is written to
/// its stdin instead of being put on the command line where `ps` shows it.
fn spawn(cmd: &str, args: &[&str], stdin_text: Option<&str>) -> Result<(), String> {
    let mut child = Command::new("timeout")
        .arg("40")
        .arg(cmd)
        .args(args)
        .stdin(if stdin_text.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if let (Some(text), Some(mut stdin)) = (stdin_text, child.stdin.take()) {
        let _ = writeln!(stdin, "{text}");
    }
    // Reap it so it never lingers as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn have(cmd: &str) -> bool {
    Command::new("sh")
        .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Splits one line of `nmcli -t` output; `\:` and `\\` are escapes, not separators.
pub fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    fields.last_mut().unwrap().push(next);
                }
            }
            ':' => fields.push(String::new()),
            c => fields.last_mut().unwrap().push(c),
        }
    }
    fields
}

fn valid_mac(mac: &str) -> bool {
    let parts: Vec<&str> = mac.split(':').collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

// ── rfkill ──────────────────────────────────────────────────────────────────

/// rfkill's name for a radio ("wifi" in the UI is "wlan" in the kernel).
fn rfkill_type(kind: &str) -> Option<&'static str> {
    match kind {
        "wifi" => Some("wlan"),
        "bluetooth" => Some("bluetooth"),
        "wwan" => Some("wwan"),
        _ => None,
    }
}

/// Soft/hard-blocked flags of every rfkill switch of this type; empty = no such radio.
fn rfkill_switches(kind: &str) -> Vec<bool> {
    let Some(want) = rfkill_type(kind) else { return Vec::new() };
    let Ok(dir) = std::fs::read_dir("/sys/class/rfkill") else { return Vec::new() };
    let mut found = Vec::new();
    for e in dir.flatten() {
        let p = e.path();
        let t = std::fs::read_to_string(p.join("type")).unwrap_or_default();
        if t.trim() != want {
            continue;
        }
        let flag = |f: &str| std::fs::read_to_string(p.join(f)).map(|s| s.trim() == "1").unwrap_or(false);
        found.push(flag("soft") || flag("hard"));
    }
    found
}

fn rfkill_set(kind: &str, block: bool) -> Result<(), String> {
    let Some(name) = (match kind {
        "wifi" => Some("wifi"),
        "bluetooth" => Some("bluetooth"),
        "wwan" => Some("wwan"),
        _ => None,
    }) else {
        return Err(format!("unknown radio '{kind}'"));
    };
    if have("rfkill") {
        return run_checked("rfkill", &[if block { "block" } else { "unblock" }, name]).map(|_| ());
    }
    // No rfkill tool: write the kernel switch directly (needs the right permissions).
    let want = rfkill_type(kind).unwrap();
    let mut wrote = false;
    if let Ok(dir) = std::fs::read_dir("/sys/class/rfkill") {
        for e in dir.flatten() {
            let p = e.path();
            if std::fs::read_to_string(p.join("type")).unwrap_or_default().trim() == want
                && std::fs::write(p.join("soft"), if block { "1" } else { "0" }).is_ok()
            {
                wrote = true;
            }
        }
    }
    if wrote { Ok(()) } else { Err("rfkill is not available".into()) }
}

// ── radios: Wi-Fi, Bluetooth, airplane ──────────────────────────────────────

fn has_wireless_iface() -> bool {
    std::fs::read_dir("/sys/class/net")
        .map(|d| d.flatten().any(|e| e.path().join("wireless").exists() || e.path().join("phy80211").exists()))
        .unwrap_or(false)
}

fn has_bluetooth_adapter() -> bool {
    std::fs::read_dir("/sys/class/bluetooth").map(|mut d| d.next().is_some()).unwrap_or(false)
}

pub fn parse_powered(show: &str) -> bool {
    show.lines().any(|l| l.trim() == "Powered: yes")
}

/// "on", "off", or "absent" when the machine has no such radio.
pub fn radio_state(kind: &str) -> &'static str {
    match kind {
        "wifi" => {
            if !has_wireless_iface() && rfkill_switches("wifi").is_empty() {
                return "absent";
            }
            if let Some(r) = run("nmcli", &["-t", "radio", "wifi"]) {
                return if r.trim() == "enabled" { "on" } else { "off" };
            }
            if radio_blocked("wifi") == Some(true) { "off" } else { "on" }
        }
        "bluetooth" => {
            if !has_bluetooth_adapter() && rfkill_switches("bluetooth").is_empty() {
                return "absent";
            }
            if radio_blocked("bluetooth") == Some(true) {
                return "off";
            }
            match run("bluetoothctl", &["show"]) {
                Some(show) => if parse_powered(&show) { "on" } else { "off" },
                None => "on",
            }
        }
        _ => "absent",
    }
}

pub fn set_radio(kind: &str, on: bool) -> Result<(), String> {
    match (kind, on) {
        ("wifi", true) => {
            let _ = rfkill_set("wifi", false);
            if have("nmcli") { run_checked("nmcli", &["radio", "wifi", "on"]).map(|_| ()) } else { Ok(()) }
        }
        ("wifi", false) => {
            if have("nmcli") { run_checked("nmcli", &["radio", "wifi", "off"]).map(|_| ()) } else { rfkill_set("wifi", true) }
        }
        ("bluetooth", true) => {
            let _ = rfkill_set("bluetooth", false);
            if have("bluetoothctl") { run_checked("bluetoothctl", &["power", "on"]).map(|_| ()) } else { Ok(()) }
        }
        ("bluetooth", false) => {
            if have("bluetoothctl") { run_checked("bluetoothctl", &["power", "off"]).map(|_| ()) } else { rfkill_set("bluetooth", true) }
        }
        _ => Err(format!("unknown radio '{kind}'")),
    }
}

/// A radio is dead when any one of its rfkill switches is blocked (laptops often
/// have a vendor switch next to the adapter's own). None = the machine has no such radio.
fn radio_blocked(kind: &str) -> Option<bool> {
    let s = rfkill_switches(kind);
    if s.is_empty() { None } else { Some(s.iter().any(|&b| b)) }
}

/// Airplane mode is on when every Wi-Fi and Bluetooth radio the machine has is off.
/// Mobile data (wwan) is blocked too but not judged: many laptops list a switch for it
/// that the firmware never lets stay blocked, which would flip the toggle back off.
pub fn airplane_state() -> bool {
    let radios: Vec<bool> = ["wifi", "bluetooth"].iter().filter_map(|k| radio_blocked(k)).collect();
    !radios.is_empty() && radios.iter().all(|&b| b)
}

pub fn set_airplane(on: bool) -> Result<(), String> {
    let mut present = 0;
    let mut failed = None;
    for kind in ["wifi", "bluetooth", "wwan"] {
        if rfkill_switches(kind).is_empty() {
            continue;
        }
        present += 1;
        if let Err(e) = rfkill_set(kind, on) {
            if kind != "wwan" {
                failed = Some(e);
            }
        }
    }
    if present == 0 {
        return Err("no wireless radios found".into());
    }
    if !on {
        // Unblocked radios come back "off" on some stacks; switch them on like the user left them.
        if have("nmcli") {
            let _ = run("nmcli", &["radio", "wifi", "on"]);
        }
        if have("bluetoothctl") {
            let _ = run("bluetoothctl", &["power", "on"]);
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    // Say so if the system did not actually do it, instead of the toggle silently flipping back.
    for kind in ["wifi", "bluetooth"] {
        if let Some(blocked) = radio_blocked(kind) {
            if on && !blocked {
                return Err(format!("could not turn off {kind}"));
            }
        }
    }
    Ok(())
}

// ── Ethernet ────────────────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Eq)]
pub struct Eth {
    pub device: String,
    pub connected: bool,
    pub connection: String,
}

/// `nmcli -t -f DEVICE,TYPE,STATE,CONNECTION device` → the first Ethernet device.
pub fn parse_ethernet(list: &str) -> Option<Eth> {
    list.lines().find_map(|l| {
        let f = split_terse(l);
        if f.len() >= 4 && f[1] == "ethernet" {
            Some(Eth { device: f[0].clone(), connected: f[2].starts_with("connected"), connection: f[3].clone() })
        } else {
            None
        }
    })
}

fn ethernet_sysfs() -> Option<(String, bool)> {
    let dir = std::fs::read_dir("/sys/class/net").ok()?;
    for e in dir.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "lo" || p.join("wireless").exists() || p.join("phy80211").exists() || !p.join("device").exists() {
            continue;
        }
        // type 1 = Ethernet; skips tunnels, bridges and the like.
        if std::fs::read_to_string(p.join("type")).map(|s| s.trim() == "1").unwrap_or(false) {
            let up = std::fs::read_to_string(p.join("carrier")).map(|s| s.trim() == "1").unwrap_or(false);
            return Some((name, up));
        }
    }
    None
}

/// JSON: {"present","connected","device","connection","ip","speed","managed"}
pub fn ethernet_info() -> String {
    let (device, connected, connection, managed) = if let Some(list) =
        run("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"])
    {
        match parse_ethernet(&list) {
            Some(e) => (e.device, e.connected, e.connection, true),
            None => (String::new(), false, String::new(), true),
        }
    } else {
        match ethernet_sysfs() {
            Some((d, up)) => (d, up, String::new(), false),
            None => (String::new(), false, String::new(), false),
        }
    };
    let present = !device.is_empty();
    let ip = if present && connected {
        run("nmcli", &["-g", "IP4.ADDRESS", "device", "show", &device])
            .and_then(|s| s.lines().next().map(|l| l.trim().to_string()))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let speed = if present && connected {
        std::fs::read_to_string(format!("/sys/class/net/{device}/speed"))
            .ok()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(0)
    } else {
        0
    };
    format!(
        "{{\"present\":{present},\"connected\":{connected},\"device\":{},\"connection\":{},\"ip\":{},\"speed\":{speed},\"managed\":{managed}}}",
        json_str(&device),
        json_str(&connection),
        json_str(&ip)
    )
}

pub fn set_ethernet(on: bool) -> Result<(), String> {
    let list = run("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device"])
        .ok_or("NetworkManager is not running")?;
    let eth = parse_ethernet(&list).ok_or("no Ethernet port found")?;
    run_checked("nmcli", &["device", if on { "connect" } else { "disconnect" }, &eth.device]).map(|_| ())
}

// ── Wi-Fi networks ──────────────────────────────────────────────────────────

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct WifiNet {
    pub ssid: String,
    pub signal: i32,
    pub secured: bool,
    pub active: bool,
}

/// `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list`: hidden networks are dropped,
/// repeated SSIDs (several access points) collapse to the strongest, the active one first.
pub fn parse_wifi_list(list: &str) -> Vec<WifiNet> {
    let mut nets: Vec<WifiNet> = Vec::new();
    for l in list.lines() {
        let f = split_terse(l);
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let net = WifiNet {
            active: f[0] == "*",
            ssid: f[1].clone(),
            signal: f[2].parse().unwrap_or(0),
            secured: !(f[3].is_empty() || f[3] == "--"),
        };
        match nets.iter_mut().find(|n| n.ssid == net.ssid) {
            Some(old) => {
                old.active |= net.active;
                if net.signal > old.signal {
                    old.signal = net.signal;
                }
            }
            None => nets.push(net),
        }
    }
    nets.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)));
    nets
}

/// `nmcli -t -f NAME,TYPE connection show` → names of saved Wi-Fi profiles.
pub fn parse_saved_wifi(list: &str) -> Vec<String> {
    list.lines()
        .filter_map(|l| {
            let f = split_terse(l);
            (f.len() >= 2 && f[1] == "802-11-wireless").then(|| f[0].clone())
        })
        .collect()
}

/// JSON array: [{"ssid","signal"(0-100),"secured","active","saved"}]
pub fn wifi_networks() -> String {
    let list = run("nmcli", &["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"]).unwrap_or_default();
    let saved = run("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"]).map(|s| parse_saved_wifi(&s)).unwrap_or_default();
    let items: Vec<String> = parse_wifi_list(&list)
        .iter()
        .map(|n| {
            format!(
                "{{\"ssid\":{},\"signal\":{},\"secured\":{},\"active\":{},\"saved\":{}}}",
                json_str(&n.ssid),
                n.signal,
                n.secured,
                n.active,
                saved.contains(&n.ssid)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Name of the network we are connected to, or "".
pub fn wifi_active_ssid() -> String {
    run("nmcli", &["-t", "-f", "IN-USE,SSID", "device", "wifi", "list"])
        .map(|l| active_ssid(&l))
        .unwrap_or_default()
}

pub fn active_ssid(list: &str) -> String {
    list.lines()
        .map(split_terse)
        .find(|f| f.len() >= 2 && f[0] == "*" && !f[1].is_empty())
        .map(|f| f[1].clone())
        .unwrap_or_default()
}

pub fn wifi_scan() -> Result<(), String> {
    spawn("nmcli", &["device", "wifi", "rescan"], None)
}

/// Joins a network. A saved network needs no password; a new one is created with it.
pub fn wifi_connect(ssid: &str, password: &str) -> Result<(), String> {
    if ssid.is_empty() {
        return Err("no network chosen".into());
    }
    if password.is_empty() {
        // Saved profile (or an open network).
        spawn("nmcli", &["--wait", "30", "device", "wifi", "connect", ssid], None)
    } else {
        // `--ask` reads the password from stdin, so it is never on the command line.
        spawn("nmcli", &["--ask", "--wait", "30", "device", "wifi", "connect", ssid], Some(password))
    }
}

pub fn wifi_disconnect() -> Result<(), String> {
    let list = run("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"]).ok_or("NetworkManager is not running")?;
    let dev = list
        .lines()
        .find_map(|l| {
            let f = split_terse(l);
            (f.len() >= 3 && f[1] == "wifi" && f[2].starts_with("connected")).then(|| f[0].clone())
        })
        .ok_or("not connected to Wi-Fi")?;
    run_checked("nmcli", &["device", "disconnect", &dev]).map(|_| ())
}

pub fn wifi_forget(ssid: &str) -> Result<(), String> {
    run_checked("nmcli", &["connection", "delete", "id", ssid]).map(|_| ())
}

// ── Bluetooth devices ───────────────────────────────────────────────────────

/// `bluetoothctl devices` lines: "Device AA:BB:CC:DD:EE:FF Name with spaces".
pub fn parse_bt_devices(list: &str) -> Vec<(String, String)> {
    list.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("Device ")?;
            let (mac, name) = rest.split_once(' ').unwrap_or((rest, ""));
            valid_mac(mac).then(|| (mac.to_string(), name.trim().to_string()))
        })
        .collect()
}

pub fn parse_bt_flag(info: &str, key: &str) -> bool {
    info.lines().any(|l| l.trim() == format!("{key}: yes"))
}

pub fn bluetooth_devices() -> String {
    let Some(all) = run("bluetoothctl", &["devices"]) else { return "[]".into() };
    let all = parse_bt_devices(&all);
    // Newer BlueZ can filter; older ones need one `info` call per device.
    let paired = run("bluetoothctl", &["devices", "Paired"]).map(|s| parse_bt_devices(&s));
    let connected = run("bluetoothctl", &["devices", "Connected"]).map(|s| parse_bt_devices(&s));
    let items: Vec<String> = all
        .iter()
        .map(|(mac, name)| {
            let (p, c) = match (&paired, &connected) {
                (Some(p), Some(c)) => (p.iter().any(|d| &d.0 == mac), c.iter().any(|d| &d.0 == mac)),
                _ => {
                    let info = run("bluetoothctl", &["info", mac]).unwrap_or_default();
                    (parse_bt_flag(&info, "Paired"), parse_bt_flag(&info, "Connected"))
                }
            };
            // Unnamed devices show their address; BlueZ itself lists them that way.
            let label = if name.is_empty() { mac.clone() } else { name.clone() };
            format!("{{\"mac\":{},\"name\":{},\"paired\":{p},\"connected\":{c}}}", json_str(mac), json_str(&label))
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Names of the connected Bluetooth devices, comma separated, or "".
pub fn bluetooth_connected_names() -> String {
    run("bluetoothctl", &["devices", "Connected"])
        .map(|l| {
            parse_bt_devices(&l)
                .into_iter()
                .map(|(mac, name)| if name.is_empty() { mac } else { name })
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

pub fn bluetooth_scan() -> Result<(), String> {
    spawn("bluetoothctl", &["--timeout", "10", "scan", "on"], None)
}

fn with_mac(mac: &str, f: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    if valid_mac(mac) { f() } else { Err("invalid Bluetooth address".into()) }
}

pub fn bluetooth_connect(mac: &str) -> Result<(), String> {
    with_mac(mac, || spawn("bluetoothctl", &["connect", mac], None))
}

pub fn bluetooth_disconnect(mac: &str) -> Result<(), String> {
    with_mac(mac, || run_checked("bluetoothctl", &["disconnect", mac]).map(|_| ()))
}

/// Pair, trust (so it reconnects by itself), then connect.
pub fn bluetooth_pair(mac: &str) -> Result<(), String> {
    with_mac(mac, || {
        spawn(
            "sh",
            &["-c", "bluetoothctl pair \"$1\" && bluetoothctl trust \"$1\" && bluetoothctl connect \"$1\"", "sh", mac],
            None,
        )
    })
}

pub fn bluetooth_remove(mac: &str) -> Result<(), String> {
    with_mac(mac, || run_checked("bluetoothctl", &["remove", mac]).map(|_| ()))
}

// ── Volume ──────────────────────────────────────────────────────────────────

/// `wpctl get-volume`: "Volume: 0.40" or "Volume: 0.40 [MUTED]" → (percent, muted).
pub fn parse_wpctl(out: &str) -> Option<(i32, bool)> {
    let rest = out.trim().strip_prefix("Volume:")?.trim();
    let num: f64 = rest.split_whitespace().next()?.parse().ok()?;
    Some(((num * 100.0).round() as i32, rest.contains("[MUTED]")))
}

/// `pactl get-sink-volume`: "Volume: front-left: 26214 /  40% / -23.92 dB, ..." → first percent.
pub fn parse_pactl_volume(out: &str) -> Option<i32> {
    let before = out.split('%').next()?;
    before.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// JSON: {"available","volume"(0-100),"muted"}
pub fn audio_info() -> String {
    let read = run("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .and_then(|s| parse_wpctl(&s))
        .or_else(|| {
            let vol = run("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]).and_then(|s| parse_pactl_volume(&s))?;
            let mute = run("pactl", &["get-sink-mute", "@DEFAULT_SINK@"]).map(|s| s.contains("yes")).unwrap_or(false);
            Some((vol, mute))
        });
    match read {
        Some((v, m)) => format!("{{\"available\":true,\"volume\":{v},\"muted\":{m}}}"),
        None => "{\"available\":false,\"volume\":0,\"muted\":false}".into(),
    }
}

pub fn set_volume(percent: i32) -> Result<(), String> {
    let p = percent.clamp(0, 100);
    if have("wpctl") {
        return run_checked("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{p}%")]).map(|_| ());
    }
    if have("pactl") {
        return run_checked("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &format!("{p}%")]).map(|_| ());
    }
    Err("no audio server found".into())
}

pub fn set_muted(muted: bool) -> Result<(), String> {
    let flag = if muted { "1" } else { "0" };
    if have("wpctl") {
        return run_checked("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", flag]).map(|_| ());
    }
    if have("pactl") {
        return run_checked("pactl", &["set-sink-mute", "@DEFAULT_SINK@", flag]).map(|_| ());
    }
    Err("no audio server found".into())
}

// ── Vibration motor ─────────────────────────────────────────────────────────

const LED_VIBRATOR: &str = "/sys/class/leds/vibrator";
const TIMED_VIBRATOR: &str = "/sys/class/timed_output/vibrator/enable";

/// Phones and tablets expose the motor as an LED-class or timed-output device;
/// laptops and desktops have none.
pub fn vibrator_present() -> bool {
    Path::new(&format!("{LED_VIBRATOR}/activate")).exists() || Path::new(TIMED_VIBRATOR).exists()
}

/// Pulses the motor for `ms` at `intensity` percent (1-100) where the driver allows it.
pub fn vibrate(ms: i32, intensity: i32) -> Result<(), String> {
    let ms = ms.clamp(10, 2000);
    if Path::new(&format!("{LED_VIBRATOR}/activate")).exists() {
        if let Ok(max) = std::fs::read_to_string(format!("{LED_VIBRATOR}/max_brightness")) {
            if let Ok(max) = max.trim().parse::<i64>() {
                let level = (max * intensity.clamp(1, 100) as i64 / 100).max(1);
                let _ = std::fs::write(format!("{LED_VIBRATOR}/brightness"), level.to_string());
            }
        }
        let _ = std::fs::write(format!("{LED_VIBRATOR}/duration"), ms.to_string());
        return std::fs::write(format!("{LED_VIBRATOR}/activate"), "1").map_err(|e| e.to_string());
    }
    if Path::new(TIMED_VIBRATOR).exists() {
        return std::fs::write(TIMED_VIBRATOR, ms.to_string()).map_err(|e| e.to_string());
    }
    Err("this device has no vibration motor".into())
}

// ── tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terse_fields_honour_escapes() {
        assert_eq!(split_terse(r"*:Home\: 5G:78:WPA2"), vec!["*", "Home: 5G", "78", "WPA2"]);
        assert_eq!(split_terse(r"a\\b:c"), vec![r"a\b", "c"]);
        assert_eq!(split_terse(":x:"), vec!["", "x", ""]);
    }

    #[test]
    fn wifi_list_dedupes_sorts_and_marks_security() {
        let list = " :Cafe:40:WPA2\n*:Home:70:WPA2 WPA3\n :Home:55:WPA2\n :Open:90:\n::60:WPA2\n :Plain:20:--";
        let nets = parse_wifi_list(list);
        let names: Vec<&str> = nets.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, vec!["Home", "Open", "Cafe", "Plain"]); // active first, then strongest
        assert!(nets[0].active && nets[0].signal == 70 && nets[0].secured);
        assert!(!nets[1].secured && !nets[3].secured);
        assert!(!names.contains(&"")); // hidden SSID dropped
    }

    #[test]
    fn saved_wifi_profiles_are_found() {
        assert_eq!(
            parse_saved_wifi("Home:802-11-wireless\nWired connection 1:802-3-ethernet\nlo:loopback\nCafe\\: 2:802-11-wireless"),
            vec!["Home", "Cafe: 2"]
        );
    }

    #[test]
    fn ethernet_device_is_picked_from_nmcli() {
        let list = "wlan0:wifi:connected:Home\nenp3s0:ethernet:connected:Wired connection 1\nlo:loopback:unmanaged:";
        assert_eq!(
            parse_ethernet(list),
            Some(Eth { device: "enp3s0".into(), connected: true, connection: "Wired connection 1".into() })
        );
        let down = "enp3s0:ethernet:unavailable:\nwlan0:wifi:disconnected:";
        assert_eq!(parse_ethernet(down).map(|e| e.connected), Some(false));
        assert_eq!(parse_ethernet("wlan0:wifi:connected:Home"), None);
    }

    #[test]
    fn bluetooth_lines_are_parsed_and_bad_macs_rejected() {
        let list = "Device AA:BB:CC:DD:EE:FF Sony WH-1000XM4\nDevice 11:22:33:44:55:66 \nDevice nope x\nhello";
        assert_eq!(
            parse_bt_devices(list),
            vec![("AA:BB:CC:DD:EE:FF".into(), "Sony WH-1000XM4".into()), ("11:22:33:44:55:66".into(), "".into())]
        );
        assert!(valid_mac("aa:bb:cc:dd:ee:ff"));
        assert!(!valid_mac("aa:bb:cc:dd:ee") && !valid_mac("aa:bb:cc:dd:ee:gg") && !valid_mac("; rm -rf /"));
        let info = "Device AA\n\tPaired: yes\n\tTrusted: no\n\tConnected: yes\n";
        assert!(parse_bt_flag(info, "Paired") && parse_bt_flag(info, "Connected") && !parse_bt_flag(info, "Trusted"));
        assert!(parse_powered("Controller X\n\tPowered: yes\n") && !parse_powered("\tPowered: no\n"));
    }

    #[test]
    fn volume_is_read_from_wpctl_and_pactl() {
        assert_eq!(parse_wpctl("Volume: 0.40\n"), Some((40, false)));
        assert_eq!(parse_wpctl("Volume: 1.00 [MUTED]\n"), Some((100, true)));
        assert_eq!(parse_wpctl("nonsense"), None);
        assert_eq!(parse_pactl_volume("Volume: front-left: 26214 /  40% / -23.92 dB,   front-right: 26214 /  40% / -23.92 dB"), Some(40));
        assert_eq!(parse_pactl_volume("Volume: mono: 65536 / 100% / 0.00 dB"), Some(100));
    }

    #[test]
    fn active_network_is_the_starred_one() {
        assert_eq!(active_ssid(" :Cafe\n*:Home\\: 5G\n :Other"), "Home: 5G");
        assert_eq!(active_ssid(" :Cafe\n*:\n"), "");
        assert_eq!(active_ssid(""), "");
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(json_str("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }

    #[test]
    fn rfkill_names_map_and_unknown_radios_are_refused() {
        assert_eq!(rfkill_type("wifi"), Some("wlan"));
        assert_eq!(rfkill_type("nfc"), None);
        assert!(set_radio("nfc", true).is_err());
        assert_eq!(radio_state("nfc"), "absent");
    }
}
