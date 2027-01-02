import QtQuick
import Qt5Compat.GraphicalEffects
import QtQuick.Window
import lib.vamora.althyn.powermenu

Window {
    id: window
    visible: false
    x: Screen.virtualX
    y: Screen.virtualY
    width: Screen.width
    height: Screen.height
    title: "althyn-power"
    objectName: "althyn-power"
    color: "transparent"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool

    readonly property bool darkMode: isDark
    readonly property color cBg: darkMode ? "#18181b" : "#fafafa"
    readonly property color cTopBar: darkMode ? "#27272a" : "#ffffff"
    readonly property color cBorder: glass ? (darkMode ? "#26ffffff" : "#26000000") : (darkMode ? "#3f3f46" : "#d4d4d8")
    readonly property color cSurface: glass ? (darkMode ? "#1fffffff" : "#59ffffff") : (darkMode ? "#27272a" : "#ffffff")
    readonly property color cSurfaceHover: glass ? (darkMode ? "#33ffffff" : "#80ffffff") : (darkMode ? "#3f3f46" : "#e4e4e7")
    readonly property color cText: darkMode ? "#f4f4f5" : "#18181b"
    readonly property color cTextMuted: darkMode ? "#a1a1aa" : "#71717a"
    readonly property color cTextFaint: darkMode ? "#71717a" : "#a1a1aa"
    readonly property color cAccent: darkMode ? "#ffffff" : "#2563eb"
    readonly property color cOnAccent: darkMode ? "#09090b" : "#ffffff"
    readonly property color cBackdrop: darkMode ? "#B309090B" : "#B3F4F4F5"

    property string confirmAction: ""
    property string confirmTitle: ""
    property string confirmDetail: ""
    property string pendingAction: ""
    property bool readyForFocus: false
    property bool isClosing: false
    // Real desktop capture when available; the blurred wallpaper is only the
    // fallback for sessions where screen capture is unavailable.
    property string backdropSource: ""
    // Accessibility preferences (accessibility.* in VamoraSys).
    readonly property bool reduceMotion: themeManager.reduceMotion()
    readonly property real textScale: themeManager.textScale()
    function fpx(base) { return Math.max(window.full ? 11 : 10, Math.round(base * textScale)) }

    FontLoader {
        id: fontRegular
        source: "../../assets/fonts/instrument-sans/InstrumentSans-Regular.ttf"
    }
    FontLoader {
        id: fontMedium
        source: "../../assets/fonts/instrument-sans/InstrumentSans-Medium.ttf"
    }
    FontLoader {
        id: fontSemibold
        source: "../../assets/fonts/instrument-sans/InstrumentSans-SemiBold.ttf"
    }

    property bool isDark: true
    property string panelStyle: "tint"
    property string accentColor: "#2563eb"
    // Phone: the whole screen is glass. PC: the card keeps the plain white/black look,
    // and the glass is the backdrop behind it (same as the panels and the status bar).
    readonly property bool panelGlass: panelStyle !== "normal"
    readonly property bool glass: panelGlass && full
    // Phone-sized screens: the card fills the screen (like the start menu),
    // so the status bar sits on the same glass instead of on a dimmed desktop.
    readonly property bool full: width <= 700

    function refreshTheme() {
        window.isDark = themeManager.refresh()
        window.panelStyle = String(themeManager.panelStyle())
        window.accentColor = String(themeManager.accentColor())
    }

    ThemeManager {
        id: themeManager
        onSettingsChanged: window.refreshTheme()
    }
    UserInfo { id: userInfo }
    PowerActions { id: powerActions }

    property var powerFeatures: [
        { action: "lock", title: "Lock screen", detail: "Secure this session", icon: "../../assets/icons/lock.svg" },
        { action: "sleep", title: "Sleep", detail: "Suspend the session", icon: "../../assets/icons/moon.svg" },
        { action: "hibernate", title: "Hibernate", detail: "Save state to disk", icon: "../../assets/icons/hibernate.svg" },
        { action: "logout", title: "Log out", detail: "End this session", icon: "../../assets/icons/logout.svg" },
        { action: "restart", title: "Restart", detail: "Reboot the computer", icon: "../../assets/icons/restart.svg" },
        { action: "shutdown", title: "Shut down", detail: "Power off the computer", icon: "../../assets/icons/shutdown.svg" }
    ]

    function beginAction(action, title, detail) {
        confirmAction = action
        confirmTitle = title
        confirmDetail = detail
    }

    function dismiss() {
        if (confirmAction !== "") {
            confirmAction = ""
            confirmTitle = ""
            confirmDetail = ""
        } else {
            closeWithAnimation()
        }
    }

    function runConfirmedAction() {
        pendingAction = confirmAction
        confirmAction = ""
        closeWithAnimation()
    }

    Timer {
        interval: 1000
        running: window.visible && !window.isClosing
        repeat: true
        onTriggered: powerActions.barPanel(true)
    }

    function closeWithAnimation() {
        if (isClosing)
            return

        isClosing = true
        readyForFocus = false
        powerActions.barPanel(false)
        panel.opacity = 0
        panel.scale = 0.96
        backdropShade.opacity = 0
        closeTimer.restart()
    }

    onActiveChanged: {
        if (readyForFocus && !active && visible)
            closeWithAnimation()
    }

    Timer {
        id: closeTimer
        interval: window.reduceMotion ? 0 : 180
        onTriggered: {
            if (window.pendingAction !== "") {
                powerActions.executeAction(window.pendingAction)
                window.pendingAction = ""
            }
            window.close()
        }
    }

    Item {
        id: scene
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: window.dismiss()

        Image {
            id: desktopImage
            anchors.fill: parent
            fillMode: Image.Stretch
            cache: false
            visible: source !== "" && !window.panelGlass
            smooth: true
            layer.enabled: visible
            layer.effect: FastBlur {
                radius: 34
                transparentBorder: false
            }
        }

        GlassBackdrop {
            id: glassBackdrop
            anchors.fill: parent
            visible: window.panelGlass && !window.full
            dark: window.darkMode
            tinted: window.panelStyle === "tint" || window.panelStyle === "accent"
            accent: window.panelStyle === "accent" ? window.accentColor : "transparent"
            source: window.backdropSource
            offsetX: 0
            offsetY: Screen.height - window.height
            // Compositor blur of what is actually behind the overlay.
            blurApi: themeManager
            blurActive: window.panelGlass && !window.full
            cornerRadius: 0
        }

        Rectangle {
            id: backdropShade
            anchors.fill: parent
            visible: !window.panelGlass
            color: window.cBackdrop
            opacity: 0

            Behavior on opacity {
                NumberAnimation { duration: window.reduceMotion ? 0 : 180; easing.type: Easing.OutCubic }
            }
        }

        // This is intentionally a single click-catcher: clicking anywhere
        // outside the card cancels the menu (or its pending confirmation).
        MouseArea {
            anchors.fill: parent
            z: 2
            onClicked: window.dismiss()
        }

        Rectangle {
            id: panel
            width: window.full ? window.width : Math.min(470, window.width - 48)
            height: window.full ? window.height : Math.min(590, window.height - 48)
            anchors.centerIn: parent
            z: 3
            radius: window.full ? 0 : 24
            color: window.glass ? "transparent" : window.cBg
            border.width: window.full ? 0 : 1
            border.color: window.cBorder
            opacity: 0
            scale: 0.96

            // Same glass as the start menu and control center.
            Item {
                anchors.fill: parent
                visible: window.glass
                z: -1
                layer.enabled: window.glass
                layer.effect: OpacityMask {
                    maskSource: Rectangle { width: panel.width; height: panel.height; radius: panel.radius }
                }
                GlassBackdrop {
                    anchors.fill: parent
                    dark: window.darkMode
                    tinted: window.panelStyle === "tint" || window.panelStyle === "accent"
                    accent: window.panelStyle === "accent" ? window.accentColor : "transparent"
                    source: window.backdropSource
                    offsetX: panel.x
                    offsetY: panel.y
                    // Compositor blur of what is actually behind the overlay.
                    blurApi: themeManager
                    blurActive: window.glass
                    cornerRadius: panel.radius
                }
            }

            Behavior on opacity {
                NumberAnimation { duration: window.reduceMotion ? 0 : 180; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                NumberAnimation { duration: window.reduceMotion ? 0 : 220; easing.type: Easing.OutBack }
            }

            // The panel itself sits above the backdrop click-catcher.
            MouseArea {
                anchors.fill: parent
                onClicked: mouse.accepted = true
            }

            Rectangle {
                id: panelHeader
                width: parent.width
                height: 170
                radius: panel.radius
                color: window.glass ? "transparent" : window.cTopBar

                Rectangle {
                    width: parent.width
                    height: parent.height / 2
                    y: parent.height / 2
                    visible: !window.glass
                    color: parent.color
                }

                Rectangle {
                    width: parent.width
                    height: 1
                    y: parent.height - 1
                    visible: !window.glass
                    color: window.cBorder
                }

                Column {
                    anchors.centerIn: parent
                    spacing: 10

                    Item {
                        width: 82
                        height: 82
                        anchors.horizontalCenter: parent.horizontalCenter

                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: pfpImage.status === Image.Ready ? window.cSurface : window.accentColor
                            border.width: 1
                            border.color: pfpImage.status === Image.Ready ? window.cBorder : window.accentColor
                        }

                        // Solid accent disc with the user's initial when no
                        // profile picture is available.
                        Text {
                            anchors.centerIn: parent
                            visible: pfpImage.status !== Image.Ready
                            text: {
                                var name = String(userInfo.username || "").trim()
                                return name.length > 0 ? name.charAt(0).toUpperCase() : "?"
                            }
                            color: "#ffffff"
                            font.family: fontSemibold.name
                            font.pixelSize: 33
                        }

                        Image {
                            id: pfpImage
                            anchors.fill: parent
                            source: userInfo.pfp_path
                            fillMode: Image.PreserveAspectCrop
                            smooth: true
                            visible: status === Image.Ready
                            layer.enabled: true
                            layer.effect: OpacityMask {
                                maskSource: Rectangle {
                                    width: pfpImage.width
                                    height: pfpImage.height
                                    radius: width / 2
                                }
                            }
                        }

                        // Keep the frame on top of the image so the face
                        // always reads as contained by the circular avatar.
                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: "transparent"
                            border.width: 1
                            border.color: pfpImage.status === Image.Ready ? window.cBorder : window.accentColor
                        }
                    }

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: userInfo.username || "Vamora user"
                        color: window.cText
                        font.family: fontSemibold.name
                        font.pixelSize: 18
                    }
                }
            }

            Column {
                id: content
                anchors.top: panelHeader.bottom
                anchors.topMargin: 22
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 22
                anchors.rightMargin: 22
                spacing: 14

                Text {
                    text: "Power menu"
                    color: window.cText
                    font.family: fontSemibold.name
                    font.pixelSize: 16
                }

                Text {
                    text: "Choose what you want to do with this session."
                    color: window.cTextMuted
                    font.family: fontRegular.name
                    font.pixelSize: 12
                }

                Grid {
                    id: featureGrid
                    columns: 2
                    rowSpacing: 10
                    columnSpacing: 10
                    width: parent.width

                    Repeater {
                        model: window.powerFeatures

                        Item {
                            width: (featureGrid.width - featureGrid.columnSpacing) / 2
                            height: 92

                            Rectangle {
                                id: featureCard
                                anchors.fill: parent
                                radius: 14
                                color: cardMouse.containsMouse ? window.cSurfaceHover : window.cSurface
                                border.width: 1
                                border.color: window.glass ? "transparent" : (cardMouse.containsMouse ? window.cTextFaint : window.cBorder)
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: modelData.title
                                Accessible.description: modelData.detail
                                Accessible.onPressAction: window.beginAction(modelData.action, modelData.title, modelData.detail)
                                Keys.onReturnPressed: window.beginAction(modelData.action, modelData.title, modelData.detail)
                                Keys.onSpacePressed: window.beginAction(modelData.action, modelData.title, modelData.detail)

                                Rectangle {
                                    anchors.fill: parent
                                    anchors.margins: 2
                                    radius: 12
                                    color: "transparent"
                                    border.width: 2
                                    border.color: window.cAccent
                                    visible: parent.activeFocus
                                }

                                Behavior on color {
                                    ColorAnimation { duration: window.reduceMotion ? 0 : 120 }
                                }
                                Behavior on border.color {
                                    ColorAnimation { duration: window.reduceMotion ? 0 : 120 }
                                }

                                Image {
                                    id: featureIcon
                                    x: 16
                                    y: 18
                                    width: 22
                                    height: 22
                                    source: modelData.icon
                                    smooth: true
                                }
                                ColorOverlay {
                                    anchors.fill: featureIcon
                                    source: featureIcon
                                    color: window.darkMode ? "#f4f4f5" : "#27272a"
                                }

                                Column {
                                    x: 16
                                    y: 51
                                    spacing: 2

                                    Text {
                                        text: modelData.title
                                        color: window.cText
                                        font.family: fontMedium.name
                                        font.pixelSize: 13
                                    }
                                    Text {
                                        text: modelData.detail
                                        color: window.cTextMuted
                                        font.family: fontRegular.name
                                        font.pixelSize: window.fpx(10)
                                    }
                                }

                                MouseArea {
                                    id: cardMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: window.beginAction(
                                        modelData.action,
                                        modelData.title,
                                        modelData.detail
                                    )
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: confirmDialog
                visible: window.confirmAction !== ""
                anchors.fill: parent
                radius: 24
                color: window.glass ? (window.darkMode ? "#cc18181b" : "#ccfafafa") : window.cBg
                z: 10

                Column {
                    anchors.centerIn: parent
                    width: parent.width - 76
                    spacing: 16

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: "Confirm action"
                        color: window.cText
                        font.family: fontSemibold.name
                        font.pixelSize: 20
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: "Run “" + window.confirmTitle + "”?"
                        color: window.cText
                        font.family: fontMedium.name
                        font.pixelSize: 15
                    }

                    Text {
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: window.confirmDetail
                        color: window.cTextMuted
                        font.family: fontRegular.name
                        font.pixelSize: 12
                    }

                    Row {
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 10

                        Rectangle {
                            width: 112
                            height: 40
                            radius: 12
                            color: window.cSurface
                            border.width: 1
                            border.color: window.cBorder
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: "Cancel"
                            Accessible.onPressAction: window.dismiss()
                            Keys.onReturnPressed: window.dismiss()
                            Keys.onEscapePressed: window.dismiss()
                            Keys.onSpacePressed: window.dismiss()

                            Text {
                                anchors.centerIn: parent
                                text: "Cancel"
                                color: window.cText
                                font.family: fontMedium.name
                                font.pixelSize: 13
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: window.dismiss()
                            }
                        }

                        Rectangle {
                            width: 112
                            height: 40
                            radius: 12
                            color: window.darkMode ? "#f4f4f5" : "#2563eb"
                            activeFocusOnTab: true
                            Accessible.role: Accessible.Button
                            Accessible.name: "Continue"
                            Accessible.onPressAction: window.runConfirmedAction()
                            Keys.onReturnPressed: window.runConfirmedAction()
                            Keys.onSpacePressed: window.runConfirmedAction()

                            Text {
                                anchors.centerIn: parent
                                text: "Continue"
                                color: window.cOnAccent
                                font.family: fontMedium.name
                                font.pixelSize: 13
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: window.runConfirmedAction()
                            }
                        }
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        // Capture while this window is still hidden so the overlay is not in
        // its own backdrop. There is no repeating screenshot or theme timer.
        var capturedPath = powerActions.captureScreen()
        themeManager.watchSettings()
        window.refreshTheme()
        // Wayland has no root-window capture: fall back to the blurred wallpaper.
        desktopImage.source = capturedPath !== "" ? capturedPath : powerActions.wallpaperPath()
        window.backdropSource = desktopImage.source

        window.visible = true
        powerActions.barPanel(true)
        backdropShade.opacity = 1
        panel.opacity = 1
        panel.scale = 1
        window.readyForFocus = true
        scene.forceActiveFocus()
    }
}