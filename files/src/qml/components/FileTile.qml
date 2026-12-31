import QtQuick
import QtQuick.Controls

// One cell of the grid view.
Item {
    id: tile
    property var entry: null
    property int tileSize: 120
    property bool selected: false
    property bool cut: false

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

    Rectangle {
        anchors { fill: parent; margins: 4 }
        radius: 16
        opacity: tile.cut ? 0.5 : (tile.entry && tile.entry.isHidden ? 0.6 : 1)
        border.width: tile.dropTarget ? 2 : 0
        border.color: tile.accent
        color: tile.dropTarget ? Qt.rgba(tile.accent.r, tile.accent.g, tile.accent.b, 0.22) : tile.selected ? Qt.rgba(tile.accent.r, tile.accent.g, tile.accent.b, 0.16)
                             : (ma.containsMouse ? (tile.dark ? "#27272a" : "#f4f4f5") : "transparent")
        Behavior on color { ColorAnimation { duration: 90 } }

        FileGlyph {
            id: glyph
            entry: tile.entry
            box: Math.round(tile.tileSize * 0.6)
            thumbnails: true
            anchors { top: parent.top; topMargin: 10; horizontalCenter: parent.horizontalCenter }
        }
        Text {
            anchors { top: glyph.bottom; topMargin: 8; left: parent.left; right: parent.right; leftMargin: 6; rightMargin: 6 }
            text: tile.entry ? tile.entry.name : ""
            color: tile.dark ? "#f4f4f5" : "#18181b"
            font { pixelSize: 12; weight: Font.Medium }
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WrapAnywhere
            maximumLineCount: 2
            elide: Text.ElideRight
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
        Drag.mimeData: ({ "text/uri-list": tile.dragData })
        Drag.imageSource: tile.win ? tile.win.dragImageUrl : ""
        Drag.hotSpot.x: 16
        Drag.hotSpot.y: 16
    }
    DragHandler {
        id: dragHandler
        target: null
        acceptedButtons: Qt.LeftButton
        enabled: !!(tile.win && !tile.win.isMobile)
        dragThreshold: 6
    }
    // ── drop target (folders only) ──
    DropArea {
        anchors.fill: parent
        enabled: !!(tile.entry && tile.entry.isDir && tile.win && tile.win.dropEnabled)
        onEntered: function(drag) {
            drag.accepted = drag.hasUrls && tile.win.dropAllowed(tile.entry.path, drag.urls)
            tile.dropTarget = drag.accepted
        }
        onExited: tile.dropTarget = false
        onDropped: function(drop) {
            tile.dropTarget = false
            drop.acceptProposedAction()
            tile.dropped(drop.urls, drop.proposedAction)
        }
    }

    MouseArea {
        id: ma
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        cursorShape: Qt.PointingHandCursor
        onPressed: function(mouse) { if (mouse.button === Qt.LeftButton) tile.dragPrepare() }
        onClicked: function(mouse) {
            if (mouse.button === Qt.RightButton) {
                var p = tile.mapToItem(null, mouse.x, mouse.y)
                tile.menuRequested(p.x, p.y)
            } else {
                tile.clicked(mouse.modifiers)
            }
        }
        onDoubleClicked: function(mouse) { if (mouse.button === Qt.LeftButton) tile.activated() }
        onPressAndHold: function(mouse) {
            var p = tile.mapToItem(null, mouse.x, mouse.y)
            tile.menuRequested(p.x, p.y)
        }
    }
}
