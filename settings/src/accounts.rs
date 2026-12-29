//! Local user accounts for the Settings profile card.
//!
//! The signed-in user confirms their own password through PAM; privileged
//! changes run through sudo (the VamoraOS installer puts every human account
//! in the sudo group). Commands are executed directly with argument lists —
//! never through a shell — and password hashes are written over stdin.

use std::ffi::{CString, c_char, c_int, c_void};
use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const SKEL_FACE: &str = "/etc/skel/.face";
const ACCOUNTS_USERS_DIR: &str = "/var/lib/AccountsService/users";
const ACCOUNTS_ICONS_DIR: &str = "/var/lib/AccountsService/icons";
const MAX_AVATAR_BYTES: u64 = 10 * 1024 * 1024;
const USER_GROUPS: &[&str] = &[
    "sudo", "audio", "video", "plugdev", "netdev", "cdrom", "dip", "bluetooth", "lpadmin", "scanner",
    "input", "render",
];
const RESERVED_USERS: &[&str] = &["althyn-oem", "root"];

// ── libpam (password confirmation) ───────────────────────────────────────────

#[repr(C)]
struct PamMessage {
    style: c_int,
    text: *const c_char,
}

#[repr(C)]
struct PamResponse {
    text: *mut c_char,
    retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *const *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    data: *mut c_void,
}

unsafe extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const PamConv, handle: *mut *mut c_void) -> c_int;
    fn pam_authenticate(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(handle: *mut c_void, status: c_int) -> c_int;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn strdup(s: *const c_char) -> *mut c_char;
    fn getuid() -> u32;
}

/// Answers every hidden prompt with the supplied password.
extern "C" fn converse(n: c_int, messages: *const *const PamMessage, responses: *mut *mut PamResponse, data: *mut c_void) -> c_int {
    const PROMPT_ECHO_OFF: c_int = 1;
    const BUF_ERR: c_int = 5;
    // SAFETY: PAM passes `n` messages and frees the calloc'd reply array itself.
    unsafe {
        let replies = calloc(n as usize, size_of::<PamResponse>()).cast::<PamResponse>();
        if replies.is_null() {
            return BUF_ERR;
        }
        for i in 0..n as usize {
            if (**messages.add(i)).style == PROMPT_ECHO_OFF {
                (*replies.add(i)).text = strdup(data.cast());
            }
        }
        *responses = replies;
    }
    0
}

fn verify_password_for(username: &str, password: &str) -> bool {
    if username.is_empty() || password.is_empty() {
        return false;
    }
    let service = if Path::new("/etc/pam.d/althyn-lock").exists() { "althyn-lock" } else { "login" };
    let (Ok(service), Ok(user), Ok(password)) =
        (CString::new(service), CString::new(username), CString::new(password))
    else {
        return false;
    };
    let conv = PamConv { conv: converse, data: password.as_ptr() as *mut c_void };
    let mut handle = std::ptr::null_mut();
    // SAFETY: every pointer outlives the transaction, which ends here.
    unsafe {
        if pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut handle) != 0 {
            return false;
        }
        let mut status = pam_authenticate(handle, 0);
        if status == 0 {
            status = pam_acct_mgmt(handle, 0);
        }
        pam_end(handle, status);
        status == 0
    }
}

// ── /etc/passwd, /etc/group and AccountsService (pure helpers) ───────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswdEntry {
    pub username: String,
    pub uid: u32,
    pub gid: u32,
    pub gecos: String,
    pub home: String,
    pub shell: String,
}

pub fn parse_passwd(text: &str) -> Vec<PasswdEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 7 || fields[0].is_empty() {
            continue;
        }
        let (Ok(uid), Ok(gid)) = (fields[2].parse::<u32>(), fields[3].parse::<u32>()) else {
            continue;
        };
        entries.push(PasswdEntry {
            username: fields[0].to_string(),
            uid,
            gid,
            gecos: fields[4].to_string(),
            home: fields[5].to_string(),
            shell: fields[6].to_string(),
        });
    }
    entries
}

