import QtQuick
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import "../components"
import lib.vamora.althyn

Window {
    id: window
    visible: true
    color: "transparent"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.Tool | Qt.NoDropShadowWindowHint

    // Wayland (layer-shell). Bottom-anchored, full output width (the
    // transparent area is the same hover/reveal strip as on X11); never
    // reserves space, so maximized windows use the whole screen. Ignored on X11.
    LayerShell.Window.scope: "althyn-dock"
    LayerShell.Window.layer: LayerShell.Window.LayerTop
    // Bottom only (no left/right): the surface keeps the width we ask for and
    // is centred, so the transparent sides stay clickable for what is beneath.
    LayerShell.Window.anchors: LayerShell.Window.AnchorBottom
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.exclusionZone: -1
    title: "Vamora Dock"

    // ---- Vamora/AlthynUI palette (zinc, follows appearance.theme + panel style) ----
    // The bar itself is a PanelBackground, the same material as the start menu and
    // control center; these are the colors of what sits on it (hover label).
    property bool isDark: true
    property color cTipBg: isDark ? "#CC09090b" : "#E6fafafa"
    property color cTipBorder: isDark ? "#26ffffff" : "#26000000"
    property color cTipText: isDark ? "#f4f4f5" : "#18181b"
    // accessibility.reduce_motion: cut animations and the unlock motion.
    readonly property bool reduceMotion: themeManager.reduceMotion()
    Behavior on cTipBg { ColorAnimation { duration: window.reduceMotion ? 0 : 220 } }
    Behavior on cTipBorder { ColorAnimation { duration: window.reduceMotion ? 0 : 220 } }
    Behavior on cTipText { ColorAnimation { duration: window.reduceMotion ? 0 : 220 } }
    // Solid-panel colors, same values as the start menu's.
    readonly property color cSolid: isDark ? "#18181b" : "#fafafa"
    readonly property color cSolidBorder: isDark ? "#3f3f46" : "#d4d4d8"
    ThemeManager { id: themeManager }
    ThemeWatcher {
        onChanged: window.isDark = themeManager.refresh()
    }

    readonly property int iconSize: 52
    readonly property int iconSpacing: 10
    readonly property int dockPadding: 10
    readonly property int dockMarginBottom: 10
    readonly property int slideDuration: window.reduceMotion ? 0 : 180
    // Extra space reserved above the bar so DockIcon's hover tooltip has
    // somewhere to render — without this the window is exactly bar-height
    // tall and the tooltip gets clipped by the window's own top edge.
    readonly property int tooltipHeadroom: 40
    // How tall the actual OS window is while "hidden": a thin sliver
    // spanning the full screen width, so the mouse can still be detected
    // anywhere along the bottom edge to re-summon the dock, while the rest
    // of the screen's bottom edge stays free for clicks into whatever's
    // maximized underneath. Kept at 3px rather than a literal 1px — a
    // single device pixel is thinner than normal mouse jitter, so the
    // cursor kept drifting in and out of it on its own and re-triggering
    // the whole show/hide cycle even with the hover debounce below.
    readonly property int hiddenWindowHeight: 3
    // Monocle navigation bar height (0 = no bar).
    property int navInset: 0
    // With the bar, the bottom edge is also where swipes start: only a pointer
    // that rests there this long brings a hidden dock back.
    readonly property int navRevealDelay: 1000
    readonly property int visibleWindowHeight: iconSize + dockPadding * 2 + dockMarginBottom + tooltipHeadroom

    property var apps: []
    // Apps with an open window that are not pinned: they join the dock while
    // they run and leave when their last window closes.
    property var runningApps: []
    property string runningJson: "[]"
    // Phone/tablet in monocle: a second, minimal layout. Only the first compactMax
    // pinned apps, never the running-only ones (dockModel.isCompactDock()).
    property bool compact: false
    readonly property int compactMax: 4
    readonly property var allApps: compact ? apps.slice(0, compactMax) : apps.concat(runningApps)
    property var windowStates: ({})
    readonly property int dockBarWidth: allApps.length > 0
        ? allApps.length * iconSize + (allApps.length - 1) * iconSpacing + dockPadding * 2
        : iconSize + dockPadding * 2
    // icons.corner_radius from VamoraSys (1-100 %, 100 = full circle), same
    // convention as the launcher, homescreen and start menu.
    property real iconCornerRadiusRaw: 25
    // Dock bar background follows the same corner-radius setting as the
    // icons inside it, scaled against its own height (32 = full pill,
    // same "32 at any size" convention as the icons).
    readonly property real dockBarRadius: Math.max(1, Math.min(iconCornerRadiusRaw, 100)) / 100 * ((iconSize + dockPadding * 2) / 2)

    // Only as wide as the dock plus a little hover margin, centred. Everything
    // to the left/right of it (even the 3px edge strip) belongs to the windows
    // and desktop underneath; the window grows with the dock as apps are added.
    // Never wider than the output: layer-shell clamps the surface, which would
    // otherwise leave the QML window and its contents disagreeing on the width.
    width: Math.min(screen.width, Math.max(dockBarWidth + 120, menuApp !== null ? 260 : 0))
    // No Behavior here on purpose — resizing the actual OS window every
    // animation frame is what caused the lag. The window snaps instantly;
    // only the bar inside it animates. See windowExpanded below.
    height: windowExpanded ? visibleWindowHeight : hiddenWindowHeight
    x: (screen.width - width) / 2
    y: screen.height - height

    DockModel {
        id: dockModel
    }

    DockAutoHide {
        id: autoHide
    }

    // Phone/tablet: swiping up on the dock opens the start menu.
    DragHandler {
        property bool fired: false
        target: null
        enabled: dockModel.isTouchDevice()
        onActiveChanged: if (active) fired = false
        onTranslationChanged: {
            if (active && !fired && translation.y < -40 && Math.abs(translation.x) < -translation.y * 0.6) {
                fired = true
                dockModel.openStartMenu("maximized")
            }
        }
    }

    function load() {
        refreshCompact()
        apps = JSON.parse(dockModel.getAppsJson())
        refreshWindowStates()
        iconCornerRadiusRaw = parseFloat(dockModel.getIconCornerRadius()) || iconCornerRadiusRaw
    }

    function refreshWindowStates() {
        var parsed = JSON.parse(dockModel.getWindowStatesJson())
        var next = ({})
        for (var i = 0; i < parsed.length; ++i) {
            next[parsed[i].execStr] = parsed[i]
        }
        windowStates = next
        // Only replace the list when it really changed, so the icons (and their
        // hover animation) are not rebuilt every poll.
        if (compact) return
        var run = String(dockModel.getRunningAppsJson())
        if (run !== runningJson) {
            runningJson = run
            runningApps = JSON.parse(run)
        }
    }

    function windowStateFor(execStr) {
        return windowStates[execStr] || { windowCount: 0, focusedIndex: -1 }
    }

    Component.onCompleted: load()

    // Wayland: the compositor's first configure can arrive with the size from before
    // load() filled the dock, and Qt then keeps that size while the binding still
    // reads the new one, so nothing resizes until the width changes again (a new
    // icon). Re-assert the width once after the first configure, then rebind.
    Timer {
        interval: 400
        running: true
        onTriggered: {
            window.width = Math.min(screen.width, window.dockBarWidth + 120)
            window.width = Qt.binding(function() { return Math.min(screen.width, Math.max(window.dockBarWidth + 120, window.menuApp !== null ? 260 : 0)) })
        }
    }

    // Dock contents (~/.VamoraSys/althyn/dock/contents/*.desktop) and
    // icons.corner_radius can both change while the dock is running —
    // the dock never closes, so it re-scans periodically rather than
    // only reading once at startup like the launcher does.
    Timer {
        interval: 3000
        running: true
        repeat: true
        onTriggered: {
            if (window.iconDragging) return
            window.refreshCompact()
            apps = JSON.parse(dockModel.getAppsJson())
            var freshRadius = parseFloat(dockModel.getIconCornerRadius())
            if (!isNaN(freshRadius) && freshRadius !== window.iconCornerRadiusRaw) {
                window.iconCornerRadiusRaw = freshRadius
            }
        }
    }

    // Window state changes are much more frequent than dock-content changes.
    // Keep this poll cheap and separate so a focused window never rebuilds
    // the Repeater or interrupts its hover animation.
    Timer {
        interval: 250
        running: true
        repeat: true
        onTriggered: {
            window.navInset = dockModel.navInset()
            window.refreshWindowStates()
        }
    }

    property bool systemWantsHide: false
    property bool dragOver: false
    // Reordering (drag a pinned icon onto another slot): slot under the pointer
    // (-1 = none), and the move to apply once the drag has finished — like the
    // homescreen, the dragged icon is not rebuilt underneath its own drag.
    property int dropSlot: -1
    // Files dragged in from elsewhere: the gap between icons (0 = before the first)
    // they will be pinned at, -1 = none.
    property int dropGap: -1
    property bool iconDragging: false
    property string pendingMovePath: ""
    property int pendingMoveSlot: -1
    readonly property int shownPinned: Math.min(apps.length, compact ? compactMax : apps.length)
    function slotAt(px, py) {
        var p = iconRow.mapFromItem(dockDrop, px, py)
        var s = Math.floor((p.x + window.iconSpacing / 2) / (window.iconSize + window.iconSpacing))
        return Math.max(0, Math.min(window.shownPinned - 1, s))
    }
    function gapAt(px, py) {
        var p = iconRow.mapFromItem(dockDrop, px, py)
        var g = Math.round((p.x + window.iconSpacing / 2) / (window.iconSize + window.iconSpacing))
        return Math.max(0, Math.min(window.shownPinned, g))
    }
    function refreshCompact() {
        var c = dockModel.isCompactDock()
        if (c === compact) return
        compact = c
        runningApps = []
        runningJson = c ? "[]" : ""   // "" forces the running list to be re-read
    }
    readonly property bool hoverRaw: revealArea.containsMouse || dockMouseTracker.containsMouse || barHover.hovered || zoneHover.hovered || dragOver
    // Debounced: hoverRaw can flicker for a moment when the window itself
    // resizes (WMs sometimes emit a spurious enter/leave around a native
    // resize or restack), which without this caused the dock to bounce up
    // and down rapidly while hovering it over a maximized window. Entering
    // reacts instantly; leaving has to hold for a beat before it counts.
    property bool hovered: false
    onHoverRawChanged: {
        if (hoverRaw) {
            hoverLeaveGrace.stop()
            if (navInset > 0 && systemWantsHide && !hovered && !dragOver)
                navDwell.restart()
            else
                window.hovered = true
        } else {
            navDwell.stop()
            hoverLeaveGrace.restart()
        }
    }

    Timer {
        id: navDwell
        interval: window.navRevealDelay
        onTriggered: window.hovered = window.hoverRaw
    }

    Timer {
        id: hoverLeaveGrace
        interval: 150
        onTriggered: window.hovered = false
    }

    // Whether the dock SHOULD be visible right now.
    readonly property bool wantVisible: !systemWantsHide || hovered || menuApp !== null
    // Whether the OS window is currently full-sized. Kept separate from
    // wantVisible so the window only shrinks once the bar has finished
    // sliding out of view — never mid-animation.
    property bool windowExpanded: true
    // Right-click menu: the entry it is open for (modelData), or null.
    property var menuApp: null
    property real menuCenterX: 0
    onWindowExpandedChanged: if (!windowExpanded) menuApp = null

    onWantVisibleChanged: {
        if (wantVisible) {
            // Showing: expand the window FIRST, in the same tick — so the
            // slide-up animation that follows has full room and never
            // fights a resizing window. Cancel any pending shrink.
            hideDelayTimer.stop()
            windowExpanded = true
        } else {
            // Hiding: let the bar slide down first, inside the still
            // full-size window. Only shrink the window once that's done.
            hideDelayTimer.restart()
        }
    }

    Timer {
        id: hideDelayTimer
        interval: window.slideDuration
        onTriggered: window.windowExpanded = false
    }

    // Poll rather than push from a background thread — simplest option
    // while the dock only has dummy icons. shouldHide() is true whenever
    // the active window is maximized, except when it's althyn-home.
    Timer {
        interval: 80
        running: true
        repeat: true
        // Hide whenever any window is under the dock; it comes back when the
        // pointer touches the bottom edge. Nothing is reserved on screen.
        onTriggered: window.systemWantsHide = autoHide.shouldHideFor(
            (screen.width - window.dockBarWidth) / 2 - 4,
            screen.height - window.dockMarginBottom - (window.iconSize + window.dockPadding * 2) - 4,
            window.dockBarWidth + 8,
            window.dockMarginBottom + window.iconSize + window.dockPadding * 2 + 8)
    }

    // Keep the reveal target fixed to the bottom edge instead of covering the
    // whole resizable window. When the dock expands, the cursor stays over
    // this same 3px strip instead of leaving a MouseArea that just moved
    // underneath it; that was the source of the up/down hover oscillation over
    // maximized X11 windows.
    MouseArea {
        id: revealArea
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: window.hiddenWindowHeight
        hoverEnabled: true
    }

    // Where the dock WILL be once shown, plus some margin. The bar itself slides
    // in, so for a moment the pointer climbing from the bottom edge is over
    // neither the 3px strip nor the bar; without this the dock counted that as
    // "left" and dropped back down while you were reaching for it (the up/down
    // bounce when summoning a hidden dock). Uses the final position, not the
    // animated one, so it is there from the first frame.
    Item {
        id: hoverZone
        x: (parent.width - window.dockBarWidth) / 2 - 40
        width: window.dockBarWidth + 80
        y: window.visibleWindowHeight - (window.iconSize + window.dockPadding * 2) - window.dockMarginBottom - 46
        height: Math.max(0, parent.height - y)
        HoverHandler { id: zoneHover }
    }

    // Accepts .desktop files dragged from the homescreen or a file manager.
    // A Move drop (the homescreen's default) takes the file out of its source.
    DropArea {
        id: dockDrop
        anchors.fill: parent
        property bool internal: false
        // The URLs themselves only arrive with the drop on Wayland, so accept
        // on the advertised format here; addDropped() ignores non-.desktop files.
        onEntered: function(drag) {
            internal = drag.formats.indexOf("application/x-althyn-dock-item") >= 0
            var ok = internal || drag.formats.indexOf("text/uri-list") >= 0
            drag.accepted = ok
            window.dragOver = ok
            window.dropSlot = internal ? window.slotAt(drag.x, drag.y) : -1
            window.dropGap = ok && !internal ? window.gapAt(drag.x, drag.y) : -1
        }
        onPositionChanged: function(drag) {
            if (internal) window.dropSlot = window.slotAt(drag.x, drag.y)
            else if (window.dropGap >= 0) window.dropGap = window.gapAt(drag.x, drag.y)
        }
        onExited: { window.dragOver = false; window.dropSlot = -1; window.dropGap = -1; internal = false }
        onDropped: function(drop) {
            window.dragOver = false
            var slot = window.dropSlot
            var gap = window.dropGap
            window.dropSlot = -1
            window.dropGap = -1
            // One of our own pinned icons: reorder (applied in the icon's onDragFinished).
            if (internal) {
                internal = false
                window.pendingMovePath = String(drop.getDataAsString("application/x-althyn-dock-item"))
                window.pendingMoveSlot = slot
                drop.acceptProposedAction()
                return
            }
            var urls = []
            for (var i = 0; i < drop.urls.length; i++) urls.push(String(drop.urls[i]))
            // Without a file-transfer portal Qt may hand back no URLs for a
            // file list; fall back to the plain-text paths our sources also set.
            if (urls.length === 0 && drop.formats.indexOf("text/plain") >= 0) {
                var lines = String(drop.getDataAsString("text/plain")).split("\n")
                for (var j = 0; j < lines.length; j++) {
                    var l = lines[j].trim()
                    if (l.indexOf("/") === 0) urls.push("file://" + l)
                    else if (l.indexOf("file://") === 0) urls.push(l)
                }
            }
            drop.accept()
            dockModel.addDroppedAt(urls.join("\n"), drop.proposedAction === Qt.MoveAction, gap < 0 ? window.shownPinned : gap)
            window.load()
        }
    }

    Rectangle {
        id: dockBar
        width: window.dockBarWidth
        height: window.iconSize + window.dockPadding * 2
        radius: window.dockBarRadius
        color: "transparent"
        anchors.horizontalCenter: parent.horizontalCenter

        // Same panel material as the start menu / control center (solid, blur or tint,
        // chosen by appearance.panel_style). offsetX/Y = this bar's screen position,
        // so the blurred wallpaper lines up with the real one.
        PanelBackground {
            anchors.fill: parent
            z: -1
            dark: window.isDark
            radius: window.dockBarRadius
            solid: window.cSolid
            border: window.cSolidBorder
            offsetX: (screen.width - window.width) / 2 + dockBar.x
            offsetY: screen.height - window.height + dockBar.y
            // real blur once the unlock animation is done; its region follows the slide
            blurActive: dockBar.prog >= 1
            animating: slideAnim.running
        }
        // Drop target highlight.
        Rectangle {
            anchors.fill: parent
            radius: window.dockBarRadius
            color: "transparent"
            border.width: window.dragOver && window.dropSlot < 0 && window.dropGap < 0 ? 1 : 0
            border.color: "#7dd3fc"
        }

        // Slides within the (already full-size, while showing/hiding) window.
        // Visible: hugs the window's bottom edge, dockMarginBottom above it,
        // with tooltipHeadroom left free above for DockIcon's hover label.
        // Hidden: sits fully past the window's bottom edge, clipped away —
        // this is the only thing that animates; the window itself doesn't.
        y: window.wantVisible
            ? window.visibleWindowHeight - height - window.dockMarginBottom
            : window.visibleWindowHeight + 4

        Behavior on y {
            NumberAnimation { id: slideAnim; duration: window.slideDuration; easing.type: Easing.OutCubic }
        }

        // Comes out of the navigation bar: starts small at the bottom, swells a little past
        // its real size, then settles at it (going away it just shrinks back).
        transformOrigin: Item.Bottom
        scale: window.wantVisible ? 1.0 : 0.6
        Behavior on scale {
            NumberAnimation {
                duration: window.reduceMotion ? 0 : (window.wantVisible ? 420 : window.slideDuration)
                easing.type: window.reduceMotion ? Easing.Linear
                    : (window.wantVisible ? Easing.OutBack : Easing.OutCubic)
                easing.overshoot: 2.6
            }
        }

        // Unlock animation (homescreen.unlock_animation, same table as the
        // homescreen's icons: althyn_common::shell::unlock): the bar fades in and
        // settles about the screen centre when the dock starts.
        readonly property var unlock: JSON.parse(String(dockModel.unlockSpec()))
        readonly property real slow: dockModel.animSlow()
        property real prog: 0
        property real fade: 0
        property real qx: 0
        property real qy: 0
        readonly property real ox: qx - x
        readonly property real oy: qy - y
        readonly property real k: unlock.dockScale + (1 - unlock.dockScale) * prog
        opacity: window.reduceMotion ? (dockBar.locked ? 0 : 1) : fade
        transform: [
            Scale { origin.x: dockBar.ox; origin.y: dockBar.oy; xScale: dockBar.k; yScale: dockBar.k },
            Translate { y: dockBar.unlock.dockRise * screen.height * (1 - dockBar.prog) }
        ]
        Component.onCompleted: {
            if (window.reduceMotion) { fade = 1; prog = 1 }
            else unlockAnim.start()
        }
        // and again after every unlock (see the home screen)
        property bool locked: false
        function hold() { unlockAnim.stop(); fade = 0; prog = 0 }
        Timer {
            interval: dockBar.locked ? 30 : 200
            running: true
            repeat: true
            onTriggered: {
                var now = dockModel.screenLocked()
                if (now === dockBar.locked) return
                dockBar.locked = now
                if (now) holdTimer.restart()
                else if (window.reduceMotion) { holdTimer.stop(); dockBar.fade = 1; dockBar.prog = 1 }
                else { holdTimer.stop(); dockBar.hold(); unlockAnim.start() }
            }
        }
        Timer { id: holdTimer; interval: 800; onTriggered: dockBar.hold() }
        SequentialAnimation {
            id: unlockAnim
            ScriptAction { script: { var p = dockBar.parent.mapFromItem(null, screen.width / 2, screen.height / 2 - window.y); dockBar.qx = p.x; dockBar.qy = p.y } }
            PauseAnimation { duration: dockBar.slow * dockBar.unlock.dockDelayMs }
            ParallelAnimation {
                NumberAnimation { target: dockBar; property: "fade"; to: 1; duration: dockBar.slow * Math.min(dockBar.unlock.fadeMs, 130); easing.type: Easing.OutQuad }
                NumberAnimation { target: dockBar; property: "prog"; to: 1; duration: dockBar.slow * dockBar.unlock.ms
                    easing.type: dockBar.unlock.back ? Easing.OutBack : Easing.OutCubic; easing.overshoot: dockBar.unlock.overshoot }
            }
        }

        // A hover MouseArea loses hover to the icons' own MouseAreas, so the dock
        // thought the pointer had left while it pointed at an icon (and hid under
        // a window, taking the click with it). HoverHandler does not compete.
        HoverHandler { id: barHover }

        MouseArea {
            id: dockMouseTracker
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.NoButton
        }

        // Reorder target: the slot the dragged icon will take.
        Rectangle {
            visible: window.dropSlot >= 0
            z: 5
            x: iconRow.x + window.dropSlot * (window.iconSize + window.iconSpacing)
            y: iconRow.y
            width: window.iconSize
            height: window.iconSize
            radius: Math.max(1, Math.min(window.iconCornerRadiusRaw, 100)) / 100 * (window.iconSize / 2)
            color: "transparent"
            border.width: 2
            border.color: "#7dd3fc"
            Behavior on x { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        }

        // Insert position for files dragged in from elsewhere.
        Rectangle {
            visible: window.dropGap >= 0
            z: 5
            x: iconRow.x + window.dropGap * (window.iconSize + window.iconSpacing) - window.iconSpacing / 2 - width / 2
            y: iconRow.y
            width: 3
            height: window.iconSize
            radius: 1.5
            color: "#7dd3fc"
            Behavior on x { NumberAnimation { duration: 100; easing.type: Easing.OutCubic } }
        }

        Row {
            id: iconRow
            anchors.centerIn: parent
            spacing: window.iconSpacing

            Repeater {
                model: window.allApps

                delegate: DockIcon {
                    id: dockIconItem
                    baseSize: window.iconSize
                    iconSource: modelData.iconPath
                    appName: modelData.appName
                    directRound: !!modelData.directRound || modelData.iconPath === ""
                    bgColor: modelData.bgColor || ""
                    iconCornerRadiusRaw: window.iconCornerRadiusRaw
                    desktopPath: modelData.desktopPath || ""
                    onDraggingChanged: window.iconDragging = dragging
                    onDragFinished: {
                        window.iconDragging = false
                        if (window.pendingMovePath !== "") {
                            dockModel.movePinned(window.pendingMovePath, window.pendingMoveSlot)
                            window.pendingMovePath = ""
                        }
                        window.load()
                    }
                    onRightClicked: {
                        var c = dockIconItem.mapToItem(null, dockIconItem.width / 2, 0)
                        window.menuCenterX = c.x
                        window.menuApp = modelData
                    }
                    tipBg: window.cTipBg
                    tipBorder: window.cTipBorder
                    tipText: window.cTipText
                    openWindowCount: modelData.running ? modelData.windowCount : window.windowStateFor(modelData.execStr).windowCount
                    focusedWindowIndex: modelData.running ? modelData.focusedIndex : window.windowStateFor(modelData.execStr).focusedIndex
                    onClicked: {
                        window.menuApp = null
                        // Running, unpinned: bring the window back (or minimize it
                        // when it is the focused one); never starts a second copy.
                        // The hint is written for an open app too: the compositor minimizes it
                        // into this icon and restores it out of it.
                        var lr = dockIconItem.launchRect()
                        var ex = modelData.execStr
                        var runId = modelData.running ? modelData.runId : ""
                        var bg = dockIconItem.effectiveBgColor
                        // lr is in window coordinates; the window is centred horizontally and
                        // sits on the bottom edge. (Without the x offset the window opened from
                        // a spot far left of the icon.)
                        var ox = (window.screen.width - window.width) / 2 + lr.x
                        var oy = window.screen.height - window.height + lr.y
                        var go = function(ok) {
                            dockModel.noteLaunchOrigin(ox, oy, lr.w, lr.h, lr.r, ok, bg)
                            if (runId !== "") dockModel.activateRunning(runId)
                            else dockModel.launchApp(ex)
                        }
                        if (!dockIconItem.iconItem.grabToImage(function(res) { go(res.saveToFile(dockModel.launchIconFile())) })) go(false)
                    }
                }
            }
        }
    }
    // Right-click menu: a row of actions in the free space above the bar (the window
    // is not tall enough for a vertical list). Hovering it keeps the dock up.
    Rectangle {
        id: menuPill
        visible: window.menuApp !== null && window.windowExpanded
        property bool open: window.menuApp !== null && (window.menuApp.running || window.windowStateFor(window.menuApp.execStr).windowCount > 0)
        property bool pinned: window.menuApp !== null && !window.menuApp.running
        property int overItems: 0
        height: 32
        width: menuRow.implicitWidth + 12
        radius: height / 2
        color: window.cTipBg
        border.width: 1
        border.color: window.cTipBorder
        x: Math.max(4, Math.min(window.width - width - 4, window.menuCenterX - width / 2))
        y: window.visibleWindowHeight - (window.iconSize + window.dockPadding * 2) - window.dockMarginBottom - height - 6
        z: 10
        HoverHandler { id: pillHover }
        Row {
            id: menuRow
            anchors.centerIn: parent
            spacing: 2
            Repeater {
                model: {
                    var m = []
                    if (menuPill.pinned) m.push({ t: "Remove from Dock", a: "unpin" })
                    if (menuPill.open) m.push({ t: "Exit", a: "exit" })
                    return m
                }
                delegate: Rectangle {
                    width: label.implicitWidth + 20
                    height: 26
                    radius: 13
                    color: itemMouse.containsMouse ? (window.isDark ? "#26ffffff" : "#1a000000") : "transparent"
                    Text {
                        id: label
                        anchors.centerIn: parent
                        text: modelData.t
                        color: "#f87171"
                        font.pixelSize: 12
                    }
                    MouseArea {
                        id: itemMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        onContainsMouseChanged: menuPill.overItems += containsMouse ? 1 : -1
                        Component.onDestruction: if (containsMouse) menuPill.overItems -= 1
                        onClicked: {
                            var app = window.menuApp
                            var act = modelData.a
                            // act first: clearing menuApp destroys this delegate and its context
                            if (act === "exit") {
                                dockModel.exitApp(app.execStr, app.running ? app.runId : "")
                            } else {
                                dockModel.removePinned(app.desktopPath || "")
                                window.load()
                            }
                            window.menuApp = null
                        }
                    }
                }
            }
        }
    }
    // pointer left both the pill and the bar: the menu goes away
    Timer {
        interval: 1200
        running: window.menuApp !== null && !pillHover.hovered && menuPill.overItems <= 0 && !window.hoverRaw
        onTriggered: window.menuApp = null
    }
}
