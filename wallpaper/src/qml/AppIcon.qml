import QtQuick

// Fake app icon for the showcase (rounded square + initial + label).
Item {
    id: ic
    property string name
    property real hue: 0.6
    property real u: 4
    property color fg: "#0a2f4d"
    property bool labels: true
    property bool show: true
    property int delay: 0
    signal clicked
    width: u * 14; height: u * 14 + (labels ? u * 5 : 0)
    opacity: show ? 1 : 0
    transform: Translate { y: ic.show ? 0 : ic.u * 3; Behavior on y { NumberAnimation { duration: 500; easing.type: Easing.OutCubic } } }
    Behavior on opacity { SequentialAnimation { PauseAnimation { duration: ic.show ? ic.delay : 0 } NumberAnimation { duration: 450 } } }
    Rectangle {
        id: sq
        width: ic.u * 14; height: ic.u * 14; radius: width * 0.2237
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.hsla(ic.hue, 0.6, 0.62, 1) }
            GradientStop { position: 1; color: Qt.hsla((ic.hue + 0.05) % 1, 0.7, 0.4, 1) }
        }
        scale: ma.pressed ? 0.88 : 1
        Behavior on scale { NumberAnimation { duration: 180; easing.type: Easing.OutBack } }
        Text { anchors.centerIn: parent; text: ic.name.charAt(0); color: "white"; font.bold: true; font.pixelSize: ic.u * 6.5; opacity: 0.92 }
    }
    Text { visible: ic.labels; anchors.top: sq.bottom; anchors.topMargin: ic.u * 1.2; anchors.horizontalCenter: sq.horizontalCenter
           text: ic.name; color: ic.fg; font.pixelSize: ic.u * 2.4; font.weight: Font.DemiBold }
    MouseArea { id: ma; anchors.fill: parent; onClicked: ic.clicked() }
}
