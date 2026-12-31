#!/usr/bin/env bash
# Althyn installer/updater.
#
# Default (no flags): builds the workspace and installs onto the running
# system (needs root for the system paths, so it uses sudo for just the
# install/copy steps below — never for the cargo build itself, so you're
# not building as root).
# Running it again later (after a `git pull`) re-builds and re-installs
# over the top — that's the "updater" half, same command either way.
#
#   ./install.sh                 install the packages it needs (apt), then
#                                 build + install everything onto this machine
#   ./install.sh --no-deps       don't install packages or Rust
#   ./install.sh --skip-build    reinstall using whatever's already in
#                                 target/release (no rebuild)
#   ./install.sh --chroot DIR    stage into DIR/config/includes.chroot
#                                 instead (for a live-build ISO project —
#                                 see below), no sudo used at all
#   ./install.sh --no-compositor skip Althyn's Wayland compositor
#                                 (compositor/); the X11 session
#                                 (althyn --run-x11) still works without it,
#                                 the Wayland session does not
#   ./install.sh --with-layer-shell-qt
#                                 build + install LayerShellQt from source (see
#                                 scripts/) if it is missing (default)
#   ./install.sh -y, --yes       no menu: install everything
#   ./install.sh --no-vamorasys  skip the VamoraSys step (you manage it yourself)
#   ./install.sh --vamorasys-dir DIR
#                                 where the VamoraSys source is (default: a
#                                 VamoraSys folder next to this repo, cloned
#                                 there if missing)
#   ./install.sh --dry-run       show what would happen, change nothing
#
# Binaries -> /usr/local/bin/ (althyn-dock, althyn-home, althyn-launcher,
#             althyn-power, althyn-error, vamora-settings, althyn-bar,
#             althyn-core (the compositor), althyn (the session runner),
#             althyn-calc (only if already built in the sibling althyn-calc repo)
# Anything installed under the previous names (vamora-dock, vamora-homescreen,
# vamora-statusbar, ...) is removed so nothing stale is left on PATH.
# Sessions -> /usr/share/xsessions/vamora.desktop
#             /usr/share/wayland-sessions/session.vamora.althyn.desktop
# Wallpapers -> /etc/VamoraSys/wallpapers/ (pictures)
#               /etc/VamoraSys/althyn/wp/ (althyn-wp wallpapers, incl. Lock Sky,
#               Edgeon 3D, adaptive Edgeon and Waves)
# Control center tiles -> /etc/VamoraSys/althyn/statusbar/controlcenter/tiles/
#
# In a terminal the script opens a small menu (same look and keys as
# `vamorasys` and Vaminfo) where you choose what to install:
#   Althyn desktop environment   required
#   VamoraSys (install or update) required; an existing install is only
#                                 updated (update.sh keeps your settings)
#   Wayland compositor           optional
#   LayerShellQt                 optional, only offered when it is missing
#   AlthynDM                     coming soon
set -euo pipefail

REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"
cd "$REPO_ROOT"

BINARIES=(althyn-dock althyn-home althyn-launcher althyn-power althyn-error vamora-settings althyn-bar althyn-lock althyn-wp althyn-files)
# Names used before the rename; removed from the install destination.
LEGACY_BINARIES=(vamora-dock vamora-homescreen vamora-launcher vamora-powermenu vamora-statusbar vamora-welcome vamora-compositor)

COMPOSITOR_BIN=althyn-core
COMPOSITOR_DIR="$REPO_ROOT/compositor"
# The calculator lives in its own repo next to Althyn. It is not built here;
# if a release binary already exists it is installed as `althyn-calc`.
CALC_DIR="${ALTHYN_CALC_DIR:-$REPO_ROOT/../althyn-calc}"

CHROOT_DIR=""
SKIP_BUILD=0
WITH_COMPOSITOR=1
WITH_LAYER_SHELL_QT=1
WITH_DEPS=1
ASSUME_YES=0
WITH_VAMORASYS=1
VAMORASYS_DIR="${VAMORASYS_SRC:-}"
DRY_RUN=0
# Set when a flag decided the matching menu entry, so the menu doesn't override it.
COMPOSITOR_FORCED=0
LSQT_FORCED=0

