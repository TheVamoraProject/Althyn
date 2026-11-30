# Control center tile providers

<img src="../../docs/screenshots/phone-control-center.png" alt="Control center tiles on phone" height="420">

A tile is a small JSON file. Built-in tiles (this folder) and tiles added by
installed apps use the same format.

Install location (later folders override earlier ones with the same file name):

1. `/etc/VamoraSys/althyn/statusbar/controlcenter/tiles/*.json`   (system, apps)
2. `~/.VamoraSys/althyn/statusbar/controlcenter/tiles/*.json` (per user)
3. `$VAMORA_TILES_DIR/*.json`                         (development)

```json
{
  "id": "org.example.vpn",
  "label": "VPN",
  "sub": "Off",
  "icon": "/usr/share/example-vpn/icon.svg",
  "kind": "toggle",
  "size": [1, 1],
  "state": "example-vpn status",
  "on": "example-vpn up",
  "off": "example-vpn down",
  "interval": 3000
}
```

| field | meaning |
|---|---|
| `id` | unique, reverse-DNS for apps. Built-ins use short ids (`wifi`, `volume`, ...). |
| `kind` | `toggle`, `slider` or `button` |
| `label`, `sub`, `icon`, `size` | used when the tile is first added. `icon` is an absolute path, a URL, or a bundled icon name. `size` is `[columns, rows]` (defaults: 1x1, slider 1x2, media 2x2). |
| `state` | command whose output is the state. toggle: `on`/`off` (optionally followed by a subtitle, e.g. `on Home Wi-Fi`). slider: a number 0-100. |
| `on`, `off` | toggle commands |
| `run` | button command |
| `set` | slider command; `{value}` is replaced by 0-100 |
| `min` | slider: lowest value sent (e.g. 1 so brightness never goes black) |
| `interval` | milliseconds between `state` polls (min 500, default 2000) |

Commands run with `sh -c` as the user, like a `.desktop` `Exec`. Only install
providers from software you trust. A provider that is removed loses its tile; a
new provider's tile is added at the bottom of the layout.

The media tile needs no provider: it talks MPRIS over D-Bus, so Spotify, Firefox,
Chromium, VLC, mpv and any other MPRIS player work (title, artist, cover, controls).
