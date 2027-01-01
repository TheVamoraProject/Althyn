import QtQuick
import Qt5Compat.GraphicalEffects

// "Add Widget" sheet: every installed widget (~/Desktop/*.widget) with a live
// preview. Picking one emits picked(); window.qml does the placing.
Item {
    id: root

    property var widgets: []
    // packages already placed on some page
    property var added: []
    // one homescreen grid cell, so previews lay out exactly as when placed
    property real cellW: 90
    property real cellH: 110
    property bool dark: true
    signal picked(var widget)

    readonly property color cCard: dark ? "#27272a" : "#ffffff"
    readonly property color cTile: dark ? "#3f3f46" : "#f4f4f5"
    readonly property color cLine: dark ? "#3f3f46" : "#d4d4d8"
    readonly property color cLabel: dark ? "#f4f4f5" : "#18181b"
    readonly property color cMuted: dark ? "#a1a1aa" : "#71717a"

    function open() { grid.contentY = 0; visible = true }
    function close() { visible = false }

    visible: false
    z: 9000

    // dim + tap outside to close
    Rectangle {
        anchors.fill: parent
        color: "#99000000"
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onClicked: root.close()
            onWheel: function(wheel) { wheel.accepted = true }
        }
    }

    Rectangle {
        id: sheet
        width: Math.min(parent.width - 16, 560)
        height: Math.min(parent.height - 32, 520)
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        radius: 24
        color: root.cCard
        border.color: root.cLine
        // swallow taps so they don't reach the dim layer
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: function(wheel) { wheel.accepted = true } }

        Text {
            id: title
            x: 20; y: 18
            text: "Add Widget"
            color: root.cLabel
            font.pixelSize: 18
            font.weight: Font.DemiBold
        }
        Rectangle {
            anchors.right: parent.right; anchors.rightMargin: 12
            anchors.verticalCenter: title.verticalCenter
            width: 32; height: 32; radius: 16
            color: root.cTile
            Text { anchors.centerIn: parent; text: "✕"; color: root.cLabel; font.pixelSize: 14 }
            MouseArea { anchors.fill: parent; onClicked: root.close() }
        }

        Text {
            anchors.centerIn: parent
            visible: root.widgets.length === 0
            text: "No widgets installed"
            color: root.cMuted
            font.pixelSize: 14
        }

        GridView {
            id: grid
            anchors.fill: parent
            anchors.topMargin: 56
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            anchors.bottomMargin: 12
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            cellWidth: width / Math.max(2, Math.floor(width / 170))
            cellHeight: 178
            model: root.visible ? root.widgets : []

            delegate: Item {
                id: entry
                width: grid.cellWidth
                height: grid.cellHeight
                readonly property var widget: modelData
                readonly property bool isAdded: root.added.indexOf(widget.package) !== -1

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 5
                    radius: 16
                    color: root.cTile
                    opacity: entry.isAdded ? 0.5 : 1

                    Item {
                        id: preview
                        // laid out at its on-screen size, then scaled to fit
                        readonly property real fit: Math.min(1, (parent.width - 20) / width, 100 / height)
                        width: Math.max(52, entry.widget.width * root.cellW - 12)
                        height: Math.max(52, entry.widget.height * root.cellH - 30)
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 10 + (100 - height) / 2
                        scale: fit
                        layer.enabled: entry.widget.vamify
                        layer.smooth: true
                        layer.effect: OpacityMask {
                            maskSource: Rectangle { width: preview.width; height: preview.height; radius: 24 }
                        }
                        Loader { anchors.fill: parent; source: entry.widget.source }
                    }
                    Text {
                        y: 118; x: 8; width: parent.width - 16
                        text: entry.widget.name
                        color: root.cLabel
                        font.pixelSize: 13
                        font.weight: Font.Medium
                        horizontalAlignment: Text.AlignHCenter
                        elide: Text.ElideRight
                    }
                    Text {
                        y: 138; width: parent.width
                        text: entry.isAdded ? "Added" : entry.widget.width + " × " + entry.widget.height
                        color: root.cMuted
                        font.pixelSize: 11
                        horizontalAlignment: Text.AlignHCenter
                    }
                    // on top of the preview, so the widget itself gets no input here
                    MouseArea {
                        anchors.fill: parent
                        enabled: !entry.isAdded
                        onClicked: root.picked(entry.widget)
                    }
                }
            }
        }
    }
}
