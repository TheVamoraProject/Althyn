//! Mounted partitions, USB sticks and other drives.
//!
//! Detection uses `lsblk` (also lists unmounted partitions) and falls back to
//! /proc/self/mountinfo. Mount / unmount / eject go through `udisksctl`
//! (udisks2), the same service most desktops use, falling back to `umount`.

use crate::fsops;
use serde_json::{Value, json};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::process::{Command, Stdio};

// Mount points that are part of the OS, not "drives" the user cares about.
// (/ is "Computer", /home is "Home".)
const SYSTEM_MOUNTS: &[&str] = &[
    "/", "/boot", "/efi", "/home", "/var", "/usr", "/nix", "/snap", "/opt", "/tmp", "/srv", "/proc", "/sys",
    "/dev", "/run/user", "/run/snapd", "/var/lib", "/var/snap",
];

fn is_system_mount(mp: &str) -> bool {
    for s in SYSTEM_MOUNTS {
        if mp == *s || (*s != "/" && mp.starts_with(&format!("{s}/"))) {
            return true;
        }
    }
    false
}

fn human(bytes: u64) -> String {
    let u = ["B", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (bytes as f64, 0);
    while v >= 1000.0 && i < u.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 { format!("{bytes} B") } else if v < 10.0 { format!("{v:.1} {}", u[i]) } else { format!("{:.0} {}", v, u[i]) }
}

/// Cheap fingerprint: changes when drives are mounted/unmounted/plugged.
pub fn state_key() -> String {
    let mut h = DefaultHasher::new();
    fs::read_to_string("/proc/self/mountinfo").unwrap_or_default().hash(&mut h);
    fs::read_to_string("/proc/partitions").unwrap_or_default().hash(&mut h);
    if let Some(p) = std::env::var_os("ALTHYN_FILES_FAKE_DEVICES") {
        fs::read_to_string(p).unwrap_or_default().hash(&mut h);
    }
    format!("{:x}", h.finish())
}

struct Node {
    path: String,
    parent_disk: String,
    label: String,
    model: String,
    fstype: String,
    mountpoint: Option<String>,
    size: u64,
    removable: bool,
    readonly: bool,
    kind: String,
}

fn str_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}
fn bool_of(v: &Value, k: &str) -> bool {
    match v.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "1" || s == "true",
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        _ => false,
    }
}
fn u64_of(v: &Value, k: &str) -> u64 {
    match v.get(k) {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0),
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn walk(v: &Value, parent_removable: bool, disk: &str, out: &mut Vec<Node>) {
    let Some(arr) = v.as_array() else { return };
    for n in arr {
        let path = str_of(n, "path");
        let removable = parent_removable || bool_of(n, "rm") || bool_of(n, "hotplug");
        let kind = str_of(n, "type");
        let this_disk = if kind == "disk" || disk.is_empty() { path.clone() } else { disk.to_string() };
        // mountpoints (new lsblk) or mountpoint (old)
        let mut mp: Option<String> = None;
        if let Some(a) = n.get("mountpoints").and_then(|m| m.as_array()) {
            mp = a.iter().filter_map(|x| x.as_str()).map(|s| s.to_string()).next();
        }
        if mp.is_none() {
            let m = str_of(n, "mountpoint");
            if !m.is_empty() {
                mp = Some(m);
            }
        }
        out.push(Node {
            path,
            parent_disk: this_disk.clone(),
            label: str_of(n, "label"),
            model: str_of(n, "model"),
            fstype: str_of(n, "fstype"),
            mountpoint: mp,
            size: u64_of(n, "size"),
            removable,
            readonly: bool_of(n, "ro"),
            kind,
        });
        if let Some(c) = n.get("children") {
            walk(c, removable, &this_disk, out);
        }
    }
}

fn lsblk_json() -> Option<Value> {
    for cols in [
        "NAME,PATH,LABEL,SIZE,FSTYPE,MOUNTPOINTS,RM,HOTPLUG,TYPE,MODEL,RO",
        "NAME,PATH,LABEL,SIZE,FSTYPE,MOUNTPOINT,RM,HOTPLUG,TYPE,MODEL,RO",
    ] {
        let out = Command::new("lsblk")
            .args(["-J", "-b", "-o", cols])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if out.status.success() {
            if let Ok(v) = serde_json::from_slice::<Value>(&out.stdout) {
                return Some(v);
            }
        }
    }
    None
}

const IGNORED_FS: &[&str] = &["swap", "LVM2_member", "linux_raid_member", "crypto_LUKS", "zfs_member", "ceph_bluestore"];

fn to_item(n: &Node) -> Option<Value> {
    // Unmounted partitions need a known filesystem; mounted ones are shown even if
    // lsblk couldn't identify the filesystem (e.g. no udev database).
    if IGNORED_FS.contains(&n.fstype.as_str()) || (n.fstype.is_empty() && n.mountpoint.is_none()) {
        return None;
    }
    if n.path.contains("zram") || n.path.contains("/ram") || (n.kind == "rom" && n.mountpoint.is_none()) {
        return None;
    }
    if let Some(mp) = &n.mountpoint {
        if mp == "[SWAP]" || is_system_mount(mp) {
            return None;
        }
    }
    let (mut size, mut free) = (n.size, 0u64);
    if let Some(mp) = &n.mountpoint {
        if let Ok(s) = fsops::storage_info(mp) {
            size = s["total"].as_u64().unwrap_or(size);
            free = s["free"].as_u64().unwrap_or(0);
        }
    }
    // udisks mounts removable / user-mounted media under /run/media or /media
    let removable = n.removable
        || n.mountpoint.as_deref().map(|m| m.starts_with("/run/media/") || m.starts_with("/media/")).unwrap_or(false);
    let name = if !n.label.is_empty() {
        n.label.clone()
    } else if !n.model.is_empty() {
        n.model.clone()
    } else {
        format!("{} {}", human(size), if removable { "USB drive" } else { "Drive" })
    };
    Some(json!({
        "id": n.path, "device": n.path, "parent": n.parent_disk,
        "name": name, "label": n.label, "fstype": n.fstype,
        "mountpoint": n.mountpoint, "mounted": n.mountpoint.is_some(),
        "size": size, "free": free, "removable": removable,
        "readonly": n.readonly, "icon": if removable { "usb" } else { "hard-drive" },
    }))
}

fn from_mountinfo() -> Vec<Value> {
    let mut out = Vec::new();
    let text = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    for line in text.lines() {
        let Some((left, right)) = line.split_once(" - ") else { continue };
        let l: Vec<&str> = left.split(' ').collect();
        let r: Vec<&str> = right.split(' ').collect();
        if l.len() < 5 || r.len() < 2 || !r[1].starts_with("/dev/") {
            continue;
        }
        let mp = l[4].replace("\\040", " ");
        if is_system_mount(&mp) || r[1].starts_with("/dev/loop") && mp.starts_with("/snap") {
            continue;
        }
        let (size, free) = fsops::storage_info(&mp)
            .map(|s| (s["total"].as_u64().unwrap_or(0), s["free"].as_u64().unwrap_or(0)))
            .unwrap_or((0, 0));
        let removable = mp.starts_with("/run/media") || mp.starts_with("/media");
        let leaf = mp.rsplit('/').next().unwrap_or("").to_string();
        out.push(json!({
            "id": r[1], "device": r[1], "parent": r[1], "name": if leaf.is_empty() { human(size) } else { leaf },
            "label": "", "fstype": r[0], "mountpoint": mp, "mounted": true, "size": size, "free": free,
            "removable": removable, "readonly": false, "icon": if removable { "usb" } else { "hard-drive" },
        }));
    }
    out
}

pub fn list() -> Result<Value, String> {
    // test hook: a JSON file with {"devices":[...]} stands in for real hardware
    if let Some(p) = std::env::var_os("ALTHYN_FILES_FAKE_DEVICES") {
        if let Ok(t) = fs::read_to_string(p) {
            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                return Ok(v);
            }
        }
    }
    let devices: Vec<Value> = match lsblk_json() {
        Some(v) => {
            let mut nodes = Vec::new();
            walk(v.get("blockdevices").unwrap_or(&Value::Null), false, "", &mut nodes);
            let mut list: Vec<Value> = nodes.iter().filter_map(to_item).collect();
            // anything mounted that lsblk missed (containers, odd setups)
            for extra in from_mountinfo() {
                let known = list.iter().any(|d| d["device"] == extra["device"] || (d["mountpoint"] == extra["mountpoint"] && !extra["mountpoint"].is_null()));
                if !known {
                    list.push(extra);
                }
            }
            list
        }
        None => from_mountinfo(),
    };
    Ok(json!({ "devices": devices }))
}

