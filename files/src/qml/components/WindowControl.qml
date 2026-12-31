import QtQuick
import QtQuick.Controls

// Window button with the shared Vamora icon set, identical to Settings' chrome.
Rectangle {
    id: ctl
    property string iconName: ""
    property string accessibleName: ""
    property bool danger: false
    signal activated()

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property bool hot: hoverArea.containsMouse
    readonly property color iconColor: ctl.danger && ctl.hot ? "#ffffff" : (ctl.dark ? "#f4f4f5" : "#18181b")

    width: 28
    height: 28
    radius: 14
    color: ctl.hot ? (ctl.danger ? "#e81123" : (ctl.dark ? "#3f3f46" : "#e4e4e7")) : "transparent"
    scale: hoverArea.pressed ? 0.88 : 1
    Accessible.role: Accessible.Button
    Accessible.name: ctl.accessibleName.length > 0 ? ctl.accessibleName : ctl.iconName
    Behavior on color { ColorAnimation { duration: 120 } }
    Behavior on scale { NumberAnimation { duration: 90; easing.type: Easing.OutCubic } }

    AppIcon {
        anchors.centerIn: parent
        name: ctl.iconName
        iconSize: 20
        tint: ctl.iconColor
    }

    MouseArea {
        id: hoverArea
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: ctl.activated()
    }
}
