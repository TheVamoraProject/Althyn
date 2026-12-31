import QtQuick
import QtQuick.Controls

// Round toolbar button in the search-pill family (42px, bgCard, 1px border).
Rectangle {
    id: btn
    property string icon: ""
    property bool active: false
    property int iconSize: 16
    signal clicked()

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property color accent: win && win.accentColor !== undefined ? win.accentColor : "#7dd3fc"

    width: 42; height: 42; radius: width / 2
    opacity: enabled ? 1 : 0.38
    scale: hover.pressed ? 0.95 : 1
    Behavior on scale { NumberAnimation { duration: 90 } }
    color: active ? Qt.rgba(accent.r, accent.g, accent.b, 0.18)
                  : (hover.containsMouse ? (dark ? "#3f3f46" : "#e4e4e7") : (dark ? "#27272a" : "#f4f4f5"))
    border.width: 1
    border.color: active ? accent : (dark ? "#27272a" : "#e4e4e7")
    Behavior on color { ColorAnimation { duration: 100 } }

    AppIcon {
        anchors.centerIn: parent
        name: btn.icon
        iconSize: btn.iconSize
        tint: btn.active ? btn.accent : undefined
    }

    MouseArea {
        id: hover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: btn.clicked()
    }
}
