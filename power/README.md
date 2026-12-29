# althyn-power

<img src="../docs/screenshots/power-menu.png" alt="Power menu" height="300"> <img src="../docs/screenshots/phone-power-menu.png" alt="Power menu on phone" height="420">

Standalone Qt/QML power overlay for the Vamora desktop.

## Behavior

- Starts full-screen and, on Wayland, takes one capture with `grim` if it is installed; otherwise it blurs the wallpaper (`/etc/VamoraSys/wallpapers/background.jpg`, or `$VAMORA_WALLPAPER`). The X11 tools (`import`, `scrot`, `maim`, `gnome-screenshot`) are only used on a plain X11 session.
- Uses the blurred background with a translucent zinc overlay.
- Reads `vamorasys settings get appearance.theme` once at startup; relaunch to pick up changes.
- Shows the current Linux account picture and username, or the user's initial in white on the accent color when no picture is set.
- Resolves a friendly full name from AccountsService or the passwd profile
  instead of displaying a login principal such as `name@vamoraos`.
- Provides Lock screen, Sleep, Hibernate, Log out, Restart, and Shut down.
- Clicking the backdrop closes the menu, or cancels a pending confirmation.

The statusbar source is not part of this directory and is not modified by this app.

## Build and run

```bash
cargo run --release
```

Wayland is the main target; no X11 `DISPLAY` is needed. The power commands
use `systemctl`/`loginctl` first and fall back to common desktop-session tools.