import QtQuick
import QtQuick.Controls

// Icon in a rounded card box, used in list rows / empty states.
Rectangle {
    id: g
    property string glyph: ""
    property var tint: undefined
    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme

    width: 36; height: 36; radius: 10
    color: dark ? "#27272a" : "#f4f4f5"

    AppIcon {
        anchors.centerIn: parent
        name: g.glyph
        iconSize: Math.round(g.width * 0.44)
        tint: g.tint
    }
}
