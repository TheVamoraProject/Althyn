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
    LayerShell.Window.anchors: LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone
    LayerShell.Window.exclusionZone: -1
    title: "Vamora Dock"

    // ---- Vamora/AlthynUI palette (dark only, zinc) ----
    readonly property color cBarBg: "#CC09090b"
    readonly property color cBorder: "#26ffffff"

    readonly property int iconSize: 52
    readonly property int iconSpacing: 10
    readonly property int dockPadding: 10
    readonly property int dockMarginBottom: 10
    readonly property int slideDuration: 180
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
    readonly property int visibleWindowHeight: iconSize + dockPadding * 2 + dockMarginBottom + tooltipHeadroom

    property var apps: []
    property var windowStates: ({})
    readonly property int dockBarWidth: apps.length > 0
        ? apps.length * iconSize + (apps.length - 1) * iconSpacing + dockPadding * 2
        : iconSize + dockPadding * 2
    // icons.corner_radius from VamoraSys (0-32, 32 = full circle), same
    // convention as the launcher, homescreen and start menu.
    property real iconCornerRadiusRaw: 8
    // Dock bar background follows the same corner-radius setting as the
    // icons inside it, scaled against its own height (32 = full pill,
    // same "32 at any size" convention as the icons).
    readonly property real dockBarRadius: Math.min(iconCornerRadiusRaw, 32) / 32 * ((iconSize + dockPadding * 2) / 2)

    width: screen.width
    // No Behavior here on purpose — resizing the actual OS window every
    // animation frame is what caused the lag. The window snaps instantly;
    // only the bar inside it animates. See windowExpanded below.
    height: windowExpanded ? visibleWindowHeight : hiddenWindowHeight
    x: 0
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
    }

    function windowStateFor(execStr) {
        return windowStates[execStr] || { windowCount: 0, focusedIndex: -1 }
    }

    Component.onCompleted: load()

    // Dock contents (~/.VamoraSys/althyn/dock/contents/*.desktop) and
    // icons.corner_radius can both change while the dock is running —
    // the dock never closes, so it re-scans periodically rather than
    // only reading once at startup like the launcher does.
    Timer {
        interval: 3000
        running: true
        repeat: true
        onTriggered: {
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
        onTriggered: window.refreshWindowStates()
    }

    property bool systemWantsHide: false
    property bool dragOver: false
    readonly property bool hoverRaw: revealArea.containsMouse || dockMouseTracker.containsMouse || dragOver
    // Debounced: hoverRaw can flicker for a moment when the window itself
    // resizes (WMs sometimes emit a spurious enter/leave around a native
    // resize or restack), which without this caused the dock to bounce up
    // and down rapidly while hovering it over a maximized window. Entering
    // reacts instantly; leaving has to hold for a beat before it counts.
    property bool hovered: false
    onHoverRawChanged: {
        if (hoverRaw) {
            hoverLeaveGrace.stop()
            window.hovered = true
        } else {
            hoverLeaveGrace.restart()
        }
    }

    Timer {
        id: hoverLeaveGrace
        interval: 150
        onTriggered: window.hovered = false
    }

    // Whether the dock SHOULD be visible right now.
    readonly property bool wantVisible: !systemWantsHide || hovered
    // Whether the OS window is currently full-sized. Kept separate from
    // wantVisible so the window only shrinks once the bar has finished
    // sliding out of view — never mid-animation.
    property bool windowExpanded: true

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
        onTriggered: window.systemWantsHide = autoHide.shouldHide()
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

    // Accepts .desktop files dragged from the homescreen or a file manager.
    // A Move drop (the homescreen's default) takes the file out of its source.
    DropArea {
        anchors.fill: parent
        // The URLs themselves only arrive with the drop on Wayland, so accept
        // on the advertised format here; addDropped() ignores non-.desktop files.
        onEntered: function(drag) {
            var ok = drag.formats.indexOf("text/uri-list") >= 0
            drag.accepted = ok
            window.dragOver = ok
        }
        onExited: window.dragOver = false
        onDropped: function(drop) {
            window.dragOver = false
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
            dockModel.addDropped(urls.join("\n"), drop.proposedAction === Qt.MoveAction)
            window.load()
        }
    }

    Rectangle {
        id: dockBar
        width: window.dockBarWidth
        height: window.iconSize + window.dockPadding * 2
        radius: window.dockBarRadius
        color: window.cBarBg
        border.width: 1
        border.color: window.dragOver ? "#7dd3fc" : window.cBorder
        anchors.horizontalCenter: parent.horizontalCenter

        // Slides within the (already full-size, while showing/hiding) window.
        // Visible: hugs the window's bottom edge, dockMarginBottom above it,
        // with tooltipHeadroom left free above for DockIcon's hover label.
        // Hidden: sits fully past the window's bottom edge, clipped away —
        // this is the only thing that animates; the window itself doesn't.
        y: window.wantVisible
            ? window.visibleWindowHeight - height - window.dockMarginBottom
            : window.visibleWindowHeight + 4

        Behavior on y {
            NumberAnimation { duration: window.slideDuration; easing.type: Easing.OutCubic }
        }

        MouseArea {
            id: dockMouseTracker
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.NoButton
        }

        Row {
            anchors.centerIn: parent
            spacing: window.iconSpacing

            Repeater {
                model: window.apps

                delegate: DockIcon {
                    id: dockIconItem
                    baseSize: window.iconSize
                    iconSource: modelData.iconPath
                    appName: modelData.appName
                    directRound: !!modelData.directRound || modelData.iconPath === ""
                    bgColor: modelData.bgColor || ""
                    iconCornerRadiusRaw: window.iconCornerRadiusRaw
                    openWindowCount: window.windowStateFor(modelData.execStr).windowCount
                    focusedWindowIndex: window.windowStateFor(modelData.execStr).focusedIndex
                    onClicked: {
                        var lr = dockIconItem.launchRect()
                        var ex = modelData.execStr
                        var bg = dockIconItem.effectiveBgColor
                        var oy = window.screen.height - window.height + lr.y
                        var go = function(ok) { dockModel.noteLaunchOrigin(lr.x, oy, lr.w, lr.h, lr.r, ok, bg); dockModel.launchApp(ex) }
                        if (!dockIconItem.iconItem.grabToImage(function(res) { go(res.saveToFile(dockModel.launchIconFile())) })) go(false)
                    }
                }
            }
        }
    }
}
