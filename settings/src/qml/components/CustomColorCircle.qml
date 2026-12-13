import QtQuick
import Qt5Compat.GraphicalEffects

// The extra circle after a row of color swatches: opens the advanced picker.
// When `customColor` is set (the current color is not one of the swatches) it
// shows that color with a check, so the user can see their custom pick is active.
Rectangle {
    id: root
    property color customColor: "transparent"
    property bool active: false
    property color ringColor: "#3b82f6"
    signal clicked()
    width: 40; height: 40; radius: width / 2
    border.width: active ? 3 : 0
    border.color: ringColor
    gradient: root.active ? null : rainbow
    color: root.active ? customColor : "transparent"

    Gradient {
        id: rainbow
        orientation: Gradient.Horizontal
        GradientStop { position: 0.0;  color: "#ef4444" }
        GradientStop { position: 0.2;  color: "#f59e0b" }
        GradientStop { position: 0.4;  color: "#22c55e" }
        GradientStop { position: 0.6;  color: "#06b6d4" }
        GradientStop { position: 0.8;  color: "#6366f1" }
        GradientStop { position: 1.0;  color: "#ec4899" }
    }

    Image {
        id: glyph
        anchors.centerIn: parent
        width: root.width * 0.46; height: width
        source: "../assets/icons/sliders-horizontal.svg"
        sourceSize: Qt.size(48, 48)
        visible: false
    }
    ColorOverlay { anchors.fill: glyph; source: glyph; color: "#ffffff"; }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
