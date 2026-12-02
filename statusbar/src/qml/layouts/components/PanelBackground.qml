import QtQuick
import Qt5Compat.GraphicalEffects
import lib.vamora.althyn

// Background for popups: solid ("normal"), blurred wallpaper ("blur") or blurred
// and tinted dark/light ("tint"), chosen by VamoraSys appearance.panel_style.
Item {
    id: root
    property bool dark: true
    property real radius: 24
    property color solid
    property color border
    property bool showBorder: true
    property real offsetX: 0
    property real offsetY: 0
    property string style: "tint"
    property color accentColor: "#2563eb"
    readonly property bool glass: style !== "normal"

    ThemeManager { id: theme }
    DeviceInfo { id: device }

    Timer {
        interval: 5000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            root.style = String(theme.panelStyle())
            root.accentColor = String(theme.accentColor())
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: !root.glass
        color: root.solid
        radius: root.radius
    }

    Item {
        anchors.fill: parent
        visible: root.glass
        // Same as the control center: only mask when the corners are actually rounded.
        // An extra effect layer around square glass can render black on some GPUs.
        layer.enabled: root.glass && root.radius > 0.5
        layer.effect: OpacityMask {
            maskSource: Rectangle { width: root.width; height: root.height; radius: root.radius }
        }
        GlassBackdrop {
            anchors.fill: parent
            dark: root.dark
            tinted: root.style === "tint" || root.style === "accent"
            accent: root.style === "accent" ? root.accentColor : "transparent"
            source: "file://" + device.wallpaperPath()
            offsetX: root.offsetX
            offsetY: root.offsetY
        }
    }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        radius: root.radius
        border.width: root.showBorder ? 1 : 0
        border.color: root.glass ? (root.dark ? "#26ffffff" : "#33ffffff") : root.border
    }
}
