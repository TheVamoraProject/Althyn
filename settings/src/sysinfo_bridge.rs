/// System information and appearance settings exposed to QML.
///
/// Read at runtime from /etc/VamoraSys/vamora-release (newer VamoraSys
/// builds) or /etc/VamoraSys/vamora-release.vmf (older builds). Nothing is
/// embedded into the binary at compile time — if neither file is present,
/// each field just falls back to a hardcoded default value in code.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "dev_vamoraos_sysinfo"]
        #[qproperty(QString, vmf_version)]
        #[qproperty(QString, name)]
        #[qproperty(QString, os_id)]
        #[qproperty(QString, id_like)]
        #[qproperty(QString, pretty_name)]
        #[qproperty(QString, version_id)]
        #[qproperty(QString, version)]
        #[qproperty(QString, codename)]
        #[qproperty(QString, arch)]
        #[qproperty(QString, kernel)]
        #[qproperty(QString, build_id)]
        #[qproperty(QString, channel)]
        #[qproperty(QString, device)]
        #[qproperty(QString, logo)]
        #[qproperty(QString, vamorasys_version)]
        #[qproperty(QString, environment)]
        #[qproperty(QString, home_url)]
        #[qproperty(QString, docs_url)]
        #[qproperty(QString, bug_url)]
        #[qproperty(QString, source_url)]
        type SysInfo = super::SysInfoRust;

        /// Collects the same core hardware modules used by Vaminfo.
        #[cxx_name = "getHardwareInfo"]
        #[qinvokable]
        fn get_hardware_info(self: &SysInfo) -> QString;

        /// Refreshes the live RAM and battery readings used by Hardware Info.
        #[cxx_name = "getHardwareUsage"]
        #[qinvokable]
        fn get_hardware_usage(self: &SysInfo) -> QString;

        /// Opts this window in to drawing under the navigation bar (Wayland).
        #[cxx_name = "startNavigation"]
        #[qinvokable]
        fn start_navigation(self: &SysInfo);

        /// Logical px the navigation bar covers at the bottom (0 when none): pad scrolling content by it.
        #[cxx_name = "navInset"]
        #[qinvokable]
        fn nav_inset(self: &SysInfo) -> i32;

        /// Goes up whenever the VamoraSys daemon reports a change (free to call).
        /// main.qml polls it a few times a second and reloads theme/accent/radius
        /// the moment it moves, so changes made anywhere show up live.
        #[cxx_name = "settingsVersion"]
        #[qinvokable]
        fn settings_version(self: &SysInfo) -> i32;

        /// Effective appearance.theme (from the VamoraSys daemon, CLI fallback).
        #[cxx_name = "getAppearanceTheme"]
        #[qinvokable]
        fn get_appearance_theme(self: &SysInfo) -> QString;

        /// Runs: vamorasys settings set appearance.theme <light|dark>
        /// Returns the selected theme on success, or an error message.
        #[cxx_name = "setAppearanceTheme"]
        #[qinvokable]
        fn set_appearance_theme(self: Pin<&mut SysInfo>, theme: QString) -> QString;

        /// Runs: vamorasys settings get appearance.accent_color
        /// The machine name, for "user@host".
        #[qinvokable]
        fn hostname(self: &SysInfo) -> QString;

        /// Runs `althyn-wp`; `args` is newline separated. See `wallpaper_cmd`.
        #[qinvokable]
        fn wallpaper(self: &SysInfo, args: &QString) -> QString;

        #[cxx_name = "getAccentColor"]
        #[qinvokable]
        fn get_accent_color(self: &SysInfo) -> QString;

        /// Runs: vamorasys settings set appearance.accent_color '<#rrggbb>'
        /// Returns the selected color on success, or an error message.
        #[cxx_name = "setAccentColor"]
        #[qinvokable]
        fn set_accent_color(self: &SysInfo, color: QString) -> QString;

        /// Runs: vamorasys settings get homescreen.grid
        #[cxx_name = "getHomescreenGrid"]
        #[qinvokable]
        fn get_homescreen_grid(self: &SysInfo) -> QString;

        /// Runs: vamorasys settings set homescreen.grid <value>
        #[cxx_name = "setHomescreenGrid"]
        #[qinvokable]
        fn set_homescreen_grid(self: &SysInfo, grid: QString) -> QString;

        /// Runs: vamorasys settings get homescreen.icon_size
        #[cxx_name = "getHomescreenIconSize"]
        #[qinvokable]
        fn get_homescreen_icon_size(self: &SysInfo) -> QString;

        /// Runs: vamorasys settings set homescreen.icon_size <value>
        #[cxx_name = "setHomescreenIconSize"]
        #[qinvokable]
        fn set_homescreen_icon_size(self: &SysInfo, size: QString) -> QString;

        /// Runs: vamorasys settings get <key>
        /// Generic getter for any VamoraSys setting not covered by one of
        /// the dedicated methods above (e.g. "icons.corner_radius",
        /// "wm.animations", "keyboard.layout"). Returns the raw value on
        /// success, or an "error: ..." message on failure.
        #[cxx_name = "getSetting"]
        #[qinvokable]
        fn get_setting(self: &SysInfo, key: QString) -> QString;

        /// Runs: vamorasys settings set <key> <value>
        /// Generic setter matching getSetting. Returns the value that was
        /// set on success, or an "error: ..." message on failure.
        #[cxx_name = "setSetting"]
        #[qinvokable]
        fn set_setting(self: &SysInfo, key: QString, value: QString) -> QString;

        // ── Connections: Wi-Fi, Bluetooth, Ethernet, airplane mode ──
        // Actions return "ok" or "error: <reason>". Lists come back as JSON text.
        // Anything slow (scan, connect, pair) starts in the background; poll the lists.

        /// "on", "off" or "absent" for kind "wifi" or "bluetooth".
        #[cxx_name = "radioState"]
        #[qinvokable]
        fn radio_state(self: &SysInfo, kind: QString) -> QString;

        #[cxx_name = "setRadio"]
        #[qinvokable]
        fn set_radio(self: &SysInfo, kind: QString, on: bool) -> QString;

        #[cxx_name = "airplaneMode"]
        #[qinvokable]
        fn airplane_mode(self: &SysInfo) -> bool;

        #[cxx_name = "setAirplaneMode"]
        #[qinvokable]
        fn set_airplane_mode(self: &SysInfo, on: bool) -> QString;

        /// JSON {present, connected, device, connection, ip, speed, managed}
        #[cxx_name = "ethernetInfo"]
        #[qinvokable]
        fn ethernet_info(self: &SysInfo) -> QString;

        #[cxx_name = "setEthernet"]
        #[qinvokable]
        fn set_ethernet(self: &SysInfo, on: bool) -> QString;

        /// JSON array of {ssid, signal, secured, active, saved}
        #[cxx_name = "wifiNetworks"]
        #[qinvokable]
        fn wifi_networks(self: &SysInfo) -> QString;

        /// Name of the connected Wi-Fi network, or "".
        #[cxx_name = "wifiActiveSsid"]
        #[qinvokable]
        fn wifi_active_ssid(self: &SysInfo) -> QString;

        #[cxx_name = "wifiScan"]
        #[qinvokable]
        fn wifi_scan(self: &SysInfo) -> QString;

        /// Empty password = saved network or open network.
        #[cxx_name = "wifiConnect"]
        #[qinvokable]
        fn wifi_connect(self: &SysInfo, ssid: QString, password: QString) -> QString;

        #[cxx_name = "wifiDisconnect"]
        #[qinvokable]
        fn wifi_disconnect(self: &SysInfo) -> QString;

        #[cxx_name = "wifiForget"]
        #[qinvokable]
        fn wifi_forget(self: &SysInfo, ssid: QString) -> QString;

        /// JSON array of {mac, name, paired, connected}
        #[cxx_name = "bluetoothDevices"]
        #[qinvokable]
        fn bluetooth_devices(self: &SysInfo) -> QString;

        /// Names of the connected Bluetooth devices, comma separated, or "".
        #[cxx_name = "bluetoothConnectedNames"]
        #[qinvokable]
        fn bluetooth_connected_names(self: &SysInfo) -> QString;

        #[cxx_name = "bluetoothScan"]
        #[qinvokable]
        fn bluetooth_scan(self: &SysInfo) -> QString;

        #[cxx_name = "bluetoothPair"]
        #[qinvokable]
        fn bluetooth_pair(self: &SysInfo, mac: QString) -> QString;

        #[cxx_name = "bluetoothConnect"]
        #[qinvokable]
        fn bluetooth_connect(self: &SysInfo, mac: QString) -> QString;

        #[cxx_name = "bluetoothDisconnect"]
        #[qinvokable]
        fn bluetooth_disconnect(self: &SysInfo, mac: QString) -> QString;

        #[cxx_name = "bluetoothRemove"]
        #[qinvokable]
        fn bluetooth_remove(self: &SysInfo, mac: QString) -> QString;

        // ── Sound and vibration ──

        /// JSON {available, volume (0-100), muted} of the default output.
        #[cxx_name = "audioInfo"]
        #[qinvokable]
        fn audio_info(self: &SysInfo) -> QString;

        #[cxx_name = "setVolume"]
        #[qinvokable]
        fn set_volume(self: &SysInfo, percent: i32) -> QString;

        #[cxx_name = "setMuted"]
        #[qinvokable]
        fn set_muted(self: &SysInfo, muted: bool) -> QString;

        /// True on devices with a vibration motor (phones, tablets).
        #[cxx_name = "vibratorPresent"]
        #[qinvokable]
        fn vibrator_present(self: &SysInfo) -> bool;

        /// Pulses the motor for `ms` at `intensity` percent.
        #[cxx_name = "vibrate"]
        #[qinvokable]
        fn vibrate(self: &SysInfo, ms: i32, intensity: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "startAppScan"]
        fn start_app_scan(self: &SysInfo);

        #[qinvokable]
        #[cxx_name = "appScanResult"]
        fn app_scan_result(self: &SysInfo) -> QString;

        /// Returns whether the VamoraSys command backend is available.
        #[cxx_name = "isVamoraSysInstalled"]
        #[qinvokable]
        fn is_vamora_sys_installed(self: &SysInfo) -> bool;

        // ── Connected Devices: live Althyn Interconnectivity backend ──

        /// JSON snapshot from the real Althyn Interconnectivity engine.
        #[cxx_name = "connectedDevicesSnapshot"]
        #[qinvokable]
        fn connected_devices_snapshot(self: &SysInfo) -> QString;

        #[cxx_name = "connectedDevicesSetSearching"]
        #[qinvokable]
        fn connected_devices_set_searching(self: &SysInfo, on: bool) -> QString;

        #[cxx_name = "connectedDevicesPair"]
        #[qinvokable]
        fn connected_devices_pair(self: &SysInfo, device: QString) -> QString;

        #[cxx_name = "connectedDevicesAnswer"]
        #[qinvokable]
        fn connected_devices_answer(self: &SysInfo, prompt: i32, yes: bool) -> QString;

        #[cxx_name = "connectedDevicesCancel"]
        #[qinvokable]
        fn connected_devices_cancel(self: &SysInfo, transfer: i32) -> QString;

        /// Opens the full Althyn Interconnectivity window.
        #[cxx_name = "openInterconnectivity"]
        #[qinvokable]
        fn open_interconnectivity(self: &SysInfo) -> QString;

        /// Stops the headless backend service when the page closes.
        #[cxx_name = "releaseInterconnectivity"]
        #[qinvokable]
        fn release_interconnectivity(self: &SysInfo);

        // ── Profile: local accounts ──

        /// JSON snapshot of the signed-in account and other local accounts:
        /// { current, can_manage, users: [{ username, display_name, avatar,
        ///   avatar_custom, is_current, is_admin, uid }] }
        #[cxx_name = "accountsSnapshot"]
        #[qinvokable]
        fn accounts_snapshot(self: &SysInfo) -> QString;

        /// Verifies the signed-in user's password with PAM. "ok" or "error: ...".
        #[cxx_name = "accountVerifyPassword"]
        #[qinvokable]
        fn account_verify_password(self: &SysInfo, password: QString) -> QString;

        /// Renames a local account (GECOS + AccountsService). Requires the
        /// signed-in user's password for authorization.
        #[cxx_name = "accountSetName"]
        #[qinvokable]
        fn account_set_name(self: &SysInfo, current_password: QString, username: QString, display_name: QString) -> QString;

        /// Copies `source_path` (a file:// URL from FileDialog or a path) into
        /// the account's profile picture (.face / .face.icon / AccountsService).
        #[cxx_name = "accountSetAvatar"]
        #[qinvokable]
        fn account_set_avatar(self: &SysInfo, current_password: QString, username: QString, source_path: QString) -> QString;

        /// Restores the default Vamora profile picture for an account.
        #[cxx_name = "accountResetAvatar"]
        #[qinvokable]
        fn account_reset_avatar(self: &SysInfo, current_password: QString, username: QString) -> QString;

        /// Sets a new password for `username` (own or another local account).
        #[cxx_name = "accountSetPassword"]
        #[qinvokable]
        fn account_set_password(self: &SysInfo, current_password: QString, username: QString, new_password: QString) -> QString;

        /// Creates a local administrator account.
        #[cxx_name = "accountAdd"]
        #[qinvokable]
        fn account_add(self: &SysInfo, current_password: QString, username: QString, display_name: QString, new_password: QString) -> QString;

        /// Deletes another local account and its home folder.
        #[cxx_name = "accountDelete"]
        #[qinvokable]
        fn account_delete(self: &SysInfo, current_password: QString, username: QString) -> QString;
        /// Emitted on the GUI thread the moment VamoraSys reports a setting change.
        #[qsignal]
        #[cxx_name = "settingsChanged"]
        fn settings_changed(self: Pin<&mut SysInfo>);

        /// Starts pushing settingsChanged(); call once from QML onCompleted.
        #[qinvokable]
        #[cxx_name = "watchSettings"]
        fn watch_settings(self: Pin<&mut SysInfo>);

    }

    impl cxx_qt::Threading for SysInfo {}
}

