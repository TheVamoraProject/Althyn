import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects

// VamoraUI "frosted glass": backdrop blur over translucent zinc, 1px border,
// soft shadow. Blurs whatever is rendered in `backdrop` underneath it.
Item {
    id: g
    property Item backdrop: null
    property real cornerRadius: height / 2
    property real blurRadius: 28
    property real glassOpacity: 0.6
    property bool shadowEnabled: true

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    property rect srcRect: Qt.rect(0, 0, 1, 1)

    function sync() {
        if (!backdrop || width < 1 || height < 1) return
        var p = g.mapToItem(backdrop, 0, 0)
        srcRect = Qt.rect(p.x, p.y, width, height)
    }
    onXChanged: sync()
    onYChanged: sync()
    onWidthChanged: sync()
    onHeightChanged: sync()
    onVisibleChanged: Qt.callLater(sync)
    Component.onCompleted: Qt.callLater(sync)

    Rectangle {
        id: shadowSrc
        anchors.fill: parent
        radius: g.cornerRadius
        color: "#000000"
        visible: false
    }
    DropShadow {
        visible: g.shadowEnabled
        anchors.fill: shadowSrc
        source: shadowSrc
        radius: 24; samples: 33
        verticalOffset: 8
        color: g.dark ? "#66000000" : "#26000000"
        cached: true
    }

    Item {
        anchors.fill: parent
        layer.enabled: true
        layer.effect: OpacityMask {
            maskSource: Rectangle { width: g.width; height: g.height; radius: g.cornerRadius }
        }
        ShaderEffectSource {
            id: ses
            anchors.fill: parent
            sourceItem: g.backdrop
            sourceRect: g.srcRect
            live: true
            visible: false
        }
        FastBlur {
            anchors.fill: parent
            source: ses
            radius: g.blurRadius
        }
        Rectangle {
            anchors.fill: parent
            color: g.dark ? Qt.rgba(0.094, 0.094, 0.106, g.glassOpacity)
                          : Qt.rgba(1, 1, 1, g.glassOpacity)
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: g.cornerRadius
        color: "transparent"
        border.width: 1
        border.color: g.dark ? Qt.rgba(1, 1, 1, 0.10) : Qt.rgba(0, 0, 0, 0.08)
    }
}
