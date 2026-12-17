import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import "../components"
import lib.vamora.althyn

Window {
    width: 320
    height: 360
    visible: true
    color: "transparent"
    title: "Vamora Calendar"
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

    // ---- Vamora/AlthynUI palette (zinc, follows appearance.theme) ----
    readonly property bool glass: panelBg.glass
    property color cBg: isDark ? "#18181b" : "#fafafa"        // zinc-900/50, solid
    property color cTopBar: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")    // zinc-800/100, solid
    property color cBorder: glass ? (isDark ? "#26ffffff" : "#26000000") : (isDark ? "#3f3f46" : "#d4d4d8")    // zinc-700/300
    property color cSurface: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")   // zinc-800/100
    property color cSurfaceHover: glass ? (isDark ? "#33ffffff" : "#99ffffff") : (isDark ? "#3f3f46" : "#e4e4e7") // zinc-700/200
    property color cText: isDark ? "#f4f4f5" : "#18181b"      // zinc-100/900
    property color cTextMuted: glass ? (isDark ? "#c8c8d0" : "#3f3f46") : (isDark ? "#a1a1aa" : "#52525b") // zinc-400/600
    property color cTextFaint: glass ? (isDark ? "#a8a8b2" : "#52525b") : ("#71717a") // zinc-500, subtle in both themes
    property color cAccent: isDark ? "#ffffff" : "#18181b"    // sole accent: white on dark, near-black on light (today marker)
    property color cOnAccent: isDark ? "#09090b" : "#fafafa"  // text on the accent
    // Theme colors fade instead of jumping when the theme or panel style changes.
    Behavior on cBg { ColorAnimation { duration: 220 } }
    Behavior on cTopBar { ColorAnimation { duration: 220 } }
    Behavior on cBorder { ColorAnimation { duration: 220 } }
    Behavior on cSurface { ColorAnimation { duration: 220 } }
    Behavior on cSurfaceHover { ColorAnimation { duration: 220 } }
    Behavior on cText { ColorAnimation { duration: 220 } }
    Behavior on cTextMuted { ColorAnimation { duration: 220 } }
    Behavior on cTextFaint { ColorAnimation { duration: 220 } }
    Behavior on cAccent { ColorAnimation { duration: 220 } }
    Behavior on cOnAccent { ColorAnimation { duration: 220 } }

    ThemeManager {
        id: themeManager
    }

    // Local QML-native mirror of themeManager.darkMode — see statusbar.qml
    // for why we don't bind directly to themeManager.darkMode.
    property bool isDark: true

    // Re-read on the VamoraSys change signal (about 0.1 s), so theme changes show live.
    ThemeWatcher {
        onChanged: {
            isDark = themeManager.refresh()
        }
    }

    onActiveChanged: {
        if (!active)
            close()
    }

    property date viewDate: new Date()
    property date today: new Date()

    function daysInMonth(y, m) {
        return new Date(y, m + 1, 0).getDate()
    }

    function firstWeekday(y, m) {
        return new Date(y, m, 1).getDay()
    }

    function isToday(y, m, d) {
        return d === today.getDate() && m === today.getMonth() && y === today.getFullYear()
    }

    Rectangle {
        id: calendar
        color: "transparent"
        width: parent.width
        height: parent.height
        radius: 24

        PanelBackground {
            id: panelBg
            anchors.fill: parent
            z: -2
            dark: isDark
            radius: 24
            solid: cBg
            border: cBorder
            offsetX: Math.max(0, posX)
            offsetY: Math.max(0, posY)
        }
        // TOP BAR
        Rectangle {
            id: topBar
            color: "transparent"
            width: parent.width
            height: 50
            clip: true

            Rectangle {
                color: cTopBar
                width: parent.width
                height: parent.height + radius
                radius: 24
            }

            Rectangle {
                color: cBorder
                width: parent.width
                height: 1
                y: 49
            }

            Button {
                x: 16
                y: ( parent.height / 2 ) - ( height / 2 )
                width: 28
                height: 28
                padding: 0

                background: Rectangle {
                    radius: width / 2
                    color: cSurface
                    border.width: 1
                    border.color: cBorder
                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        onEntered: parent.color = cSurfaceHover
                        onExited: parent.color = cSurface
                    }
                }

                onClicked: {
                    viewDate = new Date(viewDate.getFullYear(), viewDate.getMonth() - 1, 1)
                }

                Image {
                    source: "../../assets/icons/arrows/arrowleft.svg"
                    width: 14
                    height: 14
                    anchors.centerIn: parent
                    layer.enabled: true
                    layer.effect: ColorOverlay {
                        color: cText
                    }
                }
            }

            Text {
                anchors.centerIn: parent
                text: Qt.formatDate(viewDate, "MMMM yyyy")
                color: cText
                font.pixelSize: 15
                font.weight: Font.Medium
                font.family: "Instrument Sans"
            }

            Button {
                x: parent.width - width - 16
                y: ( parent.height / 2 ) - ( height / 2 )
                width: 28
                height: 28
                padding: 0

                background: Rectangle {
                    radius: width / 2
                    color: cSurface
                    border.width: 1
                    border.color: cBorder
                    MouseArea {
                        anchors.fill: parent
                        hoverEnabled: true
                        onEntered: parent.color = cSurfaceHover
                        onExited: parent.color = cSurface
                    }
                }

                onClicked: {
                    viewDate = new Date(viewDate.getFullYear(), viewDate.getMonth() + 1, 1)
                }

                Image {
                    source: "../../assets/icons/arrows/arrowright.svg"
                    width: 14
                    height: 14
                    anchors.centerIn: parent
                    layer.enabled: true
                    layer.effect: ColorOverlay {
                        color: cText
                    }
                }
            }
        }

        Row {
            id: weekdayRow
            width: parent.width - 24
            x: 12
            y: 62
            spacing: 0

            Repeater {
                model: ["S", "M", "T", "W", "T", "F", "S"]
                Item {
                    width: weekdayRow.width / 7
                    height: 20
                    Text {
                        anchors.centerIn: parent
                        text: modelData
                        color: cTextFaint
                        font.pixelSize: 12
                        font.weight: Font.Medium
                    }
                }
            }
        }

        Grid {
            id: dayGrid
            columns: 7
            width: parent.width - 24
            x: 12
            y: 90
            rowSpacing: 4
            columnSpacing: 0

            Repeater {
                model: firstWeekday(viewDate.getFullYear(), viewDate.getMonth())
                Item {
                    width: dayGrid.width / 7
                    height: 34
                }
            }

            Repeater {
                model: daysInMonth(viewDate.getFullYear(), viewDate.getMonth())

                Item {
                    width: dayGrid.width / 7
                    height: 34

                    property int dayNum: index + 1
                    property bool todayFlag: isToday(viewDate.getFullYear(), viewDate.getMonth(), dayNum)

                    Rectangle {
                        anchors.centerIn: parent
                        width: 28
                        height: 28
                        radius: 14
                        color: todayFlag ? cAccent : (dayMouse.containsMouse ? cSurfaceHover : "#00000000")
                        border.width: 0

                        Text {
                            anchors.centerIn: parent
                            text: dayNum
                            color: todayFlag ? cOnAccent : cText
                            font.pixelSize: 13
                            font.weight: todayFlag ? Font.DemiBold : Font.Normal
                        }

                        MouseArea {
                            id: dayMouse
                            anchors.fill: parent
                            hoverEnabled: true
                        }
                    }
                }
            }
        }
    }
}