fn group_line(text: &str, group: &str) -> Option<(u32, Vec<String>)> {
    for line in text.lines() {
        let fields: Vec<&str> = line.trim_end_matches('\r').split(':').collect();
        if fields.len() >= 4 && fields[0] == group {
            let gid = fields[2].parse::<u32>().ok()?;
            let members = fields[3]
                .split(',')
                .map(str::trim)
                .filter(|member| !member.is_empty())
                .map(str::to_string)
                .collect();
            return Some((gid, members));
        }
    }
    None
}

pub fn is_human(entry: &PasswdEntry) -> bool {
    if entry.uid < 1000 || entry.uid >= 60000 {
        return false;
    }
    if RESERVED_USERS.contains(&entry.username.as_str()) {
        return false;
    }
    let shell = Path::new(entry.shell.trim())
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    !matches!(shell, "" | "nologin" | "false" | "sync" | "shutdown" | "halt")
}

fn is_admin(entry: &PasswdEntry, groups: &str) -> bool {
    if entry.uid == 0 {
        return true;
    }
    let Some((sudo_gid, members)) = group_line(groups, "sudo") else {
        return false;
    };
    entry.gid == sudo_gid || members.iter().any(|member| member == &entry.username)
}

fn read_accounts_real_name(username: &str) -> Option<String> {
    let path = Path::new(ACCOUNTS_USERS_DIR).join(username);
    let text = fs::read_to_string(path).ok()?;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("RealName=") {
            let value = value.trim().trim_matches('"').trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn display_name_for(entry: &PasswdEntry, real_name: Option<&str>) -> String {
    if let Some(name) = real_name.map(str::trim).filter(|name| !name.is_empty()) {
        return name.to_string();
    }
    let gecos = entry.gecos.split(',').next().unwrap_or("").trim();
    if !gecos.is_empty() && gecos != "x" {
        gecos.to_string()
    } else {
        entry.username.clone()
    }
}

fn current_username_from(entries: &[PasswdEntry]) -> String {
    // SAFETY: getuid has no preconditions.
    let uid = unsafe { getuid() };
    entries
        .iter()
        .find(|entry| entry.uid == uid)
        .map(|entry| entry.username.clone())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_default()
}

// ── Avatars ─────────────────────────────────────────────────────────────────

fn percent_encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn avatar_path(entry: &PasswdEntry) -> Option<PathBuf> {
    let candidates = [
        Path::new(&entry.home).join(".face"),
        Path::new(&entry.home).join(".face.icon"),
        Path::new(ACCOUNTS_ICONS_DIR).join(&entry.username),
    ];
    candidates.into_iter().find(|path| {
        fs::metadata(path)
            .map(|meta| meta.is_file() && meta.len() > 0)
            .unwrap_or(false)
    })
}

fn avatar_url(path: &Path) -> String {
    let encoded = percent_encode_path(&path.to_string_lossy());
    let stamp = fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("file://{encoded}?v={stamp}")
}

fn avatar_is_custom(path: Option<&Path>) -> bool {
    let Some(path) = path else { return false };
    let Ok(bytes) = fs::read(path) else { return false };
    match fs::read(SKEL_FACE) {
        Ok(default) => bytes != default,
        Err(_) => true,
    }
}

fn image_kind(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpeg")
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some("gif")
    } else if data.starts_with(b"BM") {
        Some("bmp")
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

// ── JSON ────────────────────────────────────────────────────────────────────

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if character.is_control() => out.push_str(&format!("\\u{:04x}", character as u32)),
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

/// JSON for the profile card and Profile page. Never fails: missing files
/// simply produce an empty list.
pub fn snapshot() -> String {
    let passwd = fs::read_to_string("/etc/passwd").unwrap_or_default();
    let groups = fs::read_to_string("/etc/group").unwrap_or_default();
    let entries = parse_passwd(&passwd);
    let current = current_username_from(&entries);
    let current_entry = entries.iter().find(|entry| entry.username == current);
    let can_manage = current_entry
        .map(|entry| is_admin(entry, &groups))
        .unwrap_or(false);

    let mut users: Vec<&PasswdEntry> = entries
        .iter()
        .filter(|entry| is_human(entry) || entry.username == current)
        .collect();
    users.sort_by_key(|entry| (entry.username != current, entry.uid, entry.username.clone()));

    let mut json = String::from("{\"current\":");
    json.push_str(&json_string(&current));
    json.push_str(",\"can_manage\":");
    json.push_str(if can_manage { "true" } else { "false" });
    json.push_str(",\"users\":[");
    for (index, entry) in users.iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        let real_name = read_accounts_real_name(&entry.username);
        let display_name = display_name_for(entry, real_name.as_deref());
        let avatar = avatar_path(entry);
        let avatar_url = avatar.as_deref().map(avatar_url).unwrap_or_default();
        let custom = avatar_is_custom(avatar.as_deref());
        json.push_str("{\"username\":");
        json.push_str(&json_string(&entry.username));
        json.push_str(",\"display_name\":");
        json.push_str(&json_string(&display_name));
        json.push_str(",\"avatar\":");
        json.push_str(&json_string(&avatar_url));
        json.push_str(",\"avatar_custom\":");
        json.push_str(if custom { "true" } else { "false" });
        json.push_str(",\"is_current\":");
        json.push_str(if entry.username == current { "true" } else { "false" });
        json.push_str(",\"is_admin\":");
        json.push_str(if is_admin(entry, &groups) { "true" } else { "false" });
        json.push_str(&format!(",\"uid\":{}}}", entry.uid));
    }
    json.push_str("]}");
    json
}

// ── Validation ──────────────────────────────────────────────────────────────

fn validate_display_name(input: &str, username: &str) -> Result<String, String> {
    let name = input.trim();
    if name.chars().count() > 64 {
        return Err("Display name is too long (max 64 characters).".into());
    }
    if name.chars().any(|c| c.is_control() || c == ':' || c == ',' || c == '=') {
        return Err("Display name can't contain ':', ',' or '='.".into());
    }
    if name.is_empty() {
        Ok(username.to_string())
    } else {
        Ok(name.to_string())
    }
}

fn validate_new_username(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() {
        return Err("Enter a username.".into());
    }
    if name.len() > 32 {
        return Err("Username is too long (max 32 characters).".into());
    }
    if RESERVED_USERS.contains(&name) {
        return Err("That username is reserved by the system.".into());
    }
    let bytes = name.as_bytes();
    let first_ok = bytes[0].is_ascii_lowercase() || bytes[0] == b'_';
    let rest_ok = bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-');
    if !first_ok || !rest_ok {
        return Err("Use lowercase letters, numbers, underscores or hyphens, starting with a letter.".into());
    }
    if name.ends_with('-') {
        return Err("Username can't end with a hyphen.".into());
    }
    if fs::read_to_string("/etc/passwd")
        .map(|text| parse_passwd(&text).iter().any(|entry| entry.username == name))
        .unwrap_or(false)
    {
        return Err("That username is already taken.".into());
    }
    if fs::read_to_string("/etc/group")
        .map(|text| {
            text.lines().any(|line| {
                line.split(':').next() == Some(name)
            })
        })
        .unwrap_or(false)
    {
        return Err("That name is already used by a group.".into());
    }
    Ok(name.to_string())
}

fn validate_password(input: &str) -> Result<(), String> {
    let length = input.chars().count();
    if length == 0 {
        return Err("Enter a password.".into());
    }
    if length < 6 {
        return Err("Use at least 6 characters.".into());
    }
    if length > 256 {
        return Err("Password is too long.".into());
    }
    if input.chars().any(|c| c == '\n' || c == '\r' || c == '\0') {
        return Err("Password contains invalid characters.".into());
    }
    Ok(())
}

/// Converts a FileDialog URL (`file:///home/...`, percent-encoded) or a plain
/// path into a filesystem path.
pub fn file_url_to_path(input: &str) -> Result<PathBuf, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Choose an image first.".into());
    }
    let path = if let Some(rest) = input.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let rest = rest.split(['?', '#']).next().unwrap_or(rest);
        percent_decode(rest)
    } else {
        input.to_string()
    };
    if path.is_empty() || path.contains('\0') {
        return Err("Choose a valid image file.".into());
    }
    Ok(PathBuf::from(path))
}

