<p align="center">
<img height="80" alt="Althyn" src="https://github.com/user-attachments/assets/675f447b-dbf2-42cc-8a31-f7851afa1087" />
</p>
<p align="center">
  Adaptive user interface for desktop, mobile, and more.
</p>

## One Interface, Every Screen

<a href="https://vercel.app">VamoraUI</a> is a single set of rules for color, shape, and spacing — not a per-platform redesign. The same components and code paths adapt density automatically across phone, tablet, and desktop, so every surface stays recognizably Vamora.

- **Phone:** single column, bottom navigation, minimal controls
- **Tablet:** two-column density, navigation grows with the width
- **Desktop:** full grid density, side navigation, room for everything
- **TV:** large-scale cards, focus-driven navigation, designed for distance
- **Watch:** glanceable single-action views, edge-hugging controls, built for quick interaction
- **Others:** The UI is customizable so u can make ur custom UI profile and we would do support for more devices

## Screenshots

| Desktop | Start menu | Control centre (phone) |
|---|---|---|
| ![Desktop](docs/screenshots/desktop.png) | ![Start menu](docs/screenshots/startmenu-popup.png) | ![Phone control centre](docs/screenshots/phone-control-center.png) |

| Power menu (phone) | Welcome / setup | Start menu (phone) |
|---|---|---|
| ![Phone power menu](docs/screenshots/phone-power-menu.png) | ![Setup](docs/screenshots/setup.png) | ![Phone start menu](docs/screenshots/phone-startmenu.png) |

## What's in this repository

