#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, pfp_path)]
        #[qproperty(QString, username)]
        #[qproperty(QString, full_name)]
        #[qproperty(i32, wifi_strength)]
        #[qproperty(bool, wifi_enabled)]
        #[qproperty(bool, bluetooth_on)]
        #[qproperty(bool, battery_present)]
        #[qproperty(i32, battery_percent)]
        #[qproperty(bool, battery_charging)]
        #[qproperty(i32, battery_type)]
        #[qproperty(i32, volume_level)]
        #[qproperty(bool, volume_muted)]
        type UserInfo = super::UserInfoRust;

        #[qinvokable]
        fn refresh(self: Pin<&mut UserInfo>);

        #[qinvokable]
        #[cxx_name = "refreshVolume"]
        fn refresh_volume(self: Pin<&mut UserInfo>);
    }
}

use core::pin::Pin;
use cxx_qt_lib::QString;
use std::env;

pub struct UserInfoRust {
    pfp_path: QString,
    username: QString,
    full_name: QString,
    wifi_strength: i32,
    wifi_enabled: bool,
    bluetooth_on: bool,
    battery_present: bool,
    battery_percent: i32,
    battery_charging: bool,
    battery_type: i32,
    volume_level: i32,
    volume_muted: bool,
}

impl Default for UserInfoRust {
    fn default() -> Self {
        let net = crate::network::read();
        let bat = crate::power::read();
        let vol = crate::volume::read();
        Self {
            pfp_path: QString::from(&find_pfp_path()),
            username: QString::from(&current_username()),
            full_name: QString::from(&find_full_name()),
            wifi_strength: net.wifi_bars,
            wifi_enabled: net.wifi_on,
            bluetooth_on: net.bluetooth_on,
            battery_present: bat.present,
            battery_percent: bat.percent,
            battery_charging: bat.charging,
            battery_type: crate::power::effective_type(crate::power::battery_type()),
            volume_level: vol.level,
            volume_muted: vol.muted,
        }
    }
}

impl qobject::UserInfo {
    pub fn refresh(mut self: Pin<&mut Self>) {
        let path = find_pfp_path();
        self.as_mut().set_pfp_path(QString::from(&path));
        let user = current_username();
        self.as_mut().set_username(QString::from(&user));
        self.as_mut().set_full_name(QString::from(&find_full_name()));
        let net = crate::network::read();
        self.as_mut().set_wifi_strength(net.wifi_bars);
        self.as_mut().set_wifi_enabled(net.wifi_on);
        self.as_mut().set_bluetooth_on(net.bluetooth_on);
        let bat = crate::power::read();
        self.as_mut().set_battery_present(bat.present);
        self.as_mut().set_battery_percent(bat.percent);
        self.as_mut().set_battery_charging(bat.charging);
        self.as_mut().set_battery_type(crate::power::effective_type(crate::power::battery_type()));
        let vol = crate::volume::read();
        self.as_mut().set_volume_level(vol.level);
        self.as_mut().set_volume_muted(vol.muted);
    }

    pub fn refresh_volume(mut self: Pin<&mut Self>) {
        let vol = crate::volume::read();
        self.as_mut().set_volume_level(vol.level);
        self.as_mut().set_volume_muted(vol.muted);
    }
}

fn current_username() -> String {
    login_name()
}

/// Reads the user's display name from the GECOS field. If no full name is
/// configured, keep the login name as a useful, non-empty fallback.
fn find_full_name() -> String {
    let user = current_username();

    let accounts_service_path = format!("/var/lib/AccountsService/users/{}", user);
    if let Ok(accounts_service) =
        std::fs::read_to_string(accounts_service_path)
    {
        for line in accounts_service.lines() {
            if let Some(value) = line.strip_prefix("RealName=") {
                let name = value.trim().trim_matches('"');
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
    }

    if let Ok(passwd) = std::fs::read_to_string("/etc/passwd") {
        for line in passwd.lines() {
            let fields: Vec<&str> = line.split(':').collect();
            if fields.first().copied() == Some(user.as_str()) {
                let gecos = fields.get(4)
                    .and_then(|value| value.split(',').next())
                    .unwrap_or("")
                    .trim();
                if !gecos.is_empty()
                    && gecos != "x"
                    && gecos != "User"
                {
                    return gecos.to_string();
                }
            }
        }
    }

    user
}

/// Login name: $USER, $LOGNAME, then the passwd entry of the current uid
/// (compositor-launched sessions often have neither variable set).
fn login_name() -> String {
    for key in ["USER", "LOGNAME"] {
        if let Ok(v) = env::var(key) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    let uid = std::fs::read_to_string("/proc/self/status").ok().and_then(|st| {
        st.lines()
            .find(|l| l.starts_with("Uid:"))
            .and_then(|l| l.split_whitespace().nth(1).map(String::from))
    });
    if let (Some(uid), Ok(passwd)) = (uid, std::fs::read_to_string("/etc/passwd")) {
        for line in passwd.lines() {
            let f: Vec<&str> = line.split(':').collect();
            if f.get(2).copied() == Some(uid.as_str()) {
                return f[0].to_string();
            }
        }
    }
    String::new()
}

fn home_dir() -> String {
    if let Ok(h) = env::var("HOME") {
        if !h.is_empty() {
            return h;
        }
    }
    let user = login_name();
    format!("/home/{}", user)
}

/// Checks the common places a Linux profile picture actually lives, in
/// priority order, and returns a file:// URL QML's Image can load directly.
/// A candidate only counts if it can really be opened and is not empty
/// (AccountsService icons are sometimes unreadable). Falls back to the
/// bundled account.svg if the user has no pfp set.
fn find_pfp_path() -> String {
    let user = login_name();
    let home = home_dir();

    let candidates = [
        format!("{}/.face", home),
        format!("{}/.face.icon", home),
        // AccountsService — what GNOME/Budgie's user switcher actually reads
        format!("/var/lib/AccountsService/icons/{}", user),
    ];

    for candidate in candidates {
        if let Ok(meta) = std::fs::metadata(&candidate) {
            if meta.is_file() && meta.len() > 0 && std::fs::File::open(&candidate).is_ok() {
                return format!("file://{}", candidate);
            }
        }
    }

    "qrc:/assets/icons/account.svg".to_string()
}
