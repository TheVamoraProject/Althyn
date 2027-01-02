#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, busy)]
        #[qproperty(bool, scanning)]
        #[qproperty(bool, touching)]
        type Auth = super::AuthRust;

        #[qinvokable]
        fn submit(self: Pin<&mut Auth>, password: &QString);

        #[qinvokable]
        #[cxx_name = "scanFace"]
        fn scan_face(self: Pin<&mut Auth>);

        #[qinvokable]
        #[cxx_name = "scanFinger"]
        fn scan_finger(self: Pin<&mut Auth>);

        #[qinvokable]
        #[cxx_name = "hasFace"]
        fn has_face(self: &Auth) -> bool;

        #[qinvokable]
        #[cxx_name = "hasFinger"]
        fn has_finger(self: &Auth) -> bool;

        #[qinvokable]
        fn desk(self: &Auth) -> bool;

        #[qinvokable]
        fn avatar(self: &Auth) -> QString;

        #[qinvokable]
        fn user(self: &Auth) -> QString;

        #[qinvokable]
        /// The desktop wallpaper as "url\ntint\nshade" for this screen shape.
        #[qinvokable]
        fn wallpaper(self: &Auth, portrait: bool) -> QString;

        #[qinvokable]
        fn accent(self: &Auth) -> QString;

        #[qinvokable]
        fn dark(self: &Auth) -> bool;

        /// `accessibility.reduce_motion`: limit animations and transitions.
        #[qinvokable]
        #[cxx_name = "reduceMotion"]
        fn reduce_motion(self: &Auth) -> bool;

        /// `accessibility.high_contrast`: raise contrast of text and surfaces.
        #[qinvokable]
        #[cxx_name = "highContrast"]
        fn high_contrast(self: &Auth) -> bool;

        /// `accessibility.large_text`: interface text scale factor.
        #[qinvokable]
        #[cxx_name = "textScale"]
        fn text_scale(self: &Auth) -> f64;

        /// `homescreen.grid` as "COLSxROWS".
        #[qinvokable]
        fn grid(self: &Auth) -> QString;

        /// While held, face and fingerprint neither start nor unlock.
        #[qinvokable]
        #[cxx_name = "setHeld"]
        fn set_held(self: &Auth, held: bool);

        /// What the status icons show (see status.rs).
        #[qinvokable]
        fn status(self: &Auth) -> QString;

        /// The `lockscreen.*` switches as JSON.
        #[qinvokable]
        fn config(self: &Auth) -> QString;

        /// The style saved by the editor (JSON, empty if none).
        #[qinvokable]
        #[cxx_name = "loadLook"]
        fn load_look(self: &Auth) -> QString;

        #[qinvokable]
        #[cxx_name = "saveLook"]
        fn save_look(self: &Auth, look: &QString, font: &QString);

        /// The styles under "My styles", as a JSON array, oldest first.
        #[qinvokable]
        fn styles(self: &Auth) -> QString;

        #[qinvokable]
        #[cxx_name = "saveStyle"]
        fn save_style(self: &Auth, look: &QString);

        /// A shortcut to open once unlocked; empty cancels.
        #[qinvokable]
        #[cxx_name = "setPending"]
        fn set_pending(self: &Auth, target: &QString);

        /// Turns the torch LED on or off; returns whether it is now on.
        #[qinvokable]
        fn torch(self: &Auth, on: bool) -> bool;

        #[qsignal]
        fn failed(self: Pin<&mut Auth>);

        /// Emitted on the GUI thread the moment VamoraSys reports a setting change.
        #[qsignal]
        #[cxx_name = "settingsChanged"]
        fn settings_changed(self: Pin<&mut Auth>);

        /// Starts pushing settingsChanged(); call once from QML onCompleted.
        #[qinvokable]
        #[cxx_name = "watchSettings"]
        fn watch_settings(self: Pin<&mut Auth>);
    }

    impl cxx_qt::Threading for Auth {}
}

use core::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

static HELD: AtomicBool = AtomicBool::new(false);
static PENDING: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The command a shortcut runs. "camera" is whichever camera app is installed.
fn command_for(target: &str) -> &str {
    match target {
        "camera" => "for c in megapixels snapshot gnome-snapshot plasma-camera cheese guvcview; do command -v $c >/dev/null && exec $c; done",
        other => other,
    }
}

/// Starts the pending shortcut (it outlives us) and unlocks.
fn unlocked() -> ! {
    let target = std::mem::take(&mut *PENDING.lock().unwrap());
    if !target.is_empty() {
        use std::os::unix::process::CommandExt;
        let _ = std::process::Command::new("sh")
            .args(["-c", &format!("sleep 0.4; {}", command_for(&target))])
            .process_group(0)
            .spawn();
    }
    // Not `exit`: tearing Qt down from this thread could crash,
    // and a crash keeps the session locked.
    // SAFETY: ends the process, nothing needs flushing.
    unsafe { _exit(42) }
}

