import QtQuick
import QtQuick.Window
import lib.vamora.althyn.error

Window {
    id: window
    visible: false
    title: "althyn-error"
    color: cBg

    property bool isDark: true

    readonly property color cBg: isDark ? "#18181b" : "#fafafa"
    readonly property color cSurface: isDark ? "#27272a" : "#ffffff"
    readonly property color cSurfaceHover: isDark ? "#3f3f46" : "#e4e4e7"
    readonly property color cBorder: isDark ? "#3f3f46" : "#d4d4d8"
    readonly property color cText: isDark ? "#f4f4f5" : "#18181b"
    readonly property color cTextMuted: isDark ? "#a1a1aa" : "#71717a"
    readonly property color cAccent: isDark ? "#ffffff" : "#2563eb"
    readonly property color cOnAccent: isDark ? "#09090b" : "#ffffff"
    readonly property color cDanger: isDark ? "#f87171" : "#dc2626"

    // Scale everything from the short side so it reads on a TV and on a watch.
    readonly property real u: Math.max(0.5, Math.min(width, height) / 600)

    FontLoader { id: fontRegular; source: "assets/fonts/instrument-sans/InstrumentSans-Regular.ttf" }
    FontLoader { id: fontSemibold; source: "assets/fonts/instrument-sans/InstrumentSans-SemiBold.ttf" }

    ErrorActions { id: actions }

    // Settings is a normal window: step aside while it is open, come back after.
    Timer {
        id: settingsWatch
        interval: 500
        repeat: true
        onTriggered: {
            if (!actions.settingsRunning()) {
                stop()
                window.showFullScreen()
                window.requestActivate()
                openBtn.forceActiveFocus()
            }
        }
    }

    function openSettings() {
        if (actions.openSettings()) {
            window.showMinimized()
            settingsWatch.restart()
        }
    }

    Component.onCompleted: {
        window.isDark = actions.isDark()
        window.showFullScreen()
    }

    Item {
        anchors.fill: parent
        focus: true
        // Nothing to dismiss: Escape is deliberately ignored.
        Keys.onEscapePressed: {}

        Column {
            anchors.centerIn: parent
            width: Math.min(parent.width - 48 * window.u, 720 * window.u)
            spacing: 20 * window.u

            Rectangle {
                width: 88 * window.u
                height: width
                radius: width / 2
                anchors.horizontalCenter: parent.horizontalCenter
                color: window.cSurface
                border.width: 1
                border.color: window.cBorder

                Text {
                    anchors.centerIn: parent
                    text: "!"
                    color: window.cDanger
                    font.family: fontSemibold.name
                    font.pixelSize: 52 * window.u
                    font.weight: Font.DemiBold
                }
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: actions.title()
                color: window.cText
                font.family: fontSemibold.name
                font.pixelSize: 34 * window.u
                font.weight: Font.DemiBold
            }

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: actions.message()
                color: window.cTextMuted
                font.family: fontRegular.name
                font.pixelSize: 18 * window.u
                lineHeight: 1.25
            }

            Item { width: 1; height: 8 * window.u }

            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 16 * window.u

                // Primary: Open settings
                Rectangle {
                    id: openBtn
                    width: 200 * window.u
                    height: 56 * window.u
                    radius: 14 * window.u
                    color: window.cAccent
                    activeFocusOnTab: true
                    focus: true
                    border.width: activeFocus ? 3 * window.u : 0
                    border.color: window.cText
                    opacity: openArea.pressed ? 0.8 : 1

                    Text {
                        anchors.centerIn: parent
                        text: "Open settings"
                        color: window.cOnAccent
                        font.family: fontSemibold.name
                        font.pixelSize: 18 * window.u
                        font.weight: Font.DemiBold
                    }
                    MouseArea { id: openArea; anchors.fill: parent; onClicked: window.openSettings() }
                    Keys.onReturnPressed: window.openSettings()
                    Keys.onEnterPressed: window.openSettings()
                    Keys.onSpacePressed: window.openSettings()
                    Keys.onRightPressed: logoutBtn.forceActiveFocus()
                    KeyNavigation.tab: logoutBtn
                }

                // Secondary: Log out
                Rectangle {
                    id: logoutBtn
                    width: 200 * window.u
                    height: 56 * window.u
                    radius: 14 * window.u
                    color: logoutArea.containsMouse || activeFocus ? window.cSurfaceHover : window.cSurface
                    activeFocusOnTab: true
                    border.width: activeFocus ? 3 * window.u : 1
                    border.color: activeFocus ? window.cText : window.cBorder
                    opacity: logoutArea.pressed ? 0.8 : 1

                    Text {
                        anchors.centerIn: parent
                        text: "Log out"
                        color: window.cText
                        font.family: fontSemibold.name
                        font.pixelSize: 18 * window.u
                        font.weight: Font.DemiBold
                    }
                    MouseArea { id: logoutArea; anchors.fill: parent; hoverEnabled: true; onClicked: actions.logOut() }
                    Keys.onReturnPressed: actions.logOut()
                    Keys.onEnterPressed: actions.logOut()
                    Keys.onSpacePressed: actions.logOut()
                    Keys.onLeftPressed: openBtn.forceActiveFocus()
                    KeyNavigation.tab: openBtn
                }
            }
        }
    }
}
