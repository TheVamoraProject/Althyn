import QtQuick

// Smooth, Firefox-like scrolling for a Flickable or ScrollView.
//
// Put `SmoothScroll { target: ... }` inside the Flickable/ScrollView, with the
// Flickable (for a ScrollView: its `contentItem`) as the target. It takes over
// mouse-wheel and two-finger trackpad scrolling:
//   - trackpad movement is scaled up a little so it is not sluggish,
//   - letting go glides to a stop (Linux sends no momentum of its own),
//   - pulling past the top or bottom stretches the page like a rubber band
//     and springs back, instead of stopping dead.
// Touch dragging and the scrollbar stay with the Flickable.
// A plain object, not an Item, so it never counts as content of a ScrollView.
QtObject {
    id: root

    // Tuning
    property real gain: 1.6            // trackpad pixels -> scrolled pixels
    property real notchPixels: 110     // distance of one mouse-wheel notch
    property real friction: 4.5        // glide decay per second (higher = stops sooner)
    property real stiffness: 260       // spring pulling an overscrolled page back
    property real damping: 32          // ~ 2 * sqrt(stiffness): no wobble
    property real stretch: 0.28        // most the page can stretch, as a fraction of the view

    property Item target: null
    readonly property Item flick: target

    // Virtual, unclamped position and its speed (px/s).
    property real pos: 0
    property real vel: 0
    property double lastWheel: 0

    readonly property real minY: flick ? flick.originY - flick.topMargin : 0
    readonly property real maxY: flick
        ? Math.max(minY, flick.originY + flick.contentHeight + flick.bottomMargin - flick.height)
        : 0
    readonly property real limit: flick ? Math.max(40, flick.height * stretch) : 100

    // How far the page is visibly stretched for a virtual overshoot `d`.
    // Starts 1:1 and levels off at `limit`.
    function rubber(d) {
        return d / (1 + d / limit)
    }

    function apply() {
        var y = pos
        if (pos < minY)
            y = minY - rubber(minY - pos)
        else if (pos > maxY)
            y = maxY + rubber(pos - maxY)
        flick.contentY = y
    }

    function overshoot() {
        return pos < minY ? pos - minY : (pos > maxY ? pos - maxY : 0)
    }

    function begin() {
        // Pick up wherever the page is now (scrollbar drag, content change...).
        if (!glide.running) {
            var y = flick.contentY
            pos = y < minY ? minY - (limit * (minY - y)) / (limit - (minY - y)) // undo rubber()
                           : (y > maxY ? maxY + (limit * (y - maxY)) / (limit - (y - maxY)) : y)
            if (!isFinite(pos))
                pos = y
            vel = 0
        }
    }

    // The wheel handler is created on the target once it is known, so it has a parent from the start.
    property Component wheelComponent: Component {
        WheelHandler {
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            // Without this the Flickable would also scroll and the two would add up.
            blocking: true

            onWheel: function(event) {
                if (!root.flick || root.maxY <= root.minY) {
                    event.accepted = false
                    return
                }
                if (root.flick.dragging)
                    return

                root.begin()

                var now = Date.now()
                var dt = (now - root.lastWheel) / 1000
                root.lastWheel = now

                if (event.pixelDelta.y !== 0) {
                    // Trackpad: follow the fingers, remember how fast they moved.
                    var dy = -event.pixelDelta.y * root.gain
                    var out = root.overshoot()
                    // Pulling further past an edge gets harder and harder.
                    if (out !== 0 && (out < 0) === (dy < 0))
                        dy /= (1 + 2.5 * Math.abs(out) / root.limit)
                    root.pos += dy
                    var lo = root.minY - root.limit * 3
                    var hi = root.maxY + root.limit * 3
                    root.pos = Math.max(lo, Math.min(hi, root.pos))

                    var inst = (dt > 0.002 && dt < 0.12) ? dy / dt : dy / 0.016
                    root.vel = Math.max(-7000, Math.min(7000, root.vel * 0.4 + inst * 0.6))
                    root.apply()
                } else {
                    // Mouse wheel: each notch is an impulse that glides a fixed distance.
                    var notch = -event.angleDelta.y / 120
                    root.vel = Math.max(-7000, Math.min(7000, root.vel + notch * root.notchPixels * root.friction))
                    root.lastWheel = 0
                }
                glide.start()
            }
        }
    }

    property WheelHandler wheel: null

    function attach() {
        if (wheel) {
            wheel.destroy()
            wheel = null
        }
        if (target)
            wheel = wheelComponent.createObject(target)
    }

    onTargetChanged: attach()
    Component.onCompleted: if (!wheel) attach()

    property QtObject glideAnimation: FrameAnimation {
        id: glide

        onTriggered: {
            if (!root.flick || root.flick.dragging) {
                stop()
                return
            }
            // Fingers still moving: they drive the page.
            if (Date.now() - root.lastWheel < 55)
                return

            var dt = Math.min(frameTime, 0.05)
            var out = root.overshoot()

            if (out !== 0) {
                // Spring back to the edge.
                var a = -root.stiffness * out - root.damping * root.vel
                root.vel += a * dt
                root.pos += root.vel * dt
                if (Math.abs(root.overshoot()) < 0.3 && Math.abs(root.vel) < 8) {
                    root.pos = Math.max(root.minY, Math.min(root.maxY, root.pos))
                    root.vel = 0
                    root.apply()
                    stop()
                    return
                }
            } else {
                root.vel *= Math.exp(-root.friction * dt)
                root.pos += root.vel * dt
                if (Math.abs(root.vel) < 6) {
                    root.vel = 0
                    root.apply()
                    stop()
                    return
                }
            }
            root.apply()
        }
    }
}
