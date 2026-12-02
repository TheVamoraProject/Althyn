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

    Rectangle {
        anchors.fill: parent
        color: root.dark ? "#18181b" : "#fafafa"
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
        visible: wallpaper.status === Image.Ready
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
            lightness: root.tinted ? (root.dark ? -0.1 : 0.06) : 0
        }
    }

    Rectangle {
        visible: root.tinted
        anchors.fill: parent
        color: root.dark ? "#33000000" : "#33ffffff"
    }

    Rectangle {
        visible: root.tinted && root.accent.a > 0
        anchors.fill: parent
        color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, root.dark ? 0.32 : 0.26)
    }
}
