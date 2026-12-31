#!/usr/bin/env bash
# Installer for althyn-wp (the wallpaper service). Run as your normal user.
#
#   ./install-wp.sh               build + install althyn-wp and Edgeon (works with any desktop)
#   ./install-wp.sh --althyn      also install the new `althyn` runner and homescreen
#                                 (needs Althyn already installed; old files are kept)
#   ./install-wp.sh --as-swaybg   also add /usr/local/bin/swaybg -> althyn-wp
#   ./install-wp.sh --uninstall   remove everything this added, restore the old files
#
# DESTDIR=/tmp/x stages the files there without sudo.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

die() { echo "install-wp: $*" >&2; exit 1; }
ALTHYN=0 SWAYBG=0 REMOVE=0
for a in "$@"; do
  case "$a" in
    --althyn) ALTHYN=1 ;;
    --as-swaybg) SWAYBG=1 ;;
    --uninstall) REMOVE=1 ;;
    -h|--help) sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//p}' "$0"; exit 0 ;;
    *) die "unknown option $a (see --help)" ;;
  esac
done

D="${DESTDIR:-}"
SUDO=""
[ -n "$D" ] || [ "$(id -u)" -eq 0 ] || SUDO=sudo
BIN="$D/usr/local/bin"
WALLS="$D/etc/VamoraSys/althyn/wp"
BACKUP="$D/usr/local/share/althyn/before-wp"
LINK="$BIN/swaybg"
ours() { [ -L "$LINK" ] && [ "$(readlink "$LINK")" = althyn-wp ]; }

if [ "$REMOVE" -eq 1 ]; then
  for f in althyn althyn-home; do
    if [ -e "$BACKUP/$f" ]; then $SUDO mv -f "$BACKUP/$f" "$BIN/$f"; echo "restored $f"; fi
  done
  if ours; then $SUDO rm -f "$LINK"; fi
  $SUDO rm -f "$BIN/althyn-wp"
  for w in edgeon edgeon-static lock-sky waves bloom tint placeholder; do $SUDO rm -rf "$WALLS/$w"; done
  $SUDO rm -f "$WALLS/.default"
  echo "althyn-wp removed"
  exit 0
fi

# Check everything that can fail before building or touching the system.
command -v cargo >/dev/null || die "cargo not found (Rust 1.85 or newer is needed)"
QMAKE_BIN="${QMAKE:-$(command -v qmake6 || true)}"
[ -n "$QMAKE_BIN" ] || die "qmake6 not found (Qt 6.8+; Debian: qt6-base-dev qt6-declarative-dev)"
QTV="$("$QMAKE_BIN" -query QT_VERSION)"
[ "$(printf '6.8\n%s\n' "$QTV" | sort -V | head -n1)" = 6.8 ] || die "Qt $QTV is too old, 6.8+ is needed"
QML="$("$QMAKE_BIN" -query QT_INSTALL_QML)"
have_qml() { [ -f "$QML/$1/qmldir" ]; }
have_qml QtQuick3D || die "Qt Quick 3D is missing (Debian: qt6-quick3d-dev qml6-module-qtquick3d)"
have_qml QtQuick/Effects || die "Qt Quick Effects is missing (Debian: qml6-module-qtquick-effects)"
have_qml org/kde/layershell || echo "note: LayerShellQt not found; Wayland needs it (X11 does not). See scripts/build-layer-shell-qt.sh"
if [ "$ALTHYN" -eq 1 ]; then
  [ -x "$BIN/althyn" ] && [ -x "$BIN/althyn-home" ] || die "Althyn is not installed here; run ./install.sh first (it includes althyn-wp)"
fi
if [ "$SWAYBG" -eq 1 ] && [ -e "$LINK" ] && ! ours; then die "$LINK already exists and is not ours; not replacing it"; fi

PKGS=(-p althyn-wp)
[ "$ALTHYN" -eq 1 ] && PKGS+=(-p althyn-home)
cargo build --release "${PKGS[@]}"
T="${CARGO_TARGET_DIR:-target}/release"

UPDATING=0
if [ -e "$BIN/althyn-wp" ] || [ -e "$BIN/althyn" ]; then UPDATING=1; fi
$SUDO install -Dm755 "$T/althyn-wp" "$BIN/althyn-wp"
command -v unzip >/dev/null || die "unzip not found"
for awp in wallpaper/dist/*.awp; do
  w="$(basename "$awp" .awp)"
  $SUDO mkdir -p "$WALLS/$w"
  $SUDO unzip -qo "$awp" -d "$WALLS/$w"
done
if [ "$UPDATING" -eq 0 ]; then echo lock-sky | $SUDO tee "$WALLS/.default" >/dev/null; fi
if [ "$ALTHYN" -eq 1 ]; then
  $SUDO mkdir -p "$BACKUP"
  for f in althyn althyn-home; do
    # keep the first backup: a second run must not replace it with our own files
    [ -e "$BACKUP/$f" ] || $SUDO cp -p "$BIN/$f" "$BACKUP/$f"
  done
  $SUDO install -m755 runner/althyn "$BIN/althyn"
  $SUDO install -m755 "$T/althyn-home" "$BIN/althyn-home"
  echo "new runner installed: log out and pick Vamora Althyn (log: ~/.local/state/althyn/session.log)"
fi
[ "$SWAYBG" -eq 1 ] && $SUDO ln -sfn althyn-wp "$LINK"
echo "done. try:  althyn-wp edgeon    or    althyn-wp -i picture.jpg -m fill"
