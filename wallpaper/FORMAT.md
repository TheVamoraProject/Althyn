# `.awp` wallpaper format, v1 (Althyn Wallpaper Package)

A wallpaper is a **`.awp` file**: a plain zip with `wallpaper.json` at its root plus its files
(a folder with the same layout also works while you develop). A bare image or `.qml` file also works for the simple cases.

```
althyn-wp pack my-wallpaper/            # validates, writes my-wallpaper.awp
althyn-wp my-wallpaper.awp              # shows it (unpacked once into ~/.cache/althyn-wp/)
```
Zip-slip paths are rejected, packages are capped at 2000 files / 256 MB. **Dynamic wallpapers contain QML, which is code: only install `.awp` files you trust.**

```jsonc
{
  "format": 1,                       // optional; newer than althyn-wp supports = refused
  "type": "static" | "adaptive" | "dynamic",   // optional, inferred from the fields below
  "name": "My wallpaper", "author": "me",
  "fit": "fill",                     // fill | fit | stretch | center | tile   (images)

  // static: one image
  "image": "bg.jpg",

  // adaptive: pick by dark/light mode, and optionally by accent colour
  "dark": "dark.jpg", "light": "light.jpg",           // each falls back to "image"
  "accent_variants": [                                // nearest accent (RGB distance) wins
    { "accent": "#2563eb", "dark": "blue-d.jpg", "light": "blue-l.jpg" },
    { "accent": "#e11d48", "image": "red.jpg" }       // "image" = same for both modes
  ],

  // optional shade over images, OFF unless set (so people can keep their exact image)
  "shade": { "accent": 0.30,         // accent-colour overlay strength 0..1
             "dark_black": 0.30 },   // black overlay on top of it, dark mode only

  // dynamic: a QML scene (2D or QtQuick3D); omit "scene" for the built-in 3D "edgeon"
  "scene": "scene.qml",
  "states": ["aod", "lock", "home"], // which shell states the scene handles (informational)
  "params": [                        // user-editable settings, saved per wallpaper
    { "id": "palette", "label": "Palette", "type": "choice", "default": "ocean",
      "options": [ { "id": "ocean", "label": "Ocean", "swatch": ["#e0a030", "#2a6f9e"] } ] },
    { "id": "blur",  "label": "Blur", "type": "range", "min": 0, "max": 1, "default": 0.5 },
    { "id": "glow",  "label": "Glow", "type": "bool",  "default": true },
    { "id": "tint",  "label": "Tint", "type": "color", "default": "#2563eb" }
  ]
}
```

## Installing, packs, defaults
```
althyn-wp install my.awp            # -> ~/.VamoraSys/althyn/wp/my/
althyn-wp install some-folder       # a folder with wallpaper.json, or a pack
sudo althyn-wp install my.awp --system   # -> /etc/VamoraSys/althyn/wp/ (a default)
althyn-wp list                      # id, type, source (system | user)
althyn-wp uninstall my              # user wallpapers/packs only; defaults are refused
althyn-wp my                        # show an installed wallpaper by id (packs: pack/name)
```
Each installed wallpaper is a folder with a `wallpaper.json`. **A folder without `wallpaper.json` that contains more folders is a pack**:
each sub-folder is a wallpaper, id `<pack>/<name>`. A `.awp` can hold a single wallpaper or a pack.
The paths live in `src/library.rs` (`USER_SUBDIR`, `SYSTEM_DIRS`; overridable with `ALTHYN_WP_USER_DIR` / `ALTHYN_WP_SYSTEM_DIR`).
The legacy `/etc/VamoraSys/wallpapers/*.jpg` is listed as read-only defaults. The last choice is remembered in `~/.VamoraSys/althyn/wp/current`.