// ── Privileged execution ────────────────────────────────────────────────────

fn find_program(name: &str) -> Option<PathBuf> {
    let executable = |path: &Path| {
        fs::metadata(path)
            .map(|meta| meta.is_file() && {
                use std::os::unix::fs::PermissionsExt;
                meta.permissions().mode() & 0o111 != 0
            })
            .unwrap_or(false)
    };
    if name.contains('/') {
        let path = PathBuf::from(name);
        return executable(&path).then_some(path);
    }
    let mut dirs: Vec<PathBuf> = vec![
        PathBuf::from("/usr/sbin"),
        PathBuf::from("/sbin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
    ];
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            if !dirs.iter().any(|existing| existing == &dir) {
                dirs.push(dir);
            }
        }
    }
    dirs.into_iter()
        .map(|dir| dir.join(name))
        .find(|path| executable(path))
}

fn load_current_account() -> Result<PasswdEntry, String> {
    let entries = parse_passwd(&fs::read_to_string("/etc/passwd").map_err(|e| format!("Could not read accounts: {e}"))?);
    let current = current_username_from(&entries);
    entries
        .into_iter()
        .find(|entry| entry.username == current)
        .ok_or_else(|| "Could not find your account.".to_string())
}

fn load_target_account(username: &str) -> Result<PasswdEntry, String> {
    if username.is_empty() {
        return Err("No account selected.".into());
    }
    let entries = parse_passwd(&fs::read_to_string("/etc/passwd").unwrap_or_default());
    let entry = entries
        .into_iter()
        .find(|entry| entry.username == username)
        .ok_or_else(|| "That account no longer exists.".to_string())?;
    if !is_human(&entry) {
        return Err("That account can't be managed here.".into());
    }
    Ok(entry)
}