# ───────────────────────────── look (same as VamoraSys) ─────────────────────────────

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ] && [ "${TERM:-dumb}" != "dumb" ]; then
  if [ "${COLORTERM:-}" = "truecolor" ] || [ "${COLORTERM:-}" = "24bit" ]; then
    ACCENT=$'\e[38;2;14;165;233m'; GREEN=$'\e[38;2;22;163;74m'; RED=$'\e[38;2;220;38;38m'
    YELLOW=$'\e[38;2;245;158;11m'; DIM=$'\e[38;2;100;116;139m'
  else
    ACCENT=$'\e[38;5;39m'; GREEN=$'\e[38;5;34m'; RED=$'\e[38;5;160m'
    YELLOW=$'\e[38;5;214m'; DIM=$'\e[38;5;245m'
  fi
  BOLD=$'\e[1m'; RESET=$'\e[0m'
else
  ACCENT=""; GREEN=""; RED=""; YELLOW=""; DIM=""; BOLD=""; RESET=""
fi

info() { printf '  %s▶%s %s\n' "$ACCENT" "$RESET" "$*"; }
ok()   { printf '  %s✔%s %s\n' "$GREEN" "$RESET" "$*"; }
warn() { printf '  %s!%s %s\n' "$YELLOW" "$RESET" "$*" >&2; }
note() { printf '    %s%s%s\n' "$DIM" "$*" "$RESET"; }
die()  { printf '  %s✘%s %s\n' "$RED" "$RESET" "$*" >&2; exit 1; }

banner() { # banner TITLE  — the ╔═╗ box VamoraSys draws
  local title="$1" bar
  bar="$(printf '═%.0s' $(seq 1 $((${#title} + 4))))"
  printf '\n%s%s  ╔%s╗\n  ║  %s  ║\n  ╚%s╝%s\n\n' "$BOLD" "$ACCENT" "$bar" "$title" "$bar" "$RESET"
}

usage() {
  awk 'NR>1 && /^#/ {sub(/^# ?/, ""); print; next} NR>1 {exit}' "${BASH_SOURCE[0]}"
}

while [ $# -gt 0 ]; do
  case "$1" in
    --chroot)
      [ $# -ge 2 ] || die "--chroot needs a path"
      CHROOT_DIR="$2"; shift 2 ;;
    --chroot=*) CHROOT_DIR="${1#--chroot=}"; shift ;;
    --skip-build) SKIP_BUILD=1; shift ;;
    --no-compositor) WITH_COMPOSITOR=0; COMPOSITOR_FORCED=1; shift ;;
    --with-layer-shell-qt) WITH_LAYER_SHELL_QT=1; LSQT_FORCED=1; shift ;;
    -y|--yes) ASSUME_YES=1; shift ;;
    --no-deps) WITH_DEPS=0; shift ;;
    --no-vamorasys) WITH_VAMORASYS=0; shift ;;
    --vamorasys-dir)
      [ $# -ge 2 ] || die "--vamorasys-dir needs a path"
      VAMORASYS_DIR="$2"; shift 2 ;;
    --vamorasys-dir=*) VAMORASYS_DIR="${1#--vamorasys-dir=}"; shift ;;
    --dry-run) DRY_RUN=1; shift ;;
    -h|--help) usage; exit 0 ;;
    *) printf 'install.sh: unknown argument %q\n\n' "$1" >&2; usage; exit 1 ;;
  esac
done

if [ ! -f "$REPO_ROOT/Cargo.toml" ] || [ ! -d "$REPO_ROOT/runner" ]; then
  die "expected to sit at the repo root (next to Cargo.toml and runner/) — run it from there."
fi

# Everything that changes the system goes through run(), so --dry-run can show it instead.
run() {
  if [ "$DRY_RUN" -eq 1 ]; then
    printf '    %swould run:%s %s\n' "$DIM" "$RESET" "$*"
  else
    "$@"
  fi
}

# ───────────────────────────── what is installed / available ─────────────────────────────

compositor_missing_libs() {
  local missing="" pc
  if command -v pkg-config >/dev/null 2>&1; then
    for pc in wayland-server xkbcommon libinput libudev libseat gbm libdrm egl; do
      pkg-config --exists "$pc" 2>/dev/null || missing="$missing $pc"
    done
  else
    missing=" pkg-config"
  fi
  printf '%s' "${missing# }"
}

