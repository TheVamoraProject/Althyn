import QtQuick
import QtQuick.Window
import Qt5Compat.GraphicalEffects

// Blurred, slightly saturated wallpaper. offsetX/Y is this item's position in
// screen coordinates, so two backdrops placed on the same screen line up exactly.
Item {
    id: root
    property bool dark: true
    property bool tinted: true
    property color accent: "transparent"
    property url source
    property real offsetX: 0
    property real offsetY: 0
    clip: true

    // ── Real background blur (the compositor blurs what is behind the window) ──
    // Pass a ThemeManager as `blurApi` to use it. Where the compositor cannot
    // (no protocol, X11 without a blurring compositor, privacy mode) or while
    // `blurActive` is false (e.g. the panel is still sliding in), the blurred
    // wallpaper below is drawn instead, so the panel always looks right.
    property var blurApi: null
    property real cornerRadius: 0
    property bool blurActive: true
    // true while the panel moves/scales: its blur region follows every frame
    property bool animating: false
    property string winName: ""
    property bool blurSupported: false
    readonly property bool real: blurApi !== null && blurSupported && blurActive && visible && width > 0
    property real realAmount: real ? 1 : 0
    Behavior on realAmount { NumberAnimation { duration: 220 } }

    function probe() {
        if (!blurApi) return
        var w = Window.window
        if (!w) return
        if (!w.objectName) w.objectName = "althyn-win-" + Math.floor(Math.random() * 1e9)
        winName = w.objectName
        blurSupported = blurApi.blurSupported(winName)
    }

    // The panel's shape as horizontal strips (a rounded rectangle), in window coordinates.
    function strips() {
        var a = root.mapToItem(null, 0, 0)
        var b = root.mapToItem(null, root.width, root.height)
        var x = a.x, y = a.y, w = b.x - a.x, h = b.y - a.y
        var r = Math.max(0, Math.min(root.cornerRadius * (w / Math.max(1, root.width)), w / 2, h / 2))
        var step = Math.max(1, Math.round(r / 8))
        var out = []
        for (var i = 0; i < r; i += step) {
            var rows = Math.min(step, r - i)
            var dy = r - (i + rows / 2)
            var inset = r - Math.sqrt(Math.max(0, r * r - dy * dy))
            var sx = Math.round(x + inset), sw = Math.round(w - 2 * inset)
            out.push(sx + "," + Math.round(y + i) + "," + sw + "," + Math.ceil(rows))
            out.push(sx + "," + Math.round(y + h - i - rows) + "," + sw + "," + Math.ceil(rows))
        }
        out.push(Math.round(x) + "," + Math.round(y + r) + "," + Math.round(w) + "," + Math.round(h - 2 * r))
        return out.join(";")
    }

    function updateBlur() {
        if (!blurApi || winName === "") return
        blurApi.setBlurBehind(winName, real ? strips() : "")
    }

    onRealChanged: updateBlur()
    onOffsetXChanged: if (animating) updateBlur()
    onOffsetYChanged: if (animating) updateBlur()
    onWidthChanged: if (real) updateBlur()
    onHeightChanged: if (real) updateBlur()
    onCornerRadiusChanged: if (real) updateBlur()
    Component.onDestruction: if (blurApi && winName !== "") blurApi.setBlurBehind(winName, "")
    // The window's native surface may not exist yet when this loads: probe a few times.
    property int probes: 0
    Timer {
        interval: 250
        repeat: true
        running: root.blurApi !== null && !root.blurSupported && root.probes < 12
        onTriggered: { root.probes++; root.probe() }
    }
    Timer {
        // follow a moving/scaling panel
        interval: 16
        repeat: true
        running: root.real && root.animating
        onTriggered: root.updateBlur()
    }
    Component.onCompleted: probe()

    // Everything that depends on dark/tinted/accent fades, so a theme change is not a jump.
    property real tintLightness: tinted ? (dark ? -0.1 : 0.06) : 0
    Behavior on tintLightness { NumberAnimation { duration: 220 } }
    property real tintAmount: tinted ? 1 : 0
    Behavior on tintAmount { NumberAnimation { duration: 220 } }

    Rectangle {
        anchors.fill: parent
        color: root.dark ? "#18181b" : "#fafafa"
        // with real blur only a translucent base stays, the compositor's blur shows through
        opacity: 1 - 0.55 * root.realAmount
        Behavior on color { ColorAnimation { duration: 220 } }
    }

    Image {
        id: wallpaper
        visible: false
        source: root.source
        fillMode: Image.PreserveAspectCrop
        sourceSize.width: 640
        x: -root.offsetX
        y: -root.offsetY
        width: Screen.width
        height: Screen.height
    }

    FastBlur {
        visible: wallpaper.status === Image.Ready && root.realAmount < 1
        opacity: 1 - root.realAmount
        x: wallpaper.x
        y: wallpaper.y
        width: wallpaper.width
        height: wallpaper.height
        source: wallpaper
        radius: 48
        transparentBorder: false
        layer.enabled: true
        layer.effect: HueSaturation {
            saturation: 0.4
            lightness: root.tintLightness
        }
    }

    Rectangle {
        visible: root.tintAmount > 0
        opacity: root.tintAmount
        anchors.fill: parent
        color: root.dark ? "#33000000" : "#33ffffff"
        Behavior on color { ColorAnimation { duration: 220 } }
    }

    Rectangle {
        property real amount: root.accent.a > 0 ? 1 : 0
        Behavior on amount { NumberAnimation { duration: 220 } }
        visible: root.tinted && amount > 0
        opacity: amount
        anchors.fill: parent
        color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, root.dark ? 0.32 : 0.26)
        Behavior on color { ColorAnimation { duration: 220 } }
    }
}
