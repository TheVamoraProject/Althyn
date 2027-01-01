#!/bin/bash
# Rebuild libhybris's libEGL with the eglGetConfigAttrib display fix.
#
# libhybris hands out a wrapper EGLDisplay so it can inject the Wayland
# platform. Most EGL entry points translate it back to the real Android
# display with hybris_egl_get_real_display(), but eglGetConfigAttrib() passed
# the wrapper straight through, so every attribute query returned
# EGL_FALSE. Qt never saw the RGBA8888/alpha configs and picked an RGB565 one
# instead, making transparent windows opaque black.
#
# Run as your normal user (it asks for sudo when installing). Safe to rerun.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
[ "$(id -u)" -ne 0 ] || { echo "run without sudo (it asks when needed)" >&2; exit 1; }
[ -d /var/lib/lxc/android ] || { echo "this is not Droidian" >&2; exit 1; }

libdir="/usr/lib/aarch64-linux-gnu"
lib="$libdir/libEGL_libhybris.so.0.0.0"
patch="$PWD/droidian/patches/libhybris-eglGetConfigAttrib.patch"
version="$(dpkg-query -W -f='${Version}' libhybris)"
rev="$(printf '%s\n' "$version" | sed -n 's/.*+git[0-9]*\.\([0-9a-f]\{7,\}\).*/\1/p')"
[ -n "$rev" ] || { echo "cannot find the libhybris git revision in $version" >&2; exit 1; }

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# Source of the installed Droidian libhybris package.
curl -fsSL -o "$tmp/src.tar.gz" "https://github.com/droidian/libhybris/archive/$rev.tar.gz"
tar -xzf "$tmp/src.tar.gz" -C "$tmp"
srcroot="$(echo "$tmp"/libhybris-*/)"
src="$srcroot/hybris"

if git -C "$srcroot" apply --check "$patch" 2>/dev/null; then
  git -C "$srcroot" apply "$patch"
elif grep -Fq '(*_eglGetConfigAttrib)(hybris_egl_get_real_display(dpy)' "$src/egl/egl.c"; then
  : # already fixed upstream
else
  echo "libhybris $rev does not match the expected source" >&2
  exit 1
fi

mkdir -p "$tmp/build"
gen="hybris/egl/glvnd/generate/gen_egl_dispatch.py"
xml=(hybris/egl/glvnd/generate/egl.xml hybris/egl/glvnd/generate/egl_other.xml hybris/egl/glvnd/generate/egl_hybris.xml)
(
  cd "$srcroot"
  python3 "$gen" header "${xml[@]}" > hybris/egl/glvnd/g_egldispatchstubs.h
  python3 "$gen" source "${xml[@]}" > hybris/egl/glvnd/g_egldispatchstubs.c
)

{
  echo '#define WANT_WAYLAND 1'
  echo '#define WANT_GLVND 1'
  echo '#define GL_LIB_SUFFIX "_libhybris"'
  echo '#define PACKAGE "libhybris"'
  echo '#define VERSION "0.1.0"'
  case "$version" in
    *.lindroid.drm*) echo '#define WANT_LINDROID_DRM_GLOBAL 1' ;;
  esac
} > "$tmp/build/config.h"

cflags=(
  -fPIC -O2 -fvisibility=hidden -D_GNU_SOURCE
  "-DPKGLIBDIR=\"$libdir/libhybris\""
  -DDEFAULT_EGL_PLATFORM='"null"'
  -I"$tmp/build" -I"$src/include" -I"$src/common" -I"$src/platforms/common"
  -I"$src/egl" -I"$src/egl/glvnd" -I/usr/include/android
)

# Build from the source root with relative paths so __FILE__ (and the binary)
# does not depend on the temporary directory, keeping the cmp below stable.
(
  cd "$srcroot"
  gcc "${cflags[@]}" -c hybris/egl/egl.c -o "$tmp/build/egl.o"
  gcc "${cflags[@]}" -c hybris/egl/ws.c -o "$tmp/build/ws.o"
  gcc "${cflags[@]}" -c hybris/egl/glvnd/egldispatchstubs.c -o "$tmp/build/eds.o"
  gcc "${cflags[@]}" -c hybris/egl/glvnd/g_egldispatchstubs.c -o "$tmp/build/geds.o"
  g++ "${cflags[@]}" -c hybris/egl/helper.cpp -o "$tmp/build/helper.o"
  g++ "${cflags[@]}" -c hybris/egl/glvnd/eglglvnd.cpp -o "$tmp/build/glvnd.o"
)
g++ -shared -Wl,-soname,libEGL_libhybris.so.0 -o "$tmp/build/libEGL_libhybris.so.0.0.0" \
  "$tmp/build/egl.o" "$tmp/build/ws.o" "$tmp/build/eds.o" "$tmp/build/geds.o" \
  "$tmp/build/helper.o" "$tmp/build/glvnd.o" \
  -lhybris-common -ldl

if cmp -s "$tmp/build/libEGL_libhybris.so.0.0.0" "$lib"; then
  echo "libhybris EGL config fix is already installed."
else
  backup="/usr/local/share/althyn/libEGL_libhybris.so.0.0.0.orig"
  sudo mkdir -p "$(dirname "$backup")"
  [ -e "$backup" ] || sudo cp -a "$lib" "$backup"
  sudo install -o root -g root -m644 "$tmp/build/libEGL_libhybris.so.0.0.0" "$lib"
  echo "Installed patched libEGL_libhybris (original backed up at $backup)."
fi
