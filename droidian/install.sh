#!/bin/bash
# One command to build and install Althyn on a Droidian phone:
#   ./droidian/install.sh
# Run as your normal user. Safe to run again if it stops halfway.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
[ "$(id -u)" -ne 0 ] || { echo "run without sudo (it asks when needed)" >&2; exit 1; }
[ -d /var/lib/lxc/android ] || { echo "this is not Droidian; use ./install.sh" >&2; exit 1; }

sudo apt update
sudo apt install -y build-essential pkg-config cmake git curl \
  libwayland-dev wayland-protocols \
  qt6-base-dev qt6-declarative-dev qt6-wayland-dev qmake6 extra-cmake-modules \
  liblayershellqtinterface-dev layer-shell-qt \
  libxkbcommon-dev libinput-dev libudev-dev libseat-dev libpam0g-dev \
  libgbm-dev libdrm-dev libegl-dev libgles-dev qml6-module-qt5compat-graphicaleffects \
  xwayland swaybg android-headers-30 libhybris-dev

# the compositor needs Rust 1.85 or newer
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustc >/dev/null || [ "$(rustc --version | cut -d. -f2)" -lt 85 ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
fi

# phones run out of memory with one compile job per core
if [ "$(awk '/MemTotal/ {print $2}' /proc/meminfo)" -lt 7000000 ]; then
  export CARGO_BUILD_JOBS=2
fi

./install.sh

# ── switching between Phosh and Althyn ──
user="$(id -un)"
sudo install -m755 droidian/althyn-switch /usr/local/bin/althyn-switch
sed "s/@USER@/$user/" droidian/althyn.service | sudo tee /etc/systemd/system/althyn.service >/dev/null
sudo install -m644 droidian/althyn-switch.desktop /usr/share/applications/althyn-switch.desktop
sudo systemctl daemon-reload

echo
echo "Done. Try it:  sudo althyn-switch althyn   (or tap 'Switch to Althyn' in Phosh)"
echo "Logging out of Althyn, or rebooting, brings Phosh back."