// ───────────────────────── actions ─────────────────────────

fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound { format!("{cmd} isn't installed") } else { e.to_string() }
        })?;
    let so = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let se = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(so)
    } else {
        Err(if se.is_empty() { so } else { se })
    }
}

fn tidy_err(e: String) -> String {
    // udisks prefixes its errors with a long "Error mounting ...:" boilerplate
    e.rsplit(": ").next().map(|s| s.to_string()).filter(|s| !s.is_empty()).unwrap_or(e)
}

pub fn mount(dev: &str) -> Result<Value, String> {
    let out = run("udisksctl", &["mount", "-b", dev, "--no-user-interaction"]).map_err(tidy_err)?;
    // "Mounted /dev/sdb1 at /run/media/user/LABEL"
    let mp = out
        .split(" at ")
        .nth(1)
        .map(|s| s.trim().trim_end_matches('.').trim_matches('"').to_string())
        .unwrap_or_default();
    Ok(json!({ "mountpoint": mp, "message": "Mounted" }))
}

fn unmount_inner(dev: &str, mountpoint: Option<&str>) -> Result<(), String> {
    match run("udisksctl", &["unmount", "-b", dev, "--no-user-interaction"]) {
        Ok(_) => Ok(()),
        Err(e) if e.contains("isn't installed") => {
            run("umount", &[mountpoint.unwrap_or(dev)]).map(|_| ()).map_err(tidy_err)
        }
        Err(e) if e.to_lowercase().contains("not mounted") => Ok(()),
        Err(e) => Err(tidy_err(e)),
    }
}

pub fn unmount(dev: &str, mountpoint: &str) -> Result<Value, String> {
    unmount_inner(dev, if mountpoint.is_empty() { None } else { Some(mountpoint) })?;
    Ok(json!({ "message": "Unmounted" }))
}

pub fn eject(dev: &str, parent: &str, mountpoint: &str, removable: bool) -> Result<Value, String> {
    unmount_inner(dev, if mountpoint.is_empty() { None } else { Some(mountpoint) })?;
    if removable {
        let disk = if parent.is_empty() { dev } else { parent };
        match run("udisksctl", &["power-off", "-b", disk, "--no-user-interaction"]) {
            Ok(_) => return Ok(json!({ "message": "Safe to remove" })),
            Err(_) => return Ok(json!({ "message": "Unmounted — safe to remove" })),
        }
    }
    Ok(json!({ "message": "Unmounted" }))
}