## Baked rendering (dynamic wallpapers)
Dynamic scenes are **not rendered in real time** (that wastes CPU/GPU for a wallpaper). Like Xiaomi's super wallpapers, the scene is rendered once, frame by frame, into short clips:
an **idle loop per shell state** (`home`, `lock`, `notif`, `aod`, `settings`; 8 s, 20 fps) and a **transition clip** between states (0.9 s). The window then just plays the frames
(JPEG flipbook, no codec, no GPU work); a state change plays the matching transition and drops into the new loop, so shapes really fly between poses.
- Cache: `~/.cache/althyn-wp/bake/<wallpaper>-<hash>/<clip>/NNNN.jpg` (bounded: 16 folders / 400 MB, oldest evicted). ~8 MB for the built-in wallpaper.
- Frames are stored at a small reference size (the scenes are blurred); only the **aspect ratio** matters, so every screen of the same shape shares one bake, and a different shape re-renders.
- A new bake happens when the screen shape, dark/light, accent (if the scene uses it), the scene itself, or a param that affects the picture changes. The current state's clips are rendered first;
  until they exist the scene runs live. On the sandbox test machine (no GPU, 1 core) the full set took ~2 min; idle playback ~16 % of one core vs ~91 % live.
- Mark params that don't change the picture with `"affects_bake": false` (e.g. speed). A param named `speed` (`slow`/`normal`/`fast`) changes the playback rate.
- AOD playback freezes after 20 s. Touch/tilt: tilt shifts the clip (parallax); touch/app-click bumps are only visible with `--live` (the bumps are not baked).
- `althyn-wp --live` / `ctl live on` renders in real time instead.

### Reaction clips
Besides the state loops/transitions the host also bakes: **pop** clips (`bump-<state>`, 16 frames: `wp.bakeBump` goes 0..1 and the scene must show a bounce of its elements, returning to the rest pose)
and **page** states `home1`, `home2` (the home pose on page 1, 2: elements slide by `pageStep` of the width per page; `home` is page 0). The host plays the pop on `app-click`/`touch`
and the page transitions when the shell's page changes. Scenes without these clips just fall back to live/flat reactions.

### What a scene must do to be bakeable
While baking, the host sets `wp.baking = true` and drives the scene deterministically:
`wp.bakeFrom` / `wp.bakeTo` (state keys), `wp.bakeP` (0..1 progress), `wp.bakeT` (seconds into the idle loop) and increments `wp.bakeTick` for every frame to render.
On each `bakeTick` the scene must show exactly: `blend(pose(bakeFrom) frozen at t=0 -> pose(bakeTo) at bakeT)` with `bakeP` eased the way the live transition is, no animation of its own.
For loops (`bakeFrom == bakeTo`, `bakeP == 1`) the idle motion must be periodic with an **8 s period** so the clip loops seamlessly. `settings` = the home pose with the settings blur.
See `EdgeonScene.qml` (`bakeFrame()`, `floatAt()`). Scenes that don't implement this still work, but only live.

## Rules
- Paths are relative to the folder. Images: png jpg webp bmp gif svg tif.
- `adaptive` needs at least one image; `dynamic` needs nothing (built-in scene) or a `scene`.
- A shade given with `--shade` / `ctl shade` overrides the manifest's. `--shade 0.3` implies a 0.3 black shade in dark mode unless `--dark-shade` is given.
- `params` types: `choice` (value = option id), `range` (number), `bool`, `color` (`#rrggbb`).
  Change at runtime with `althyn-wp ctl param blur 0.7`; values persist in `~/.config/althyn-wp/params.json`.

## Scene contract (dynamic)
Root `Item` with `property var wp`. `wp` (all reactive): `state` (`aod`/`lock`/`home`/custom), `dark`, `accent`, `timeOfDay` (0-24),
`page`, `tiltX`/`tiltY` (-1..1), `hinge` (deg, 180 flat), `params` (current values), `paramDefs`,
`unit` (1% of the short side; size everything in units so it fits phones, tablets, monitors), `sizeClass`, `width`, `height`,
and signal `event(name, x, y)`: `touch`, `app-click`, `folder-open`, `folder-close`, `page-change`, ...
Handle with `Connections { target: wp; ignoreUnknownSignals: true; function onEvent(name, x, y) { ... } }`.
Unknown states should fall back to `home`. Pause idle animation when `state === "aod"`.
