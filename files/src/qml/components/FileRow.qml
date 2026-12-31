import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// One row of the list view (AppsPage row style: 58px, 40px glyph box).
Rectangle {
    id: row
    property var entry: null
    property int rowIndex: 0
    property bool selected: false
    property bool cut: false
    property bool wide: true          // show size + modified columns
    property bool showLocation: false // search results: show parent folder

    signal clicked(int modifiers)
    signal activated()
    signal menuRequested(real sx, real sy)
    property string dragData: ""
    property bool dropTarget: false
    signal dragPrepare()
    signal dropped(var urls, int action)

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme
    readonly property color accent: win && win.accentColor !== undefined ? win.accentColor : "#7dd3fc"

    height: 58
    radius: 16
    opacity: cut ? 0.5 : (entry && entry.isHidden ? 0.6 : 1)
    border.width: dropTarget ? 2 : 0
    border.color: accent
    color: dropTarget ? Qt.rgba(accent.r, accent.g, accent.b, 0.22) : selected ? Qt.rgba(accent.r, accent.g, accent.b, 0.16)
                    : (ma.containsMouse ? (dark ? "#27272a" : "#f4f4f5") : "transparent")
    Behavior on color { ColorAnimation { duration: 90 } }

    readonly property string subtitle: {
        if (!entry || !win) return ""
        if (showLocation) return win.prettyDir(entry.dir)
        if (wide) return win.kindLabel(entry)
        var tail = entry.isDir ? (entry.items >= 0 ? win.itemWord(entry.items) : "Folder") : win.formatSize(entry.size)
        return win.formatDate(entry.modified) + "  |  " + tail
    }

    RowLayout {
        anchors { fill: parent; leftMargin: 12; rightMargin: 16 }
        spacing: 12

        FileGlyph { entry: row.entry; box: 40; thumbnails: true }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            Text {
                Layout.fillWidth: true
                text: row.entry ? row.entry.name : ""
                color: row.dark ? "#f4f4f5" : "#18181b"
                font { pixelSize: 13; weight: Font.Medium }
                elide: Text.ElideMiddle
            }
            Text {
                Layout.fillWidth: true
                text: row.subtitle
                color: row.dark ? "#a1a1aa" : "#71717a"
                font.pixelSize: 11
                elide: Text.ElideMiddle
            }
        }

        Text {
            visible: row.wide
            Layout.preferredWidth: 84
            horizontalAlignment: Text.AlignRight
            text: row.entry && !row.entry.isDir && row.win ? row.win.formatSize(row.entry.size) : "—"
            color: row.dark ? "#a1a1aa" : "#71717a"
            font.pixelSize: 12
        }
        Text {
            visible: row.wide
            Layout.preferredWidth: 130
            horizontalAlignment: Text.AlignRight
            text: row.entry && row.win ? row.win.formatDate(row.entry.modified) : ""
            color: row.dark ? "#a1a1aa" : "#71717a"
            font.pixelSize: 12
        }
        AppIcon {
            visible: !row.wide && row.entry !== null && row.entry.isDir
            name: "chevron-right"; iconSize: 16; opacity: 0.55
        }
    }


    // ── drag source (text/uri-list, so other apps can receive it too) ──
    Item {
        id: ghost
        width: 1; height: 1
        Drag.active: dragHandler.active
        Drag.dragType: Drag.Automatic
        Drag.supportedActions: Qt.CopyAction | Qt.MoveAction
        Drag.proposedAction: Qt.MoveAction
        Drag.mimeData: ({ "text/uri-list": row.dragData })
        Drag.imageSource: row.win ? row.win.dragImageUrl : ""
        Drag.hotSpot.x: 16
        Drag.hotSpot.y: 16
    }
    DragHandler {
        id: dragHandler
        target: null
        acceptedButtons: Qt.LeftButton
        enabled: !!(row.win && !row.win.isMobile)
        dragThreshold: 6
    }
    // ── drop target (folders only) ──
    DropArea {
        anchors.fill: parent
        enabled: !!(row.entry && row.entry.isDir && row.win && row.win.dropEnabled)
        onEntered: function(drag) {
            drag.accepted = drag.hasUrls && row.win.dropAllowed(row.entry.path, drag.urls)
            row.dropTarget = drag.accepted
        }
        onExited: row.dropTarget = false
        onDropped: function(drop) {
            row.dropTarget = false
            drop.acceptProposedAction()
            row.dropped(drop.urls, drop.proposedAction)
        }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.PointingHandCursor
        onPressed: function(mouse) { if (mouse.button === Qt.LeftButton) row.dragPrepare() }
        onClicked: function(mouse) {
            if (mouse.button === Qt.RightButton) {
                var p = row.mapToItem(null, mouse.x, mouse.y)
                row.menuRequested(p.x, p.y)
            } else {
                row.clicked(mouse.modifiers)
            }
        }
        onDoubleClicked: function(mouse) { if (mouse.button === Qt.LeftButton) row.activated() }
        onPressAndHold: function(mouse) {
            var p = row.mapToItem(null, mouse.x, mouse.y)
            row.menuRequested(p.x, p.y)
        }
    }
}
