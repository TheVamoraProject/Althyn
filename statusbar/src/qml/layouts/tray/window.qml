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
    height: 244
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
            anchors.fill: parent
            anchors.margins: 16
            spacing: 10

            Text {
                text: "SYSTEM TRAY"
                color: trayWindow.cText
                font.pixelSize: 12
                font.weight: Font.DemiBold
                font.letterSpacing: 1
                font.family: "Instrument Sans"
            }

            Text {
                text: "Quick access to background tools"
                color: trayWindow.cMuted
                font.pixelSize: 10
                font.family: "Instrument Sans"
            }

            Repeater {
                model: [
                    { label: "Clipboard", icon: "../../assets/icons/folder.svg" },
                    { label: "Downloads", icon: "../../assets/icons/download.svg" },
                    { label: "Night light", icon: "../../assets/icons/crescent moon.svg" }
                ]

                delegate: Rectangle {
                    width: parent.width
                    height: 34
                    radius: 9
                    color: trayMouse.containsMouse
                        ? trayWindow.cHover : trayWindow.cSurface

                    Image {
                        anchors.left: parent.left
                        anchors.leftMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        width: 16
                        height: 16
                        source: modelData.icon
                        smooth: false
                        sourceSize.width: 64
                        sourceSize.height: 64
                        layer.enabled: true
                        layer.effect: ColorOverlay {
                            color: trayWindow.cText
                        }
                    }

                    Text {
                        anchors.left: parent.left
                        anchors.leftMargin: 36
                        anchors.verticalCenter: parent.verticalCenter
                        text: modelData.label
                        color: trayWindow.cText
                        font.pixelSize: 11
                        font.family: "Instrument Sans"
                    }

                    Text {
                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        text: "›"
                        color: trayWindow.cMuted
                        font.pixelSize: 16
                    }

                    MouseArea {
                        id: trayMouse
                        anchors.fill: parent
                        hoverEnabled: true
                    }
                }
            }
        }
    }
}