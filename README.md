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

### Runtime dependencies

- **Core:** `vamorasys` (built and installed automatically by `install.sh`)
- **Wayland session:** `swaybg`
- **X11 session (fallback):** `openbox`, `feh`, `picom`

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

The workspace contains the packages in `dock`, `home`, `launcher`, `power`,
`settings`, `statusbar`, and `setup/oem`. The compositor (`compositor/`) is
its own Cargo project with a separate lockfile; `install.sh` builds it too.

## Layout and executables

| Directory | Package / executable |
|---|---|
| `compositor/` | `althyn-core` |
| `dock/` | `althyn-dock` |
| `home/` | `althyn-home` |
| `launcher/` | `althyn-launcher` |
| `power/` | `althyn-power` |
| `runner/` | `althyn` (session launcher script) |
| `settings/` | `vamora-settings` |
| `statusbar/` | `althyn-bar` |
| `setup/oem/` | `althyn-setup` |
| `branding/` | wallpapers and other branding assets |
| `scripts/` | helper scripts (`build-layer-shell-qt.sh`) |

## Install

```bash
./install.sh                # build + install to /usr/local/bin (uses sudo)
./install.sh --no-compositor # skip althyn-core (X11 session only)
./install.sh --chroot DIR   # stage into a live-build project instead
```

Then pick "Vamora Althyn" (Wayland) or
"Vamora Althyn (X11)" in the session menu. Runtime needs: `vamorasys`,
`swaybg` (Wayland wallpaper), and `openbox`, `feh`, `picom` (X11 session).
