import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects

// Small bare icon (no container) pointing at assets/icons/<name>.svg.
// Recolored with ColorOverlay so one SVG set works in light and dark mode,
// exactly like Settings' AppIcon.
Item {
    id: ic
    property string name: ""
    property int iconSize: 16
    property var tint: undefined   // optional colour override

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme

    width: iconSize
    height: iconSize

    Image {
        id: src
        anchors.fill: parent
        source: ic.name.length > 0 ? "../assets/icons/" + ic.name + ".svg" : ""
        fillMode: Image.PreserveAspectFit
        smooth: true
        visible: false
        sourceSize: Qt.size(ic.iconSize * 2, ic.iconSize * 2)
    }

    ColorOverlay {
        anchors.fill: src
        source: src
        color: ic.tint !== undefined ? ic.tint : (ic.dark ? "#e4e4e7" : "#303640")
    }
}