# StatusBar, Dock and HomeScreen import `org.kde.layershell` (KDE's
# LayerShellQt) in QML to become Wayland layer-shell surfaces, in both the
# Wayland and X11 sessions, so the QML module must be installed. It must be
# built against the same Qt the apps use.
layer_shell_qt_present() {
  local d
  for d in $(qmake6 -query QT_INSTALL_QML 2>/dev/null) \
           /usr/lib/*/qt6/qml /usr/lib/qt6/qml /usr/local/lib/qt6/qml /usr/local/lib/*/qt6/qml; do
    [ -f "$d/org/kde/layershell/qmldir" ] && return 0
  done
  return 1
}

vamorasys_version() { vamorasys --version 2>/dev/null | head -n1 || true; }

# Where the VamoraSys source lives: --vamorasys-dir / $VAMORASYS_SRC, then a
# VamoraSys folder next to this repo, then one inside it.
find_vamorasys_src() {
  local d
  for d in "$VAMORASYS_DIR" "$REPO_ROOT/../VamoraSys" "$REPO_ROOT/VamoraSys"; do
    [ -n "$d" ] && [ -f "$d/Cargo.toml" ] && [ -f "$d/install.sh" ] && { (cd "$d" && pwd); return 0; }
  done
  return 1
}

# ───────────────────────────── the menu ─────────────────────────────

IS_CHROOT=0; [ -n "$CHROOT_DIR" ] && IS_CHROOT=1
INTERACTIVE=0
if [ "$ASSUME_YES" -eq 0 ] && [ "$IS_CHROOT" -eq 0 ] && [ -t 0 ] && [ -t 1 ]; then
  INTERACTIVE=1
fi

# Entries: id|label|detail|state   state: on, off, locked (on, can't change), soon (can't select)
MENU_IDS=(); MENU_LABELS=(); MENU_DETAILS=(); MENU_STATES=()
menu_add() { MENU_IDS+=("$1"); MENU_LABELS+=("$2"); MENU_DETAILS+=("$3"); MENU_STATES+=("$4"); }

build_menu() {
  menu_add althyn "Althyn desktop environment" "build and install the shell, sessions and wallpapers" locked

  local vs_detail vs_src=""
  if command -v vamorasys >/dev/null 2>&1; then
    local ver; ver="$(vamorasys_version)"
    vs_detail="REQUIRED · installed${ver:+ ($ver)} → will update, your settings are kept"
  else
    vs_detail="REQUIRED · not installed → will install"
  fi
  menu_add vamorasys "Install or update VamoraSys" "$vs_detail" locked

  local missing; missing="$(compositor_missing_libs)"
  if [ "$COMPOSITOR_FORCED" -eq 1 ]; then
    [ "$WITH_COMPOSITOR" -eq 1 ] && menu_add compositor "Wayland compositor (althyn-core)" "needed for the Wayland session" on \
                                 || menu_add compositor "Wayland compositor (althyn-core)" "skipped by --no-compositor, X11 session only" off
  elif [ -n "$missing" ] && [ "$SKIP_BUILD" -eq 0 ] && { [ "$WITH_DEPS" -eq 0 ] || ! command -v apt-get >/dev/null 2>&1; }; then
    menu_add compositor "Wayland compositor (althyn-core)" "missing libraries: $missing" off
  else
    menu_add compositor "Wayland compositor (althyn-core)" "needed for the Wayland session; X11 works without it" on
  fi

  if ! layer_shell_qt_present; then
    menu_add layershell "LayerShellQt" "missing — the bar, dock and home screen need it" on
  fi

  menu_add althyndm "Install AlthynDM" "login screen · soon" soon
}

state_on() { [ "${MENU_STATES[$1]}" = on ] || [ "${MENU_STATES[$1]}" = locked ]; }

read_key() { # sets KEY to: up down space enter quit all other
  local k rest
  IFS= read -rsn1 k || { KEY=quit; return; }
  case "$k" in
    $'\e')
      rest=""; IFS= read -rsn2 -t 0.05 rest || true
      case "$rest" in '[A') KEY=up ;; '[B') KEY=down ;; *) KEY=quit ;; esac ;;
    k) KEY=up ;; j) KEY=down ;; ' ') KEY=space ;; '') KEY=enter ;; q|Q) KEY=quit ;; a|A) KEY=all ;; *) KEY=other ;;
  esac
}

menu_cleanup() { printf '\e[?25h\e[?1049l'; }

