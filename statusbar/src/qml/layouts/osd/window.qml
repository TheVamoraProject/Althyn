import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import "../components"
import lib.vamora.althyn

// Volume and brightness indicators: fully rounded pills on the right edge, centred vertically.
// The one that changed last appears at the right edge. If another is already showing, the new one
// goes to its left; when the right one leaves, the others slide over to take its place.
Window {
    id: osd
    width: 150
    height: 232
    // The window exists only while a pill is on screen.
    visible: volumePill.opacity > 0.01 || brightnessPill.opacity > 0.01
    color: "transparent"
    title: "Vamora Indicators"
    // On X11 it is a tooltip-type window: the dock and taskbars skip those, so the indicator
    // never shows up as a running app. (Wayland layer surfaces are not toplevels at all.)
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus | (Qt.platform.pluginName === "xcb" ? Qt.ToolTip : 0)

    // X11 puts it at the right edge, centred vertically. On Wayland it is a layer-shell
    // overlay anchored to the right (centred by the compositor). It takes pointer and touch
    // input (the pills can be dragged) but never keyboard focus.
    x: screen.width - width
    y: Math.round((screen.height - height) / 2)
    LayerShell.Window.scope: "althyn-osd"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorRight
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.exclusionZone: -1

    // Not shown while the quick settings (which have their own sliders) are open.
    property bool suppressed: false

    property bool isDark: true
    property color accent: "#2563eb"

    // What is on screen, rightmost first. Showing a new one appends it, so it lands left of
    // the others; hiding one removes it and the rest move up.
    property var order: []
    function slotOf(kind) { return Math.max(0, order.indexOf(kind)) }
    function isShown(kind) { return order.indexOf(kind) >= 0 }
    function show(kind) {
        console.log("osd: " + kind + " changed (suppressed=" + suppressed + ")")
        if (suppressed) return
        if (!isShown(kind)) order = order.concat([kind]);
        var pill = kind === "volume" ? volumePill : brightnessPill;
        // A pill that is being touched stays until it is let go.
        if (!pill.held) (kind === "volume" ? volumeTimer : brightnessTimer).restart();
    }
    function hide(kind) { order = order.filter(function(k) { return k !== kind }) }

    ThemeManager { id: themeManager }
    OsdFeed { id: feed }

    ThemeWatcher {
        onChanged: {
            osd.isDark = themeManager.refresh()
            osd.accent = String(themeManager.accentColor())
        }
    }

    Component.onCompleted: feed.start()

    // Each indicator leaves on its own timer, so the older one goes first.
    Timer { id: volumeTimer; interval: 1600; onTriggered: osd.hide("volume") }
    Timer { id: brightnessTimer; interval: 1600; onTriggered: osd.hide("brightness") }

    // Dragging sends the level at most ~30 times a second (each one runs a helper process).
    property int wantVolume: -1
    property int wantBrightness: -1
    Timer {
        interval: 33
        repeat: true
        running: volumePill.pressed || brightnessPill.pressed || osd.wantVolume >= 0 || osd.wantBrightness >= 0
        onTriggered: {
            if (osd.wantVolume >= 0) { feed.setVolume(osd.wantVolume); osd.wantVolume = -1 }
            if (osd.wantBrightness >= 0) { feed.setBrightness(osd.wantBrightness); osd.wantBrightness = -1 }
        }
    }

    // --- volume ---
    property int volLevel: 0
    property bool volMuted: false
    property string volKind: "speaker"
    property bool volPrimed: false      // the first reading is the starting point, not news
    property int volVersion: 0

    function volumeIcon() {
        if (volMuted) return "volume-x"
        switch (volKind) {
        case "headphones": return "headphones"
        case "bluetooth": return "bluetooth"
        case "hdmi": return "monitor"
        case "usb": return "usb"
        }
        return volLevel <= 0 ? "volume-x" : (volLevel < 50 ? "volume-1" : "volume-2")
    }

    // --- brightness ---
    property int brightLevel: 0
    property bool brightPrimed: false
    property int brightVersion: 0

    Timer {
        interval: 80
        running: true
        repeat: true
        onTriggered: {
            var v = feed.version()
            if (v > 0 && v !== osd.volVersion) {
                osd.volVersion = v
                var l = feed.level(), m = feed.muted(), k = String(feed.kind())
                var changed = l !== osd.volLevel || m !== osd.volMuted || k !== osd.volKind
                osd.volLevel = l
                osd.volMuted = m
                osd.volKind = k
                if (osd.volPrimed && changed) osd.show("volume")
                osd.volPrimed = true
            }
            var b = feed.brightnessVersion()
            if (b > 0 && b !== osd.brightVersion) {
                osd.brightVersion = b
                var bl = feed.brightness()
                if (bl >= 0) {
                    var bchanged = bl !== osd.brightLevel
                    osd.brightLevel = bl
                    if (osd.brightPrimed && bchanged) osd.show("brightness")
                    osd.brightPrimed = true
                }
            }
        }
    }

    OsdPill {
        id: volumePill
        isDark: osd.isDark
        accent: osd.accent
        hostWidth: osd.width
        hostHeight: osd.height
        shown: osd.isShown("volume")
        slot: osd.slotOf("volume")
        level: osd.volLevel
        dimmed: osd.volMuted
        icon: osd.volumeIcon()
        onLevelRequested: function(l) { osd.wantVolume = l }
        onIconTapped: feed.toggleMute()
        onTouched: if (osd.isShown("volume") && !held) volumeTimer.restart()
        onHeldChanged: { if (held) volumeTimer.stop(); else if (osd.isShown("volume")) volumeTimer.restart() }
    }

    OsdPill {
        id: brightnessPill
        isDark: osd.isDark
        accent: osd.accent
        hostWidth: osd.width
        hostHeight: osd.height
        shown: osd.isShown("brightness")
        slot: osd.slotOf("brightness")
        level: osd.brightLevel
        icon: "sun"
        onLevelRequested: function(l) { osd.wantBrightness = l }
        onTouched: if (osd.isShown("brightness") && !held) brightnessTimer.restart()
        onHeldChanged: { if (held) brightnessTimer.stop(); else if (osd.isShown("brightness")) brightnessTimer.restart() }
    }
}
