import QtQuick
import Qt5Compat.GraphicalEffects

Item {
    id: dockIcon

    property string iconSource: ""
    property string appName: ""
    property int baseSize: 52
    property int openWindowCount: 0
    property int focusedWindowIndex: -1
    // Hover label / window dots follow the theme (set by dock.qml).
    property color tipBg: "#CC09090b"
    property color tipBorder: "#26ffffff"
    property color tipText: "#f4f4f5"
    readonly property bool magnified: mouseArea.containsMouse

    // True for Vamora's own icons (no iconPath resolved) and for apps
    // whose .desktop file declares VamoraPackage=<anything> — a known-
    // good, full-bleed square icon that's safe to round directly.
    // Everything else gets an adaptive-icon-style backplate instead,
    // since rounding an arbitrary, possibly non-square icon directly
    // can clip it. Same convention as the homescreen, start menu and
    // launcher.
    property bool directRound: true
    // BGColor=#RRGGBB from the .desktop file, if any. Empty falls back
    // to white, same as the homescreen.
    property string bgColor: ""
    readonly property string effectiveBgColor: bgColor !== "" ? bgColor : "#ffffff"
    // icons.corner_radius from VamoraSys (0-32, 32 = full circle at any
    // pixel size, since the fraction below is always relative to 32).
    property real iconCornerRadiusRaw: 25
    function radiusFor(size) {
        return Math.max(1, Math.min(dockIcon.iconCornerRadiusRaw, 100)) / 100 * (size / 2)
    }

    signal clicked()
    signal dragFinished()
    signal rightClicked()

    // Pinned icons can be dragged out as their .desktop file (text/uri-list), the
    // same way the start menu and homescreen do it. A Move takes the file out of
    // the dock's contents folder, so the icon moves instead of being duplicated.
    property string desktopPath: ""
    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.MoveAction
    Drag.proposedAction: Qt.MoveAction
    Drag.onDragFinished: dockIcon.dragFinished()
    // Icon rectangle in window coordinates, for the open animation.
    property var iconItem: iconSlot
    function launchRect() {
        var p = iconSlot.mapToItem(null, 0, 0)
        var q = iconSlot.mapToItem(null, iconSlot.width, iconSlot.height)
        var w = q.x - p.x
        return { x: p.x, y: p.y, w: w, h: q.y - p.y, r: dockIcon.radiusFor(w) }
    }

    // True while this icon is being dragged (dock.qml pauses its re-scan meanwhile,
    // and the icon fades so the gap it leaves is visible).
    readonly property bool dragging: Drag.active
    opacity: dragging ? 0.35 : 1.0
    Behavior on opacity { NumberAnimation { duration: 120 } }

    width: baseSize
    height: baseSize

    // Tooltip label shown above the icon on hover
    Item {
        id: tooltip
        visible: opacity > 0
        opacity: dockIcon.magnified ? 1.0 : 0.0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.top
        anchors.bottomMargin: 10
        width: tooltipText.implicitWidth + 16
        height: tooltipText.implicitHeight + 8

        Behavior on opacity {
            NumberAnimation { duration: 120 }
        }

        Rectangle {
            anchors.fill: parent
            radius: 6
            color: dockIcon.tipBg
            border.width: 1
            border.color: dockIcon.tipBorder
        }

        Text {
            id: tooltipText
            anchors.centerIn: parent
            text: dockIcon.appName
            color: dockIcon.tipText
            font.pixelSize: 12
        }
    }

    Item {
        id: iconSlot
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        width: dockIcon.baseSize
        height: dockIcon.baseSize

        Rectangle {
            id: adaptiveBg
            anchors.fill: parent
            radius: dockIcon.radiusFor(width)
            color: dockIcon.effectiveBgColor
            visible: !dockIcon.directRound
        }

        // Same backdrop behind a direct-round icon too — a verified
        // square icon can still have transparent padding/corners, so
        // this keeps it from showing whatever's behind the dock
        // through instead of a solid tile. Same convention as the
        // homescreen's AppTile.
        Rectangle {
            id: directRoundBg
            anchors.fill: parent
            radius: dockIcon.radiusFor(width)
            color: dockIcon.effectiveBgColor
            visible: dockIcon.directRound
        }

        Image {
            id: iconImage
            anchors.centerIn: parent
            width: dockIcon.directRound ? parent.width : parent.width * 0.66
            height: dockIcon.directRound ? parent.height : parent.height * 0.66
            source: dockIcon.iconSource !== "" ? dockIcon.iconSource : "qrc:/assets/icons/unknown.svg"
            fillMode: Image.PreserveAspectFit
            smooth: true
            mipmap: true
            // Direct-round icons are drawn through the OpacityMask
            // below instead; non-direct-round ones sit inset on the
            // backplate as-is.
            visible: !dockIcon.directRound
        }

        Rectangle {
            id: iconMask
            anchors.fill: parent
            radius: dockIcon.radiusFor(width)
            visible: false
        }

        OpacityMask {
            anchors.fill: parent
            source: iconImage
            maskSource: iconMask
            visible: dockIcon.directRound
        }

        // EWMH taskbar-style indicators. There is one dot per managed window;
        // the dot for the active window is longer so focus is visible without
        // changing the icon itself.
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: parent.bottom
            anchors.bottomMargin: -2
            spacing: 2
            z: 3

            Repeater {
                model: Math.max(0, dockIcon.openWindowCount)

                delegate: Rectangle {
                    readonly property bool isFocused: index === dockIcon.focusedWindowIndex
                    width: isFocused ? 11 : 5
                    height: 4
                    radius: 2
                    color: dockIcon.tipText
                    border.width: 1
                    border.color: dockIcon.tipBorder
                }
            }
        }
    }

    MouseArea {
        id: mouseArea
        anchors.fill: parent
        hoverEnabled: true
        property real pressX: 0
        property real pressY: 0
        onPressed: function(mouse) { pressX = mouse.x; pressY = mouse.y }
        onPositionChanged: function(mouse) {
            if (!pressed || dockIcon.Drag.active || dockIcon.desktopPath === "") return
            var dx = mouse.x - pressX, dy = mouse.y - pressY
            if (Math.sqrt(dx * dx + dy * dy) < Qt.styleHints.startDragDistance) return
            var hx = pressX, hy = pressY
            dockIcon.iconItem.grabToImage(function(result) {
                if (!mouseArea.pressed) return   // released before the snapshot was ready
                dockIcon.Drag.imageSource = result.url
                dockIcon.Drag.hotSpot = Qt.point(hx, hy)
                var uri = encodeURI("file://" + dockIcon.desktopPath).replace(/#/g, "%23").replace(/\?/g, "%3F")
                // application/x-althyn-dock-item marks our own icons, so a drop on the dock
                // itself reorders instead of pinning (same idea as the homescreen's
                // application/x-althyn-home-item).
                dockIcon.Drag.mimeData = { "text/uri-list": uri + "\r\n", "text/plain": dockIcon.desktopPath, "application/x-althyn-dock-item": dockIcon.desktopPath }
                dockIcon.Drag.active = true
            })
        }
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: function(mouse) {
            if (mouse.button === Qt.RightButton) dockIcon.rightClicked()
            else dockIcon.clicked()
        }
    }
}