run_menu() {
  local n=${#MENU_IDS[@]} sel=0 i label_w=0 msg="" line mark
  for ((i = 0; i < n; i++)); do [ ${#MENU_LABELS[i]} -gt $label_w ] && label_w=${#MENU_LABELS[i]}; done
  trap menu_cleanup EXIT
  printf '\e[?1049h\e[?25l'
  while true; do
    printf '\e[H\e[2J'
    banner "Althyn Setup"
    printf '  %s↑/↓ or j/k move · Space toggles · a all optional · Enter installs · q cancels%s\n\n' "$DIM" "$RESET"
    for ((i = 0; i < n; i++)); do
      case "${MENU_STATES[i]}" in
        on) mark="[x]" ;; locked) mark="[x]" ;; *) mark="[ ]" ;;
      esac
      printf -v line '%-*s' "$label_w" "${MENU_LABELS[i]}"
      if [ "${MENU_STATES[i]}" = soon ]; then
        if [ "$i" -eq "$sel" ]; then
          printf '  %s▶  %s%s  %s%s%s\n' "$ACCENT$BOLD" "$mark $line" "$RESET" "$DIM" "${MENU_DETAILS[i]}" "$RESET"
        else
          printf '     %s%s %s  %s%s\n' "$DIM" "$mark" "$line" "${MENU_DETAILS[i]}" "$RESET"
        fi
      elif [ "$i" -eq "$sel" ]; then
        printf '  %s▶  %s%s  %s%s%s\n' "$ACCENT$BOLD" "$mark $line" "$RESET" "$DIM" "${MENU_DETAILS[i]}" "$RESET"
      else
        printf '     %s  %s%s%s\n' "$mark $line" "$DIM" "${MENU_DETAILS[i]}" "$RESET"
      fi
    done
    printf '\n'
    [ -n "$msg" ] && printf '  %s%s%s\n' "$YELLOW" "$msg" "$RESET"
    msg=""
    read_key
    case "$KEY" in
      up)   sel=$(((sel + n - 1) % n)) ;;
      down) sel=$(((sel + 1) % n)) ;;
      space)
        case "${MENU_STATES[sel]}" in
          on) MENU_STATES[sel]=off ;;
          off) MENU_STATES[sel]=on ;;
          locked) msg="${MENU_LABELS[sel]} is required." ;;
          soon) msg="${MENU_LABELS[sel]#Install } is not available yet." ;;
        esac ;;
      all) for ((i = 0; i < n; i++)); do [ "${MENU_STATES[i]}" = off ] && MENU_STATES[i]=on; done ;;
      enter) break ;;
      quit) menu_cleanup; trap - EXIT; printf '\n  Cancelled — nothing was changed.\n\n'; exit 130 ;;
    esac
  done
  menu_cleanup; trap - EXIT
  for ((i = 0; i < n; i++)); do
    case "${MENU_IDS[i]}" in
      compositor) state_on "$i" && WITH_COMPOSITOR=1 || WITH_COMPOSITOR=0 ;;
      layershell) state_on "$i" && WITH_LAYER_SHELL_QT=1 || WITH_LAYER_SHELL_QT=0 ;;
    esac
  done
}

if [ "$INTERACTIVE" -eq 1 ]; then
  build_menu
  run_menu
fi

banner "Althyn Setup"

# ───────────────────────────── destination root ─────────────────────────────
# Real system: DESTROOT is "" (paths below are absolute, e.g. /usr/local/bin).
# --chroot DIR: DESTROOT is DIR/config/includes.chroot — live-build copies
# that tree verbatim into the ISO's chroot filesystem at the same relative
# paths, so staging into it is identical to a real install, just without
# ever touching the host machine or needing root.
if [ -n "$CHROOT_DIR" ]; then
  DESTROOT="$CHROOT_DIR/config/includes.chroot"
  [ -d "$CHROOT_DIR/config" ] || die "'$CHROOT_DIR/config' doesn't exist — is this a live-build project (has 'lb config' been run there)?"
  run mkdir -p "$DESTROOT"
  SUDO=""
  info "staging into $DESTROOT"
else
  DESTROOT=""
  if [ "$(id -u)" -eq 0 ]; then
    SUDO=""
  else
    SUDO="sudo"
    info "installing onto the running system, using sudo for system paths"
  fi
fi

