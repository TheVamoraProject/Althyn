# althyn-wp

The VamoraOS wallpaper service: images, adaptive wallpapers and dynamic 3D ones (Edgeon).
It takes the same options as `swaybg`. Package format: `FORMAT.md`.

> Althyn integration is partial: only the homescreen talks to it. Lock screen and AOD wait for the
> display manager and Althyn Alpha 2. The Settings wallpaper page is not connected.

## Install
From the repo root, as your normal user (Rust 1.85+, Qt 6.8+ with Quick 3D and Quick Effects;
LayerShellQt on Wayland):

    ./install-wp.sh               # wallpaper only, any desktop
    ./install-wp.sh --althyn      # + new `althyn` runner and homescreen (Althyn already installed)
    ./install-wp.sh --as-swaybg   # + /usr/local/bin/swaybg -> althyn-wp
    ./install-wp.sh --uninstall   # restores what was there before

## Use
    althyn-wp edgeon
    althyn-wp -i photo.jpg -m fill
    althyn-wp -c 112233
    althyn-wp -o DP-1 -i a.jpg -m fit -o HDMI-A-1 -i b.jpg -m fill

A swaybg-style command stays in the foreground and replaces the running wallpaper.
`--mode dark|light|auto` is the theme; `--mode fill` etc. is the fit, as in swaybg.
`center` and `tile` are not adjusted for HiDPI scaling (untested there).

sway: remove any `output * bg ...` line, or sway's own background covers this one.
Dynamic packages contain QML, which is code: only open `.awp` files you trust.

## Tested (virtual displays, software OpenGL, one core)
* Althyn X11 session through the new runner: app click, drag between pages, page dots, press-and-hold move.
* swaybg options: `test/swaybg-compat.sh`, 15/15 on X11 and sway.
* Edgeon: 29% of one core and 188 MB pre-rendered (20 fps); 97% and 220 MB with `--live`.

Not tested: Althyn's own Wayland session, a real GPU, a real screen, multi-monitor, labwc and others,
a `sudo` install on a real system, phone layout, the showcase window.
