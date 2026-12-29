import QtQuick
import QtQuick.Controls
import Qt5Compat.GraphicalEffects
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import "../components"
import lib.vamora.althyn

Window {
    id: window
    // The layer-shell window is bigger than the panel: a transparent margin
    // (animPad) around it gives the animations room to move and scale, so the
    // rounded panel is never clipped square by the window bounds.
    readonly property int animPad: 56
    property int panelW: 550
    property int panelH: 570
    readonly property int padL: isMaximized ? 0 : Math.min(animPad, Math.max(0, posX))
    readonly property int padT: isMaximized ? 0 : Math.min(animPad, Math.max(0, posY))
    readonly property int padR: isMaximized ? 0 : animPad
    readonly property int padB: isMaximized ? 0 : animPad
    width: panelW + padL + padR
    height: panelH + padT + padB
    visible: true
    color: "transparent"
    title: "StartMenu"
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
    LayerShell.Window.margins.left: Math.max(0, posX) - padL
    LayerShell.Window.margins.top: Math.max(0, posY) - padT
    // X11: x/y are assigned by the bar (placePopup); shift by the padding so the panel lands where asked.
    function syncX11() { x = posX - padL; y = posY - padT }
    onPosXChanged: syncX11()
    onPosYChanged: syncX11()
    onPadLChanged: syncX11()
    onPadTChanged: syncX11()

    // Clicks in the transparent padding count as "outside" and close the menu.
    MouseArea {
        anchors.fill: parent
        z: -10
        onPressed: window.closeAnimated()
    }

    // ---- VamoraUI palette (zinc, follows appearance.theme) ----
    readonly property bool glass: panelBg.glass
    property color cBg: isDark ? "#18181b" : "#fafafa"        // zinc-900/50, solid
    property color cTopBar: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")    // zinc-800/100, solid
    property color cBorder: glass ? (isDark ? "#26ffffff" : "#26000000") : (isDark ? "#3f3f46" : "#d4d4d8")    // zinc-700/300
    property color cSurface: glass ? (isDark ? "#1fffffff" : "#59ffffff") : (isDark ? "#27272a" : "#f4f4f5")   // zinc-800/100 (pills / inputs)
    property color cSurfaceHover: glass ? (isDark ? "#33ffffff" : "#99ffffff") : (isDark ? "#3f3f46" : "#e4e4e7") // zinc-700/200
    property color cText: isDark ? "#f4f4f5" : "#18181b"      // zinc-100/900
    property color cTextMuted: glass ? (isDark ? "#c8c8d0" : "#3f3f46") : (isDark ? "#a1a1aa" : "#52525b") // zinc-400/600
    property color cAccent: isDark ? "#ffffff" : "#18181b"    // sole accent: white on dark, near-black on light
    property color cOnAccent: isDark ? "#09090b" : "#fafafa"  // text/icons on the accent
    // Theme colors fade instead of jumping when the theme or panel style changes.
    Behavior on cBg { ColorAnimation { duration: 220 } }
    Behavior on cTopBar { ColorAnimation { duration: 220 } }
    Behavior on cBorder { ColorAnimation { duration: 220 } }
    Behavior on cSurface { ColorAnimation { duration: 220 } }
    Behavior on cSurfaceHover { ColorAnimation { duration: 220 } }
    Behavior on cText { ColorAnimation { duration: 220 } }
    Behavior on cTextMuted { ColorAnimation { duration: 220 } }
    Behavior on cAccent { ColorAnimation { duration: 220 } }
    Behavior on cOnAccent { ColorAnimation { duration: 220 } }

    ThemeManager {
        id: themeManager
    }

    // Local QML-native mirror of themeManager.darkMode — see statusbar.qml
    // for why we don't bind directly to themeManager.darkMode.
    property bool isDark: true
    property color accentColor: "#2563eb"

    Timer {
        interval: 5000
        running: true
        repeat: true
        triggeredOnStart: true
        onTriggered: {
            var freshRadius = parseFloat(appList.getIconCornerRadius())
            if (!isNaN(freshRadius) && freshRadius !== window.iconCornerRadiusRaw) {
                window.iconCornerRadiusRaw = freshRadius
            }
        }
    }

    // Re-read on the VamoraSys change signal (about 0.1 s), so theme changes show live.
    ThemeWatcher {
        onChanged: {
            isDark = themeManager.refresh()
            accentColor = themeManager.accentColor()
        }
    }

    property bool isMaximized: false
    DeviceInfo { id: devInfo }
    readonly property bool mobile: devInfo.isPhoneOrTablet()
    readonly property bool mobileMax: mobile && isMaximized
    property bool searchOpen: false
    // Top-row buttons match the control centre's GlassButton: 36/18 on phone, 26/13 on PC.
    readonly property int topH: mobileMax ? 64 : 50
    readonly property int btnSize: mobile ? 36 : 26
    readonly property int btnIcon: mobile ? 18 : 13
    readonly property int btnPad: mobile ? 22 : 16

    // Open/close animation, chosen with startmenu.animation:
    //   1 slide up (default) · 2 fade · 3 zoom up · 4 drop down · 5 bloom (rim glow)
    //   6 slide from the left · 7 spring pop from the start button.
    // Any other number falls back to 1; a maximized phone panel always rises from the bottom.
    // Every look is derived from openProgress (0 = closed, 1 = open), so closing plays it backwards.
    // The bar reads openProgress so its backdrop fades in with the panel.
    readonly property int anim: mobileMax ? 1 : ((animationId >= 1 && animationId <= 7) ? animationId : 1)
    readonly property real p: openProgress
    property real openProgress: animationId > 0 ? 0 : 1
    property bool closing: false
    NumberAnimation {
        id: enterAnim
        target: window; property: "openProgress"
        to: 1; duration: window.anim === 7 ? 420 : 340
        easing.type: window.anim === 7 ? Easing.OutBack : Easing.OutQuint
        easing.overshoot: 1.5
    }
    NumberAnimation {
        id: exitAnim
        target: window; property: "openProgress"
        to: 0; duration: 240; easing.type: Easing.InCubic
        onFinished: window.close()
    }
    function closeAnimated() {
        if (animationId > 0 && !closing) { closing = true; enterAnim.stop(); exitAnim.start() }
        else if (!closing) window.close()
    }
    property bool ignoreDeactivate: false
    // An app is being dragged out of the menu (see the grid delegate).
    property bool dragging: false
    property real normalX: 0
    property real normalY: 0
    property real normalWidth: 550
    property real normalHeight: 570
    property int statusBarHeight: 30 // set by the status bar to its real height

    // Context menu state
    property string ctxDesktopPath: ""

    // Favorites tab data (loaded on demand)
    property var favoritesApps: []

    // click outside ==> close
    onActiveChanged: {
        if (!active && !ignoreDeactivate) {
            window.closeAnimated()
        }
    }

    Timer {
        id: resizeGuardTimer
        interval: 250
        onTriggered: ignoreDeactivate = false
    }

    function toggleMaximize() {
        ignoreDeactivate = true
        resizeGuardTimer.restart()

        if (!isMaximized) {
            // posX/posY mirror x/y and are what layer-shell uses on Wayland
            normalX = window.posX
            normalY = window.posY
            normalWidth = window.panelW
            normalHeight = window.panelH

            window.x = 0
            window.y = statusBarHeight
            window.posX = 0
            window.posY = statusBarHeight
            window.panelW = Screen.width
            window.panelH = Screen.height - statusBarHeight
            isMaximized = true
        } else {
            window.x = normalX
            window.y = normalY
            window.posX = normalX
            window.posY = normalY
            window.panelW = normalWidth
            window.panelH = normalHeight
            isMaximized = false
        }
    }

    UserInfo {
        id: userInfo
    }

    AppList {
        id: appList
    }

    // --- App data from rust---
    property var allApps: []
    property var filteredApps: []
    property int homeCols: 4
    // startmenu.animation: 1-7 (see `anim` above).
    readonly property int animationId: appList.getStartMenuAnimation()
    property int cols: isMaximized ? homeCols : 5
    property real cellSize: (startmenu.width - 24) / cols
    // icons.corner_radius from VamoraSys (1-100 %, 100 = full circle), read
    // once at startup — same convention as the launcher and homescreen.
    property real iconCornerRadiusRaw: 25

    function applyFilter(text) {
        var q = text.toLowerCase().trim()
        filteredApps = (q === "")
            ? allApps.slice()
            : allApps.filter(function(a) {
                  return a.appName.toLowerCase().indexOf(q) !== -1
              })
    }

    Component.onCompleted: {
        allApps = JSON.parse(appList.getAppsJson())
        filteredApps = allApps.slice()
        iconCornerRadiusRaw = parseFloat(appList.getIconCornerRadius()) || iconCornerRadiusRaw
        homeCols = parseInt(String(appList.getHomescreenGrid()).split("x")[0]) || 4
        if (animationId > 0) enterAnim.start()
    }

    Rectangle {
        id: startmenu
        color: "transparent"
        width: window.panelW
        height: window.panelH
        // phone: top corners round while rising and flatten to 0 as the panel reaches the bar
        radius: window.mobileMax ? 24 * (1 - window.openProgress) : (isMaximized ? 0 : 24)
        y: window.padT + (window.anim === 1 ? (1 - window.p) * (isMaximized ? window.height : 44)
         : window.anim === 4 ? -(1 - window.p) * (isMaximized ? window.height : 36)
         : 0)
        x: window.padL + (window.anim === 6 ? -(1 - window.p) * 70 : 0)
        scale: (window.anim === 3 || window.anim === 5) ? 0.9 + 0.1 * window.p
             : window.anim === 7 ? 0.55 + 0.45 * window.p
             : 1
        transformOrigin: window.anim === 7 ? Item.TopLeft : (window.anim === 3 ? Item.Bottom : Item.Center)
        opacity: window.anim === 2 ? window.p
               : window.anim === 7 ? Math.min(1, window.p * 3)
               : Math.min(1, window.p * 1.8)

        PanelBackground {
            id: panelBg
            anchors.fill: parent
            z: -2
            dark: isDark
            radius: startmenu.radius
            solid: cBg
            border: cBorder
            showBorder: !(window.mobileMax || isMaximized)
            // wallpaper blur while the panel moves, the compositor's real blur once it rests
            blurActive: window.p >= 0.999
            offsetX: Math.max(0, posX) - window.padL + startmenu.x
            // keep the wallpaper aligned to the screen while the panel slides
            offsetY: Math.max(0, posY) - window.padT + startmenu.y
        }
        // bloom (animation 5): a light rim that swells and fades while the panel opens
        Rectangle {
            anchors.fill: parent
            z: 50
            enabled: false
            radius: startmenu.radius
            color: "transparent"
            border.width: 8
            border.color: window.isDark ? "#ffffff" : "#18181b"
            opacity: window.anim === 5 ? Math.sin(Math.PI * Math.min(1, window.p)) * 0.18 : 0
            visible: opacity > 0.005
        }
        Rectangle {
            anchors.fill: parent
            z: 50
            enabled: false
            radius: startmenu.radius
            color: "transparent"
            border.width: 2
            border.color: window.isDark ? "#ffffff" : "#18181b"
            opacity: window.anim === 5 ? Math.sin(Math.PI * Math.min(1, window.p)) * 0.75 : 0
            visible: opacity > 0.005
        }
        MouseArea {
            anchors.fill: parent
            z: -1
            onClicked: {
                if (ctxMenu.visible) {
                    ctxMenu.visible = false
                } else {
                    window.closeAnimated()
                }
            }
        }

        Rectangle {
            // top bar
            color: "transparent"
            width: parent.width
            height: window.topH
            clip: true

            Rectangle {
                color: (window.mobileMax || isMaximized) ? "transparent" : cTopBar
                width: parent.width
                height: parent.height + radius
                radius: isMaximized ? 0 : 24
            }

            Rectangle {
                // topbar outline fyi
                visible: !isMaximized
                color: cBorder
                width: parent.width
                height: 1
                y: window.topH - 1
            }

            Button {
                id: pfpButton
                x: window.btnPad
                y: ( parent.height / 2 ) - ( height / 2 )
                width: window.btnSize
                height: width

                background: Rectangle {
                    radius: width / 2
                    color: pfpImage.status === Image.Ready ? cSurface : accentColor
                    border.width: 1
                    border.color: pfpImage.status === Image.Ready ? cBorder : accentColor
                }

                Image {
                    id: pfpImage
                    anchors.centerIn: parent
                    width: parent.width
                    height: parent.height
                    source: userInfo.pfp_path
                    fillMode: Image.PreserveAspectCrop
                    visible: status === Image.Ready
                    smooth: false
                    sourceSize.width: 128
                    sourceSize.height: 128
                    layer.enabled: true
                    layer.effect: OpacityMask {
                        maskSource: Rectangle {
                            width: pfpImage.width
                            height: pfpImage.height
                            radius: width / 2
                        }
                    }
                }

                // Solid accent disc with the user's initial when no profile
                // picture is set.
                Text {
                    anchors.centerIn: parent
                    visible: pfpImage.status !== Image.Ready
                    text: {
                        var name = String(userInfo.full_name || userInfo.username || "").trim()
                        return name.length > 0 ? name.charAt(0).toUpperCase() : "?"
                    }
                    color: "#ffffff"
                    font.family: "Instrument Sans"
                    font.pixelSize: Math.max(11, Math.round(pfpButton.width * 0.42))
                    font.weight: Font.DemiBold
                }
            }

            // Custom VamoraUI username tooltip
            Rectangle {
                id: usernameTooltip
                visible: pfpButton.hovered
                parent: startmenu
                x: pfpButton.x + pfpButton.width / 2 - width / 2
                y: window.topH + 8
                z: 300
                width: usernameText.implicitWidth + 20
                height: 28
                radius: 8
                color: cSurface
                border.color: cBorder
                border.width: 1

                // small triangle pointer
                Canvas {
                    width: 10
                    height: 6
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.top

                    onPaint: {
                        var ctx = getContext("2d")
                        ctx.clearRect(0, 0, width, height)
                        ctx.fillStyle = cSurface
                        ctx.strokeStyle = cBorder
                        ctx.lineWidth = 1
                        ctx.beginPath()
                        ctx.moveTo(0, height)
                        ctx.lineTo(width / 2, 0)
                        ctx.lineTo(width, height)
                        ctx.closePath()
                        ctx.fill()
                        ctx.stroke()
                    }
                }

                Text {
                    id: usernameText
                    anchors.centerIn: parent
                    text: userInfo.full_name
                    color: cText
                    font.pixelSize: 12
                    font.family: "Instrument Sans"
                    font.weight: Font.Medium
                }

                Behavior on visible {
                    // instant show, instant hide — keeps it snappy like the rest of the UI
                }
            }

            TextField {
                // the search bar
                id: searchField
                visible: !window.mobileMax
                width: 284
                height: 32
                color: cText
                x: ( parent.width / 2 ) - ( width / 2 )
                y: ( parent.height / 2 ) - ( height / 2 )
                leftPadding: 35
                placeholderText: "Search"
                placeholderTextColor: cTextMuted
                font.pixelSize: 13

                onTextChanged: applyFilter(text)

                background: Rectangle {
                    color: cSurface
                    border.color: searchField.activeFocus ? cAccent : cBorder
                    border.width: 1
                    radius: 25

                    Behavior on border.color {
                        ColorAnimation { duration: 150 }
                    }
                }
                Image {
                    source: "../../assets/icons/search.svg"
                    width: 16
                    height: 16
                    anchors.verticalCenter: parent.verticalCenter
                    x: 12
                    layer.enabled: true
                    layer.effect: ColorOverlay {
                        color: cTextMuted
                    }
                }
            }

            Button {
                // grid stack view: placeholder for a future feature
                id: stackBtn
                x: window.mobile ? parent.width - width - window.btnPad : parent.width - window.btnPad - window.btnSize - 8 - width
                y: ( parent.height / 2 ) - ( height / 2 )
                width: window.btnSize
                height: width

                background: Rectangle {
                    radius: width / 2
                    color: stackBtn.hovered ? cSurfaceHover : cSurface
                    border.width: 1
                    border.color: cBorder
                }
                Image {
                    id: stackImg
                    source: "../../assets/icons/stackview.svg"
                    width: window.btnIcon
                    height: width
                    anchors.centerIn: parent
                    layer.enabled: true
                    layer.effect: ColorOverlay { color: cText }
                }
            }

            Button {
                visible: !window.mobile
                x: parent.width - width - window.btnPad
                y: ( parent.height / 2 ) - ( height / 2 )
                width: window.btnSize
                height: width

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

                onClicked: toggleMaximize()

                Image {
                    source: isMaximized ? "../../assets/icons/minimize.svg" : "../../assets/icons/maximize.svg"
                    width: window.btnIcon
                    height: width
                    anchors.centerIn: parent
                    layer.enabled: true
                    layer.effect: ColorOverlay {
                        color: cText
                    }
                }
            }

        }

        // App grid area (scrollable)
        Item {
            id: gridArea
            x: 12
            width: parent.width - 24
            y: window.topH + 6
            height: parent.height - window.topH - 6 - (window.mobileMax ? 50 + 16 + 10 : 36 + 22)
            clip: true

            GridView {
                id: appGrid
                anchors.fill: parent
                cellWidth: cellSize
                cellHeight: isMaximized ? Math.min(cellSize, 140) : cellSize
                model: startmenu.selectedCategoryIndex === 1 ? window.favoritesApps : filteredApps
                clip: true

                boundsBehavior: Flickable.StopAtBounds
                flickDeceleration: 3000
                maximumFlickVelocity: 2500

                ScrollBar.vertical: ScrollBar {
                    policy: window.mobile ? ScrollBar.AlwaysOff : ScrollBar.AsNeeded
                    width: 6

                    background: Rectangle { color: "transparent" }
                    contentItem: Rectangle {
                        radius: 3
                        color: cSurfaceHover
                    }
                }

                delegate: Item {
                    id: iconWrap
                    width: appGrid.cellWidth
                    height: appGrid.cellHeight
                    opacity: 0
                    scale: 0.75

                    Component.onCompleted: entranceAnim.start()

                    SequentialAnimation {
                        id: entranceAnim
                        PauseAnimation { duration: index * 18 }
                        ParallelAnimation {
                            NumberAnimation { target: iconWrap; property: "opacity"; to: 1; duration: 200; easing.type: Easing.OutQuad }
                            NumberAnimation { target: iconWrap; property: "scale"; to: 1;   duration: 240; easing.type: Easing.OutBack }
                        }
                    }

                    Behavior on scale {
                        NumberAnimation { duration: 130; easing.type: Easing.OutQuad }
                    }

                    GridIcon {
                        id: gridIcon
                        anchors.fill: parent
                        appName: modelData.appName
                        iconPath: modelData.iconPath
                        execStr: modelData.execStr
                        directRound: !!modelData.directRound || modelData.iconPath === ""
                        bgColor: modelData.bgColor || ""
                        iconCornerRadiusRaw: window.iconCornerRadiusRaw
                        textColor: cText
                        hoverColor: cSurfaceHover
                    }

                    // Drag an app out of the menu onto the dock or the homescreen: the
                    // .desktop file is offered as a Copy, those two pin it.
                    Drag.dragType: Drag.Automatic
                    Drag.supportedActions: Qt.CopyAction
                    Drag.proposedAction: Qt.CopyAction
                    Drag.onDragFinished: function(action) {
                        window.dragging = false
                        window.close()
                    }
                    function beginNativeDrag(gx, gy) {
                        var path = modelData.desktopPath || ""
                        if (path === "") return
                        iconWrap.grabToImage(function(result) {
                            if (!iconMouse.pressed) return   // released before the snapshot was ready
                            window.ignoreDeactivate = true
                            window.dragging = true
                            iconWrap.Drag.imageSource = result.url
                            iconWrap.Drag.hotSpot = Qt.point(gx, gy)
                            iconWrap.Drag.mimeData = {
                                "text/uri-list": encodeURI("file://" + path) + "\r\n",
                                "text/plain": path
                            }
                            iconWrap.Drag.active = true
                        })
                    }

                    MouseArea {
                        id: iconMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        propagateComposedEvents: true
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        property real pressX: 0
                        property real pressY: 0
                        property bool dragStarted: false
                        onPressed: function(mouse) { pressX = mouse.x; pressY = mouse.y; dragStarted = false }
                        onPositionChanged: function(mouse) {
                            if (!pressed || dragStarted || iconWrap.Drag.active || mouse.buttons !== Qt.LeftButton) return
                            var dx = mouse.x - pressX, dy = mouse.y - pressY
                            if (Math.sqrt(dx * dx + dy * dy) < Qt.styleHints.startDragDistance) return
                            dragStarted = true
                            iconWrap.beginNativeDrag(pressX, pressY)
                        }
                        onEntered: iconWrap.scale = 1.08
                        onExited:  iconWrap.scale = 1
                        onClicked: function(mouse) {
                            if (mouse.button === Qt.RightButton) {
                                ctxDesktopPath = modelData.desktopPath || ""
                                var pos = mapToItem(startmenu, mouse.x, mouse.y)
                                var mx = Math.min(pos.x, startmenu.width - ctxMenu.width - 6)
                                var my = Math.min(pos.y, startmenu.height - ctxMenu.height - 6)
                                ctxMenu.x = mx
                                ctxMenu.y = my
                                ctxMenu.visible = true
                            } else {
                                if (modelData.execStr !== "") {
                                    var it = gridIcon.iconItem
                                    var sp = it.mapToItem(null, 0, 0)
                                    var sz = it.width
                                    var ex = modelData.execStr
                                    var ox = Math.max(0, window.posX) + sp.x
                                    var oy = Math.max(0, window.posY) + sp.y
                                    var rr = it.radiusFor(sz)
                                    var bg = gridIcon.effectiveBgColor
                                    // the snapshot is taken before the popup closes
                                    var go = function(ok) { appList.noteLaunchOrigin(ox, oy, sz, sz, rr, ok, bg + " fade"); appList.launchApp(ex); window.close() }
                                    if (!it.grabToImage(function(res) { go(res.saveToFile(appList.launchIconFile())) })) go(false)
                                }
                            }
                        }
                    }
                }
            }
        }

        // ── Context menu ──────────────────────────────────────────────────────
        Rectangle {
            id: ctxMenu
            visible: false
            z: 200
            width: 192
            radius: 10
            color: cSurface
            border.color: cBorder
            border.width: 1
            height: ctxMenuItems.height + 10

            // Dismiss layer — transparent, covers the rest of the window
            MouseArea {
                parent: startmenu
                anchors.fill: parent
                z: ctxMenu.z - 1
                enabled: ctxMenu.visible
                onClicked: ctxMenu.visible = false
            }

            Column {
                id: ctxMenuItems
                anchors.top: parent.top
                anchors.topMargin: 5
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 5
                anchors.rightMargin: 5
                spacing: 2

                // "Add to Dock"
                Rectangle {
                    width: parent.width
                    height: 34
                    radius: 6
                    color: dockMa.containsMouse ? cSurfaceHover : "transparent"

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        spacing: 8
                        Item {
                            width: 14; height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            Image {
                                id: iconDock
                                anchors.fill: parent
                                source: "../../assets/icons/bottom-panel-open.svg"
                                smooth: true
                            }
                            ColorOverlay {
                                anchors.fill: iconDock
                                source: iconDock
                                color: cText
                            }
                        }
                        Text {
                            text: "Add to Dock"
                            color: cText
                            font.pixelSize: 13
                            font.family: "Instrument Sans"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    MouseArea {
                        id: dockMa
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            appList.copyToDock(ctxDesktopPath)
                            ctxMenu.visible = false
                        }
                    }
                }

                // "Add to Homescreen"
                Rectangle {
                    width: parent.width
                    height: 34
                    radius: 6
                    color: hsMa.containsMouse ? cSurfaceHover : "transparent"

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        spacing: 8
                        Item {
                            width: 14; height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            Image {
                                id: iconHomescreen
                                anchors.fill: parent
                                source: "../../assets/icons/home.svg"
                                smooth: true
                            }
                            ColorOverlay {
                                anchors.fill: iconHomescreen
                                source: iconHomescreen
                                color: cText
                            }
                        }
                        Text {
                            text: "Add to Homescreen"
                            color: cText
                            font.pixelSize: 13
                            font.family: "Instrument Sans"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    MouseArea {
                        id: hsMa
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            appList.copyToDesktop(ctxDesktopPath)
                            ctxMenu.visible = false
                        }
                    }
                }

                // Divider
                Rectangle {
                    width: parent.width - 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 1
                    color: cBorder
                    opacity: 0.6
                }

                // "Add to Favorite"
                Rectangle {
                    width: parent.width
                    height: 34
                    radius: 6
                    color: favMa.containsMouse ? cSurfaceHover : "transparent"

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        spacing: 8
                        Item {
                            width: 14; height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            Image {
                                id: iconFavorite
                                anchors.fill: parent
                                source: "../../assets/icons/star.svg"
                                smooth: true
                            }
                            ColorOverlay {
                                anchors.fill: iconFavorite
                                source: iconFavorite
                                color: cText
                            }
                        }
                        Text {
                            text: "Add to Favorite"
                            color: cText
                            font.pixelSize: 13
                            font.family: "Instrument Sans"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    MouseArea {
                        id: favMa
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            appList.copyToFavorites(ctxDesktopPath)
                            ctxMenu.visible = false
                        }
                    }
                }

                // Divider
                Rectangle {
                    width: parent.width - 8
                    anchors.horizontalCenter: parent.horizontalCenter
                    height: 1
                    color: cBorder
                    opacity: 0.6
                }

                // "App Info"
                Rectangle {
                    width: parent.width
                    height: 34
                    radius: 6
                    color: infoMa.containsMouse ? cSurfaceHover : "transparent"

                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        spacing: 8
                        Item {
                            width: 14; height: 14
                            anchors.verticalCenter: parent.verticalCenter
                            Image {
                                id: iconInfo
                                anchors.fill: parent
                                source: "../../assets/icons/info.svg"
                                smooth: true
                            }
                            ColorOverlay {
                                anchors.fill: iconInfo
                                source: iconInfo
                                color: cText
                            }
                        }
                        Text {
                            text: "App Info"
                            color: cText
                            font.pixelSize: 13
                            font.family: "Instrument Sans"
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                    MouseArea {
                        id: infoMa
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            // placeholder — no action yet
                            ctxMenu.visible = false
                        }
                    }
                }
            }
        }
        // ── End context menu ──────────────────────────────────────────────────

        // Always on bottom navbar (https://vamora.vercel.app/blog/vamui)
        property int selectedCategoryIndex: 0

        onSelectedCategoryIndexChanged: {
            if (selectedCategoryIndex === 1) {
                window.favoritesApps = JSON.parse(appList.getFavoritesJson())
            }
        }

        Rectangle {
            id: bottomNav
            readonly property bool mm: window.mobileMax
            readonly property bool collapsed: mm && window.searchOpen
            width: mm ? (collapsed ? 50 : 168) : 168
            height: mm ? 50 : 38
            color: collapsed ? cAccent : cSurface
            border.width: 1
            border.color: collapsed ? cAccent : cBorder
            x: mm ? (collapsed ? 16 : (parent.width - 228) / 2) : (parent.width - width) / 2
            y: parent.height - height - (mm ? 16 : 14)
            radius: 50
            clip: true

            Behavior on width { enabled: bottomNav.mm; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
            Behavior on x { enabled: bottomNav.mm; NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }

            readonly property int btnWidth: 52
            readonly property int btnSpacing: 4

            // collapsed: a circle showing the current category, tap to go back
            Image {
                id: collapsedIcon
                anchors.centerIn: parent
                width: 18; height: 18
                opacity: bottomNav.collapsed ? 1 : 0
                visible: opacity > 0
                Behavior on opacity { NumberAnimation { duration: 160 } }
                source: startmenu.selectedCategoryIndex === 0 ? "../../assets/icons/apps.svg"
                      : startmenu.selectedCategoryIndex === 1 ? "../../assets/icons/star.svg"
                      : "../../assets/icons/history.svg"
                layer.enabled: true
                layer.effect: ColorOverlay { color: cOnAccent }
            }
            MouseArea {
                anchors.fill: parent
                z: 5
                enabled: bottomNav.collapsed
                onClicked: { window.searchOpen = false; mSearchInput.text = ""; mSearchInput.focus = false }
            }

            Rectangle {
                id: selectOverlay
                height: parent.height - 8
                width: bottomNav.btnWidth
                radius: height / 2
                color: cAccent
                anchors.verticalCenter: parent.verticalCenter
                opacity: bottomNav.collapsed ? 0 : 1
                x: navRow.x + startmenu.selectedCategoryIndex * (bottomNav.btnWidth + bottomNav.btnSpacing)

                Behavior on x {
                    NumberAnimation { duration: 250; easing.type: Easing.OutQuart }
                }
            }

            Row {
                id: navRow
                opacity: bottomNav.collapsed ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: 140 } }
                anchors.centerIn: parent
                spacing: bottomNav.btnSpacing
                height: parent.height

                Button {
                    width: bottomNav.btnWidth
                    height: parent.height
                    background: Rectangle { color: "#00000000" }

                    Image {
                        id: appsIcon
                        anchors.centerIn: parent
                        source: "../../assets/icons/apps.svg"
                        width: 16
                        height: 16
                    }
                    ColorOverlay {
                        anchors.fill: appsIcon
                        source: appsIcon
                        color: startmenu.selectedCategoryIndex === 0 ? cOnAccent : cText
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: startmenu.selectedCategoryIndex = 0
                    }
                }
                Button {
                    width: bottomNav.btnWidth
                    height: parent.height
                    background: Rectangle { color: "#00000000" }

                    Image {
                        id: starIcon
                        anchors.centerIn: parent
                        source: "../../assets/icons/star.svg"
                        width: 16
                        height: 16
                    }
                    ColorOverlay {
                        anchors.fill: starIcon
                        source: starIcon
                        color: startmenu.selectedCategoryIndex === 1 ? cOnAccent : cText
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: startmenu.selectedCategoryIndex = 1
                    }
                }
                Button {
                    width: bottomNav.btnWidth
                    height: parent.height
                    background: Rectangle { color: "#00000000" }

                    Image {
                        id: historyIcon
                        anchors.centerIn: parent
                        source: "../../assets/icons/history.svg"
                        width: 16
                        height: 16
                    }
                    ColorOverlay {
                        anchors.fill: historyIcon
                        source: historyIcon
                        color: startmenu.selectedCategoryIndex === 2 ? cOnAccent : cText
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: startmenu.selectedCategoryIndex = 2
                    }
                }
            }
        }

        // Mobile: the search lives in the bottom stack, never on top (VamUI "always on bottom").
        Rectangle {
            id: mSearch
            visible: window.mobileMax
            height: 50
            radius: 25
            color: cSurface
            border.width: 1
            border.color: mSearchInput.activeFocus ? cAccent : cBorder
            x: bottomNav.x + bottomNav.width + 10
            width: window.searchOpen ? parent.width - 16 - (16 + 50 + 10) : 50
            y: parent.height - height - 16
            clip: true
            Behavior on width { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }

            Image {
                x: window.searchOpen ? 16 : 16
                anchors.verticalCenter: parent.verticalCenter
                width: 18; height: 18
                source: "../../assets/icons/search.svg"
                layer.enabled: true
                layer.effect: ColorOverlay { color: window.searchOpen ? cTextMuted : cText }
            }
            TextField {
                id: mSearchInput
                visible: window.searchOpen
                anchors.fill: parent
                leftPadding: 46
                rightPadding: 16
                color: cText
                placeholderText: "Search"
                placeholderTextColor: cTextMuted
                font.pixelSize: 15
                background: Item {}
                onTextChanged: applyFilter(text)
                onActiveFocusChanged: if (!activeFocus && text === "") window.searchOpen = false
            }
            MouseArea {
                anchors.fill: parent
                enabled: !window.searchOpen
                onClicked: { window.searchOpen = true; mSearchInput.forceActiveFocus() }
            }
        }
    }
}
