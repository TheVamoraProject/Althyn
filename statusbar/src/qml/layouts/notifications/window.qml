import QtQuick
import QtQuick.Controls
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import Qt5Compat.GraphicalEffects
import "../components"
import lib.vamora.althyn

Window {
    id: notificationWindow

    width: 360
    height: 330
    visible: true
    color: "transparent"
    title: "Notifications"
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
    // Accessibility preferences (accessibility.* in VamoraSys).
    property bool reduceMotion: themeManager.reduceMotion()
    property bool highContrast: themeManager.highContrast()
    property real textScale: themeManager.textScale()
    DeviceInfo { id: deviceInfo }
    // Touch surfaces get 44 px targets; desktop pointers keep the compact 28 px.
    readonly property bool touch: deviceInfo.isPhoneOrTablet()
    readonly property int minTarget: touch ? 44 : 28
    function fs(base) { return Math.round(base * textScale) }

    property color cBg: isDark ? "#18181b" : "#fafafa"
    property color cTopBar: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")
    property color cSurface: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")
    property color cHover: glass ? (isDark ? "#33ffffff" : "#99ffffff") : (isDark ? "#3f3f46" : "#e4e4e7")
    property color cBorder: highContrast ? (isDark ? "#8a8a93" : "#52525b")
        : (glass ? (isDark ? "#26ffffff" : "#26000000") : (isDark ? "#3f3f46" : "#d4d4d8"))
    property color cText: isDark ? "#f4f4f5" : "#18181b"
    property color cMuted: highContrast ? cText
        : (glass ? (isDark ? "#c8c8d0" : "#3f3f46") : (isDark ? "#a1a1aa" : "#52525b"))
    property color cAccent: isDark ? "#ffffff" : "#18181b"
    property color cOnAccent: isDark ? "#09090b" : "#fafafa"
    // Theme colors fade instead of jumping when the theme or panel style changes.
    Behavior on cBg { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTopBar { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cSurface { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cHover { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cBorder { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cText { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cMuted { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cAccent { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cOnAccent { ColorAnimation { duration: reduceMotion ? 0 : 220 } }

    property bool isDark: true

    ThemeManager { id: themeManager }
    // icons.corner_radius in percent, applied to app icons on the cards.
    property real iconPct: themeManager.iconCornerPct()
    function iconRadius(size) { return iconPct / 100 * (size / 2) }

    // Re-read on the VamoraSys change signal (about 0.1 s), so theme changes show live.
    ThemeWatcher {
        onChanged: {
            isDark = themeManager.refresh()
            iconPct = themeManager.iconCornerPct()
            reduceMotion = themeManager.reduceMotion()
            highContrast = themeManager.highContrast()
            textScale = themeManager.textScale()
        }
    }

    // Real notifications, from the compositor's notification service.
    property var items: []
    property double nowSecs: Date.now() / 1000

    NotificationStore { id: store }

    function refresh() {
        notificationWindow.nowSecs = Date.now() / 1000
        try { notificationWindow.items = JSON.parse(store.json()) } catch (e) { notificationWindow.items = [] }
    }

    function ago(t) {
        var d = Math.max(0, notificationWindow.nowSecs - t)
        if (d < 60) return "now"
        if (d < 3600) return Math.floor(d / 60) + "m"
        if (d < 86400) return Math.floor(d / 3600) + "h"
        return Math.floor(d / 86400) + "d"
    }

    Component.onCompleted: refresh()
    Timer { interval: 1000; repeat: true; running: notificationWindow.visible; onTriggered: notificationWindow.refresh() }

    onActiveChanged: {
        if (!active)
            notificationWindow.close()
    }

    Rectangle {
        anchors.fill: parent
        color: "transparent"
        radius: 24

        PanelBackground {
            id: panelBg
            anchors.fill: parent
            z: -2
            dark: notificationWindow.isDark
            radius: 24
            solid: notificationWindow.cBg
            border: notificationWindow.cBorder
            offsetX: Math.max(0, posX)
            offsetY: Math.max(0, posY)
        }
        Item {
            anchors.fill: parent
            anchors.margins: 16

            // Header
            Item {
                id: header
                width: parent.width
                height: Math.max(30, clearButton.height)

                Column {
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 1
                    Text {
                        text: "NOTIFICATIONS"
                        color: notificationWindow.cText
                        font.pixelSize: notificationWindow.fs(11)
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.6
                        font.family: "Instrument Sans"
                    }
                    Text {
                        text: notificationWindow.items.length === 0
                            ? "You're all caught up"
                            : notificationWindow.items.length + (notificationWindow.items.length === 1 ? " notification" : " notifications")
                        color: notificationWindow.cMuted
                        font.pixelSize: Math.max(notificationWindow.touch ? 11 : 10, notificationWindow.fs(10))
                        font.family: "Instrument Sans"
                    }
                }

                Rectangle {
                    id: clearButton
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    visible: notificationWindow.items.length > 0
                    width: 74
                    height: notificationWindow.minTarget
                    radius: 9
                    color: clearMouse.pressed || clearMouse.containsMouse
                        ? notificationWindow.cHover : notificationWindow.cSurface
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: "Clear all notifications"
                    Accessible.onPressAction: clearButton.activate()

                    function activate() { store.clear(); notificationWindow.refresh() }

                    Text {
                        id: clearLabel
                        anchors.centerIn: parent
                        text: "Clear all"
                        color: notificationWindow.cText
                        font.pixelSize: Math.max(notificationWindow.touch ? 11 : 10, notificationWindow.fs(10))
                        font.family: "Instrument Sans"
                    }

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 1
                        radius: 8
                        color: "transparent"
                        border.width: 2
                        border.color: notificationWindow.cAccent
                        visible: clearButton.activeFocus
                    }

                    Keys.onReturnPressed: clearButton.activate()
                    Keys.onSpacePressed: clearButton.activate()

                    MouseArea {
                        id: clearMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: clearButton.activate()
                    }
                }
            }

            // Empty state
            Rectangle {
                visible: notificationWindow.items.length === 0
                anchors.top: header.bottom
                anchors.topMargin: 10
                width: parent.width
                height: 74
                radius: 14
                color: notificationWindow.cSurface
                border.width: 1
                border.color: notificationWindow.cBorder

                Text {
                    anchors.centerIn: parent
                    text: "No new notifications"
                    color: notificationWindow.cMuted
                    font.pixelSize: notificationWindow.fs(11)
                    font.family: "Instrument Sans"
                }
            }

            Flickable {
                id: flick
                visible: notificationWindow.items.length > 0
                anchors.top: header.bottom
                anchors.topMargin: 10
                anchors.bottom: parent.bottom
                width: parent.width
                contentHeight: list.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: list
                    width: parent.width
                    spacing: 7

                    Repeater {
                        model: notificationWindow.items

                        Rectangle {
                            id: card
                            required property var modelData
                            readonly property int hue: { var h = 7; for (var i = 0; i < modelData.app.length; i++) h = (h * 31 + modelData.app.charCodeAt(i)) % 360; return h }
                            width: list.width
                            height: Math.max(66, textCol.implicitHeight + 24)
                            radius: 14
                            color: cardMouse.pressed || cardMouse.containsMouse ? notificationWindow.cHover : notificationWindow.cSurface
                            border.width: 1
                            border.color: notificationWindow.cBorder
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: {
                                var a = card.modelData
                                return (a.summary || a.app) + ", from " + a.app + ", " + notificationWindow.ago(a.time) + " ago"
                            }
                            Accessible.description: card.modelData.body
                            Accessible.onPressAction: card.open()

                            function open() {
                                store.open(card.modelData.id)
                                notificationWindow.close()
                            }
                            function dismiss() {
                                store.dismiss(card.modelData.id)
                                notificationWindow.refresh()
                            }

                            Keys.onReturnPressed: card.open()
                            Keys.onSpacePressed: card.open()

                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: 2
                                z: 3
                                radius: 12
                                color: "transparent"
                                border.width: 2
                                border.color: notificationWindow.cAccent
                                visible: card.activeFocus
                            }

                            // Media on the left: sender picture with a small app
                            // badge on its corner, or the app icon / initial alone.
                            Item {
                                id: cardIcon
                                anchors.left: parent.left
                                anchors.leftMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                width: 44
                                height: 44

                                Image {
                                    id: pic
                                    anchors.fill: parent
                                    visible: card.modelData.image !== "" && status === Image.Ready
                                    source: card.modelData.image !== "" ? "file://" + card.modelData.image : ""
                                    sourceSize.width: 132
                                    sourceSize.height: 132
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                    layer.enabled: true
                                    layer.effect: OpacityMask {
                                        maskSource: Rectangle { width: 44; height: 44; radius: 22 }
                                    }
                                }
                                Image {
                                    id: iconImg
                                    anchors.fill: parent
                                    visible: !pic.visible && card.modelData.icon !== "" && status === Image.Ready
                                    source: card.modelData.icon !== "" ? "file://" + card.modelData.icon : ""
                                    sourceSize.width: 132
                                    sourceSize.height: 132
                                    fillMode: Image.PreserveAspectFit
                                    asynchronous: true
                                    layer.enabled: true
                                    layer.effect: OpacityMask {
                                        maskSource: Rectangle { width: 44; height: 44; radius: notificationWindow.iconRadius(44) }
                                    }
                                }
                                Rectangle {
                                    id: fallbackIcon
                                    anchors.fill: parent
                                    visible: !pic.visible && !iconImg.visible
                                    radius: notificationWindow.iconRadius(width)
                                    color: Qt.hsla((card.hue % 360) / 360, notificationWindow.isDark ? 0.45 : 0.55, notificationWindow.isDark ? 0.42 : 0.5, 1)
                                    Text {
                                        anchors.centerIn: parent
                                        text: card.modelData.app.length > 0 ? card.modelData.app.charAt(0).toUpperCase() : "!"
                                        color: "white"
                                        font.pixelSize: 18
                                        font.weight: Font.DemiBold
                                        font.family: "Instrument Sans"
                                    }
                                }

                                // App badge overlapping the avatar's bottom-right corner.
                                Rectangle {
                                    visible: pic.visible
                                    anchors.right: parent.right
                                    anchors.bottom: parent.bottom
                                    anchors.rightMargin: -3
                                    anchors.bottomMargin: -3
                                    width: 22
                                    height: 22
                                    radius: 11
                                    color: card.color

                                    Image {
                                        id: badgeImg
                                        anchors.fill: parent
                                        anchors.margins: 2
                                        visible: card.modelData.icon !== "" && status === Image.Ready
                                        source: card.modelData.icon !== "" ? "file://" + card.modelData.icon : ""
                                        sourceSize.width: 72
                                        sourceSize.height: 72
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                        layer.enabled: true
                                        layer.effect: OpacityMask {
                                            maskSource: Rectangle { width: 18; height: 18; radius: notificationWindow.iconRadius(18) }
                                        }
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        anchors.margins: 2
                                        visible: !badgeImg.visible
                                        radius: notificationWindow.iconRadius(width)
                                        color: Qt.hsla((card.hue % 360) / 360, notificationWindow.isDark ? 0.45 : 0.55, notificationWindow.isDark ? 0.42 : 0.5, 1)
                                        Text {
                                            anchors.centerIn: parent
                                            text: card.modelData.app.length > 0 ? card.modelData.app.charAt(0).toUpperCase() : "!"
                                            color: "white"
                                            font.pixelSize: 11
                                            font.weight: Font.DemiBold
                                            font.family: "Instrument Sans"
                                        }
                                    }
                                }
                            }

                            Column {
                                id: textCol
                                anchors.left: cardIcon.right
                                anchors.leftMargin: 12
                                anchors.right: notificationWindow.touch ? cardDismiss.left : parent.right
                                anchors.rightMargin: notificationWindow.touch ? 4 : 12
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 3

                                Text {
                                    width: parent.width
                                    text: card.modelData.app + "  ·  " + notificationWindow.ago(card.modelData.time)
                                    color: notificationWindow.cMuted
                                    font.pixelSize: Math.max(notificationWindow.touch ? 11 : 10, notificationWindow.fs(9))
                                    font.weight: Font.Medium
                                    font.capitalization: Font.AllUppercase
                                    font.family: "Instrument Sans"
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    text: card.modelData.summary
                                    color: notificationWindow.cText
                                    font.pixelSize: notificationWindow.fs(12)
                                    font.weight: Font.Medium
                                    font.family: "Instrument Sans"
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    visible: text !== ""
                                    text: card.modelData.body
                                    color: notificationWindow.cMuted
                                    font.pixelSize: Math.max(notificationWindow.touch ? 11 : 10, notificationWindow.fs(10))
                                    font.family: "Instrument Sans"
                                    wrapMode: Text.WordWrap
                                    maximumLineCount: 3
                                    elide: Text.ElideRight
                                }
                            }

                            MouseArea {
                                id: cardMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                acceptedButtons: Qt.LeftButton | Qt.RightButton
                                // click goes to what sent it, right click dismisses
                                onClicked: mouse => {
                                    if (mouse.button === Qt.RightButton) card.dismiss()
                                    else card.open()
                                }
                            }

                            // Visible dismiss control: right click is not available on
                            // touch, and a keyboard or screen reader needs a named target.
                            Rectangle {
                                id: cardDismiss
                                visible: notificationWindow.touch
                                anchors.right: parent.right
                                anchors.rightMargin: 4
                                anchors.verticalCenter: parent.verticalCenter
                                width: notificationWindow.minTarget
                                height: notificationWindow.minTarget
                                radius: 9
                                color: dismissMouse.pressed || dismissMouse.containsMouse
                                    ? notificationWindow.cHover : "transparent"
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: "Dismiss notification from " + card.modelData.app
                                Accessible.onPressAction: card.dismiss()
                                Keys.onReturnPressed: card.dismiss()
                                Keys.onSpacePressed: card.dismiss()

                                Text {
                                    anchors.centerIn: parent
                                    text: "×"
                                    color: notificationWindow.cMuted
                                    font.pixelSize: 20
                                    font.family: "Instrument Sans"
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    radius: 8
                                    color: "transparent"
                                    border.width: 2
                                    border.color: notificationWindow.cAccent
                                    visible: cardDismiss.activeFocus
                                }

                                MouseArea {
                                    id: dismissMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: card.dismiss()
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
