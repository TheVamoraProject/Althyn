# Vamora Settings refresh

## Settings UX and accessibility

- Added one shared search field for Settings, Help & Support, Apps and Application Settings, with a clear button, a placeholder that stays visible until you type, and Escape to clear or leave the field. Ctrl+F focuses search from the Settings shell.
- Added empty states when a search has no matches on the Settings shell, Apps and Application Settings pages.
- Added keyboard-only focus rings (following each row's corner radius, shown after Tab and cleared on pointer click), Enter/Space activation, shortcut hints and screen-reader roles, names and toggle/checkbox states to custom rows, the profile card, window controls, search controls, toggles, sliders and choice/slider dialogs. The mobile back button now uses a 44 px target.
- Toggles respond across the whole row, and sliders and dialogs can be driven from the keyboard. Slider changes apply when released by pointer and immediately when changed by keyboard.
- Raised muted-text contrast on search placeholders and section labels so secondary text meets 4.5:1 on both dark and light zinc surfaces.
- Unified Security & Privacy, Sound and vibration, Network & Connections, Vamify and custom color/choice dialogs on the zinc palette, and fixed the empty settings-row icon path that logged a missing `.svg` warning.

## Profile and local accounts

- Added a profile card at the top of the sidebar (and the top of the mobile list) that opens a new Profile page with the signed-in account and every other local account on the device.
- From Profile you can change your display name, profile picture and password. Display names update the account's GECOS field and AccountsService; pictures are validated (PNG, JPEG, WebP, GIF, BMP, up to 10 MB), written to `.face`, `.face.icon` and the AccountsService icon, and can be reset to the Vamora default.
- Accounts without a profile picture show their first initial in white on the user's accent color across Settings, the lock screen, the power menu and the start menu.
- Accounts with administrator rights can add another local administrator account (with the same hardware groups as the installer plus `sudo`) or manage another account's name, picture, password and deletion after confirming their own password.
- Every change re-verifies the signed-in user's password with PAM and runs privileged commands through sudo directly with argument lists (never a shell); passwords are written over stdin. The confirmed password stays in memory only while the Profile page is open and clears after five idle minutes.
- Security & Privacy's "Change Password" row now opens Profile instead of showing a placeholder confirmation.

## Connected Devices is live Althyn Interconnectivity

- Connected Devices now shows a live mini view of Althyn Interconnectivity instead of a copy of Network & Connections: paired devices, nearby devices, pairing prompts, active transfers and progress.
- The page talks to the real Althyn Interconnectivity backend over its local socket. When the full app is closed, Settings starts a headless `vamora-share --service`; opening the app by hand hands that same engine over to the full window.
- The "Open app" button launches Althyn Interconnectivity, and opening the page keeps discovery running while it is visible.

## Advanced Features, Accessibility and Help & Support

- Advanced Features is now its own bundled page with a dummy design for developer options, system behaviour and system tools instead of being a copy of Security & Privacy.
- Accessibility was rebuilt to match the current Settings design with Vision, Screen reader, Hearing and Dexterity cards, choice rows and sliders.
- Help & Support is now a native page with searchable help topics, expandable answers and support tools. It no longer embeds Qt WebView, and the settings backend no longer exposes the WebView installer.


## About Device banner

- Optional manufacturer/device intro on the About Device banner, controlled by `appearance.osbanner` in VamoraSys (`0` = off, default; `1` = on; no GUI toggle). When off, the banner card and background are visible immediately and only its inner content fades in once when Settings starts.
- When enabled, the banner starts with a clean manufacturer mark (Dell, HP or Redmi) above the device name with the brand prefix removed (`Dell Latitude 5550` shows the Dell logo and `Latitude 5550`), plus a small VamoraOS lockup at the bottom for two seconds. The lockup then glides to the center and grows into the standard VamoraOS banner with its version caption.

## Device model detection

- About Device now reads the hardware model from DMI (`/sys/class/dmi/id`) or device-tree instead of showing "Unknown Device" when the release files omit `DEVICE`.
- Vendor names are normalized and de-duplicated, so a Dell machine reports `Dell Latitude 5550` rather than a bare product name or a repeated vendor.
- Placeholder firmware strings such as "System Product Name" and "To Be Filled By O.E.M." are ignored, with a fallback to the board name when needed.

## UI

- Reworked the shell palette to use Vamora's zinc surfaces, true-black dark mode, softer 24px cards, and light-blue accent states.
- Added a clearer settings sidebar header and improved application/device lists.
- Replaced emoji UI icons with the bundled line/icon assets.
- Updated About, Applications, Connections, and Help surfaces to follow the system theme instead of forcing dark-only cards.

## Skill

The supplied `vamora-design` skill is installed at `.agents/skills/vamora-design/`, with QML and TSX references.

## Connections and Sound (real controls)

- Wi-Fi, Bluetooth, Ethernet and Airplane Mode in Network & Connections now control the system (NetworkManager, BlueZ, rfkill) instead of local toggles; state is re-read every 2 s.
- Wi-Fi: scan, join (password on stdin, never on the command line), disconnect, forget. Bluetooth: scan, pair + trust + connect, disconnect, forget. Ethernet: status, IP, link speed, connect/disconnect.
- "Sound and vibration" is a real page (it was a copy of Security and not in qml.qrc, so it could not open): sound mode, volume/mute (wpctl, pactl fallback), notification/touch sounds, vibration strength and test (only when a vibration motor exists).
- Backend is `src/controls.rs` (std only, unit tested), exposed through the SysInfo bridge. Sound settings need VamoraSys with the new `sound` table.

## Smooth scrolling

- `components/SmoothScroll.qml`: trackpad/mouse-wheel scrolling with gain, inertia and a rubber band at both ends (all Settings pages).
- Wi-Fi/Bluetooth lists update in place instead of being rebuilt every poll, so a page no longer jumps to the top while you scroll it.

## Apps page (one list of every installed app)

- The Apps page now lists the real installed apps from every package manager as one list: icon, name and package name. Icons use the shell's icon system (white tile, `icons.corner_radius`; Mosaic and Android icons full-bleed and rounded, others inset, `unknown.svg` when none).
- Detection reads the package managers themselves, not `.desktop` files: dpkg + `apt-mark showmanual` (libraries, headers, docs, kernels filtered out), `flatpak list --app`, `mosaic --json list app`, `waydroid app list` (needs the Waydroid session running).
- Icons are customised through the app's .desktop file: `BGColor=#RRGGBB` (tile colour) and `Icon=` (override). Only these two are read from it; it never decides which apps exist.
- The scan runs on its own thread (`settings/src/apps.rs`); the page shows "Loading apps…" until it is done. Search matches name, package name and type.
- Mosaic icons are full-bleed squares and are rounded with the user's `icons.corner_radius`.
- Fixed in the same page: the search box used `placeholderText` on a `TextInput` (does not exist, so the whole page failed to load in Qt 6) and a few stray `;` after property groups.

## Start menu: Android apps

- The start menu now shows Waydroid (Android) apps. On open it runs `waydroid app list` (only apps with a launcher icon, so Android's hidden system apps stay out) and makes sure each has a `waydroid.<package>.desktop` in `~/.local/share/applications` (`statusbar/src/waydroid.rs`). Files Waydroid wrote itself and files you edited are never overwritten; generated files of uninstalled apps are removed. If Waydroid is not running the list is left as it is.
- Android icons are drawn full-bleed and rounded; the entries can be pinned to the dock and customised with `BGColor=` / `Icon=` like any other app.

## No ghost close animation (Android)

- `compositor/src/shell.rs` (`animate_away`): a window that leaves without ever being really on screen no longer plays the fold-into-the-icon animation: input-method / keyboard windows (app id or title containing keyboard, inputmethod, "input method" or the word ime) and windows that lived under one second. Each time a window leaves, an info log line (`window leaving, checking whether to animate`) records its app id, title and lifetime, to find the real culprit if the ghost animation still shows.

## Resize handle only on resizable windows

- `compositor/src/titlebar.rs` (`is_resizable`): a window whose client fixed its size (min size = max size in both directions, like a dialog) gets no resize handle, and its handle area and frame edges no longer start a resize. `compositor/src/render.rs` only draws the handle when `is_resizable`.