fn look_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::Path::new(&home).join(".VamoraSys/althyn/lock-look.json")
}

fn styles_dir() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::Path::new(&home).join(".VamoraSys/althyn/lock/mystyles")
}

fn lock_setting(key: &str, default: &str) -> String {
    althyn_common::sys::get(&format!("lockscreen.{key}"))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}

#[derive(Default)]
pub struct AuthRust {
    busy: bool,
    scanning: bool,
    touching: bool,
    watching: bool,
}

unsafe extern "C" {
    fn _exit(status: i32) -> !;
}

/// A real keyboard (has EV_REP, unlike power/volume buttons) or a mouse/touchpad.
fn has_peripheral(devices: &str) -> bool {
    devices.split("\n\n").any(|block| {
        let handlers = block.lines().find_map(|l| l.strip_prefix("H: Handlers=")).unwrap_or("");
        let events = block
            .lines()
            .find_map(|l| l.strip_prefix("B: EV="))
            .and_then(|v| u64::from_str_radix(v.trim(), 16).ok())
            .unwrap_or(0);
        let has = |p: &str| handlers.split_whitespace().any(|h| h.starts_with(p));
        (has("kbd") && events & (1 << 20) != 0) || has("mouse")
    })
}

/// Asked once: the form factor doesn't change while locked.
fn is_mobile() -> bool {
    static MOBILE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MOBILE.get_or_init(|| {
        std::process::Command::new("vamorasys")
            .args(["device", "get", "form_factor"])
            .output()
            .is_ok_and(|o| {
                let form = String::from_utf8_lossy(&o.stdout);
                let form = form.trim();
                form.ends_with("phone") || form.ends_with("tablet") || form == "watch"
            })
    })
}

impl qobject::Auth {
    pub fn desk(&self) -> bool {
        !is_mobile()
            || std::fs::read_to_string("/proc/bus/input/devices").is_ok_and(|d| has_peripheral(&d))
    }