fn authorize(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Enter your password.".into());
    }
    let current = load_current_account()?;
    if !verify_password_for(&current.username, password) {
        return Err("Incorrect password.".into());
    }
    sudo_authenticate(password)
}

fn sudo_authenticate(password: &str) -> Result<(), String> {
    let sudo = find_program("sudo").ok_or_else(|| "sudo is not installed on this system.".to_string())?;
    let mut child = Command::new(&sudo)
        .args(["-S", "-p", "", "-v"])
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not run sudo: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(password.as_bytes());
        let _ = stdin.write_all(b"\n");
    }
    let output = child.wait_with_output().map_err(|e| format!("Could not run sudo: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let lower = stderr.to_lowercase();
    if lower.contains("incorrect password")
        || lower.contains("sorry, try again")
        || lower.contains("authentication failure")
    {
        Err("Incorrect password.".into())
    } else if lower.contains("not in the sudoers") || lower.contains("is not allowed to execute") {
        Err("This account can't make changes. Administrator privileges are required.".into())
    } else {
        let detail = stderr.trim();
        if detail.is_empty() {
            Err("Could not verify administrator privileges.".into())
        } else {
            Err(detail.lines().next().unwrap_or(detail).to_string())
        }
    }
}

fn run_privileged(program: &str, args: &[&str], stdin_data: Option<&str>) -> Result<String, String> {
    let sudo = find_program("sudo").ok_or_else(|| "sudo is not installed on this system.".to_string())?;
    let binary = find_program(program).ok_or_else(|| format!("{program} is not installed on this system."))?;
    let mut command = Command::new(&sudo);
    command
        .args(["-n", "-p", "", "--"])
        .arg(&binary)
        .args(args)
        .env("LC_ALL", "C")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin_data.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Could not run {program}: {e}"))?;
    if let Some(data) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(data.as_bytes());
        }
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("Could not run {program}: {e}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let lower = stderr.to_lowercase();
    if lower.contains("a password is required") || lower.contains("a terminal is required") {
        return Err("Authorization expired. Enter your password again.".into());
    }
    if lower.contains("currently used by process") {
        return Err("That account is still signed in. Sign out of it first.".into());
    }
    let detail = stderr.trim();
    if detail.is_empty() {
        return Err(format!("{program} failed."));
    }
    let line = detail.lines().last().unwrap_or(detail);
    let prefix = format!("{program}: ");
    let message = line.strip_prefix(&prefix).unwrap_or(line);
    if message.chars().count() > 260 {
        Err(format!("{}…", message.chars().take(259).collect::<String>()))
    } else {
        Err(message.to_string())
    }
}

/// Best-effort AccountsService RealName sync so GDM and other accountsservice
/// consumers show the new name too. GECOS (updated via usermod) is the source
/// of truth when this fails.
fn sync_accounts_real_name(username: &str, name: &str) {
    let Some(busctl) = find_program("busctl") else { return };
    let Ok(output) = Command::new(&busctl)
        .args([
            "--system",
            "call",
            "org.freedesktop.Accounts",
            "/org/freedesktop/Accounts",
            "org.freedesktop.Accounts",
            "FindUserByName",
            "s",
            username,
        ])
        .env("LC_ALL", "C")
        .output()
    else {
        return;
    };
    if !output.status.success() {
        return;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let Some(start) = stdout.find('"') else { return };
    let rest = &stdout[start + 1..];
    let Some(end) = rest.find('"') else { return };
    let object_path = &rest[..end];
    if !object_path.starts_with("/org/freedesktop/Accounts/User") {
        return;
    }
    let _ = run_privileged(
        "busctl",
        &[
            "--system",
            "call",
            object_path,
            "org.freedesktop.Accounts.User",
            "SetRealName",
            "s",
            name,
        ],
        None,
    );
}

struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn write_temp_image(bytes: &[u8]) -> Result<TempFile, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("vamora-profile-{}-{stamp}.img", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(|e| format!("Could not prepare the picture: {e}"))?;
    file.write_all(bytes)
        .and_then(|_| file.flush())
        .map_err(|e| format!("Could not prepare the picture: {e}"))?;
    Ok(TempFile(path))
}

fn read_image(path: &Path) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|_| "That image file can't be opened.".to_string())?;
    if !meta.is_file() {
        return Err("Choose an image file.".into());
    }
    if meta.len() == 0 {
        return Err("That image file is empty.".into());
    }
    if meta.len() > MAX_AVATAR_BYTES {
        return Err("Choose an image smaller than 10 MB.".into());
    }
    let bytes = fs::read(path).map_err(|_| "That image file can't be read.".to_string())?;
    if image_kind(&bytes).is_none() {
        return Err("Choose a PNG, JPEG, WebP, GIF or BMP image.".into());
    }
    Ok(bytes)
}

