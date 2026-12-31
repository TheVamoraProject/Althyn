import QtQuick
import QtQuick.Controls

// VamoraUI button: always a pill. kind: "primary" (inverted zinc),
// "secondary" (zinc), "danger" (zinc + red text). Press scales to 95%.
Rectangle {
    id: pb
    property string text: ""
    property string kind: "secondary"
    property string icon: ""
    signal clicked()

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property color base: kind === "primary" ? (dark ? "#f4f4f5" : "#18181b")
                                                      : (dark ? "#27272a" : "#f4f4f5")
    readonly property color fg: kind === "primary" ? (dark ? "#18181b" : "#fafafa")
                              : kind === "danger" ? "#ef4444"
                              : (dark ? "#f4f4f5" : "#18181b")

    implicitWidth: row.implicitWidth + 40
    height: 40
    radius: height / 2
    opacity: enabled ? (kind === "primary" && ma.containsMouse ? 0.88 : 1) : 0.4
    scale: ma.pressed ? 0.95 : 1
    Behavior on scale { NumberAnimation { duration: 90 } }
    color: kind !== "primary" && ma.containsMouse ? (dark ? "#3f3f46" : "#e4e4e7") : base
    Behavior on color { ColorAnimation { duration: 100 } }
    border.width: kind === "primary" ? 0 : 1
    border.color: dark ? "#3f3f46" : "#e4e4e7"

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 4
        AppIcon {
            visible: pb.icon.length > 0
            name: pb.icon
            iconSize: 16
            tint: pb.fg
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            text: pb.text
            color: pb.fg
            font { pixelSize: 13; weight: Font.DemiBold }
            anchors.verticalCenter: parent.verticalCenter
        }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: pb.clicked()
    }
}
