# VamoraOS / Althyn requirements

How sure each line is:
**Tested** = run on real hardware by the author. **Measured** = measured in a headless test (software
rendering, nested Wayland, so real GPUs will differ). **Expected** = follows from the code or the
dependencies, not tried. Nothing here is a guess dressed up as a fact; where it is a guess, it says so.

## At a glance

| | Minimum (works, with care) | Recommended |
|---|---|---|
| **Session** | X11 (Openbox + picom) | Wayland (Althyn compositor) |
| **CPU** | x86_64, 2 cores (Tested: Core 2 / Celeron class laptop) | x86_64, 2+ cores, 2 GHz+ |
| **RAM** | **2 GB + 2 GB swap** (X11, Tested) | **4 GB** |
| **Swap** | 2 GB (enough on X11, Tested) | 2 GB or more as a safety net |
| **Graphics** | Anything with a working X11 driver | A GPU with a KMS/DRM driver and EGL/OpenGL ES |
| **Display** | Any | Any |
| **Storage** | no exact number yet: VamoraOS is unfinished | no exact number yet: VamoraOS is unfinished |

The tier system in VamoraSys (`vamorasys device get tier`) treats under about 3 GB of RAM as `budget`
(blur off, minimal animations, 2 background processes) and under about 5 GB as `entry`.

## RAM

**What the shell itself costs (Measured, Wayland session, software rendering, 1280x800):**

"Software rendering" here describes how these numbers were measured (a headless test), not how
Althyn runs: the Wayland session renders on the GPU (EGL/GLES + linux-dmabuf), and the X11
session uses picom's GLX backend when the driver provides it.

| Part | Memory (proportional) |
|---|---|
| Compositor (`althyn-core`) | about 101 MB |
| Status bar and start menu (`althyn-bar`) | about 118 MB idle, about 183 MB with the start menu open (about 207 MB with glass blur on) |
| Dock (`althyn-dock`) | about 100 MB |
| Home screen (`althyn-home`) | about 142 MB |
| Settings daemon (`vamorasysd`) | about 3 MB |
| **Total at idle** | **about 465 MB** |

- Opening the start menu adds roughly 65 to 90 MB, because it loads the menu and every app icon.
- The X11 session was not measured. It runs the same three Qt programs (bar, dock, home) plus Openbox,
  picom and X, so expect a similar total.
- Linux itself and any apps come on top of that. On a 2 GB machine that leaves very little RAM free.

**What the author saw on a 2 GB laptop (Tested, VamoraOS pre-alpha 3, X11):**

- With no swap, animations through picom crashed the whole session.
- With swap added it ran smoothly. The author first tried 8 GB and later confirmed that **2 GB of swap is enough on X11**.
- The display manager login loop seen on 2 GB was a bug and has since been fixed (reported by the
  author; not re-checked after the fix).

So: **2 GB of RAM works on X11 only with swap (2 GB is enough), and it is a minimum, not a comfortable setup.**
**4 GB is the recommended floor** for running apps alongside the desktop and for the planned background services.

## Graphics

- **X11 session:** needs a GPU or software driver that X11 can use, plus picom for compositing. Old Intel
  graphics are fine here (Tested).
- **Wayland session:** the Althyn compositor draws through EGL on a KMS/DRM driver using GBM. The GPU and
  driver must support that. Old GPUs that cannot do it cannot run the Wayland session (Tested: the
  author's 2 GB laptop cannot). There is no software-rendering fallback in the compositor, so on such
  hardware use X11.
- **Blur:** the glass panels blur the wallpaper with a shader effect. It costs memory (about 24 MB in the
  bar alone, Measured) and a lot of GPU time (Expected). On weak graphics set
  `vamorasys settings set appearance.panel_style normal` to turn it off.

## CPU

- 64-bit x86 only for now; Mosaic packages are built for `x86_64`.
- Two cores are enough for the shell at idle (Measured: the bar, dock and home use almost no CPU;
  the compositor dominates under software rendering, which a real GPU avoids).
- Apps start slowly on old low-clock CPUs; nothing in Althyn needs special instructions (Expected).

## Software

- Qt 6 with QtQuick, QtQuick Controls and `Qt5Compat.GraphicalEffects` (blur and masks).
- A D-Bus session bus (the bar, start menu, notifications and VamoraSys daemon all use it).
- X11 session: `openbox-session`, `feh`, `picom`.
- Wayland session: `swaybg`, `xwayland` (X11 apps; optional, the session works without it), plus `libwayland`, `libxkbcommon`, `libinput`, `libudev`, `libseat`, `libgbm`,
  `libdrm`, `libEGL` and `libGLES` (the compositor's build and runtime libraries).
- Volume keys and the volume indicator: `wpctl` (WirePlumber). `pactl` (`pulseaudio-utils` / `pipewire-pulse`) is optional: with it the indicator reacts instantly, without it the bar polls.
- `vamorasys` and `vamorasysd` (VamoraSys) for settings; apps fall back to the CLI if the daemon is not running.

## Tips for 2 GB machines

1. Add swap (2 GB is enough on X11) before anything else.
2. Use the X11 session if the GPU cannot do Wayland.
3. `vamorasys settings set appearance.panel_style normal` (no blur).
4. Keep the start menu closed when you do not need it; it is the biggest single jump in memory.
5. Run `vamorasysd` (the session scripts start it) so apps do not spawn `vamorasys` on a timer.

## Not measured yet

Disk space: VamoraOS is unfinished, so there is no exact number yet and the size will change before release. Also not measured: boot time, idle power draw, touch and phone hardware, and real GPU
behaviour on any machine other than the one above. These will be filled in as they are measured.