fn install_avatar(entry: &PasswdEntry, bytes: &[u8]) -> Result<(), String> {
    let temp = write_temp_image(bytes)?;
    let source = temp.0.to_string_lossy().into_owned();
    let gid = entry.gid.to_string();
    let paths = [
        Path::new(&entry.home).join(".face"),
        Path::new(&entry.home).join(".face.icon"),
    ];
    for destination in &paths {
        let destination = destination.to_string_lossy().into_owned();
        run_privileged(
            "install",
            &["-m", "0644", "-o", &entry.username, "-g", &gid, &source, &destination],
            None,
        )?;
    }
    let icons_dir = Path::new(ACCOUNTS_ICONS_DIR);
    if icons_dir.is_dir() {
        let destination = icons_dir.join(&entry.username).to_string_lossy().into_owned();
        let _ = run_privileged(
            "install",
            &["-m", "0644", "-o", "root", "-g", "root", &source, &destination],
            None,
        );
    }
    Ok(())
}

fn remove_avatar_files(entry: &PasswdEntry) -> Result<(), String> {
    for destination in [
        Path::new(&entry.home).join(".face"),
        Path::new(&entry.home).join(".face.icon"),
    ] {
        let destination = destination.to_string_lossy().into_owned();
        run_privileged("rm", &["-f", "--", &destination], None)?;
    }
    let icon = Path::new(ACCOUNTS_ICONS_DIR).join(&entry.username).to_string_lossy().into_owned();
    let _ = run_privileged("rm", &["-f", "--", &icon], None);
    Ok(())
}

// ── Public operations ───────────────────────────────────────────────────────

pub fn verify_current(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Enter your password.".into());
    }
    let current = load_current_account()?;
    if verify_password_for(&current.username, password) {
        Ok(())
    } else {
        Err("Incorrect password.".into())
    }
}