    pub fn submit(mut self: Pin<&mut Self>, password: &QString) {
        if self.rust().busy {
            return;
        }
        self.as_mut().set_busy(true);
        let password = password.to_string();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            if crate::pam::check(&password) {
                unlocked()
            }
            let _ = thread.queue(|mut auth| {
                auth.as_mut().set_busy(false);
                auth.as_mut().failed();
            });
        });
    }

    pub fn scan_face(mut self: Pin<&mut Self>) {
        if self.rust().scanning || HELD.load(Ordering::SeqCst) || !crate::pam::has_face() {
            return;
        }
        self.as_mut().set_scanning(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            // a scan already running when the editor opened is ignored
            if crate::pam::check_face() && !HELD.load(Ordering::SeqCst) {
                unlocked()
            }
            let _ = thread.queue(|mut auth| auth.as_mut().set_scanning(false));
        });
    }

    pub fn scan_finger(mut self: Pin<&mut Self>) {
        if self.rust().touching || HELD.load(Ordering::SeqCst) || !crate::pam::has_finger() {
            return;
        }
        self.as_mut().set_touching(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            if crate::pam::check_finger() && !HELD.load(Ordering::SeqCst) {
                unlocked()
            }
            let _ = thread.queue(|mut auth| auth.as_mut().set_touching(false));
        });
    }

    pub fn has_face(&self) -> bool {
        crate::pam::has_face()
    }

    pub fn has_finger(&self) -> bool {
        crate::pam::has_finger()
    }

    /// `~/.face`, `~/.face.icon` or the AccountsService picture; empty if none.
    pub fn avatar(&self) -> QString {
        let home = std::env::var("HOME").unwrap_or_default();
        [
            format!("{home}/.face"),
            format!("{home}/.face.icon"),
            format!("/var/lib/AccountsService/icons/{}", crate::pam::user()),
        ]
        .iter()
        .find(|path| std::fs::File::open(path).is_ok_and(|f| f.metadata().is_ok_and(|m| m.is_file())))
        .map(|path| QString::from(format!("file://{path}").as_str()))
        .unwrap_or_default()
    }

    pub fn user(&self) -> QString {
        QString::from(crate::pam::full_name().as_str())
    }

    pub fn wallpaper(&self, portrait: bool) -> QString {
        const FALLBACK: &str = "file:///etc/VamoraSys/wallpapers/lock-sky.jpg";
        if let Ok(path) = std::env::var("VAMORA_WALLPAPER") {
            return QString::from(format!("file://{path}").as_str());
        }
        // Same choice as the desktop: the remembered one, else the install default.
        let home = std::env::var("HOME").unwrap_or_default();
        let id = std::fs::read_to_string(format!("{home}/.VamoraSys/althyn/wp/current"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let out = std::process::Command::new("althyn-wp").arg("default").output().ok()?;
                out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
            })
            .unwrap_or_else(|| "lock-sky".into());
        let out = std::process::Command::new("althyn-wp")
            .args(["preview", &id, if self.dark() { "dark" } else { "light" }, &self.accent().to_string()])
            .arg(if portrait { "1" } else { "0" })
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
            .filter(|s| !s.is_empty() && !s.starts_with('\n'));
        QString::from(out.as_deref().unwrap_or(FALLBACK))
    }

    pub fn dark(&self) -> bool {
        // the daemon's cached copy (CLI fallback), so asking often is cheap
        althyn_common::sys::get("appearance.theme").is_some_and(|t| t.trim().eq_ignore_ascii_case("dark"))
    }

    pub fn reduce_motion(&self) -> bool {
        althyn_common::a11y::reduce_motion()
    }

    pub fn high_contrast(&self) -> bool {
        althyn_common::a11y::high_contrast()
    }

    pub fn text_scale(&self) -> f64 {
        althyn_common::a11y::text_scale()
    }

    pub fn grid(&self) -> QString {
        let grid = althyn_common::shell::setting("homescreen.grid");
        QString::from(if grid.is_empty() { "4x6" } else { grid.as_str() })
    }

    pub fn status(&self) -> QString {
        QString::from(crate::status::line().as_str())
    }

    pub fn config(&self) -> QString {
        let on = |key| lock_setting(key, "1") != "0";
        let json = serde_json::json!({
            "clock": on("clock"),
            "date": on("date"),
            "clockFont": lock_setting("clock_font", "default"),
            "dateFormat": lock_setting("date_format", "default"),
            "shortcuts": on("shortcuts"),
            "left": lock_setting("shortcut_left", "flashlight"),
            "right": lock_setting("shortcut_right", "camera"),
        });
        QString::from(json.to_string().as_str())
    }

    pub fn load_look(&self) -> QString {
        QString::from(std::fs::read_to_string(look_path()).unwrap_or_default().as_str())
    }

    pub fn save_look(&self, look: &QString, font: &QString) {
        let path = look_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, look.to_string());
        let _ = std::process::Command::new("vamorasys")
            .args(["settings", "set", "lockscreen.clock_font", &font.to_string()])
            .status();
    }

    pub fn styles(&self) -> QString {
        let mut files: Vec<_> = std::fs::read_dir(styles_dir())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        let list: Vec<serde_json::Value> = files
            .iter()
            .filter_map(|p| serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok())
            .filter(serde_json::Value::is_object)
            .collect();
        QString::from(serde_json::Value::from(list).to_string().as_str())
    }

    pub fn save_style(&self, look: &QString) {
        let dir = styles_dir();
        let _ = std::fs::create_dir_all(&dir);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        if let Err(e) = std::fs::write(dir.join(format!("style-{now}.json")), look.to_string()) {
            eprintln!("lock: could not save style: {e}");
        }
    }

    pub fn set_pending(&self, target: &QString) {
        *PENDING.lock().unwrap() = target.to_string();
    }

    pub fn torch(&self, on: bool) -> bool {
        let mut done = false;
        for led in std::fs::read_dir("/sys/class/leds").into_iter().flatten().flatten() {
            let name = led.file_name().to_string_lossy().to_lowercase();
            if !(name.contains("torch") || name.contains("flash")) {
                continue;
            }
            let max = std::fs::read_to_string(led.path().join("max_brightness")).unwrap_or_else(|_| "1".into());
            let value = if on { max.trim() } else { "0" };
            // sysfs is often root-only; brightnessctl goes through logind
            done |= std::fs::write(led.path().join("brightness"), value).is_ok()
                || std::process::Command::new("brightnessctl")
                    .arg(format!("--device={}", led.file_name().to_string_lossy()))
                    .args(["--class=leds", "set", value])
                    .status()
                    .is_ok_and(|s| s.success());
        }
        on && done
    }

    pub fn set_held(&self, held: bool) {
        HELD.store(held, Ordering::SeqCst);
    }

    pub fn accent(&self) -> QString {
        let value = althyn_common::sys::get("appearance.accent_color")
            .map(|v| v.trim().to_string())
            .filter(|v| v.len() == 7 && v.starts_with('#'));
        QString::from(value.as_deref().unwrap_or("#2563eb"))
    }

    pub fn watch_settings(mut self: Pin<&mut Self>) {
        if self.rust().watching {
            return;
        }
        self.as_mut().rust_mut().watching = true;
        let qt = self.qt_thread();
        althyn_common::sys::on_change(move || {
            let _ = qt.queue(|mut obj| {
                obj.as_mut().settings_changed();
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::has_peripheral;

    #[test]
    fn power_buttons_are_not_a_keyboard() {
        assert!(!has_peripheral("H: Handlers=kbd event0\nB: EV=3\n\nH: Handlers=event2\nB: EV=b\n"));
        assert!(has_peripheral("H: Handlers=sysrq kbd event3 leds\nB: EV=120013\n"));
        assert!(has_peripheral("H: Handlers=mouse0 event5\nB: EV=17\n"));
    }
}
