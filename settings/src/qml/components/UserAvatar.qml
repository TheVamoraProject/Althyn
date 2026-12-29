import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects

// Circular account picture with an initial fallback. `source` is the file://
// URL from accountsSnapshot (it carries a version query so updates refresh).
Item {
    id: root
    property string source: ""
    property string name: ""
    property string username: ""
    property int size: 40
    property bool ring: false

    readonly property var appWindow: ApplicationWindow.window
    readonly property bool dark: !appWindow || appWindow.darkTheme !== false
    readonly property color accent: appWindow && appWindow.accentColor !== undefined
                                   ? appWindow.accentColor : "#7dd3fc"
    readonly property color fallbackBg: accent
    readonly property color borderDefault: dark ? "#3f3f46" : "#e4e4e7"
    readonly property string initial: {
        var text = String(name || "").trim()
        if (text.length === 0)
            text = String(username || "").trim()
        return text.length > 0 ? text.charAt(0).toUpperCase() : "?"
    }

    width: size
    height: size

    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: root.fallbackBg
        border.width: root.ring ? 2 : 1
        border.color: root.ring ? root.accent
                    : (picture.status === Image.Ready ? root.borderDefault : root.accent)
    }

    Image {
        id: picture
        anchors.fill: parent
        anchors.margins: root.ring ? 4 : 1
        source: root.source
        sourceSize: Qt.size(Math.max(64, root.size * 2), Math.max(64, root.size * 2))
        fillMode: Image.PreserveAspectCrop
        smooth: true
        asynchronous: false
        cache: false
        visible: status === Image.Ready
        layer.enabled: true
        layer.effect: OpacityMask {
            maskSource: Rectangle {
                width: picture.width
                height: picture.height
                radius: width / 2
            }
        }
    }

    Text {
        anchors.centerIn: parent
        visible: picture.status !== Image.Ready
        text: root.initial
        color: "#ffffff"
        font.family: "Instrument Sans"
        font.pixelSize: Math.max(12, Math.round(root.size * 0.4))
        font.weight: Font.DemiBold
    }
}