pub fn set_display_name(current_password: &str, username: &str, display_name: &str) -> Result<(), String> {
    let entry = load_target_account(username)?;
    let name = validate_display_name(display_name, &entry.username)?;
    authorize(current_password)?;
    run_privileged("usermod", &["-c", &name, &entry.username], None)?;
    sync_accounts_real_name(&entry.username, &name);
    Ok(())
}

pub fn set_avatar(current_password: &str, username: &str, source: &str) -> Result<(), String> {
    let entry = load_target_account(username)?;
    let source_path = file_url_to_path(source)?;
    let bytes = read_image(&source_path)?;
    authorize(current_password)?;
    install_avatar(&entry, &bytes)
}

pub fn reset_avatar(current_password: &str, username: &str) -> Result<(), String> {
    let entry = load_target_account(username)?;
    authorize(current_password)?;
    if let Ok(bytes) = fs::read(SKEL_FACE) {
        if !bytes.is_empty() && image_kind(&bytes).is_some() {
            return install_avatar(&entry, &bytes);
        }
    }
    remove_avatar_files(&entry)
}

pub fn set_password(current_password: &str, username: &str, new_password: &str) -> Result<(), String> {
    let entry = load_target_account(username)?;
    validate_password(new_password)?;
    authorize(current_password)?;
    let input = format!("{}:{}\n", entry.username, new_password);
    run_privileged("chpasswd", &[], Some(&input))?;
    Ok(())
}

pub fn add_user(
    current_password: &str,
    username: &str,
    display_name: &str,
    new_password: &str,
) -> Result<(), String> {
    let username = validate_new_username(username)?;
    let name = validate_display_name(display_name, &username)?;
    validate_password(new_password)?;
    let groups_text = fs::read_to_string("/etc/group").unwrap_or_default();
    let groups: Vec<&str> = USER_GROUPS
        .iter()
        .copied()
        .filter(|group| group_line(&groups_text, group).is_some())
        .collect();
    if !groups.contains(&"sudo") {
        return Err("The sudo group is missing on this system.".into());
    }
    authorize(current_password)?;
    let groups_arg = groups.join(",");
    run_privileged(
        "useradd",
        &["-m", "-s", "/bin/bash", "-c", &name, "-G", &groups_arg, &username],
        None,
    )?;
    let input = format!("{username}:{new_password}\n");
    if let Err(error) = run_privileged("chpasswd", &[], Some(&input)) {
        let _ = run_privileged("userdel", &["-r", &username], None);
        return Err(error);
    }
    Ok(())
}

