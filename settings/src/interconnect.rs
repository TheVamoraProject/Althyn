//! Client for the Althyn Interconnectivity backend.
//!
//! Settings never starts a second engine. It talks over the same local socket
//! the full app exposes, and starts the app's headless service only while the
//! mini view needs data. Opening the full app hands the engine over to it.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const APP_BINARY: &str = "vamora-share";
const COOLDOWN: Duration = Duration::from_secs(5);

fn socket_path() -> PathBuf {
    if let Some(path) = std::env::var_os("VAMORA_INTERCONNECTIVITY_SOCKET")
        && !path.is_empty()
    {
        return PathBuf::from(path);
    }
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR")
        && !dir.is_empty()
    {
        return PathBuf::from(dir).join("vamora-interconnectivity.sock");
    }
    use std::os::unix::fs::MetadataExt;
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0);
    PathBuf::from(format!("/tmp/vamora-interconnectivity-{uid}.sock"))
}

fn connect() -> Result<UnixStream, String> {
    let stream = UnixStream::connect(socket_path()).map_err(|e| e.to_string())?;
    stream
        .set_read_timeout(Some(Duration::from_millis(1200)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_millis(1200)))
        .map_err(|e| e.to_string())?;
    Ok(stream)
}

fn request(line: &str) -> Result<String, String> {
    if line.contains(['\n', '\r']) {
        return Err("invalid command".into());
    }
    let mut stream = connect()?;
    stream
        .write_all(line.as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|e| e.to_string())?;
    let reply = reply.trim_end_matches(['\r', '\n']);
    if let Some(data) = reply.strip_prefix("ok\t") {
        Ok(data.to_string())
    } else if reply == "ok" {
        Ok(String::new())
    } else if let Some(error) = reply.strip_prefix("err\t") {
        Err(error.to_string())
    } else {
        Err("unexpected reply from Althyn Interconnectivity".into())
    }
}

fn probe() -> Option<String> {
    request("hello").ok().filter(|mode| !mode.is_empty())
}

fn cooldown_slot() -> &'static Mutex<Option<Instant>> {
    static SLOT: OnceLock<Mutex<Option<Instant>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn in_cooldown() -> bool {
    cooldown_slot()
        .lock()
        .ok()
        .and_then(|until| *until)
        .is_some_and(|until| Instant::now() < until)
}

fn set_cooldown(duration: Duration) {
    if let Ok(mut until) = cooldown_slot().lock() {
        *until = Some(Instant::now() + duration);
    }
}

fn find_binary() -> Option<PathBuf> {
    let executable = |path: &PathBuf| {
        std::fs::metadata(path)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    };
    if let Some(path) = std::env::var_os("VAMORA_SHARE_BIN").map(PathBuf::from)
        && executable(&path)
    {
        return Some(path);
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(APP_BINARY);
            if executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    for candidate in [
        PathBuf::from("/usr/local/bin").join(APP_BINARY),
        PathBuf::from("/usr/bin").join(APP_BINARY),
    ] {
        if executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Starts `vamora-share` detached so it is reparented instead of becoming a
/// zombie when it exits. `sh` returns as soon as the background job is spawned.
fn spawn_detached(binary: &PathBuf, args: &[&str]) -> Result<(), String> {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg("exec \"$0\" \"$@\" >/dev/null 2>&1 &")
        .arg(binary);
    for arg in args {
        command.arg(arg);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("could not start {APP_BINARY}: {e}"))?;
    Ok(())
}

fn ensure_service() -> Result<(), String> {
    if probe().is_some() {
        return Ok(());
    }
    let binary = find_binary().ok_or_else(|| "Althyn Interconnectivity is not installed".to_string())?;
    spawn_detached(&binary, &["--service"])?;
    for _ in 0..120 {
        if probe().is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("Althyn Interconnectivity did not start".into())
}

fn action(line: &str) -> String {
    match request(line) {
        Ok(_) => "ok".into(),
        Err(first) => {
            if in_cooldown() {
                return format!("error: {first}");
            }
            if let Err(error) = ensure_service() {
                return format!("error: {error}");
            }
            match request(line) {
                Ok(_) => "ok".into(),
                Err(error) => format!("error: {error}"),
            }
        }
    }
}

fn error_json(message: &str) -> String {
    let mut quoted = String::with_capacity(message.len() + 2);
    quoted.push('"');
    for character in message.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            character if character.is_control() => quoted.push_str(&format!("\\u{:04x}", character as u32)),
            character => quoted.push(character),
        }
    }
    quoted.push('"');
    format!("{{\"error\":{quoted}}}")
}

/// Snapshot JSON for the mini view, or `{"starting":true}` while the app takes
/// over the backend, or `{"error":"..."}` when the service cannot be reached.
pub fn snapshot() -> String {
    if let Ok(data) = request("snapshot") {
        return data;
    }
    if in_cooldown() {
        return "{\"starting\":true}".into();
    }
    if let Err(error) = ensure_service() {
        return error_json(&error);
    }
    match request("snapshot") {
        Ok(data) => data,
        Err(error) => error_json(&error),
    }
}

pub fn set_searching(on: bool) -> String {
    action(&format!("set_searching\t{}", u8::from(on)))
}

pub fn pair(device: &str) -> String {
    if device.is_empty() || device.contains(['\t', '\n', '\r']) {
        return "error: invalid device".into();
    }
    action(&format!("pair\t{device}"))
}

pub fn answer(prompt: i32, yes: bool) -> String {
    action(&format!("answer\t{prompt}\t{}", u8::from(yes)))
}

pub fn cancel(transfer: i32) -> String {
    action(&format!("cancel\t{transfer}"))
}

/// Opens the full Althyn Interconnectivity window, handing the backend over
/// from the headless service when necessary.
pub fn open_app() -> String {
    match probe().as_deref() {
        Some("app") => return "ok".into(),
        Some("service") => {
            let _ = request("shutdown");
            let path = socket_path();
            for _ in 0..100 {
                if !path.exists() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        _ => {}
    }
    let Some(binary) = find_binary() else {
        return "error: Althyn Interconnectivity is not installed".into();
    };
    if let Err(error) = spawn_detached(&binary, &[]) {
        return format!("error: {error}");
    }
    // While the window starts, polling must not launch a competing service.
    set_cooldown(COOLDOWN);
    "ok".into()
}

/// Called when leaving the page: a headless service has no reason to stay.
pub fn release() {
    if probe().as_deref() == Some("service") {
        let _ = request("shutdown");
    }
}