Althyn is VamoraOS's desktop environment: a Wayland compositor written in Rust on
[Smithay](https://github.com/Smithay/smithay), plus the shell, apps and session tooling written in
Rust + Qt 6/QML with [cxx-qt](https://github.com/KDAB/cxx-qt).

It ships a Wayland session (`althyn-core`) and an optional X11 compatibility session (Openbox +
picom). The same shell components run on both: status bar, start menu, control centre,
notifications, dock, home screen, launcher, power menu, lock screen, first-run welcome flow and
the Settings app. Settings, themes, wallpapers, layouts and feature toggles are stored in
[VamoraSys](https://github.com/TheVamoraProject/VamoraOS/) and read live over the `vamorasys` CLI
and daemon.

### Session runner — `althyn` (`runner/althyn`)

- Starts the Wayland session (`althyn-core -s <startup script>`) or the X11 session
  (`althyn --run-x11`, using `openbox-session`, `feh`, `picom` with a GLX → xrender fallback).
- Starts `swaybg`, `vamorasysd`, the status bar, dock and home screen with the right protocol flags
  (`--run-x11` on X11; layer-shell on Wayland).
- On the first run, runs the welcome screen (`althyn-setup`) before the homescreen/bar/dock and
  records a first-run marker in `~/.VamoraSys/althyn/runner/first-run-done`.
- Detects the device form factor from VamoraSys (`vamorasys device get form_factor`) and supports
  kiosk-style `tv` and `watch` devices: only the external `althyn-tv` / `althyn-watch` UI runs,
  with `althyn-error` shown if it is missing. Override with `ALTHYN_FORM_FACTOR=tv|watch|...`.
- Sets the cursor theme and size from VamoraSys (`appearance.cursor_theme`,
  `accessibility.cursor_size`), disables XWayland when `ALTHYN_NO_XWAYLAND=1`, and paints the
  wallpaper from inside the homescreen on Droidian.
- Logs the whole session to `~/.local/state/althyn/session.log`.
- Helper scripts installed alongside it:
  - `althyn-startmenu [open|toggle|close] [popup|center|maximized]` — open the start menu over D-Bus.
  - `althyn-hotkey <action>` — volume/mic/brightness/screenshot/calculator/Copilot/screen-cast
    actions shared by the Wayland compositor and the X11 bar.
  - `althyn-screenshot` — save a screenshot to `~/Pictures/Screenshots` and copy it to the clipboard.
  - `althyn-screenrecord` — start/stop a Wayland screen recording with `wf-recorder` into
    `~/Videos/Recordings`.

### Wayland compositor — `althyn-core` (`compositor/`)

See [`compositor/README.md`](compositor/README.md) for build details and its Smithay notes.

- **Backends:** `winit` (nested window for development/testing), `udev` (DRM/KMS + GBM + EGL/GLES,
  libinput, libseat, VT switching, output hot-plug) and `hwc` (Droidian/libhybris). The backend is
  chosen automatically, or with `--backend winit|udev|hwc`.
- **Window management:** stacking (default), monocle, master-stack, tiling, overview and recents
  views; workspaces/desktops; click or pointer-follow focus; open animations; fullscreen.
- **Decorations:** compositor-drawn server-side titlebar for clients that request it, configurable
  titlebar buttons, corner radius, window outline, and a resize handle on resizable windows.
- **Protocols:** wl_compositor, xdg-shell, xdg-decoration, wlr-layer-shell, xdg-activation,
  ext-foreign-toplevel-list, wlr-foreign-toplevel-management (dock/status bar), viewporter,
  fractional-scale, cursor-shape, data-device + primary selection, linux-dmabuf, shm, xdg-output,
  idle-inhibit, XWayland, plus Althyn's `althyn-navigation-v1` phone/tablet navigation bar
  protocol (overlay mode, insets, universal back).
- **Blur:** background blur for surfaces through `org_kde_kwin_blur` and
  `ext-background-effect-v1`; disable with `ALTHYN_NO_BLUR=1`.
- **Screen capture:** `wlr-screencopy-unstable-v1` and `ext-image-copy-capture-v1`, with a
  compositor-drawn Allow/Deny permission card remembered for the session.
- **Notifications:** freedesktop notification daemon (D-Bus) used by the status bar's notification
  centre.
- **Lock screen host:** owns locking, idle timeout, screen-off, suspend and `loginctl lock-session`;
  launches `althyn-lock` and only unlocks when it exits with status 42.
- **Desktop fallback menu:** right-click on an empty desktop opens Launcher, Terminal, Settings,
  Start shell, Power menu and Exit Althyn.
- **Settings read live from VamoraSys:** window management, keyboard layout, appearance theme,
  corner radius/outline/buttons, cursor theme/size, lock timers, display scale and icon corner
  radius (polled every 2 s; failures fall back to defaults).
- **XWayland** is started by the compositor when available (`ALTHYN_NO_XWAYLAND=1` turns it off).

### Status bar, start menu and control centre — `althyn-bar` (`statusbar/`)

See [`statusbar/README.md`](statusbar/README.md) and [`statusbar/tiles/README.md`](statusbar/tiles/README.md).

- **Top status bar:** live clock/date (compact on phones), profile button (picture or initial on the
  accent colour), tray icons, Wi-Fi/battery/volume indicators, notification bell, settings shortcut.
  Adapts transparency and light/dark content to the wallpaper and maximized windows.
- **Start menu:** popup, centre or maximized layouts; live app search; app grid; favorites; drag
  apps out to pin them to the dock or home screen; context menu actions; configurable open
  animations (`startmenu.animation` 1–7).
- **Android apps:** on open, reads `waydroid app list` and generates missing
  `waydroid.<package>.desktop` entries in `~/.local/share/applications` so Android apps appear like
  native ones (user-written entries are preserved).
- **Control centre:** full-screen on phones, popup on desktop; draggable/resizable tile grid with
  edit mode, group/folder tiles, media tile (MPRIS over D-Bus), and JSON-backed tile providers in
  `statusbar/tiles/`. Provider format and search paths are documented in
  [`statusbar/tiles/README.md`](statusbar/tiles/README.md).
- **Notifications centre:** real notifications from the compositor's notification service, with
  grouping/clearing.
- **Calendar, system tray, volume/brightness OSD pills** and quick settings.
- **Desktop integration:** D-Bus colour API so an app can paint the bar to match its header:
  `service.vamora.althyn.statusbar` (`SetColor` / `Reset` / `SetPanel`); start menu toggle through
  `althyn-startmenu` and `keyboard.startmenu_key`.

### Dock — `althyn-dock` (`dock/`)

- Pinned apps from `~/.VamoraSys/althyn/dock/contents/*.desktop` (falls back to a single Settings
  entry when empty), plus running apps that are not pinned.
- Autohide with a bottom reveal strip, hover animation and labels; on Wayland it is a layer-shell
  surface that reserves no space; on X11 it is an EWMH dock.
- Phone/tablet compact layout in monocle mode; swipe up on the dock opens the start menu.
- Drag pinned icons to reorder; drop `.desktop` files from a file manager to pin; window
  indicators and context actions.

### Home screen — `althyn-home` (`home/`)

See [`home/README.md`](home/README.md).

- Paged homescreen grid with a persisted layout in
  `~/.VamoraSys/althyn/homescreen/layout.json` (columns/rows from `homescreen.grid`, icon size from
  `homescreen.icon_size`, animatable unlock transitions from `homescreen.unlock_animation`).
- App icons from `~/Desktop/*.desktop`, folders, widgets from `.widget` manifests (sample widgets in
  [`examples/widgets/`](examples/widgets/)), drag-and-drop reordering, moving items between pages and
  dropping files from other apps, right-click context menus (including resize mode and removal).
- Icon packs from `icons.theme`, full-bleed `VamoraPackage` packs, and corner rounding from
  `icons.corner_radius` (1–100 %). Launch animations grow windows out of the icon they were
  launched from.
- On Wayland it sits on the background layer behind windows; on X11 it pins itself below other
  windows. Droidian can also paint the wallpaper inside the homescreen itself.

### Launcher — `althyn-launcher` (`launcher/`)

- Full-screen search overlay (opened from the desktop right-click menu): app search plus command
  results; unmatched text can run as a terminal command and shows an error card if it fails.
- Follows the VamoraUI panel style (solid/tint/blur) and icon settings, and closes with the
  launched app.

### Settings — `vamora-settings` (`settings/`)

See [`settings/CHANGES.md`](settings/CHANGES.md) for the detailed feature list.

- Pages: **About Device**, **Network & Connections**, **Connected Devices**, **Sound and
  vibration**, **Display**, **Vamify**, **Security & Privacy**, **Advanced Features**, **Apps**,
  **Accessibility**, **Help & Support**, **Application Settings**, **Profile** and **Licenses**.
- **Adaptive/mobile UI:** width < 700 px switches to a single-column mobile shell with in-page back
  navigation, 16 px margins, reflowed rows/grids and viewport-clamped dialogs. All pages, including
  every Vamify subpage (Wallpaper, Homescreen, Lockscreen, Icons, AOD, Statusbar, Dock, Keyboard,
  …) and Vamify Icons, are usable at phone widths.
- **Vamify** controls themes, accent/custom colours, wallpaper, homescreen/lockscreen/statusbar/dock
  options, cursor, keyboard, icon theme/size/corner radius/tint, window options and more. Some
  generic subpages are placeholders not yet wired to VamoraSys.
- **Profile & local accounts:** profile card, display name, profile picture (validated and written
  to `.face`/AccountsService), password change, and (for admins) adding/managing/deleting local
  accounts after PAM re-authentication. Passwords are passed over stdin, never shell-interpolated.
- **Connected Devices:** live Althyn Interconnectivity view (paired/nearby devices, pairing prompts
  and transfers) over `vamora-share`'s socket, starting a headless `vamora-share --service` if
  needed and handing over to the full app.
- **Network & Connections:** real Wi-Fi (scan/join/disconnect/forget), Bluetooth
  (scan/pair/connect/forget), Ethernet status and Airplane Mode via NetworkManager, BlueZ and
  rfkill.
- **Sound:** sound mode, volume/mute (`wpctl`, `pactl` fallback), notification/touch sounds,
  vibration strength/test where hardware exists.
- **Apps & Application Settings:** one searchable list of every installed app from dpkg/apt,
  Flatpak, Mosaic and Waydroid, with app icons, package names and `.desktop` overrides
  (`BGColor=`, `Icon=`).
- **Security & Privacy**, **Display**, **Accessibility**, **Advanced Features** (prototype developer
  page), searchable **Help & Support**, keyboard focus rings, screen-reader names/states, smooth
  scrolling, device-model detection, optional About banner (`appearance.osbanner`) and system
  diagnostics.

### Lock screen — `althyn-lock` (`lock/`)

- Started by the compositor on `Super+L`, the power key, `loginctl lock-session`, suspend or idle;
  draws overlay layer-shell surfaces on every output and only exits with status 42 on a successful
  unlock. If it crashes, the session stays locked and it is restarted.
- Clock page with user name/avatar and wallpaper, swipe up (touch) or click/scroll (desktop) to
  reveal the password prompt; password verification through PAM (`/etc/pam.d/althyn-lock`).
- Optional face unlock through Howdy and fingerprint unlock through `fprintd` when the installer
  finds them (`/etc/pam.d/althyn-lock-face`, `/etc/pam.d/althyn-lock-finger`).
- **Lock screen editor prototype:** hold the clock page to open `LockEditor.qml` (style carousel,
  lock/home preview, colour options). This is currently a dummy — it does not save settings,
  "Apply" only lasts until the lock app exits, and unlocking is disabled while it is open.
- Timers and wallpaper from VamoraSys: `lockscreen.idle_seconds` (default 300, `0` = never),
  `lockscreen.screen_off_seconds` (default 30) and `lockscreen.wallpaper`.

### Power menu — `althyn-power` (`power/`)

See [`power/README.md`](power/README.md).

- Full-screen overlay with a blurred screenshot/wallpaper: Lock screen, Sleep, Hibernate,
  Log out, Restart, Shut down (with confirmation).
- Shows the user's avatar and friendly name; follows `appearance.theme`; closes on backdrop click.

### Error screen — `althyn-error` (`error/`)

- Full-screen error page with **Open settings** and **Log out** actions.
- Used by the session runner as a fallback when a required TV/watch UI or shell component is
  missing; accepts `--title` and `--message`; follows the theme.

### Live setup and installer — `althyn-setup` (`setup/` submodule)

[`setup/`](setup) is the
[`althyn-live-setup`](https://github.com/TheVamoraProject/althyn-live-setup) git submodule: the
welcome flow plus built-in live system installer. It is a standalone Rust + Qt 6/QML Cargo project
(the binary is still named `althyn-setup`) with its own README, tests and feature flags.

- **Live session:** welcome → language → terms → **Install / Try**; language selection applied via
  `localectl`/`/etc/locale.conf`, battery indicator, frosted-glass card and animated navigation
  button.
- **Built-in installer:** type → disk & method (erase whole disk, install alongside, manual) →
  keyboard → timezone → account → review → progress → restart. Supports ext4/xfs/btrfs, optional
  separate `/home`, RAM-sized swap, optional LUKS2 encryption, BIOS/UEFI bootloader setup, package
  groups and pre-install validation/verification. The UI runs a root helper
  (`althyn-setup --run-install`) that reports JSON-line progress.
- **OEM mode:** prepares the machine with a temporary `althyn-oem` user and
  `/etc/althyn/oem-pending`; on first boot `althyn-setup` detects OEM mode, asks language,
  keyboard, timezone and account, applies them and reboots.
- **Helper modes without Qt** (`cargo build --no-default-features`, e.g. `--probe`, `--plan`,
  `--run-install`, `--oem-finish`, `--net-status`, `--wifi-list`, `--wifi-connect`, `--cleanup`) and
  test switches are documented in [`setup/README.md`](setup/README.md).

### Shared library — `althyn-common` (`common/`)

- Shared Rust helpers used across components: session/form-factor detection, wallpaper and
  VamoraSys setting access, blur helpers (`org_kde_kwin_blur` on X11/Wayland), foreign-toplevel
  helpers and the Althyn navigation protocol.

## Keyboard shortcuts and hardware keys

| Shortcut / key | Action |
|---|---|
| Tap `Super` (configurable with `keyboard.startmenu_key`) | Toggle the start menu |
| `Super+L` | Lock the screen |
| `Super+Y` / `Super+Shift+Y` | Next / previous window-management mode |
| `Ctrl+Alt+Right` / `Left` (configurable with `keyboard.desktop_shortcut`: `ctrl+alt`, `ctrl+super`, `alt+super`, `super`, `none`) | Next / previous desktop |
| `Ctrl+Alt+Shift+Right` / `Left` (or `desktop_shortcut` + Shift) | Move the focused window to the next / previous desktop |
| `Esc` | Close overview / deny a screen-capture prompt |
| `Ctrl+Alt+F1`..`F12` | Switch VT |
| Volume / mute / mic-mute keys | Change volume / toggle mute / mic mute (`wpctl`) |
| Brightness keys | Change backlight brightness |
| `Print` / `SysRq` | Screenshot (`althyn-screenshot`) |
| Calculator key | Launch `althyn-calc` |
| Display-switch key / `Super+P` | Screen-cast key (currently shows a "not available yet" toast) |
| Copilot key | Launch `vamora-ai --mini` |

`keyboard.startmenu_key` accepts `super`, `ctrl`, `alt`, `alt+space`, `ctrl+space`, `copilot`,
`menu`, `pause`, `scrolllock`, `f13`..`f24`, `launch1`..`launch9`, or `none`.

## Configuration and customisation

Settings live in VamoraSys and are changed with `vamorasys settings set <key> <value>` (or through
Settings). Components keep working with defaults if `vamorasys` is missing. Commonly used keys:

| Area | Keys |
|---|---|
| Appearance | `appearance.theme`, `appearance.accent_color`, `appearance.primary_color`, `appearance.secondary_color`, `appearance.surface_color`, `appearance.text_color`, `appearance.success_color`, `appearance.warning_color`, `appearance.error_color`, `appearance.panel_style`, `appearance.cursor_theme`, `appearance.font_size`, `appearance.icon_theme`, `appearance.osbanner` |
| Icons | `icons.theme`, `icons.corner_radius` (1–100 %, see [`docs/ICON-PACKS.md`](docs/ICON-PACKS.md)) |
| Window manager | `wm.mode`, `wm.focus_mode`, `wm.animations`, `wm.transparency`, `wm.window_effects`, `wm.corner_radius`, `wm.stroke`, `wm.stroke_color`, `wm.stroke_size`, `wm.button_minimize`, `wm.button_maximize`, `wm.button_close` |
| Homescreen | `homescreen.grid`, `homescreen.icon_size`, `homescreen.wallpaper`, `homescreen.unlock_animation`, `homescreen.layout`, `homescreen.widgets` |
| Lock screen | `lockscreen.wallpaper`, `lockscreen.idle_seconds`, `lockscreen.screen_off_seconds`, `lockscreen.clock_style`, `lockscreen.show_date`, `lockscreen.show_notifications` |
| Keyboard | `keyboard.layout`, `keyboard.layouts`, `keyboard.model`, `keyboard.variant`, `keyboard.options`, `keyboard.startmenu_key`, `keyboard.desktop_shortcut` |
| Display / accessibility | `display.scale`, `accessibility.cursor_size` (1=24, 2=32, 3=48, 4=64 px) |
| Sound | VamoraSys `sound` table used by Settings' Sound page |

User data and layout files:

- `~/.VamoraSys/althyn/homescreen/layout.json` — homescreen pages, icon positions, widget items.
- `~/.VamoraSys/althyn/homescreen/widgets/` — installed home-screen widgets.
- `~/.VamoraSys/althyn/dock/contents/*.desktop` — pinned dock apps.
- `~/.VamoraSys/althyn/statusbar/controlcenter/tiles/*.json` — per-user control-centre tile
  providers (plus `$VAMORA_TILES_DIR` for development; see [`statusbar/tiles/README.md`](statusbar/tiles/README.md)).
- `~/.VamoraSys/althyn/runner/` — session runner state (`first-run-done`, `wayland-startup.sh`).
- `~/Desktop/*.desktop` — homescreen app shortcuts; `~/.local/share/applications/` — user app
  entries; `~/Desktop/.favorites/` — start-menu favorites.
- `/etc/VamoraSys/wallpapers/` — system wallpapers; `/etc/VamoraSys/althyn/` — installed picom and
  control-centre configuration.

Examples: [`examples/widgets/`](examples/widgets/) has sample Clock, Calendar, Weather and Notes
widgets; [`examples/showcase/`](examples/showcase/) builds themed demo desktops via
`build.py`/`mark-packs.sh`; [`docs/ANIMATIONS.md`](docs/ANIMATIONS.md) documents the unlock
animation curves; [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md) lists tested/minimum hardware and
software requirements.

### Environment variables

| Variable | Effect |
|---|---|
| `ALTHYN_FORM_FACTOR` | Override VamoraSys form factor (`desktop`, `phone`, `tablet`, `tv`, `watch`) for the session runner |
| `ALTHYN_NO_XWAYLAND=1` | Do not start XWayland |
| `ALTHYN_NO_BLUR=1` | Disable compositor background blur |
| `ALTHYN_ANIM_SLOW=<factor>` | Slow animations by a factor ≥ 1 (debugging/recording) |
| `ALTHYN_SCALE=<factor>` | Scale a nested compositor session (e.g. `2`) |
| `ALTHYN_VCLOCK` / `ALTHYN_DUMP=<dir>` | Virtual animation clock and frame dumping for recording animations |
| `VAMORA_NO_PLANES=0` | Allow hardware plane scanout (default `1` disables overlay planes on affected GPUs) |
| `VAMORA_DRM_DEVICE` | Pick the DRM/GPU device for the compositor |
| `VAMORA_FORCE_SOFTWARE=1` | Allow the compositor's software-rendering fallback path |
| `VAMORA_WALLPAPER` | Override the wallpaper used by the power/lock screens |
| `VAMORA_TILES_DIR` | Additional control-centre tile directory (development) |
| `VAMORA_PICOM_CONF` | Override the X11 session's picom config path |
| `VAMORA_INTERCONNECTIVITY_SOCKET` / `VAMORA_SHARE_BIN` | Override the Althyn Interconnectivity socket / `vamora-share` binary for Connected Devices |
| `XCURSOR_THEME`, `XCURSOR_SIZE` | Default cursor theme/size (the session runner sets these from VamoraSys) |
| `VAMORASYS_SRC`, `ALTHYN_CALC_DIR` | Source directories used by `install.sh` for VamoraSys and the optional calculator |

## Dependencies

### Build dependencies (Debian / Ubuntu)

Install the Rust toolchain (`cargo`, `rustc`) along with the required C/C++, Qt 6, Wayland, and compositor development libraries:

```bash
sudo apt update
sudo apt install -y \
  build-essential pkg-config cmake mold git \
  libwayland-dev wayland-protocols \
  qt6-base-dev qt6-declarative-dev qt6-wayland-dev qmake6 extra-cmake-modules \
  liblayershellqtinterface-dev layer-shell-qt \
  libxkbcommon-dev libinput-dev libudev-dev libseat-dev libpam0g-dev breeze-cursor-theme \
  libgbm-dev libdrm-dev libegl-dev libgles-dev qml6-module-qt5compat-graphicaleffects \
  xwayland
```

`xwayland` runs X11 apps inside the Wayland session (the compositor starts it by itself; set `ALTHYN_NO_XWAYLAND=1` to turn it off).

*(Note: If `liblayershellqtinterface-dev` is unavailable on your distribution or you want to build `LayerShellQt` from source, `install.sh` can build it via `scripts/build-layer-shell-qt.sh`—make sure it matches your installed Qt 6 version.)*

Droidian builds use the `hwc` backend and have their own installer/instructions in
[`droidian/README.md`](droidian/README.md).

### Runtime dependencies

- **Core:** `vamorasys` and `vamorasysd` (built and installed automatically by `install.sh`)
- **Wayland session:** `swaybg`, plus `xwayland` for X11 apps
- **X11 session (fallback):** `openbox`, `feh`, `picom`
- **Shell:** Qt 6 with QtQuick, QtQuick Controls, Qt5Compat.GraphicalEffects, and the
  LayerShellQt QML module (`org.kde.layershell`)
- **Desktop integration (optional, per feature):**
  - Settings/control centre: NetworkManager (`nmcli`), BlueZ (`bluetoothctl`), `rfkill`,
    WirePlumber (`wpctl`; `pactl` optional), `power-profiles-daemon` (`powerprofilesctl`)
  - Screenshots/recording/clipboard: `grim`, `wl-clipboard`, `wf-recorder`, `notify-send`,
    `xdg-desktop-portal` + `xdg-desktop-portal-wlr` / `xdg-desktop-portal-gtk`
  - Lock screen: PAM; optional `fprintd` for fingerprint and Howdy for face unlock
  - Apps page: `flatpak`, Mosaic and Waydroid sessions are detected when installed
  - Connected Devices: Althyn Interconnectivity (`vamora-share`)

```bash
sudo apt install -y swaybg openbox feh picom
```

The X11 session's compositor (picom) runs on the GPU through GLX;
`install.sh` installs `/etc/VamoraSys/althyn/picom.conf`, and the session
runner falls back to xrender (CPU) only when GLX is unavailable.

## Build

The desktop environment components are managed as one Cargo workspace. Build
all components from the repository root:

```bash
cargo build --workspace --release
```

Build or run one component with its package name:

```bash
cargo build -p althyn-bar
cargo run -p althyn-launcher
```

After a fresh clone, initialise the submodules first:

```bash
git submodule update --init --recursive
```

The workspace contains the packages in `common` (`althyn-common`), `dock`, `error`, `home`,
`launcher`, `lock`, `power`, `settings`, and `statusbar`. Two components are separate Cargo
projects built on their own:

- `compositor/` — the Wayland compositor `althyn-core` (separate lockfile; `install.sh` builds it
  with `--features udev` for real hardware, or `--features hwc` on Droidian).
- `setup/` — the `althyn-live-setup` submodule producing `althyn-setup` (welcome flow + live
  installer). Build it with `cargo build --release` inside `setup/`.

```bash
(cd setup && cargo build --release)
```

## Layout and executables

| Directory | Package / executable |
|---|---|
| `compositor/` | `althyn-core` (Wayland compositor) |
| `common/` | `althyn-common` (shared Rust library) |
| `dock/` | `althyn-dock` |
| `error/` | `althyn-error` |
| `home/` | `althyn-home` |
| `launcher/` | `althyn-launcher` |
| `lock/` | `althyn-lock` |
| `power/` | `althyn-power` |
| `runner/` | `althyn` (session launcher script) + helper scripts, fonts, session/portal files |
| `settings/` | `vamora-settings` |
| `statusbar/` | `althyn-bar` |
| `setup/` | `althyn-live-setup` submodule — `althyn-setup` (welcome + live installer) |
| `branding/` | wallpapers, Instrument Sans font files |
| `scripts/` | helper scripts (`build-layer-shell-qt.sh`) |
| `docs/` | specifications, screenshots, icons/animations/requirements notes |
| `examples/` | sample widgets and desktop showcase builder |
| `droidian/` | Droidian installer, systemd service and switch helpers |

## Install

```bash
./install.sh                 # build + install to /usr/local/bin (uses sudo for install only)
./install.sh --skip-build    # reinstall using existing target/release binaries
./install.sh --chroot DIR    # stage into a live-build project instead (no sudo)
./install.sh --no-compositor # skip althyn-core (X11 session only)
./install.sh --no-vamorasys  # skip the VamoraSys install/update step
./install.sh --vamorasys-dir DIR  # VamoraSys source directory (default: sibling folder)
./install.sh --with-layer-shell-qt # build/install LayerShellQt from source if missing
./install.sh -y | --yes      # non-interactive install (VamoraSys + Althyn + compositor)
./install.sh --dry-run       # show what would happen, change nothing
```

In a terminal `install.sh` shows a menu (Althyn desktop environment, VamoraSys, compositor,
LayerShellQt, and the planned AlthynDM). Re-running it updates an existing installation. The
installer:

- initialises/builds the `setup/` submodule and installs its `althyn-setup` binary alongside the
  workspace and compositor binaries (`althyn-dock`, `althyn-home`, `althyn-launcher`,
  `althyn-power`, `althyn-error`, `althyn-lock`, `vamora-settings`, `althyn-bar`, `althyn-core`,
  `althyn`) into `/usr/local/bin` and removes legacy `vamora-*` names;
- installs `althyn-calc` if a built calculator binary exists in a sibling `althyn-calc` repo;
- installs the session entries `/usr/share/wayland-sessions/session.vamora.althyn.desktop` and
  `/usr/share/xsessions/vamora.desktop`, plus the helper scripts and xdg-desktop-portal configs;
- installs the Instrument Sans font, `/etc/fonts` alias, wallpapers into
  `/etc/VamoraSys/wallpapers/`, picom config and control-centre tiles;
- installs the lock screen PAM service `/etc/pam.d/althyn-lock` and, when detected, fingerprint
  (`althyn-lock-finger`) and Howdy face (`althyn-lock-face`) services;
- writes an install breadcrumb to `/usr/local/share/althyn/installed` (commit + timestamp).

After installing, log out and pick **"Vamora Althyn"** (Wayland) or **"Vamora Althyn (X11)"** in the
session menu. Runtime needs: `vamorasys`, `swaybg` (Wayland wallpaper), and `openbox`, `feh`,
`picom` (X11 session). For Droidian, see [`droidian/README.md`](droidian/README.md).

## Documentation

- [`compositor/README.md`](compositor/README.md) — compositor backends, build flags, Smithay notes, limitations.
- [`statusbar/README.md`](statusbar/README.md) — status bar, start menu, calendar, colour API and bar states.
- [`statusbar/tiles/README.md`](statusbar/tiles/README.md) — control-centre tile provider JSON format.
- [`home/README.md`](home/README.md), [`power/README.md`](power/README.md) — component notes.
- [`setup/README.md`](setup/README.md) — `althyn-live-setup` submodule: welcome flow, installer, partitioning, OEM mode and image requirements.
- [`settings/CHANGES.md`](settings/CHANGES.md) — Settings features and UX/accessibility changes.
- [`docs/ANIMATIONS.md`](docs/ANIMATIONS.md) — unlock animation curves and timing.
- [`docs/ICON-PACKS.md`](docs/ICON-PACKS.md) — icon themes and `VamoraPackage` packs.
- [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md) — hardware/software requirements, RAM measurements and tips for low-RAM machines.
- [`droidian/README.md`](droidian/README.md) — Althyn on Droidian phones.

## Known limitations

- The Wayland compositor has no software-rendering path: a GPU with KMS/DRM and EGL/GLES support
  is required. Use the X11 session on older GPUs.
- Not yet done in the compositor: multi-GPU, presentation-time/explicit sync, per-shape cursors,
  display make/model, mode and scale selection (preferred mode at scale 1), and a real minimize.
- The lock screen editor (hold the lock clock) is a non-functional prototype: it does not write
  settings and its preview does not persist.
- The dedicated screen-cast/display-switch key currently only notifies that casting is not
  available yet (screenshot/capture protocols work).
- Some Vamify subpages (e.g. Cursor, AOD, Bootloader, Desktops) are placeholder designs rather than
  live VamoraSys controls; the start-menu History tab and some context-menu items are UI-only.
- Droidian does not yet support screen rotation, external displays or XWayland GPU acceleration.
- VamoraOS is unfinished; disk-space and some hardware numbers are not yet measured (see
  [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md)).

## License

MIT — see [`LICENSE`](LICENSE).