use cxx_qt::{CxxQtType, Threading};
use core::pin::Pin;
use cxx_qt_lib::QString;

use crate::controls;

pub struct SysInfoRust {
    pub watching: bool,
    pub vmf_version: QString,
    pub name: QString,
    pub os_id: QString,
    pub id_like: QString,
    pub pretty_name: QString,
    pub version_id: QString,
    pub version: QString,
    pub codename: QString,
    pub arch: QString,
    pub kernel: QString,
    pub build_id: QString,
    pub channel: QString,
    pub device: QString,
    pub logo: QString,
    pub home_url: QString,
    pub docs_url: QString,
    pub bug_url: QString,
    pub source_url: QString,
    pub vamorasys_version: QString,
    pub environment: QString,
}

impl Default for SysInfoRust {
    fn default() -> Self {
        let info = OsInfo::read();
        Self {
            watching: false,
            vmf_version: qs(&info.vmf_version),
            name: qs(&info.name),
            os_id: qs(&info.os_id),
            id_like: qs(&info.id_like),
            pretty_name: qs(&info.pretty_name),
            version_id: qs(&info.version_id),
            version: qs(&info.version),
            codename: qs(&info.codename),
            arch: qs(&info.arch),
            kernel: qs(&info.kernel),
            build_id: qs(&info.build_id),
            channel: qs(&info.channel),
            device: qs(&info.device),
            logo: qs(&info.logo),
            home_url: qs(&info.home_url),
            docs_url: qs(&info.docs_url),
            bug_url: qs(&info.bug_url),
            source_url: qs(&info.source_url),
            vamorasys_version: qs(&info.vamorasys_version),
            environment: qs(&info.environment),
        }
    }
}

