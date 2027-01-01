.pragma library
// Clock colours that suit a wallpaper. `px` is RGBA bytes of a shrunk copy of
// the part of the picture behind the clock.
function suggest(px) {
    var lum = 0, n = 0, bins = []
    for (var b = 0; b < 12; b++) bins.push({ w: 0, x: 0, y: 0 })
    for (var i = 0; i + 3 < px.length; i += 4) {
        var r = px[i] / 255, g = px[i + 1] / 255, bl = px[i + 2] / 255
        lum += 0.299 * r + 0.587 * g + 0.114 * bl
        n++
        var max = Math.max(r, g, bl), d = max - Math.min(r, g, bl)
        if (d < 0.08) continue
        var h = max === r ? ((g - bl) / d + 6) % 6 : max === g ? (bl - r) / d + 2 : (r - g) / d + 4
        h /= 6
        var bin = bins[Math.floor(h * 12) % 12]
        bin.w += d
        bin.x += Math.cos(h * 2 * Math.PI) * d
        bin.y += Math.sin(h * 2 * Math.PI) * d
    }
    if (!n) return []
    lum /= n
    var best = bins.reduce(function (a, c) { return c.w > a.w ? c : a })
    var hue = best.w > 0 ? (Math.atan2(best.y, best.x) / (2 * Math.PI) + 1) % 1 : 0.1
    // light ink on dark pictures, dark ink on bright ones
    var light = lum < 0.62
    function tone(h, s, dark, bright) { return hex((h + 1) % 1, s, light ? bright : dark) }
    var ink = light ? "#ffffff" : "#18181b"
    var other = hue + 0.5
    return [
        { name: "Match", hour: tone(hue, 0.7, 0.2, 0.86), minute: tone(hue, 0.7, 0.2, 0.86),
          colon: tone(hue, 0.85, 0.35, 0.68), date: tone(hue, 0.5, 0.22, 0.9) },
        { name: "Contrast", hour: ink, minute: tone(other, 0.9, 0.28, 0.76),
          colon: tone(other, 0.9, 0.4, 0.64), date: ink },
        { name: "Duo", hour: tone(hue - 0.09, 0.75, 0.22, 0.82), minute: tone(hue + 0.09, 0.75, 0.22, 0.82),
          colon: tone(other, 0.85, 0.42, 0.66), date: ink },
        { name: "Mono", hour: ink, minute: ink, colon: ink, date: ink }
    ]
}

function hex(h, s, l) {
    function channel(k) {
        var a = s * Math.min(l, 1 - l), x = (k + h * 12) % 12
        var v = Math.round(255 * (l - a * Math.max(-1, Math.min(x - 3, 9 - x, 1))))
        return (v < 16 ? "0" : "") + v.toString(16)
    }
    return "#" + channel(0) + channel(8) + channel(4)
}
