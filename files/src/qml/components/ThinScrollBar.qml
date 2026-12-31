import QtQuick
import QtQuick.Controls

ScrollBar {
    id: sb
    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    policy: ScrollBar.AsNeeded
    implicitWidth: 10
    minimumSize: 0.08
    contentItem: Rectangle {
        implicitWidth: 6
        radius: 3
        color: sb.dark ? "#71717a" : "#a1a1aa"
        opacity: sb.pressed ? 0.9 : (sb.hovered || sb.active ? 0.65 : 0.0)
        Behavior on opacity { NumberAnimation { duration: 150 } }
    }
    background: Item {}
}
