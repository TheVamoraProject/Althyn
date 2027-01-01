.pragma library
// Fonts a lock screen style can name. The system ones and branding/fonts/clock/
// (installed by install.sh) are listed first; any installed font works too.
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

// Everything else the user has installed, from Qt.fontFamilies().
function installed(families) {
    return families.filter(function (f) { return all.indexOf(f) < 0 && f.indexOf("Vamora Clock") !== 0 })
}

// These have no ":" of their own.
function noColon(family) {
    return family === "Vamora Clock Nothing Thin" || family.endsWith(" NC")
}

// Wallpapers a style can use, by its `wall` number; 0 is the desktop one.
var walls = ["", "lock-sky", "lock-rose", "lock-amber", "lock-forest", "lock-night",
             "nature-lake", "nature-mesa", "nature-coast", "nature-autumn"]

// `lockscreen.date_format`: "default", or something like MMDDYY, DD/MM/YYYY.
function dateFormat(setting) {
    if (!setting || setting === "default") return "dddd, d MMMM"
    return setting.replace(/D/g, "d").replace(/Y/g, "y")
}
