import QtQuick
import Qt5Compat.GraphicalEffects

// An app object drawn the way AppTile draws it: rounded, on its backdrop.
Rectangle {
    id: root
    property var app: ({})
    property real size: 52
    property real radiusRaw: 25
    readonly property bool direct: !!app.directRound || !app.iconPath

    width: size
    height: size
    radius: Math.max(1, Math.min(radiusRaw, 100)) / 100 * (size / 2)
    color: app.bgColor || "#ffffff"

    Image {
        id: img
        anchors.centerIn: parent
        width: root.direct ? root.size : root.size * 0.66
        height: width
        sourceSize: Qt.size(128, 128)
        source: root.app.iconPath || "../../assets/icons/unknown.svg"
        fillMode: Image.PreserveAspectFit
        visible: !root.direct
    }
    Rectangle { id: mask; anchors.fill: parent; radius: root.radius; visible: false }
    OpacityMask { anchors.fill: parent; source: img; maskSource: mask; visible: root.direct }
}