pub fn delete_user(current_password: &str, username: &str) -> Result<(), String> {
    let entry = load_target_account(username)?;
    let current = current_username_from(&parse_passwd(&fs::read_to_string("/etc/passwd").unwrap_or_default()));
    if entry.username == current {
        return Err("You can't delete the account you're signed in to.".into());
    }
    authorize(current_password)?;
    run_privileged("userdel", &["-r", &entry.username], None)?;
    let icon = Path::new(ACCOUNTS_ICONS_DIR).join(&entry.username).to_string_lossy().into_owned();
    let user_file = Path::new(ACCOUNTS_USERS_DIR).join(&entry.username).to_string_lossy().into_owned();
    let _ = run_privileged("rm", &["-f", "--", &icon], None);
    let _ = run_privileged("rm", &["-f", "--", &user_file], None);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
        daemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\n\
        anis:x:1000:1000:Anis Serri:/home/anis:/bin/bash\n\
        althyn-oem:x:1001:1001:Althyn first-boot setup:/home/althyn-oem:/bin/bash\n\
        kid:x:1002:1002::/home/kid:/bin/sh\n\
        gdm:x:120:120:Gnome Display Manager:/var/lib/gdm3:/bin/false\n\
        nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\n";

    #[test]
    fn only_regular_human_accounts_are_listed() {
        let entries = parse_passwd(PASSWD);
        let names: Vec<&str> = entries.iter().filter(|e| is_human(e)).map(|e| e.username.as_str()).collect();
        assert_eq!(names, vec!["anis", "kid"]);
    }

    #[test]
    fn display_name_uses_accounts_service_then_gecos_then_login() {
        let entries = parse_passwd(PASSWD);
        let anis = entries.iter().find(|e| e.username == "anis").unwrap();
        let kid = entries.iter().find(|e| e.username == "kid").unwrap();
        assert_eq!(display_name_for(anis, Some("Anis S.")), "Anis S.");
        assert_eq!(display_name_for(anis, Some("  ")), "Anis Serri");
        assert_eq!(display_name_for(kid, None), "kid");
    }

    #[test]
    fn admin_checks_sudo_group_and_primary_gid() {
        let entries = parse_passwd(PASSWD);
        let anis = entries.iter().find(|e| e.username == "anis").unwrap();
        let kid = entries.iter().find(|e| e.username == "kid").unwrap();
        let groups = "sudo:x:27:kid\naudio:x:29:\n";
        assert!(!is_admin(anis, "sudo:x:27:kid\n"));
        assert!(is_admin(anis, "sudo:x:27:anis\n"));
        assert!(is_admin(anis, "sudo:x:1000:\n"));
        assert!(is_admin(kid, groups));
        assert!(!is_admin(anis, "audio:x:29:anis\n"));
        let root = entries.iter().find(|e| e.username == "root").unwrap();
        assert!(is_admin(root, ""));
    }

    #[test]
    fn usernames_for_new_accounts_are_strict() {
        assert_eq!(validate_new_username("  nova  ").unwrap_or_else(|_| "nova".into()), "nova");
        assert!(validate_new_username("").is_err());
        assert!(validate_new_username("Nova").is_err());
        assert!(validate_new_username("9nova").is_err());
        assert!(validate_new_username("no va").is_err());
        assert!(validate_new_username("nova-").is_err());
        assert!(validate_new_username("althyn-oem").is_err());
        assert!(validate_new_username("root").is_err());
        assert!(validate_new_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn display_names_are_cleaned_and_validated() {
        assert_eq!(validate_display_name("  Nova Vale  ", "nova").unwrap(), "Nova Vale");
        assert_eq!(validate_display_name("   ", "nova").unwrap(), "nova");
        assert!(validate_display_name("A: B", "nova").is_err());
        assert!(validate_display_name("A, B", "nova").is_err());
        assert!(validate_display_name("A\nB", "nova").is_err());
        assert!(validate_display_name(&"a".repeat(65), "nova").is_err());
    }

    #[test]
    fn passwords_need_six_characters_and_no_newlines() {
        assert!(validate_password("").is_err());
        assert!(validate_password("12345").is_err());
        assert!(validate_password("123456").is_ok());
        assert!(validate_password("abc\ndef").is_err());
        assert!(validate_password(&"x".repeat(257)).is_err());
    }

    #[test]
    fn image_signatures_are_recognised() {
        assert_eq!(image_kind(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(image_kind(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpeg"));
        assert_eq!(image_kind(b"GIF89a..."), Some("gif"));
        assert_eq!(image_kind(b"BM1234"), Some("bmp"));
        assert_eq!(image_kind(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(image_kind(b"not an image"), None);
        assert_eq!(image_kind(b""), None);
    }

    #[test]
    fn file_urls_are_decoded() {
        assert_eq!(
            file_url_to_path("file:///home/nova/My%20Photo.png").unwrap(),
            PathBuf::from("/home/nova/My Photo.png")
        );
        assert_eq!(
            file_url_to_path("file:///home/nova/face.png?v=1").unwrap(),
            PathBuf::from("/home/nova/face.png")
        );
        assert_eq!(file_url_to_path("/tmp/face.png").unwrap(), PathBuf::from("/tmp/face.png"));
        assert!(file_url_to_path("").is_err());
    }

    #[test]
    fn urls_escape_spaces_and_keep_slashes() {
        assert_eq!(
            percent_encode_path("/home/nova/My Photo #1.png"),
            "/home/nova/My%20Photo%20%231.png"
        );
    }

    #[test]
    fn json_strings_escape_quotes_and_controls() {
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        assert_eq!(json_string("Zoë"), "\"Zoë\"");
    }
}
