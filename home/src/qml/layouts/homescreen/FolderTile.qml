import QtQuick
import QtQuick.Window
import lib.vamora.althyn

// An app folder on the grid. At 1x1 it is an icon-sized plate with previews.
// Resized bigger, its apps are large enough to launch straight from the plate;
// when they do not all fit, the last slot is a cluster that opens the folder.
Item {
    id: tile

    property var members: []          // app objects, see window.buildPages
    property string name: "Folder"
    property int spanW: 1
    property int spanH: 1
    property real iconCornerRadiusRaw: 25
    property color textColor: "#f4f4f5"
    // Label size in px; HomePage scales this with accessibility.large_text.
    property real labelSize: 12
    property bool dark: true
    // Dark label over a bright wallpaper, as AppTile does.
    property bool darkLabel: false
    function updateLabelColor() {
        var w = tile.Window.window
        if (!w || !tile.visible || tile.width <= 0) return
        var p = tile.mapToItem(null, 0, tile.height - 20)
        var l = wallLuma.luminance(Math.round(p.x), Math.round(p.y), Math.round(tile.width), 20, w.width, w.height)
        if (l < 0) return
        tile.darkLabel = tile.darkLabel ? l > 0.44 : l > 0.5
    }
    WallLuma { id: wallLuma }
    Timer { interval: 350; repeat: true; running: tile.visible; triggeredOnStart: true; onTriggered: tile.updateLabelColor() }

    readonly property bool big: spanW > 1 || spanH > 1
    readonly property int perSide: members.length > 4 ? 3 : 2
    readonly property int bigCols: Math.max(2, Math.round(plate.width / 92))
    readonly property int bigRows: Math.max(2, Math.round(plate.height / 92))
    readonly property bool overflow: big && members.length > bigCols * bigRows
    readonly property int shown: overflow ? bigCols * bigRows - 1 : Math.min(members.length, big ? bigCols * bigRows : 9)

    property var iconItem: plate
    // Window rectangles the open folder grows from: the plate, and each member
    // that has a preview (null for the ones hidden behind the overflow).
    function sourceRects() {
        function rectOf(item) { var p = item.mapToItem(null, 0, 0); return Qt.rect(p.x, p.y, item.width, item.height) }
        var icons = []
        var rep = big ? bigRepeater : smallRepeater
        for (var i = 0; i < members.length; i++) {
            var it = i < rep.count ? rep.itemAt(i) : null
            icons.push(it ? rectOf(big ? it.icon : it) : null)
        }
        return { plate: rectOf(plate), icons: icons }
    }
    signal rightClicked(real x, real y)
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.RightButton
        onPressed: function(mouse) { var p = tile.mapToItem(null, mouse.x, mouse.y); tile.rightClicked(p.x, p.y) }
    }

    // Called with a point in tile coordinates: the app hit, or null to open the folder.
    function hit(x, y) {
        if (!big) return null
        for (var i = 0; i < bigRepeater.count; i++) {
            var it = bigRepeater.itemAt(i)
            if (!it) continue
            var p = tile.mapToItem(it, x, y)
            if (p.x >= 0 && p.y >= 0 && p.x < it.width && p.y < it.height) return { app: it.app, item: it.icon }
        }
        return null
    }

    Column {
        anchors.centerIn: parent
        spacing: 6

        Rectangle {
            id: plate
            anchors.horizontalCenter: parent.horizontalCenter
            width: tile.big ? Math.max(52, tile.width - 12) : 52
            height: tile.big ? Math.max(52, tile.height - 30) : 52
            radius: tile.big ? 28 : radiusFor(Math.min(width, height))
            color: tile.dark ? "#8c27272a" : "#a6ffffff"
            function radiusFor(size) { return Math.max(1, Math.min(tile.iconCornerRadiusRaw, 100)) / 100 * (size / 2) }

            // small preview (1x1)
            Grid {
                visible: !tile.big
                anchors.centerIn: parent
                columns: tile.perSide
                spacing: 3
                Repeater {
                    id: smallRepeater
                    model: tile.big ? [] : tile.members.slice(0, tile.perSide * tile.perSide)
                    RoundIcon { size: (44 - 3 * (tile.perSide - 1)) / tile.perSide; app: modelData; radiusRaw: tile.iconCornerRadiusRaw }
                }
            }

            // large: directly launchable
            Grid {
                visible: tile.big
                anchors.fill: parent
                anchors.margins: 10
                columns: tile.bigCols
                Repeater {
                    id: bigRepeater
                    model: tile.big ? tile.members.slice(0, tile.shown) : []
                    Item {
                        readonly property var app: modelData
                        property alias icon: ic
                        width: (plate.width - 20) / tile.bigCols
                        height: (plate.height - 20) / tile.bigRows
                        RoundIcon { id: ic; anchors.centerIn: parent; size: Math.min(parent.width, parent.height) - 12; app: parent.app; radiusRaw: tile.iconCornerRadiusRaw }
                    }
                }
                Item {
                    visible: tile.overflow
                    width: (plate.width - 20) / tile.bigCols
                    height: (plate.height - 20) / tile.bigRows
                    Grid {
                        anchors.centerIn: parent
                        columns: 2
                        spacing: 3
                        Repeater {
                            model: tile.overflow ? tile.members.slice(tile.shown, tile.shown + 4) : []
                            RoundIcon { size: Math.max(8, (Math.min(plate.width / tile.bigCols, plate.height / tile.bigRows) - 24) / 2); app: modelData; radiusRaw: tile.iconCornerRadiusRaw }
                        }
                    }
                }
            }
        }

        Text {
            text: tile.name
            color: tile.darkLabel ? "#18181b" : tile.textColor
            font.pixelSize: tile.labelSize
            font.weight: Font.Medium
            width: tile.width
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
        }
    }
}