impl qobject::SysInfo {
    pub fn start_navigation(&self) {
        althyn_common::navigation::start();
    }

    pub fn nav_inset(&self) -> i32 {
        althyn_common::navigation::inset() as i32
    }

    pub fn settings_version(&self) -> i32 {
        (althyn_common::sys::version() & 0x7fff_ffff) as i32
    }

    pub fn get_appearance_theme(&self) -> QString {
        if let Some(value) = althyn_common::sys::get("appearance.theme") {
            let value = value.trim().to_lowercase();
            if value == "dark" || value == "light" {
                return qs(&value);
            }
        }
        let output = std::process::Command::new("vamorasys")
            .args(["settings", "get", "appearance.theme"])
            .output();

        match output {
            Ok(result) if result.status.success() => {
                let value = String::from_utf8_lossy(&result.stdout)
                    .trim()
                    .to_lowercase();
                if value == "dark" || value == "light" {
                    return qs(&value);
                }
                qs("error: vamorasys returned an invalid appearance.theme value")
            }
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys settings get failed")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    fn hostname(&self) -> QString {
        let name = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
        QString::from(name.trim())
    }

    fn wallpaper(&self, args: &QString) -> QString {
        QString::from(&wallpaper_cmd(&args.to_string()))
    }

    pub fn get_accent_color(&self) -> QString {
        if let Some(value) = althyn_common::sys::get("appearance.accent_color") {
            let value = value.trim().to_string();
            if is_hex_color(&value) {
                return qs(&value);
            }
        }
        let output = std::process::Command::new("vamorasys")
            .args(["settings", "get", "appearance.accent_color"])
            .output();

        match output {
            Ok(result) if result.status.success() => {
                let value = String::from_utf8_lossy(&result.stdout).trim().to_string();
                if is_hex_color(&value) {
                    qs(&value)
                } else {
                    qs("error: vamorasys returned an invalid appearance.accent_color value")
                }
            }
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys settings get failed")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    pub fn set_accent_color(&self, color: QString) -> QString {
        let selected = color.to_string().trim().to_lowercase();
        if !is_hex_color(&selected) {
            return qs("error: color must be a hex value like #2563eb");
        }

        match std::process::Command::new("vamorasys")
            .args(["settings", "set", "appearance.accent_color", &selected])
            .output()
        {
            Ok(result) if result.status.success() => qs(&selected),
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys could not set the accent color")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    pub fn get_hardware_info(&self) -> QString {
        let hardware = [
            ("BIOS", collect_bios()),
            ("CPU", collect_cpu()),
            ("GPU", collect_gpu()),
            ("RAM", collect_ram()),
            ("Disk", collect_disk()),
            ("Battery", collect_battery()),
        ];

        qs(&hardware_json(&hardware))
    }

    pub fn get_hardware_usage(&self) -> QString {
        let hardware = [
            ("RAM", collect_ram()),
            ("Battery", collect_battery()),
        ];

        qs(&hardware_json(&hardware))
    }

    pub fn set_appearance_theme(self: Pin<&mut Self>, theme: QString) -> QString {
        let selected = theme.to_string().trim().to_lowercase();
        if selected != "dark" && selected != "light" {
            return qs("error: theme must be light or dark");
        }

        match std::process::Command::new("vamorasys")
            .args(["settings", "set", "appearance.theme", &selected])
            .output()
        {
            Ok(result) if result.status.success() => qs(&selected),
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys could not set the theme")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    pub fn get_homescreen_grid(&self) -> QString {
        match std::process::Command::new("vamorasys")
            .args(["settings", "get", "homescreen.grid"])
            .output()
        {
            Ok(result) if result.status.success() => {
                let value = String::from_utf8_lossy(&result.stdout).trim().to_string();
                if value.is_empty() {
                    qs("error: vamorasys returned an empty homescreen.grid value")
                } else {
                    qs(&value)
                }
            }
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys settings get failed")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    pub fn set_homescreen_grid(&self, grid: QString) -> QString {
        let selected = grid.to_string().trim().to_string();
        if selected.is_empty() {
            return qs("error: grid size cannot be empty");
        }

        match std::process::Command::new("vamorasys")
            .args(["settings", "set", "homescreen.grid", &selected])
            .output()
        {
            Ok(result) if result.status.success() => qs(&selected),
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys could not set the grid size")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    pub fn get_homescreen_icon_size(&self) -> QString {
        match std::process::Command::new("vamorasys")
            .args(["settings", "get", "homescreen.icon_size"])
            .output()
        {
            Ok(result) if result.status.success() => {
                let value = String::from_utf8_lossy(&result.stdout).trim().to_string();
                if value.is_empty() {
                    qs("error: vamorasys returned an empty homescreen.icon_size value")
                } else {
                    qs(&value)
                }
            }
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys settings get failed")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    pub fn set_homescreen_icon_size(&self, size: QString) -> QString {
        let selected = size.to_string().trim().to_string();
        if selected.is_empty() {
            return qs("error: icon size cannot be empty");
        }

        match std::process::Command::new("vamorasys")
            .args(["settings", "set", "homescreen.icon_size", &selected])
            .output()
        {
            Ok(result) if result.status.success() => qs(&selected),
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys could not set the icon size")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    /// Runs: vamorasys settings get <key>
    pub fn get_setting(&self, key: QString) -> QString {
        let key = key.to_string();
        if key.trim().is_empty() {
            return qs("error: setting key cannot be empty");
        }
        // Daemon copy first (no process spawn); an unset key falls through to the CLI.
        if let Some(value) = althyn_common::sys::get(key.trim()).filter(|v| !v.trim().is_empty()) {
            return qs(value.trim());
        }

        match std::process::Command::new("vamorasys")
            .args(["settings", "get", &key])
            .output()
        {
            Ok(result) if result.status.success() => {
                let value = String::from_utf8_lossy(&result.stdout).trim().to_string();
                qs(&value)
            }
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys settings get failed")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    /// Runs: vamorasys settings set <key> <value>
    pub fn set_setting(&self, key: QString, value: QString) -> QString {
        let key = key.to_string();
        let selected = value.to_string();
        if key.trim().is_empty() {
            return qs("error: setting key cannot be empty");
        }

        match std::process::Command::new("vamorasys")
            .args(["settings", "set", &key, &selected])
            .output()
        {
            Ok(result) if result.status.success() => qs(&selected),
            Ok(result) => {
                let detail = String::from_utf8_lossy(&result.stderr).trim().to_string();
                if detail.is_empty() {
                    qs("error: vamorasys could not set that value")
                } else {
                    qs(&format!("error: {detail}"))
                }
            }
            Err(error) => qs(&format!("error: {error}")),
        }
    }

    // ── Connections and sound (see controls.rs) ──

    pub fn radio_state(&self, kind: QString) -> QString {
        qs(controls::radio_state(&kind.to_string()))
    }
    pub fn set_radio(&self, kind: QString, on: bool) -> QString {
        done(controls::set_radio(&kind.to_string(), on))
    }
    pub fn airplane_mode(&self) -> bool {
        controls::airplane_state()
    }
    pub fn set_airplane_mode(&self, on: bool) -> QString {
        done(controls::set_airplane(on))
    }
    pub fn ethernet_info(&self) -> QString {
        qs(&controls::ethernet_info())
    }
    pub fn set_ethernet(&self, on: bool) -> QString {
        done(controls::set_ethernet(on))
    }
    pub fn wifi_networks(&self) -> QString {
        qs(&controls::wifi_networks())
    }
    pub fn wifi_active_ssid(&self) -> QString {
        qs(&controls::wifi_active_ssid())
    }
    pub fn wifi_scan(&self) -> QString {
        done(controls::wifi_scan())
    }
    pub fn wifi_connect(&self, ssid: QString, password: QString) -> QString {
        done(controls::wifi_connect(&ssid.to_string(), &password.to_string()))
    }
    pub fn wifi_disconnect(&self) -> QString {
        done(controls::wifi_disconnect())
    }
    pub fn wifi_forget(&self, ssid: QString) -> QString {
        done(controls::wifi_forget(&ssid.to_string()))
    }
    pub fn bluetooth_devices(&self) -> QString {
        qs(&controls::bluetooth_devices())
    }
    pub fn bluetooth_connected_names(&self) -> QString {
        qs(&controls::bluetooth_connected_names())
    }
    pub fn bluetooth_scan(&self) -> QString {
        done(controls::bluetooth_scan())
    }
    pub fn bluetooth_pair(&self, mac: QString) -> QString {
        done(controls::bluetooth_pair(&mac.to_string()))
    }
    pub fn bluetooth_connect(&self, mac: QString) -> QString {
        done(controls::bluetooth_connect(&mac.to_string()))
    }
    pub fn bluetooth_disconnect(&self, mac: QString) -> QString {
        done(controls::bluetooth_disconnect(&mac.to_string()))
    }
    pub fn bluetooth_remove(&self, mac: QString) -> QString {
        done(controls::bluetooth_remove(&mac.to_string()))
    }
    pub fn audio_info(&self) -> QString {
        qs(&controls::audio_info())
    }
    pub fn set_volume(&self, percent: i32) -> QString {
        done(controls::set_volume(percent))
    }
    pub fn set_muted(&self, muted: bool) -> QString {
        done(controls::set_muted(muted))
    }
    pub fn vibrator_present(&self) -> bool {
        controls::vibrator_present()
    }
    pub fn vibrate(&self, ms: i32, intensity: i32) -> QString {
        done(controls::vibrate(ms, intensity))
    }
    pub fn start_app_scan(&self) {
        crate::apps::start();
    }
    pub fn app_scan_result(&self) -> QString {
        qs(&crate::apps::result())
    }

    pub fn is_vamora_sys_installed(&self) -> bool {
        std::process::Command::new("vamorasys")
            .arg("--help")
            .output()
            .is_ok()
    }

    // ── Connected Devices (Althyn Interconnectivity backend) ──

    pub fn connected_devices_snapshot(&self) -> QString {
        qs(&crate::interconnect::snapshot())
    }
    pub fn connected_devices_set_searching(&self, on: bool) -> QString {
        qs(&crate::interconnect::set_searching(on))
    }
    pub fn connected_devices_pair(&self, device: QString) -> QString {
        qs(&crate::interconnect::pair(&device.to_string()))
    }
    pub fn connected_devices_answer(&self, prompt: i32, yes: bool) -> QString {
        qs(&crate::interconnect::answer(prompt, yes))
    }
    pub fn connected_devices_cancel(&self, transfer: i32) -> QString {
        qs(&crate::interconnect::cancel(transfer))
    }
    pub fn open_interconnectivity(&self) -> QString {
        qs(&crate::interconnect::open_app())
    }
    pub fn release_interconnectivity(&self) {
        crate::interconnect::release();
    }

    // ── Profile: local accounts ──

    pub fn accounts_snapshot(&self) -> QString {
        qs(&crate::accounts::snapshot())
    }
    pub fn account_verify_password(&self, password: QString) -> QString {
        done(crate::accounts::verify_current(&password.to_string()))
    }
    pub fn account_set_name(&self, current_password: QString, username: QString, display_name: QString) -> QString {
        done(crate::accounts::set_display_name(
            &current_password.to_string(),
            &username.to_string(),
            &display_name.to_string(),
        ))
    }
    pub fn account_set_avatar(&self, current_password: QString, username: QString, source_path: QString) -> QString {
        done(crate::accounts::set_avatar(
            &current_password.to_string(),
            &username.to_string(),
            &source_path.to_string(),
        ))
    }
    pub fn account_reset_avatar(&self, current_password: QString, username: QString) -> QString {
        done(crate::accounts::reset_avatar(
            &current_password.to_string(),
            &username.to_string(),
        ))
    }
    pub fn account_set_password(&self, current_password: QString, username: QString, new_password: QString) -> QString {
        done(crate::accounts::set_password(
            &current_password.to_string(),
            &username.to_string(),
            &new_password.to_string(),
        ))
    }
    pub fn account_add(
        &self,
        current_password: QString,
        username: QString,
        display_name: QString,
        new_password: QString,
    ) -> QString {
        done(crate::accounts::add_user(
            &current_password.to_string(),
            &username.to_string(),
            &display_name.to_string(),
            &new_password.to_string(),
        ))
    }
    pub fn account_delete(&self, current_password: QString, username: QString) -> QString {
        done(crate::accounts::delete_user(
            &current_password.to_string(),
            &username.to_string(),
        ))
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

/// Accepts #rgb or #rrggbb (case-insensitive), which covers the swatch
/// values used by the accent color picker as well as anything typed
/// directly via `vamorasys settings set`.
fn is_hex_color(value: &str) -> bool {
    let hex = match value.strip_prefix('#') {
        Some(rest) => rest,
        None => return false,
    };
    (hex.len() == 3 || hex.len() == 6) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

/// "ok" or "error: <reason>", the convention every action invokable follows.
fn done(result: Result<(), String>) -> QString {
    match result {
        Ok(()) => qs("ok"),
        Err(e) => qs(&format!("error: {e}")),
    }
}

fn qs(value: &str) -> QString {
    QString::from(value)
}

// These collectors intentionally follow Vaminfo's hardware modules rather
// than inventing a second set of hardware-detection rules for Settings.
fn collect_bios() -> Option<String> {
    let base = "/sys/class/dmi/id";
    let vendor = std::fs::read_to_string(format!("{base}/bios_vendor"))
        .ok()?
        .trim()
        .to_string();
    let version = std::fs::read_to_string(format!("{base}/bios_version"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let date = std::fs::read_to_string(format!("{base}/bios_date"))
        .unwrap_or_default()
        .trim()
        .to_string();

    if vendor.is_empty() {
        return None;
    }

    let mut parts = vec![vendor];
    if !version.is_empty() {
        parts.push(version);
    }
    if !date.is_empty() {
        parts.push(date);
    }
    Some(parts.join("  "))
}

fn collect_cpu() -> Option<String> {
    use sysinfo::{CpuRefreshKind, RefreshKind, System};

    let mut system = System::new_with_specifics(
        RefreshKind::new().with_cpu(CpuRefreshKind::everything()),
    );
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    system.refresh_cpu_usage();

    let cpus = system.cpus();
    if cpus.is_empty() {
        return None;
    }

    let brand = cpus[0].brand().trim().to_string();
    let cores = cpus.len();
    let usage: f32 = cpus.iter().map(|cpu| cpu.cpu_usage()).sum::<f32>() / cores as f32;
    let frequency = cpus[0].frequency();

    Some(format!(
        "{} ({} cores) @ {:.0} MHz  [{:.1}% load]",
        brand, cores, frequency, usage
    ))
}

fn collect_gpu() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
            for entry in entries.flatten() {
                let path = entry.path().join("device/product_name");
                if let Ok(name) = std::fs::read_to_string(&path) {
                    let name = name.trim().to_string();
                    if !name.is_empty() {
                        return Some(name);
                    }
                }

                let vendor_path = entry.path().join("device/vendor");
                let device_path = entry.path().join("device/device");
                if let (Ok(vendor), Ok(device)) = (
                    std::fs::read_to_string(&vendor_path),
                    std::fs::read_to_string(&device_path),
                ) {
                    let vendor = vendor.trim();
                    let device = device.trim();
                    if !vendor.is_empty() && !device.is_empty() {
                        return Some(format!("GPU [{vendor} {device}]"));
                    }
                }
            }
        }
    }

    None
}

fn collect_ram() -> Option<String> {
    use sysinfo::{MemoryRefreshKind, RefreshKind, System};

    let mut system = System::new_with_specifics(
        RefreshKind::new().with_memory(MemoryRefreshKind::everything()),
    );
    system.refresh_memory();

    let total = system.total_memory();
    let used = system.used_memory();
    let percent = if total > 0 {
        used as f64 / total as f64 * 100.0
    } else {
        0.0
    };

    Some(format!(
        "{} / {} ({:.1}%)",
        format_bytes_binary(used, 2),
        format_bytes_binary(total, 2),
        percent
    ))
}

fn collect_disk() -> Option<String> {
    use sysinfo::Disks;

    let disks = Disks::new_with_refreshed_list();
    let mut parts = Vec::new();

    for disk in disks.list() {
        let mount = disk.mount_point().to_string_lossy();
        if mount != "/" && !mount.starts_with("/home") {
            continue;
        }

        let total = disk.total_space();
        let free = disk.available_space();
        let used = total.saturating_sub(free);
        let percent = if total > 0 {
            used as f64 / total as f64 * 100.0
        } else {
            0.0
        };

        parts.push(format!(
            "{}: {} / {} ({:.1}%)",
            mount,
            format_bytes_binary(used, 1),
            format_bytes_binary(total, 1),
            percent
        ));
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("  |  "))
    }
}

fn collect_battery() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        for battery in ["/sys/class/power_supply/BAT0", "/sys/class/power_supply/BAT1"] {
            let capacity_path = format!("{battery}/capacity");
            let status_path = format!("{battery}/status");
            if let Ok(capacity) = std::fs::read_to_string(&capacity_path) {
                let capacity = capacity.trim();
                let status = std::fs::read_to_string(&status_path)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                return Some(format!("{capacity}%  [{status}]"));
            }
        }
    }

    None
}

fn format_bytes_binary(bytes: u64, decimals: usize) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;

    if bytes >= GIB {
        let value = bytes as f64 / GIB as f64;
        if decimals == 2 {
            format!("{value:.2} GiB")
        } else {
            format!("{value:.1} GiB")
        }
    } else {
        format!("{:.0} MiB", bytes as f64 / MIB as f64)
    }
}

fn json_quote(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for character in value.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            character if character.is_control() => {
                quoted.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

fn hardware_json(hardware: &[(&str, Option<String>)]) -> String {
    let entries = hardware
        .iter()
        .map(|(label, value)| {
            format!(
                "{{\"label\":{},\"value\":{}}}",
                json_quote(label),
                json_quote(value.as_deref().unwrap_or(""))
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    format!("[{entries}]")
}

struct OsInfo {
    vmf_version: String,
    name: String,
    os_id: String,
    id_like: String,
    pretty_name: String,
    version_id: String,
    version: String,
    codename: String,
    arch: String,
    kernel: String,
    build_id: String,
    channel: String,
    device: String,
    logo: String,
    home_url: String,
    docs_url: String,
    bug_url: String,
    source_url: String,
    vamorasys_version: String,
    environment: String,
}

impl OsInfo {
    fn read() -> Self {
        // Newer VamoraSys builds drop the .vmf extension; older ones keep it.
        // Try both at runtime. If neither exists (e.g. running this UI on a
        // machine without VamoraSys installed), `vmf` is just empty and every
        // field below falls back to the hardcoded defaults in `get(...)` —
        // nothing here is ever baked into the binary at compile time.
        let vmf = read_kv_file("/etc/VamoraSys/vamora-release")
            .or_else(|| read_kv_file("/etc/VamoraSys/vamora-release.vmf"))
            .unwrap_or_default();

        let release = read_kv_file("/etc/os-release")
            .or_else(|| read_kv_file("/usr/lib/os-release"))
            .unwrap_or_default();

        let get = |keys: &[&str], fallback: &str| -> String {
            keys.iter()
                .find_map(|key| vmf.get(*key).or_else(|| release.get(*key)))
                .cloned()
                .unwrap_or_else(|| fallback.to_string())
        };

        let arch = get(
            &["ARCHITECTURE", "ARCH", "UNAME_M"],
            &uname("-m", std::env::consts::ARCH),
        );
        // The running kernel, not whatever the release file was written with.
        let kernel = {
            let value = uname("-r", "Linux");
            if value == "Linux" { value } else { format!("Linux {value}") }
        };
        let release_device = get(&["DEVICE"], "");
        let device = resolve_device_model(Some(&release_device));

        Self {
            vmf_version: get(&["VMF_VERSION"], ""),
            name: get(&["NAME"], "VamoraOS"),
            os_id: get(&["ID"], "vamora"),
            id_like: get(&["ID_LIKE"], "linux"),
            pretty_name: get(&["PRETTY_NAME", "NAME"], "VamoraOS"),
            version_id: get(&["VERSION_ID"], "1.0"),
            version: get(&["VERSION", "PRETTY_NAME"], "VamoraOS"),
            codename: get(&["VERSION_CODENAME"], ""),
            arch,
            kernel,
            build_id: get(&["BUILD_ID"], ""),
            channel: get(&["CHANNEL"], ""),
            device,
            logo: get(&["LOGO"], ""),
            home_url: get(&["HOME_URL"], "https://vamora.vercel.app"),
            docs_url: get(&["DOCUMENTATION_URL"], "https://vamora.vercel.app/docs"),
            bug_url: get(
                &["BUG_REPORT_URL", "SUPPORT_URL"],
                "https://github.com/TheVamoraProject/VamoraOS/issues",
            ),
            source_url: get(
                &["SOURCE_URL", "VCS_URL"],
                "https://github.com/TheVamoraProject/VamoraOS",
            ),
            vamorasys_version: get(&["VAMORASYS_VERSION"], ""),
            environment: detect_environment(),
        }
    }
}

/// Uses an explicit DEVICE value from the release files when it is real,
/// otherwise reads the machine model from firmware/device-tree. Release files
/// usually omit DEVICE, so the runtime probe is the normal path.
fn resolve_device_model(release_value: Option<&str>) -> String {
    match release_value.map(str::trim).filter(|value| !is_placeholder_hardware(value)) {
        Some(value) => value.to_string(),
        None => detect_device_model().unwrap_or_else(|| "Unknown Device".to_string()),
    }
}

fn detect_device_model() -> Option<String> {
    detect_dmi_model(std::path::Path::new("/sys/class/dmi/id"))
        .or_else(detect_device_tree_model)
}

fn detect_dmi_model(dmi: &std::path::Path) -> Option<String> {
    let vendor = read_firmware_text(&dmi.join("sys_vendor"))
        .and_then(|value| normalize_vendor(&value));
    let product_name = read_firmware_text(&dmi.join("product_name"))
        .filter(|value| !is_placeholder_hardware(value));
    let product_version = read_firmware_text(&dmi.join("product_version"))
        .filter(|value| !is_placeholder_hardware(value))
        .filter(|value| !looks_like_hardware_revision(value));
    let board_name = read_firmware_text(&dmi.join("board_name"))
        .filter(|value| !is_placeholder_hardware(value));

    let model = product_name.or(product_version).or(board_name)?;
    Some(format_device_model(vendor.as_deref(), &model))
}

fn detect_device_tree_model() -> Option<String> {
    for path in [
        "/proc/device-tree/model",
        "/sys/firmware/devicetree/base/model",
    ] {
        if let Some(model) = read_firmware_text(std::path::Path::new(path))
            .filter(|value| !is_placeholder_hardware(value))
        {
            return Some(format_device_model(None, &model));
        }
    }
    None
}

/// Sysfs DMI attributes and device-tree strings end with a newline or NUL.
fn read_firmware_text(path: &std::path::Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes)
        .trim_matches(|character: char| character == '\0' || character.is_whitespace())
        .to_string();
    (!text.is_empty()).then_some(text)
}

fn is_placeholder_hardware(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        ""
            | "unknown"
            | "unknown device"
            | "none"
            | "n/a"
            | "na"
            | "not specified"
            | "not applicable"
            | "not available"
            | "system product name"
            | "system manufacturer"
            | "system version"
            | "default string"
            | "default"
            | "to be filled by o.e.m."
            | "to be filled by o.e.m"
            | "to be filled by oem"
            | "o.e.m."
            | "oem"
            | "type1productconfigid"
            | "computer"
            | "desktop"
            | "laptop"
            | "notebook"
            | "server"
    )
}

fn looks_like_hardware_revision(value: &str) -> bool {
    let lower = value.trim().to_ascii_lowercase();
    if lower.starts_with("rev") || lower.starts_with("version") {
        return true;
    }
    let has_digit = lower.chars().any(|character| character.is_ascii_digit());
    let has_space = lower.chars().any(char::is_whitespace);
    has_digit && !has_space && lower.len() <= 6
}

fn normalize_vendor(vendor: &str) -> Option<String> {
    if is_placeholder_hardware(vendor) {
        return None;
    }

    let mut words: Vec<&str> = vendor.split_whitespace().collect();
    while let Some(last) = words.last() {
        let token = last
            .trim_matches(|character: char| !character.is_alphanumeric())
            .to_ascii_lowercase();
        if matches!(
            token.as_str(),
            "inc"
                | "incorporated"
                | "corp"
                | "corporation"
                | "ltd"
                | "limited"
                | "llc"
                | "co"
                | "company"
                | "plc"
                | "gmbh"
        ) {
            words.pop();
        } else {
            break;
        }
    }

    let cleaned = words
        .join(" ")
        .trim_matches(|character: char| {
            character == ',' || character == '.' || character.is_whitespace()
        })
        .to_string();
    if cleaned.is_empty() {
        return None;
    }

    let key = cleaned
        .chars()
        .map(|character| {
            if character.is_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    let mapped = match key.as_str() {
        "dell" => Some("Dell"),
        "hp" | "hewlett packard" => Some("HP"),
        "lenovo" => Some("Lenovo"),
        "asus" | "asustek" | "asustek computer" => Some("ASUS"),
        "acer" => Some("Acer"),
        "apple" => Some("Apple"),
        "msi" | "micro star international" | "microstar international" => Some("MSI"),
        "samsung" | "samsung electronics" => Some("Samsung"),
        "toshiba" | "toshiba client solutions" => Some("Toshiba"),
        "framework" => Some("Framework"),
        "system76" => Some("System76"),
        "razer" => Some("Razer"),
        "microsoft" => Some("Microsoft"),
        "google" => Some("Google"),
        "huawei" => Some("Huawei"),
        "xiaomi" => Some("Xiaomi"),
        "gigabyte" | "gigabyte technology" => Some("Gigabyte"),
        "asrock" => Some("ASRock"),
        "intel" => Some("Intel"),
        "nvidia" => Some("NVIDIA"),
        "amd" | "advanced micro devices" => Some("AMD"),
        "valve" => Some("Valve"),
        "purism" => Some("Purism"),
        "pine64" => Some("Pine64"),
        _ => None,
    };
    if let Some(name) = mapped {
        return Some(name.to_string());
    }

    let all_upper = cleaned
        .chars()
        .filter(|character| character.is_alphabetic())
        .all(|character| character.is_uppercase());
    if all_upper {
        let titled = cleaned
            .split_whitespace()
            .map(|word| {
                let mut chars = word.chars();
                match chars.next() {
                    Some(first) => {
                        first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        Some(titled)
    } else {
        Some(cleaned)
    }
}

fn format_device_model(vendor: Option<&str>, model: &str) -> String {
    let model = model.trim();
    if let Some(vendor) = vendor.map(str::trim).filter(|value| !value.is_empty()) {
        let model_lower = model.to_lowercase();
        let vendor_lower = vendor.to_lowercase();
        let already_has_vendor = model_lower == vendor_lower
            || model_lower.starts_with(&format!("{vendor_lower} "))
            || model_lower.starts_with(&format!("{vendor_lower}-"))
            || model_lower.starts_with(&format!("{vendor_lower},"));
        if already_has_vendor {
            return model.to_string();
        }
        return format!("{vendor} {model}");
    }
    model.to_string()
}

/// Detects the running desktop environment (e.g. "GNOME", "KDE") from the
/// standard session env vars. Falls back to "Althyn" (VamoraOS's own shell)
/// when nothing recognizable is set, rather than showing a blank/unknown value.
fn detect_environment() -> String {
    let candidates = ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION"];
    for key in candidates {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim();
            if !value.is_empty() {
                // XDG_CURRENT_DESKTOP can be a colon-separated list (e.g. "ubuntu:GNOME");
                // the first entry is the one that matters for display.
                return value
                    .split(':')
                    .next()
                    .unwrap_or(value)
                    .to_string();
            }
        }
    }
    "Althyn".to_string()
}

fn uname(argument: &str, fallback: &str) -> String {
    std::process::Command::new("uname")
        .arg(argument)
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn read_kv_file(path: &str) -> Option<std::collections::HashMap<String, String>> {
    let content = std::fs::read_to_string(path).ok()?;
    Some(parse_kv_file(&content))
}

fn parse_kv_file(content: &str) -> std::collections::HashMap<String, String> {
    let mut values = std::collections::HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            values.insert(
                key.trim().to_string(),
                value
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string(),
            );
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);

    struct DmiFixture(PathBuf);

    impl DmiFixture {
        fn new(files: &[(&str, &str)]) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "vamora-settings-dmi-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            for (name, content) in files {
                fs::write(dir.join(name), content).unwrap();
            }
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for DmiFixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn detects_dell_latitude_from_dmi() {
        let fixture = DmiFixture::new(&[
            ("sys_vendor", "Dell Inc.\n"),
            ("product_name", "Latitude 5550\n"),
            ("product_version", "\n"),
        ]);
        assert_eq!(
            detect_dmi_model(fixture.path()).as_deref(),
            Some("Dell Latitude 5550")
        );
    }

    #[test]
    fn does_not_repeat_vendor_already_in_product_name() {
        let fixture = DmiFixture::new(&[
            ("sys_vendor", "Dell Inc.\n"),
            ("product_name", "Dell Latitude 5550\n"),
        ]);
        assert_eq!(
            detect_dmi_model(fixture.path()).as_deref(),
            Some("Dell Latitude 5550")
        );
    }

    #[test]
    fn falls_back_to_board_name_when_product_name_is_placeholder() {
        let fixture = DmiFixture::new(&[
            ("sys_vendor", "ASUSTeK COMPUTER INC.\n"),
            ("product_name", "System Product Name\n"),
            ("product_version", "1.0\n"),
            ("board_name", "ROG STRIX B650E-F GAMING WIFI\n"),
        ]);
        assert_eq!(
            detect_dmi_model(fixture.path()).as_deref(),
            Some("ASUS ROG STRIX B650E-F GAMING WIFI")
        );
    }

    #[test]
    fn ignores_all_placeholder_dmi_values() {
        let fixture = DmiFixture::new(&[
            ("sys_vendor", "To Be Filled By O.E.M.\n"),
            ("product_name", "To Be Filled By O.E.M.\n"),
            ("product_version", "Default string\n"),
            ("board_name", "Default string\n"),
        ]);
        assert_eq!(detect_dmi_model(fixture.path()), None);
    }

    #[test]
    fn strips_nul_from_device_tree_model() {
        let fixture = DmiFixture::new(&[("model", "Purism Librem 5\0")]);
        assert_eq!(
            read_firmware_text(&fixture.path().join("model")).as_deref(),
            Some("Purism Librem 5")
        );
    }

    #[test]
    fn explicit_release_device_is_used_when_not_placeholder() {
        assert_eq!(resolve_device_model(Some("Custom Device")), "Custom Device");
        assert_eq!(
            resolve_device_model(Some("Unknown Device")),
            detect_device_model().unwrap_or_else(|| "Unknown Device".to_string())
        );
    }

    #[test]
    fn reports_this_hosts_model_when_dmi_is_readable() {
        if !Path::new("/sys/class/dmi/id").exists() {
            return;
        }
        let Some(model) = detect_device_model() else {
            return;
        };
        println!("Detected device model: {model}");
        assert!(!is_placeholder_hardware(&model));
    }
}

/// `apply <id>` starts the wallpaper (the new process takes over the old one),
/// `current` returns the remembered id, everything else returns althyn-wp's output.
fn wallpaper_cmd(args: &str) -> String {
    use std::process::{Command, Stdio};
    // no shell in between, so expand "~/" ourselves
    let home = std::env::var("HOME").unwrap_or_default();
    let args: Vec<String> = args.lines().map(|a| a.strip_prefix("~/").map_or_else(|| a.to_string(), |r| format!("{home}/{r}"))).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["current"] => std::env::var("HOME")
            .ok()
            .and_then(|h| std::fs::read_to_string(format!("{h}/.VamoraSys/althyn/wp/current")).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| wallpaper_cmd("default")),
        ["apply", id] => match Command::new("althyn-wp").arg(id).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait()); // no zombies
                "ok".into()
            }
            Err(e) => format!("error: althyn-wp: {e}"),
        },
        _ => match Command::new("althyn-wp").args(&args).output() {
            Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
            Ok(o) => format!("error: {}", String::from_utf8_lossy(&o.stderr).trim()),
            Err(e) => format!("error: althyn-wp: {e}"),
        },
    }
}