# ───────────────────────────── packages ─────────────────────────────
# Everything needed to build and run Althyn. Names your release does not have are
# skipped with a warning instead of failing the whole apt run.
APT_PACKAGES=(
  build-essential pkg-config cmake git curl unzip extra-cmake-modules
  libwayland-dev wayland-protocols libxkbcommon-dev libinput-dev libudev-dev libseat-dev
  libpam0g-dev libgbm-dev libdrm-dev libegl-dev libgles-dev
  qt6-base-dev qt6-base-private-dev qt6-declarative-dev qt6-wayland-dev qt6-quick3d-dev
  qt6-svg-plugins qmake6
  qml6-module-qtcore qml6-module-qtqml qml6-module-qtqml-workerscript qml6-module-qtquick
  qml6-module-qtquick-controls qml6-module-qtquick-dialogs qml6-module-qtquick-effects
  qml6-module-qtquick-layouts qml6-module-qtquick-shapes qml6-module-qtquick-templates
  qml6-module-qtquick-window qml6-module-qtquick3d qml6-module-qt5compat-graphicaleffects
  liblayershellqtinterface-dev layer-shell-qt
  openbox picom xwayland breeze-cursor-theme
  grim wf-recorder wl-clipboard libnotify-bin xdg-desktop-portal-wlr xdg-desktop-portal-gtk
  pipewire wireplumber
)

