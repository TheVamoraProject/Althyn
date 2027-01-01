#!/bin/bash
# One command to build and install Althyn on a Droidian phone:
#   ./droidian/install.sh
# Run as your normal user. Safe to run again if it stops halfway.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
[ "$(id -u)" -ne 0 ] || { echo "run without sudo (it asks when needed)" >&2; exit 1; }
[ -d /var/lib/lxc/android ] || { echo "this is not Droidian; use ./install.sh" >&2; exit 1; }

sudo apt update
sudo apt install -y build-essential pkg-config cmake git curl mold \
  libwayland-dev wayland-protocols \
  qt6-base-dev qt6-base-private-dev qt6-declarative-dev qt6-wayland-dev qt6-svg-plugins grim qmake6 extra-cmake-modules \
  liblayershellqtinterface-dev layer-shell-qt \
  libxkbcommon-dev libinput-dev libudev-dev libseat-dev libpam0g-dev \
  libgbm-dev libdrm-dev libegl-dev libgles-dev qml6-module-qt5compat-graphicaleffects \
  xwayland breeze-cursor-theme android-headers-30 libhybris-dev

# libhybris's eglGetConfigAttrib() ignores its wrapper display, so Qt only
# finds RGB565/no-alpha configs and transparent windows come out black.
./droidian/fix-libhybris.sh

# Debian's libQt6Gui cannot draw through libhybris; Droidian builds one for
# OpenGL ES. Only that file is swapped (installing the package would remove the
# Qt development packages). dpkg-divert keeps upgrades from overwriting it.
lib="$(readlink -f /usr/lib/aarch64-linux-gnu/libQt6Gui.so.6)"
tmp="$(mktemp -d)"
( cd "$tmp" && apt-get download libqt6gui6-gles && dpkg-deb -x libqt6gui6-gles_*.deb root )
gles="$tmp/root$lib"
[ -f "$gles" ] || { echo "libqt6gui6-gles does not match the installed Qt (${lib##*/})" >&2; exit 1; }
if ! cmp -s "$gles" "$lib" || [ -z "$(dpkg-divert --list "$lib")" ]; then
  sudo dpkg-divert --local --rename --divert "$lib.debian" --add "$lib"
  sudo install -m644 "$gles" "$lib"
  sudo ldconfig
fi
rm -rf "$tmp"

# the compositor needs Rust 1.85 or newer
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustc >/dev/null || [ "$(rustc --version | cut -d. -f2)" -lt 85 ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi

# phones run out of memory with one compile job per core
if [ "$(awk '/MemTotal/ {print $2}' /proc/meminfo)" -lt 7000000 ]; then
  export CARGO_BUILD_JOBS=2
fi

# Qt crates often fail to link with the default GNU ld
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-fuse-ld=mold"

# packages and Rust were handled above; the desktop apt list does not fit a phone
./install.sh --no-deps

# ── switching between Phosh and Althyn ──
user="$(id -un)"
sudo install -m755 droidian/althyn-switch /usr/local/bin/althyn-switch
sed "s/@USER@/$user/" droidian/althyn.service | sudo tee /etc/systemd/system/althyn.service >/dev/null
sudo install -m644 droidian/althyn-switch.desktop /usr/share/applications/althyn-switch.desktop
sudo install -Dm644 droidian/hwcomposer.conf /etc/systemd/system/android-service@hwcomposer.service.d/50-althyn.conf
sudo install -m644 droidian/switch-to-phosh.desktop /usr/share/applications/switch-to-phosh.desktop
# replaced by the service file itself
sudo rm -f /etc/systemd/system/althyn.service.d/10-droidian-fix.conf
sudo systemctl daemon-reload

# phone defaults, set once so later changes in Settings stick
marker="$HOME/.config/althyn-droidian-defaults"
if [ ! -e "$marker" ]; then
  vamorasys settings set wm.mode monocle
  vamorasys settings set display.scale 2.75
  vamorasys settings set wm.transparency true
  vamorasys settings set statusbar.transparency true
  vamorasys settings set appearance.panel_style blur
  mkdir -p "${marker%/*}" && touch "$marker"
fi

echo
echo "Done. Try it:  sudo althyn-switch althyn   (or tap 'Switch to Althyn' in Phosh)"
echo "Logging out of Althyn, or rebooting, brings Phosh back."
