.pragma library
// Fonts a lock screen can use, by the `font` number of its style. The first four
// are system fonts; the rest are branding/fonts/clock/, installed by install.sh.
var system = ["Instrument Sans", "DejaVu Serif", "DejaVu Sans Mono", "DejaVu Sans"]
var clock = ["Vamora Clock Badeen",
             "Vamora Clock Bodoni Moda",
             "Vamora Clock Chamberi",
             "Vamora Clock Comfortaa",
             "Vamora Clock CookieRun",
             "Vamora Clock Creato Bold",
             "Vamora Clock Creato",
             "Vamora Clock DM Serif",
             "Vamora Clock Pixel Inflate",
             "Vamora Clock Gravitas",
             "Vamora Clock Harmony Chinese",
             "Vamora Clock Harmony Bold",
             "Vamora Clock Mi Serif",
             "Vamora Clock Monoton",
             "Vamora Clock Moto Milky",
             "Vamora Clock NType 82",
             "Vamora Clock Ndot 55",
             "Vamora Clock Nothing Thin",
             "Vamora Clock OPPO",
             "Vamora Clock OPPO NC",
             "Vamora Clock OPPO Short",
             "Vamora Clock OPPO Short NC",
             "Vamora Clock Poppins",
             "Vamora Clock Riviera",
             "Vamora Clock Xiaomi Rounded"]
var all = system.concat(clock)

// These have no ":" of their own.
function noColon(family) {
    return family === "Vamora Clock Nothing Thin" || family.endsWith(" NC")
}