install_packages() {
  if ! command -v apt-get >/dev/null 2>&1; then
    warn "no apt-get here: install the packages in docs/REQUIREMENTS.md yourself."
    return 0
  fi
  info "installing packages (apt)"
  run $SUDO apt-get update || warn "apt-get update failed; using the package lists already there"
  local p have=() missing=()
  for p in "${APT_PACKAGES[@]}"; do
    if apt-cache show "$p" >/dev/null 2>&1; then have+=("$p"); else missing+=("$p"); fi
  done
  [ ${#missing[@]} -eq 0 ] || warn "not available from apt, skipped: ${missing[*]}"
  run $SUDO apt-get install -y "${have[@]}"
}

# The compositor needs Rust 1.85 or newer, which many distro cargo packages are not.
install_rust() {
  export PATH="$HOME/.cargo/bin:$PATH"
  if command -v rustc >/dev/null 2>&1 && [ "$(rustc --version | cut -d. -f2)" -ge 85 ]; then return 0; fi
  info "installing Rust (rustup)"
  if [ "$DRY_RUN" -eq 1 ]; then
    note "would run: rustup installer from https://sh.rustup.rs"
  else
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    command -v rustup >/dev/null 2>&1 && rustup default stable
  fi
}

if [ "$WITH_DEPS" -eq 1 ] && [ "$IS_CHROOT" -eq 0 ]; then
  install_packages
  [ "$SKIP_BUILD" -eq 1 ] || install_rust
fi

# ───────────────────────────── VamoraSys (required) ─────────────────────────────
# An existing install is only updated (update.sh replaces the binaries and keeps
# every database); a missing one gets install.sh. Both run as the normal user and
# use sudo themselves for system paths.
install_vamorasys() {
  local src action script
  if [ "$IS_CHROOT" -eq 1 ]; then
    warn "VamoraSys is not installed by --chroot; add it to the image separately."
    return 0
  fi
  if ! src="$(find_vamorasys_src)" && [ "$WITH_DEPS" -eq 1 ] && [ -z "$VAMORASYS_DIR" ] \
     && [ ! -e "$REPO_ROOT/../VamoraSys" ]; then
    info "fetching VamoraSys next to this repo"
    run git clone --depth 1 https://github.com/TheVamoraProject/VamoraSys.git "$REPO_ROOT/../VamoraSys" \
      || warn "could not clone VamoraSys"
    src="$(find_vamorasys_src)" || src=""
    if [ -z "$src" ] && [ "$DRY_RUN" -eq 1 ]; then return 0; fi
  fi
  if [ -z "${src:-}" ]; then
    if [ "$INTERACTIVE" -eq 1 ]; then
      printf '  %sVamoraSys source folder not found next to this repo.%s\n' "$YELLOW" "$RESET"
      read -r -e -p "  Path to the VamoraSys folder (empty to skip): " VAMORASYS_DIR
      [ -n "$VAMORASYS_DIR" ] && src="$(find_vamorasys_src)" || src=""
    fi
    if [ -z "${src:-}" ]; then
      if command -v vamorasys >/dev/null 2>&1; then
        warn "VamoraSys source not found — keeping the installed $(vamorasys_version) as it is."
        return 0
      fi
      die "VamoraSys is required but its source was not found. Put it next to this repo, or pass --vamorasys-dir DIR (or --no-vamorasys if you install it yourself)."
    fi
  fi
  if command -v vamorasys >/dev/null 2>&1; then
    action=update; script=update.sh
    info "updating VamoraSys from $src (settings are kept)"
  else
    action=install; script=install.sh
    info "installing VamoraSys from $src"
  fi
  [ -f "$src/$script" ] || die "$src/$script is missing."
  if [ "$DRY_RUN" -eq 0 ] && [ "$(id -u)" -eq 0 ] && [ -z "${SUDO_USER:-}" ]; then
    die "run install.sh as your normal user (it uses sudo only for system paths); VamoraSys refuses to build as root."
  fi
  ( cd "$src" && run bash "./$script" )
  [ "$action" = update ] && ok "VamoraSys updated" || ok "VamoraSys installed"
}

if [ "$WITH_VAMORASYS" -eq 1 ]; then
  install_vamorasys
else
  command -v vamorasys >/dev/null 2>&1 || warn "'vamorasys' isn't on PATH and --no-vamorasys was given; Althyn needs it at runtime."
fi

# ───────────────────────────── build ─────────────────────────────
if [ "$SKIP_BUILD" -eq 0 ]; then
  command -v cargo >/dev/null 2>&1 || die "cargo not found on PATH — can't build. Use --skip-build if target/release is already built."
  [ -f /usr/include/security/pam_appl.h ] \
    || die "the lock screen needs the PAM headers: sudo apt install libpam0g-dev"
  info "building Althyn (cargo build --release --workspace)"
  run cargo build --release --workspace
fi

# ---- compositor ----
# Althyn's Wayland compositor (Rust + Smithay) is its own cargo project in
# compositor/ (it is not part of the workspace). It is built with the `udev`
# feature, i.e. the real DRM/KMS + libinput + libseat backend, which needs a
# few system development libraries; check for them first so a missing one
# produces a clear message instead of a linker error.
if [ "$WITH_COMPOSITOR" -eq 1 ]; then
  [ -f "$COMPOSITOR_DIR/Cargo.toml" ] || die "compositor/ is missing — use --no-compositor to skip it."
  if [ "$SKIP_BUILD" -eq 0 ]; then
    missing="$(compositor_missing_libs)"
    if [ -n "$missing" ] && [ "$DRY_RUN" -eq 0 ]; then
      warn "the compositor needs these development libraries, not found: $missing"
      note "Debian/Ubuntu: sudo apt install pkg-config libwayland-dev libxkbcommon-dev libinput-dev libudev-dev libseat-dev libpam0g-dev libgbm-dev libdrm-dev libegl-dev libgles-dev xwayland"
      die "install them, or run with --no-compositor (only the X11 session will work then)."
    fi
    features=udev
    # Droidian: add the hwcomposer backend (needs the libhybris dev packages)
    if [ -d /var/lib/lxc/android ]; then
      pkg-config --exists android-headers hwcomposer-egl libhwc2 \
        || die "Droidian: run: sudo apt install android-headers-30 libhybris-dev"
      features=udev,hwc
    fi
    info "building the compositor (cargo build --release --features $features)"
    ( cd "$COMPOSITOR_DIR" && run cargo build --release --features "$features" )
  fi
  if [ "$DRY_RUN" -eq 0 ] && [ ! -x "$COMPOSITOR_DIR/target/release/$COMPOSITOR_BIN" ]; then
    die "compositor/target/release/$COMPOSITOR_BIN is missing — build it first (drop --skip-build)."
  fi
fi

# ---- calculator ----
# Built and installed from its own repository. Althyn only installs an
# already-built binary when one is present; it never compiles the calculator.

# ---- LayerShellQt ----
if ! layer_shell_qt_present; then
  if [ "$WITH_LAYER_SHELL_QT" -eq 1 ] && [ -z "$CHROOT_DIR" ]; then
    info "building LayerShellQt (scripts/build-layer-shell-qt.sh)"
    ( cd "$(mktemp -d)" && run $SUDO env PREFIX=/usr/local "$REPO_ROOT/scripts/build-layer-shell-qt.sh" ) \
      || warn "LayerShellQt did not build (usually a Qt version mismatch, see scripts/build-layer-shell-qt.sh)"
  else
    warn "LayerShellQt (QML module org.kde.layershell) was not found."
    note "The status bar, dock and home screen will not start without it."
    note "Install your distro's Qt6 package of it, or re-run and tick LayerShellQt (or --with-layer-shell-qt)."
  fi
fi

if [ "$DRY_RUN" -eq 0 ]; then
  for bin in "${BINARIES[@]}"; do
    [ -x "target/release/$bin" ] || die "target/release/$bin is missing — build it first (drop --skip-build, or build just this crate)."
  done
fi

# ───────────────────────────── install ─────────────────────────────
put() { # put SRC DEST-RELATIVE-TO-DESTROOT MODE
  local src="$1" rel="$2" mode="$3"
  run $SUDO install -Dm"$mode" "$src" "$DESTROOT$rel"
}

UPDATING=0
if [ -e "$DESTROOT/usr/local/bin/althyn" ]; then UPDATING=1; fi

for old in "${LEGACY_BINARIES[@]}"; do
  if [ -e "$DESTROOT/usr/local/bin/$old" ] || [ -L "$DESTROOT/usr/local/bin/$old" ]; then
    info "removing old binary name $DESTROOT/usr/local/bin/$old"
    run $SUDO rm -f "$DESTROOT/usr/local/bin/$old"
  fi
done

info "installing binaries → ${DESTROOT}/usr/local/bin/"
for bin in "${BINARIES[@]}"; do
  put "target/release/$bin" "/usr/local/bin/$bin" 755
done
if [ "$WITH_COMPOSITOR" -eq 1 ]; then
  put "$COMPOSITOR_DIR/target/release/$COMPOSITOR_BIN" "/usr/local/bin/$COMPOSITOR_BIN" 755
fi
CALC_BUILT="$CALC_DIR/target/release/vamora-calculator"
if [ -x "$CALC_BUILT" ]; then
  put "$CALC_BUILT" "/usr/local/bin/althyn-calc" 755
else
  note "Althyn Calculator is not built ($CALC_BUILT missing); install it from its own repository if you want the calculator key to launch it."
fi
# the default cursor theme
if [ ! -d /usr/share/icons/breeze_cursors ] && command -v apt-get >/dev/null 2>&1; then
  info "installing the Breeze cursor theme"
  run $SUDO apt-get install -y breeze-cursor-theme || warn "could not install breeze-cursor-theme"
fi
# lock screen: check the password like a normal login
put "lock/pam/althyn-lock" "/etc/pam.d/althyn-lock" 644
# fingerprint unlock, if fprintd's PAM module is installed
if ls /usr/lib/security/pam_fprintd.so /usr/lib/*/security/pam_fprintd.so /lib/*/security/pam_fprintd.so >/dev/null 2>&1; then
  info "fprintd found: enabling fingerprint unlock on the lock screen"
  if [ "$DRY_RUN" -eq 0 ]; then
    printf '#%%PAM-1.0\nauth required pam_fprintd.so max-tries=5 timeout=30\naccount required pam_permit.so\n' | $SUDO tee "$DESTROOT/etc/pam.d/althyn-lock-finger" >/dev/null
  fi
fi
# face unlock: reuse the Howdy module line this system already has
howdy="$(grep -rhE '^auth.*(pam_howdy\.so|pam_python\.so.*howdy)' /etc/pam.d/common-auth /etc/pam.d/sudo 2>/dev/null | head -n1 | grep -oE '[^[:space:]]*(pam_howdy|pam_python)\.so.*' || true)"
if [ -n "$howdy" ]; then
  info "Howdy found: enabling face unlock on the lock screen"
  if [ "$DRY_RUN" -eq 0 ]; then
    printf '#%%PAM-1.0\nauth required %s\naccount required pam_permit.so\n' "$howdy" | $SUDO tee "$DESTROOT/etc/pam.d/althyn-lock-face" >/dev/null
  fi
fi
put "runner/althyn" "/usr/local/bin/althyn" 755
put "runner/althyn-startmenu" "/usr/local/bin/althyn-startmenu" 755
put "runner/althyn-hotkey" "/usr/local/bin/althyn-hotkey" 755
put "runner/althyn-screenshot" "/usr/local/bin/althyn-screenshot" 755
put "runner/althyn-screenrecord" "/usr/local/bin/althyn-screenrecord" 755
put "runner/wayland/portal/vamora-portals.conf" "/usr/share/xdg-desktop-portal/vamora-portals.conf" 644
put "runner/wayland/portal/xdg-desktop-portal-wlr.conf" "/etc/xdg/xdg-desktop-portal-wlr/Vamora" 644
for tool in grim wf-recorder wl-copy; do
  command -v "$tool" >/dev/null 2>&1 || note "$tool is not installed: screenshots / recording need it (sudo apt install grim wf-recorder wl-clipboard xdg-desktop-portal-wlr xdg-desktop-portal-gtk pipewire wireplumber)"
done

info "installing session files"
put "runner/x11/vamora.desktop" "/usr/share/xsessions/vamora.desktop" 644
put "runner/wayland/session.vamora.althyn.desktop" "/usr/share/wayland-sessions/session.vamora.althyn.desktop" 644

info "installing fonts (Instrument Sans)"
for w in Regular Medium SemiBold Bold; do
  put "branding/fonts/instrument-sans/InstrumentSans-$w.ttf" "/usr/share/fonts/truetype/instrument-sans/InstrumentSans-$w.ttf" 644
done
put "branding/fonts/instrument-sans/OFL.txt" "/usr/share/fonts/truetype/instrument-sans/OFL.txt" 644
put "runner/fonts/10-vamora-instrument-sans.conf" "/etc/fonts/conf.d/10-vamora-instrument-sans.conf" 644
command -v fc-cache >/dev/null 2>&1 && run $SUDO fc-cache -f >/dev/null 2>&1 || note "fc-cache not found: run it once so Instrument Sans is picked up"

info "installing lock screen clock fonts"
for f in branding/fonts/clock/*.ttf; do
  put "$f" "/usr/share/fonts/truetype/vamora-clock/$(basename "$f")" 644
done
command -v fc-cache >/dev/null 2>&1 && run $SUDO fc-cache -f >/dev/null 2>&1 || true

info "installing X11 compositor config"
put "runner/x11/picom.conf" "/etc/VamoraSys/althyn/picom.conf" 644

info "installing wallpapers"
for f in branding/wallpapers/*; do
  put "$f" "/etc/VamoraSys/wallpapers/$(basename "$f")" 644
done

command -v unzip >/dev/null 2>&1 || { echo "unzip is needed to install wallpapers" >&2; exit 1; }
# Extra wallpapers older installers shipped; only these system copies are removed.
for w in bloom tint placeholder; do
  run $SUDO rm -rf "$DESTROOT/etc/VamoraSys/althyn/wp/$w"
done
for w in lock-sky edgeon-static edgeon waves; do
  awp="wallpaper/dist/$w.awp"
  run $SUDO mkdir -p "$DESTROOT/etc/VamoraSys/althyn/wp/$w"
  run $SUDO unzip -qo "$awp" -d "$DESTROOT/etc/VamoraSys/althyn/wp/$w"
done
# Mark Lock Sky as the default when the system has no default yet. Without this
# file althyn-wp picks Lock Sky too; a wallpaper the user chose is never changed.
if [ ! -e "$DESTROOT/etc/VamoraSys/althyn/wp/.default" ]; then
  run $SUDO sh -c 'echo lock-sky > "$1"' _ "$DESTROOT/etc/VamoraSys/althyn/wp/.default"
fi

# Some .awp files store their entries owner-only; unpacked by root, nobody else could read them.
run $SUDO chmod -R a+rX "$DESTROOT/etc/VamoraSys/althyn/wp"

info "installing control center tile providers"
for f in statusbar/tiles/*.json; do
  put "$f" "/etc/VamoraSys/althyn/statusbar/controlcenter/tiles/$(basename "$f")" 644
done

# Small breadcrumb for "did this get updated, and when" — not required to
# run Althyn, just handy when something's not matching what you expect.
VERSION_FILE="/usr/local/share/althyn/installed"
GIT_REF="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
run $SUDO mkdir -p "$DESTROOT/usr/local/share/althyn"
if [ "$DRY_RUN" -eq 0 ]; then
  printf 'commit: %s\ninstalled: %s\n' "$GIT_REF" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" | $SUDO tee "$DESTROOT$VERSION_FILE" >/dev/null
fi

printf '\n'
if [ -n "$CHROOT_DIR" ]; then
  ok "done — staged into $DESTROOT (build the ISO with lb build as usual)."
elif [ "$DRY_RUN" -eq 1 ]; then
  ok "dry run finished — nothing was changed."
else
  ok "done — log out and pick 'Vamora Althyn' from the session menu."
  if [ "$WITH_COMPOSITOR" -eq 1 ]; then
    note "The Wayland session uses althyn-core (it needs seat access: systemd-logind or seatd)."
  fi
fi