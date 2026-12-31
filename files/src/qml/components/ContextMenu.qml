import QtQuick
import QtQuick.Controls

// Popup menu in the VamoraUI card style. model entries:
// { label, icon, shortcut, danger, checked, disabled, sep, action }
Popup {
    id: menu
    property var model: []
    signal triggered(string action)

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme

    parent: Overlay.overlay
    padding: 6
    width: 244
    modal: false
    focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    function openAt(sx, sy, items) {
        model = items
        var h = 12
        for (var i = 0; i < items.length; i++) h += items[i].sep ? 9 : 38
        var maxX = (win ? win.width : 800) - width - 8
        var maxY = (win ? win.height : 600) - h - 8
        x = Math.max(8, Math.min(sx, maxX))
        y = Math.max(8, Math.min(sy, maxY))
        open()
    }

    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 90 } }
    exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 70 } }

    background: GlassSurface {
        backdrop: menu.win ? menu.win.pageLayerItem : null
        cornerRadius: 16
        glassOpacity: 0.78
    }

    contentItem: Column {
        spacing: 0
        Repeater {
            model: menu.model
            delegate: Item {
                id: it
                required property var modelData
                width: menu.width - 12
                height: modelData.sep ? 9 : 38

                Rectangle {
                    visible: it.modelData.sep === true
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 8; rightMargin: 8 }
                    height: 1
                    color: menu.dark ? "#27272a" : "#e4e4e7"
                }

                Rectangle {
                    visible: it.modelData.sep !== true
                    anchors.fill: parent
                    radius: 12
                    color: ma.containsMouse && it.modelData.disabled !== true
                           ? (menu.dark ? "#27272a" : "#f4f4f5") : "transparent"

                    Row {
                        anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                        spacing: 10
                        AppIcon {
                            name: it.modelData.icon || ""
                            iconSize: 16
                            tint: it.modelData.danger === true ? "#f87171" : undefined
                            opacity: it.modelData.disabled === true ? 0.4 : 1
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            text: it.modelData.label || ""
                            color: it.modelData.danger === true ? "#f87171" : (menu.dark ? "#f4f4f5" : "#18181b")
                            opacity: it.modelData.disabled === true ? 0.4 : 1
                            font.pixelSize: 13
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    Text {
                        anchors { right: parent.right; rightMargin: it.modelData.checked === true ? 34 : 12; verticalCenter: parent.verticalCenter }
                        text: it.modelData.shortcut || ""
                        color: menu.dark ? "#71717a" : "#a1a1aa"
                        font.pixelSize: 11
                    }
                    AppIcon {
                        visible: it.modelData.checked === true
                        name: "check"
                        iconSize: 15
                        anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    }
                    MouseArea {
                        id: ma
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: it.modelData.disabled === true ? Qt.ArrowCursor : Qt.PointingHandCursor
                        onClicked: {
                            if (it.modelData.disabled === true) return
                            var a = it.modelData.action
                            menu.close()
                            menu.triggered(a)
                        }
                    }
                }
            }
        }
    }
}
