import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// One drive / USB stick / partition in the sidebar: label, free space bar,
// eject button, drop target (mounted drives only).
Rectangle {
    id: dr
    property var device: null
    property bool active: false
    property bool dropOn: false
    signal opened()
    signal ejectClicked()
    signal menuRequested(real sx, real sy)
    signal dropped(var urls, int action)

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property color accent: win && win.accentColor !== undefined ? win.accentColor : "#7dd3fc"
    readonly property bool mounted: device !== null && device.mounted === true
    readonly property real usedFrac: device && device.size > 0 ? Math.max(0, Math.min(1, (device.size - device.free) / device.size)) : 0
    readonly property bool canEject: device !== null && (device.removable === true || mounted)

    height: 64
    radius: 16
    border.width: dropOn ? 2 : 0
    border.color: accent
    color: dropOn ? Qt.rgba(accent.r, accent.g, accent.b, 0.2)
                  : active ? (dark ? "#27272a" : "#f4f4f5")
                  : (ma.containsMouse ? (dark ? "#27272a" : "#f4f4f5") : "transparent")
    Behavior on color { ColorAnimation { duration: 90 } }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.PointingHandCursor
        onClicked: function(mouse) {
            if (mouse.button === Qt.RightButton) {
                var p = dr.mapToItem(null, mouse.x, mouse.y)
                dr.menuRequested(p.x, p.y)
            } else dr.opened()
        }
        onPressAndHold: function(mouse) {
            var p = dr.mapToItem(null, mouse.x, mouse.y)
            dr.menuRequested(p.x, p.y)
        }
    }

    RowLayout {
        anchors { fill: parent; leftMargin: 10; rightMargin: 8 }
        spacing: 12
        IconGlyph {
            glyph: dr.device ? dr.device.icon : "hard-drive"
            tint: dr.active ? dr.accent : undefined
            color: dr.active ? (dr.dark ? "#3f3f46" : "#e4e4e7") : (dr.dark ? "#27272a" : "#f4f4f5")
            opacity: dr.mounted ? 1 : 0.6
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3
            Text {
                Layout.fillWidth: true
                text: dr.device ? dr.device.name : ""
                color: dr.dark ? "#f4f4f5" : "#18181b"
                font { pixelSize: 13; weight: dr.active ? Font.DemiBold : Font.Medium }
                elide: Text.ElideRight
            }
            Text {
                Layout.fillWidth: true
                text: !dr.device ? "" : dr.mounted
                      ? dr.win.formatSize(dr.device.free) + " free of " + dr.win.formatSize(dr.device.size)
                      : "Not mounted · " + dr.win.formatSize(dr.device.size)
                color: dr.dark ? "#a1a1aa" : "#71717a"
                font.pixelSize: 11
                elide: Text.ElideRight
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 4
                radius: 2
                visible: dr.mounted && dr.device.size > 0
                color: dr.dark ? "#27272a" : "#e4e4e7"
                Rectangle {
                    width: Math.max(dr.usedFrac > 0 ? 4 : 0, parent.width * dr.usedFrac)
                    height: parent.height; radius: 2
                    color: dr.usedFrac > 0.9 ? "#ef4444" : dr.accent
                }
            }
        }
        Rectangle {
            visible: dr.canEject
            Layout.preferredWidth: 30; Layout.preferredHeight: 30
            radius: 15
            color: ejectMa.containsMouse ? (dr.dark ? "#3f3f46" : "#e4e4e7") : "transparent"
            AppIcon { anchors.centerIn: parent; name: "eject"; iconSize: 15; opacity: ejectMa.containsMouse ? 1 : 0.7 }
            MouseArea {
                id: ejectMa
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: dr.ejectClicked()
            }
        }
    }

    DropArea {
        anchors.fill: parent
        enabled: !!(dr.mounted && dr.win && dr.win.dropEnabled)
        onEntered: function(drag) {
            drag.accepted = drag.hasUrls && dr.win.dropAllowed(dr.device.mountpoint, drag.urls)
            dr.dropOn = drag.accepted
        }
        onExited: dr.dropOn = false
        onDropped: function(drop) {
            dr.dropOn = false
            drop.acceptProposedAction()
            dr.dropped(drop.urls, drop.proposedAction)
        }
    }
}
