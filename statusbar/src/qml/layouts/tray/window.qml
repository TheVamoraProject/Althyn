import QtQuick
import QtQuick.Controls
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import Qt5Compat.GraphicalEffects
import "../components"
import lib.vamora.althyn

Window {
    id: trayWindow

    width: 290
    height: content.implicitHeight + 32
    visible: true
    color: "transparent"
    title: "System Tray"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint

    // Wayland (layer-shell). Popups are overlay surfaces pinned to the
    // top-left corner; the posX/posY that the status bar assigns (next to x/y,
    // which only work on X11) become margins: same absolute screen coordinates. Ignored on X11.
    LayerShell.Window.scope: "vamora-popup"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand
    LayerShell.Window.exclusionZone: -1
    property int posX: 0
    property int posY: 0
    LayerShell.Window.margins.left: Math.max(0, posX)
    LayerShell.Window.margins.top: Math.max(0, posY)

    readonly property bool glass: panelBg.glass
    property color cBg: isDark ? "#18181b" : "#fafafa"
    property color cSurface: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")
    property color cHover: glass ? (isDark ? "#33ffffff" : "#99ffffff") : (isDark ? "#3f3f46" : "#e4e4e7")
    property color cBorder: glass ? (isDark ? "#26ffffff" : "#26000000") : (isDark ? "#3f3f46" : "#d4d4d8")
    property color cText: isDark ? "#f4f4f5" : "#18181b"
    property color cMuted: glass ? (isDark ? "#c8c8d0" : "#3f3f46") : (isDark ? "#a1a1aa" : "#52525b")
    // Theme colors fade instead of jumping when the theme or panel style changes.
    Behavior on cBg { ColorAnimation { duration: 220 } }
    Behavior on cSurface { ColorAnimation { duration: 220 } }
    Behavior on cHover { ColorAnimation { duration: 220 } }
    Behavior on cBorder { ColorAnimation { duration: 220 } }
    Behavior on cText { ColorAnimation { duration: 220 } }
    Behavior on cMuted { ColorAnimation { duration: 220 } }

    property bool isDark: true

    ThemeManager { id: themeManager }

    Tray { id: tray }
    property var items: []
    property string menuFor: ""     // item whose menu is unfolded
    property var entries: []

    function refresh() {
        items = JSON.parse(tray.items())
        if (menuFor !== "" && !items.some(i => i.id === menuFor)) menuFor = ""
    }
    function toggleMenu(id) {
        if (menuFor === id) { menuFor = ""; return }
        entries = JSON.parse(tray.menu(id))
        menuFor = id
    }
    Component.onCompleted: { isDark = themeManager.refresh(); refresh() }
    Timer { interval: 1000; running: true; repeat: true; onTriggered: trayWindow.refresh() }

    // Re-read on the VamoraSys change signal (about 0.1 s), so theme changes show live.
    ThemeWatcher {
        onChanged: {
            isDark = themeManager.refresh()
        }
    }

    onActiveChanged: {
        if (!active)
            trayWindow.close()
    }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        radius: 22

        PanelBackground {
            id: panelBg
            anchors.fill: parent
            z: -2
            dark: trayWindow.isDark
            radius: 22
            solid: trayWindow.cBg
            border: trayWindow.cBorder
            offsetX: Math.max(0, posX)
            offsetY: Math.max(0, posY)
        }
        Column {
            id: content
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
            spacing: 6

            Text {
                text: "SYSTEM TRAY"
                color: trayWindow.cText
                font.pixelSize: 12
                font.weight: Font.DemiBold
                font.letterSpacing: 1
                font.family: "Instrument Sans"
            }

            Text {
                visible: trayWindow.items.length === 0
                text: "No apps running in the tray"
                color: trayWindow.cMuted
                font.pixelSize: 11
                font.family: "Instrument Sans"
            }

            Flickable {
                width: parent.width
                height: Math.min(list.implicitHeight, 420)
                contentHeight: list.implicitHeight
                clip: true

                Column {
                    id: list
                    width: parent.width
                    spacing: 4

                    Repeater {
                        model: trayWindow.items
                        delegate: Column {
                            id: row
                            required property var modelData
                            width: list.width
                            spacing: 2

                            Rectangle {
                                width: parent.width
                                height: 36
                                radius: 9
                                color: itemMouse.containsMouse ? trayWindow.cHover : trayWindow.cSurface

                                Text {   // no icon found: the first letter
                                    anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
                                    visible: trayIcon.status !== Image.Ready
                                    text: row.modelData.title.charAt(0).toUpperCase()
                                    color: trayWindow.cText
                                    font.pixelSize: 13
                                    font.weight: Font.DemiBold
                                }
                                Image {
                                    id: trayIcon
                                    anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                                    width: 18
                                    height: 18
                                    source: row.modelData.icon
                                    sourceSize: Qt.size(64, 64)
                                }
                                Text {
                                    anchors { left: parent.left; leftMargin: 38; right: parent.right; rightMargin: 36; verticalCenter: parent.verticalCenter }
                                    text: row.modelData.title
                                    elide: Text.ElideRight
                                    color: trayWindow.cText
                                    font.pixelSize: 12
                                    font.family: "Instrument Sans"
                                }
                                // left click opens the app, right click its menu
                                MouseArea {
                                    id: itemMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                                    onClicked: mouse => {
                                        const item = row.modelData
                                        if (mouse.button === Qt.RightButton || item.menuOnly || !tray.activate(item.id))
                                            trayWindow.toggleMenu(item.id)
                                        else
                                            trayWindow.close()
                                    }
                                    onPressAndHold: trayWindow.toggleMenu(row.modelData.id)
                                }
                                Text {
                                    visible: row.modelData.hasMenu
                                    anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
                                    text: trayWindow.menuFor === row.modelData.id ? "⌄" : "›"
                                    color: trayWindow.cMuted
                                    font.pixelSize: 16
                                    MouseArea {
                                        anchors { fill: parent; margins: -10 }
                                        onClicked: trayWindow.toggleMenu(row.modelData.id)
                                    }
                                }
                            }

                            Repeater {
                                model: trayWindow.menuFor === row.modelData.id ? trayWindow.entries : []
                                delegate: Rectangle {
                                    required property var modelData
                                    width: list.width
                                    height: modelData.separator ? 7 : 28
                                    radius: 7
                                    color: entryMouse.containsMouse && entryMouse.enabled ? trayWindow.cHover : "transparent"

                                    Rectangle {
                                        visible: modelData.separator
                                        anchors.centerIn: parent
                                        width: parent.width - 20
                                        height: 1
                                        color: trayWindow.cBorder
                                    }
                                    Text {
                                        anchors { left: parent.left; leftMargin: 14 + modelData.depth * 12; right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                                        text: (modelData.checked ? "✓ " : "") + modelData.label
                                        elide: Text.ElideRight
                                        color: modelData.enabled ? trayWindow.cText : trayWindow.cMuted
                                        font.pixelSize: 11
                                        font.family: "Instrument Sans"
                                    }
                                    MouseArea {
                                        id: entryMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        enabled: modelData.enabled && !modelData.separator && !modelData.submenu
                                        onClicked: {
                                            tray.menuClick(row.modelData.id, modelData.id)
                                            trayWindow.close()
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
