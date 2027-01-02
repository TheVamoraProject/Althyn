.pragma library
// Pure grid/folder/stack logic, no QML. Tested by home/tests/layout.test.js.

function key(it) { return it.type + ":" + (it.id || it.package || it.path || "") }

function overlaps(a, x, y, w, h) {
    return !(x + w <= a.x || a.x + a.width <= x || y + h <= a.y || a.y + a.height <= y)
}

function canPlace(items, x, y, w, h, cols, rows, ignore) {
    if (x < 0 || y < 0 || x + w > cols || y + h > rows) return false
    return items.every(function (i) { return i === ignore || !overlaps(i, x, y, w, h) })
}

// Free w×h spot closest to (col,row), or null.
function nearestFree(items, col, row, w, h, cols, rows) {
    var best = null, bestDist = 1e9
    for (var y = 0; y <= rows - h; y++) for (var x = 0; x <= cols - w; x++) {
        var d = (x - col) * (x - col) + (y - row) * (y - row)
        if (d < bestDist && canPlace(items, x, y, w, h, cols, rows)) { bestDist = d; best = { x: x, y: y } }
    }
    return best
}

// First free spot on any page, appending a page when all are full.
function findFree(pages, w, h, cols, rows) {
    for (var p = 0; p < pages.length; p++)
        for (var y = 0; y <= rows - h; y++)
            for (var x = 0; x <= cols - w; x++)
                if (canPlace(pages[p], x, y, w, h, cols, rows)) return { page: p, x: x, y: y }
    if (pages.length >= 100) return null
    pages.push([])
    return { page: pages.length - 1, x: 0, y: 0 }
}

// The item under a point given in cell units (1.5 = middle of the second column).
// `inner` is true when the point is in its central part, which means "put it in".
function itemAt(items, cx, cy) {
    for (var i = 0; i < items.length; i++) {
        var it = items[i]
        if (cx < it.x || cy < it.y || cx >= it.x + it.width || cy >= it.y + it.height) continue
        var fx = (cx - it.x) / it.width, fy = (cy - it.y) / it.height
        return { item: it, inner: fx > 0.22 && fx < 0.78 && fy > 0.22 && fy < 0.78 }
    }
    return null
}

function isWidget(it) { return it.type === "widget" || it.type === "stack" }

function canMerge(src, dst) {
    if (src.type === "app") return dst.type === "app" || dst.type === "appfolder"
    return isWidget(src) && isWidget(dst)
}

// `src` dropped into `dst`: the folder / stack that takes dst's place.
function merge(src, dst, id) {
    var r = { x: dst.x, y: dst.y, width: dst.width, height: dst.height, page: dst.page }
    if (src.type === "app") {
        r.type = "appfolder"
        r.id = dst.type === "appfolder" ? dst.id : id
        r.name = dst.type === "appfolder" ? dst.name : "Folder"
        r.apps = (dst.type === "appfolder" ? dst.apps : [dst.id]).concat([src.id])
    } else {
        var have = dst.type === "stack" ? dst.packages : [dst.package]
        var add = src.type === "stack" ? src.packages : [src.package]
        r.type = "stack"
        r.id = dst.type === "stack" ? dst.id : id
        r.packages = have.concat(add)
        r.current = have.length       // show what was just dropped on it
    }
    return r
}

// Drops members that no longer exist. A folder / stack with one member left
// turns back into that member; with none it disappears (null).
function normalize(it, hasApp, hasWidget) {
    if (it.type !== "appfolder" && it.type !== "stack") return it
    var folder = it.type === "appfolder"
    var list = (folder ? it.apps : it.packages).filter(folder ? hasApp : hasWidget)
    if (list.length === 0) return null
    if (list.length === 1) {
        var one = { x: it.x, y: it.y, width: it.width, height: it.height, page: it.page }
        one.type = folder ? "app" : "widget"
        if (folder) one.id = list[0]; else one.package = list[0]
        return one
    }
    if (folder) it.apps = list
    else { it.packages = list; it.current = Math.max(0, Math.min(list.length - 1, it.current || 0)) }
    return it
}

// Re-places every saved item when homescreen.grid changes, keeping folders and stacks.
function reflow(pages, cols, rows) {
    var out = [[]]
    pages.forEach(function (p) {
        (p.items || []).forEach(function (it) {
            var c = Object.assign({}, it, { width: Math.min(it.width || 1, cols), height: Math.min(it.height || 1, rows) })
            var s = findFree(out, c.width, c.height, cols, rows)
            if (!s) return
            c.x = s.x; c.y = s.y; c.page = s.page
            out[s.page].push(c)
        })
    })
    return out
}

// A damped spring (damping ratio, response in seconds) from 0 to 1 as an
// Easing.BezierSpline, so any NumberAnimation can play it.
function spring(damping, response) {
    var w = 2 * Math.PI / response
    function at(t) {
        if (damping >= 1) return { p: 1 - (1 + w * t) * Math.exp(-w * t), v: w * w * t * Math.exp(-w * t) }
        var wd = w * Math.sqrt(1 - damping * damping), e = Math.exp(-damping * w * t)
        return { p: 1 - e * (Math.cos(wd * t) + damping * w / wd * Math.sin(wd * t)), v: e * w * w / wd * Math.sin(wd * t) }
    }
    var end = response * 3
    while (end > response / 2 && Math.abs(1 - at(end - 0.005).p) < 0.004) end -= 0.005
    var n = 9, dt = end / n, curve = []    // Qt overflows its buffers past 10 segments
    for (var i = 0; i < n; i++) {
        var a = at(i * dt), b = at((i + 1) * dt), last = i === n - 1
        var bp = last ? 1 : b.p, bv = last ? 0 : b.v
        curve.push((i + 1 / 3) / n, a.p + a.v * dt / 3, (i + 2 / 3) / n, bp - bv * dt / 3, last ? 1 : (i + 1) / n, bp)
    }
    return { duration: Math.round(end * 1000), curve: curve }
}

// Where the items under a w×h landing spot move to so it can be taken:
// {key: {x, y}}, or null when there is no room. `self` is the dragged item.
function displace(items, col, row, w, h, self, cols, rows) {
    var rest = items.filter(function (i) { return key(i) !== self })
    var landing = { x: col, y: row, width: w, height: h }
    var taken = [landing].concat(rest.filter(function (i) { return !overlaps(i, col, row, w, h) }))
    var moves = {}
    var under = rest.filter(function (i) { return overlaps(i, col, row, w, h) })
    for (var n = 0; n < under.length; n++) {
        var it = under[n], s = nearestFree(taken, it.x, it.y, it.width, it.height, cols, rows)
        if (!s) return null
        moves[key(it)] = s
        taken.push({ x: s.x, y: s.y, width: it.width, height: it.height })
    }
    return moves
}
