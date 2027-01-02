import QtQuick
import "layout.js" as Layout

Item {
    id: page
    property var items: []
    property int cols: 4
    property int rows: 6
    property color textColor: "#f4f4f5"
    property color hoverColor: "#26f4f4f5"
    signal launch(string execStr)
    signal launchFrom(real x, real y, real w, real h, real r, var item, string execStr, string bg)
    signal itemChanged(var item)
    signal appRightClicked(real x, real y, var itemData)
    signal bgRightClicked(real x, real y)
    signal swipeRequested(int dir)          // 1 = next page, -1 = previous (a quick sideways mouse drag)
    property bool holdToDrag: true          // icons are picked up by press-and-hold; set false for the old drag-immediately behaviour
    property int holdMs: 250
    // window.qml owns the drag itself: this page's cells can be rebuilt mid-drag.
    signal dragRequested(var itemData, url image, real gx, real gy, var mime)
    property string draggedKey: ""
    signal stackTurned(var itemData)        // saved without rebuilding, so the slide plays
    signal openAppFolder(var itemData, var from)
    // From window.qml while dragging: neighbours that step aside, and the merge target.
    property var displaced: ({})
    property string mergeKey: ""
    readonly property var placeSpring: Layout.spring(0.85, 0.278)
    readonly property var pressSpring: Layout.spring(0.9, 0.30)
    readonly property var targetSpring: Layout.spring(0.8, 0.284)
    // {key: {x,y,w,h}} - where rebuilt cells should move in from.
    property var motionFrom: ({})
    property bool dark: true
    signal openFolder(string path)
    property int pageIndex: 0
    readonly property int pageCellW: Math.max(1, Math.floor((page.width - 32) / page.cols))
    readonly property int pageCellH: Math.max(1, Math.floor((page.height - 32) / page.rows))
    // When true, newly-created icon cells play a staggered "bloom" entrance
    // (HyperOS-style cascade) instead of appearing instantly. Set by the
    // window for the initial homescreen load only.
    property bool animateEntrance: false
    // The unlock animation to play (motion table as an object, null = none),
    // where the screen centre and the screen height are in window coordinates,
    // and the time stretch (ALTHYN_ANIM_SLOW, 1 = normal).
    property var unlock: null
    property real unlockCx: 0
    property real unlockCy: 0
    property real unlockH: 0
    property real animSlow: 1
    // accessibility.large_text scale passed down to the tile labels.
    property real textScale: 1
    // icons.corner_radius passed down from window.qml (1-100 %, 100 = circle).
    property real iconCornerRadiusRaw: 25
    // Widgets discovered from ~/Desktop/*.widget manifests (see
    // window.qml/applist.rs), each already resolved to its actual QML
    // file. A "widget" item in the layout references one by package.
    property var availableWidgets: []
    // The item (if any) currently in explicit "Resize" mode (see
    // window.qml's beginResize/endResize) — forces that item's resize
    // handle visible even without hover, e.g. for touch.
    property var resizingItem: null
    function isResizing(item) { return !!resizingItem && Layout.key(resizingItem) === Layout.key(item) }
    // Fired when a resize drag that was started via the explicit "Resize"
    // menu action finishes, so window.qml can turn page-swiping back on.
    signal endResizeItem()

    // ---- Drag and drop ----------------------------------------------------
    // Every icon is dragged as a real file (text/uri-list), so it can be dropped
    // on the Dock or into a file manager, and files from a file manager can be
    // dropped here. The extra application/x-althyn-home-item format marks our own
    // icons so a drop inside the homescreen just repositions them.
    function uriFor(path) {
        return encodeURI("file://" + path).replace(/#/g, "%23").replace(/\?/g, "%3F")
    }
    function sourcePath(item) {
        if (item.type === "app") return item.desktopPath || ""
        if (item.type === "folder") return item.path || ""
        if (item.type !== "widget") return ""   // app folders and stacks exist only in the layout
        var w = page.availableWidgets.find(function(x) { return x.package === item.package })
        return w ? (w.manifest || "") : ""
    }
    function mimeFor(item, gx, gy) {
        var m = {}
        m["application/x-althyn-home-item"] = JSON.stringify({
            type: item.type, id: item.id || "", package: item.package || "", path: item.path || "",
            gx: gx, gy: gy, w: item.width || 1, h: item.height || 1 })
        var path = page.sourcePath(item)
        if (path !== "") { m["text/uri-list"] = page.uriFor(path) + "\r\n"; m["text/plain"] = path }
        return m
    }
    MouseArea {
        anchors.fill: parent
        // RightButton for desktop right-click; LeftButton is accepted too
        // so a long press on empty space works as the touch equivalent
        // (see onPressAndHold below) — a plain tap is ignored.
        acceptedButtons: Qt.RightButton | Qt.LeftButton
        onPressed: function(mouse) {
            if (mouse.button === Qt.RightButton) {
                var p = page.mapToItem(null, mouse.x, mouse.y)
                page.bgRightClicked(p.x, p.y)
            }
        }
        onPressAndHold: function(mouse) {
            if (mouse.button === Qt.LeftButton) {
                var p = page.mapToItem(null, mouse.x, mouse.y)
                page.bgRightClicked(p.x, p.y)
            }
        }
    }

    // Plays the unlock animation again on every icon / widget of this page (the Refresh action).
    function replayEntrance() {
        for (var i = 0; i < cellRepeater.count; i++) {
            var c = cellRepeater.itemAt(i)
            if (c) c.replayEntrance()
        }
    }

    function holdEntrance() {
        for (var i = 0; i < cellRepeater.count; i++) {
            var c = cellRepeater.itemAt(i)
            if (c) c.holdEntrance()
        }
    }

    Repeater {
        id: cellRepeater
        model: page.items
        delegate: Item {
            id: cell
            property var itemData: modelData
            property int cellW: Math.max(1, Math.floor((page.width - 32) / page.cols))
            property int cellH: Math.max(1, Math.floor((page.height - 32) / page.rows))
            // itemData is a plain object: these are what bindings watch while resizing.
            property int spanW: itemData.width || 1
            property int spanH: itemData.height || 1
            property int current: itemData.current || 0     // shown member of a stack
            property real pull: 0                           // how far the finger has dragged the card
            x: 16 + itemData.x * cellW
            y: 16 + itemData.y * cellH
            width: spanW * cellW
            height: spanH * cellH
            readonly property bool lifted: page.draggedKey === Layout.key(itemData)
            z: settle.running ? 10 : 1
            // press feedback, and the hole left behind while the icon is in the air
            readonly property bool merging: page.mergeKey === Layout.key(itemData)
            property real press: merging ? 1.1 : dragArea.pressed && !cell.lifted ? 0.9 : 1
            Behavior on press { NumberAnimation { duration: (cell.merging ? page.targetSpring : page.pressSpring).duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: (cell.merging ? page.targetSpring : page.pressSpring).curve } }
            scale: press
            // step aside for the icon being dragged
            readonly property var aside: page.displaced[Layout.key(itemData)] || null
            property bool ready: false
            Behavior on width { enabled: cell.ready; NumberAnimation { duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve } }
            Behavior on height { enabled: cell.ready; NumberAnimation { duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve } }

            // After a drop the cells are rebuilt: move in from where the item was.
            ParallelAnimation {
                id: settle
                NumberAnimation { id: sx; target: cell; property: "x"; duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve }
                NumberAnimation { id: sy; target: cell; property: "y"; duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve }
                NumberAnimation { id: ss; target: cell; property: "press"; from: 1.08; to: 1; duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve }
            }
            function settleIn() {
                var from = page.motionFrom[Layout.key(itemData)]
                if (!from) return
                delete page.motionFrom[Layout.key(itemData)]
                sx.from = from.x; sx.to = cell.x; sy.from = from.y; sy.to = cell.y
                ss.from = from.pop ? 0.6 : 1.08
                settle.start()
            }

            // Native drag (see "Drag and drop" above), run by window.qml.
            function beginNativeDrag(gx, gy) {
                cell.grabToImage(function(result) {
                    if (!dragArea.pressed) return   // released before the snapshot was ready
                    page.dragRequested(itemData, result.url, gx, gy, page.mimeFor(itemData, gx, gy))
                }, Qt.size(cell.width * 1.1, cell.height * 1.1))   // lifted while held
            }

            // Unlock animation (VamoraSys homescreen.unlock_animation, motion table in
            // althyn_common::shell::unlock, measured in docs/ANIMATIONS.md): only on
            // the initial homescreen load (page.animateEntrance). Every icon scales
            // about the screen centre from spec.scale to 1 (and rises spec.rise x
            // screen height), fading in; icons nearer the centre start first.
            readonly property var spec: page.unlock
            property bool playEntrance: page.animateEntrance && !!page.unlock
            property real distFromCenter: spec && spec.wave ? itemData.x + itemData.y * 0.5   // wave: sweeps from the top-left
                : Math.sqrt(Math.pow(itemData.x - (page.cols - 1) / 2, 2) + Math.pow(itemData.y - (page.rows - 1) / 2, 2))
            property real prog: playEntrance ? 0 : 1    // 0 = start pose, 1 = in place (OutBack goes past 1)
            property real fade: playEntrance ? 0 : 1
            property real qx: 0                          // screen centre in the parent's coordinates
            property real qy: 0
            readonly property real ox: qx - x            // ... and in this cell's (follows the cell if it moves)
            readonly property real oy: qy - y
            readonly property real k: spec ? spec.scale + (1 - spec.scale) * prog : 1
            opacity: fade * (lifted ? 0 : 1)
            transform: [
                Translate {
                    x: cell.aside ? (cell.aside.x - itemData.x) * cell.cellW : 0
                    y: cell.aside ? (cell.aside.y - itemData.y) * cell.cellH : 0
                    Behavior on x { enabled: page.draggedKey !== ""; NumberAnimation { duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve } }
                    Behavior on y { enabled: page.draggedKey !== ""; NumberAnimation { duration: page.placeSpring.duration * page.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: page.placeSpring.curve } }
                },
                Scale { origin.x: cell.ox; origin.y: cell.oy; xScale: cell.k; yScale: cell.k },
                Translate { y: cell.spec ? cell.spec.rise * page.unlockH * (1 - cell.prog) : 0 }
            ]
            Component.onCompleted: {
                if (playEntrance) entranceAnim.start()
                else settleIn()
                ready = true
            }
            // Same animation again on a cell that is already on screen: back to the start pose,
            // then run it (assigning prog / fade also drops their "firstLoad" bindings, which
            // is fine: the animation ends at 1 and nothing resets them afterwards).
            function holdEntrance() {
                if (!spec) return
                entranceAnim.stop()
                fade = 0
                prog = 0
            }
            function replayEntrance() {
                if (!spec) return
                holdEntrance()
                entranceAnim.start()
            }
            SequentialAnimation {
                id: entranceAnim
                ScriptAction { script: { var p = cell.parent.mapFromItem(null, page.unlockCx, page.unlockCy); cell.qx = p.x; cell.qy = p.y } }
                PauseAnimation { duration: page.animSlow * (cell.spec.delayMs + cell.spec.staggerMs * cell.distFromCenter) }
                ParallelAnimation {
                    NumberAnimation { target: cell; property: "fade"; to: 1; duration: page.animSlow * cell.spec.fadeMs; easing.type: Easing.OutQuad }
                    NumberAnimation { target: cell; property: "prog"; to: 1; duration: page.animSlow * cell.spec.ms
                        easing.type: cell.spec.back ? Easing.OutBack : Easing.OutCubic; easing.overshoot: cell.spec.overshoot }
                }
            }

            Rectangle { anchors.fill: parent; anchors.margins: 4; radius: 14; color: dragArea.containsMouse ? page.hoverColor : "transparent"; visible: itemData.type !== "app" || dragArea.containsMouse }
            Loader {
                id: tileLoader
                anchors.fill: parent; anchors.margins: Math.max(4, Math.floor(Math.min(cellW,cellH)*0.08))
                sourceComponent: itemData.type === "appfolder" ? folderTileComponent
                    : Layout.isWidget(itemData) ? widgetTileComponent : appTileComponent
            }

            Component {
                id: folderTileComponent
                FolderTile {
                    members: itemData.members || []
                    name: itemData.name || "Folder"
                    spanW: cell.spanW
                    spanH: cell.spanH
                    iconCornerRadiusRaw: page.iconCornerRadiusRaw
                    textColor: page.textColor
                    dark: page.dark
                    labelSize: Math.round(12 * page.textScale)
                    onRightClicked: function(px,py) { page.appRightClicked(px,py,itemData) }
                }
            }

            Component {
                id: appTileComponent
                AppTile {
                    id: tileItem
                    appName: itemData.appName || (itemData.type === "folder" ? (itemData.name || "Folder") : "")
                    iconPath: itemData.type === "folder" ? "../../assets/icons/folder.svg" : (itemData.iconPath || "../../assets/icons/unknown.svg")
                    directRound: !!itemData.directRound || !itemData.iconPath
                    bgColor: itemData.bgColor || ""
                    iconCornerRadiusRaw: page.iconCornerRadiusRaw
                    tileSpanW: cell.spanW
                    tileSpanH: cell.spanH
                    textColor: page.textColor; hoverColor: page.hoverColor
                    labelSize: Math.round(12 * page.textScale)
                    onClicked: {
                        if (itemData.type === "app") {
                            var lr = tileItem.launchRect()
                            page.launchFrom(lr.x, lr.y, lr.w, lr.h, lr.r, tileItem.iconItem, itemData.execStr || "", tileItem.effectiveBgColor)
                        }
                        else if (itemData.type === "folder") page.openFolder(itemData.path || "")
                    }
                    onRightClicked: function(px,py) { page.appRightClicked(px,py,itemData) }
                }
            }

            Component {
                id: widgetTileComponent
                WidgetTile {
                    // itemData.package identifies which discovered widget
                    // this placed instance is — matches Package= from its
                    // .widget manifest (see applist.rs).
                    // A stack lists several packages; a plain widget is a stack of one.
                    readonly property var stack: (itemData.packages || [itemData.package]).map(function(p) {
                        return page.availableWidgets.find(function(w) { return w.package === p }) })
                    readonly property var widget: stack[cell.current]
                    widgetName: widget ? widget.name : "Widget"
                    sources: stack.map(function(w) { return w ? w.source : "" })
                    current: cell.current
                    pull: cell.pull
                    animSlow: page.animSlow
                    vamifyEnabled: widget ? widget.vamify : true
                    iconCornerRadiusRaw: page.iconCornerRadiusRaw
                    tileSpanW: cell.spanW
                    tileSpanH: cell.spanH
                    textColor: page.textColor
                    labelSize: Math.round(12 * page.textScale)
                    onRightClicked: function(px,py) { page.appRightClicked(px,py,itemData) }
                }
            }
            MouseArea {
                id: dragArea; anchors.fill: parent; acceptedButtons: Qt.LeftButton; hoverEnabled: true; propagateComposedEvents: true
                // Keeps the page swipe from taking over once an icon is pressed.
                preventStealing: true
                property real pressX: 0
                property real pressY: 0
                property real pressMs: 0
                property bool dragStarted: false
                property bool swiped: false
                property bool turning: false      // dragging a stack card up or down
                onReleased: endTurn()
                onCanceled: endTurn()
                function endTurn() {
                    if (!turning) return
                    turning = false
                    var pulled = cell.pull
                    cell.pull = 0
                    var dir = Math.abs(pulled) > cell.height * 0.18 ? (pulled < 0 ? 1 : -1) : 0
                    if (dir) cell.flip(dir, pulled)
                    else tileLoader.item.release(0, pulled)
                }
                onPressed: function(mouse) { pressX = mouse.x; pressY = mouse.y; pressMs = Date.now(); dragStarted = false; swiped = false }
                // Scroll over a stack turns it.
                onWheel: function(wheel) {
                    if (itemData.type !== "stack" || wheel.angleDelta.y === 0 || (wheel.modifiers & Qt.ShiftModifier)) { wheel.accepted = false; return }
                    if (!flipCooldown.running) { flipCooldown.start(); cell.flip(wheel.angleDelta.y < 0 ? 1 : -1, 0) }
                }
                Timer { id: flipCooldown; interval: 320 }
                // A swipe must not also launch the app under the pointer (the click would propagate to the tile).
                onClicked: function(mouse) {
                    if (!swiped && itemData.type === "appfolder") cell.tapFolder(mouse.x, mouse.y)
                    mouse.accepted = swiped || itemData.type === "appfolder"
                }
                onPressAndHold: function(mouse) {
                    if (itemData.type !== "appfolder" || dragStarted) { mouse.accepted = false; return }
                    swiped = true   // the release that follows must not open the folder
                    var p = cell.mapToItem(null, mouse.x, mouse.y)
                    page.appRightClicked(p.x, p.y, itemData)
                }
                onPositionChanged: function(mouse) {
                    if (!pressed || dragStarted || (swiped && !turning)) return
                    var dx = mouse.x - pressX, dy = mouse.y - pressY
                    var dist = Math.sqrt(dx * dx + dy * dy)
                    if (dist < Qt.styleHints.startDragDistance) return
                    if (itemData.type === "stack" && (turning || (Date.now() - pressMs <= page.holdMs && Math.abs(dy) > 10 && Math.abs(dy) > Math.abs(dx)))) {
                        turning = true
                        swiped = true
                        cell.pull = Math.max(-cell.height, Math.min(cell.height, dy))
                        return
                    }
                    // Mouse users have no touch swipe: a quick sideways drag changes the page, and an icon is picked up
                    // by pressing and holding it first (as on phones), then dragging.
                    if (!page.holdToDrag || Date.now() - pressMs > page.holdMs) {
                        dragStarted = true
                        cell.beginNativeDrag(pressX, pressY)
                    } else if (Math.abs(dx) > 40 && Math.abs(dx) > Math.abs(dy)) {
                        dragStarted = true
                        swiped = true
                        page.swipeRequested(dx < 0 ? 1 : -1)
                    } else if (dist > 60) {
                        dragStarted = true
                        cell.beginNativeDrag(pressX, pressY)
                    }
                }
            }
            function flip(dir, from) {
                var n = itemData.packages.length
                current = (current + dir + n) % n
                itemData.current = current
                tileLoader.item.release(dir, from)
                page.stackTurned(itemData)
            }
            function tapFolder(mx, my) {
                var tileItem = tileLoader.item
                var p = cell.mapToItem(tileItem, mx, my)
                var h = tileItem.hit(p.x, p.y)
                if (h) {
                    var q = h.item.mapToItem(null, 0, 0)
                    page.launchFrom(q.x, q.y, h.item.width, h.item.height, h.item.radius, h.item, h.app.execStr || "", String(h.app.bgColor || "#ffffff"))
                } else {
                    page.openAppFolder(itemData, tileItem.sourceRects())
                }
            }
            // VamoraUI handle on the icon (not the card): the corner resizes it.
            // Shown only while this item is in "Resize" mode.
            Item {
                id: handleHost
                readonly property var ic: tileLoader.item ? tileLoader.item.iconItem : null
                visible: page.isResizing(itemData) && ic !== null
                // Follow the icon's real on-screen rect. It sits inside layouts and
                // animations, so it is re-read every frame while the handle is shown.
                function sync() {
                    if (!ic) return
                    var p = ic.mapToItem(cell, 0, 0)
                    x = p.x; y = p.y; width = ic.width; height = ic.height
                }
                onVisibleChanged: if (visible) sync()
                Timer { interval: 16; repeat: true; running: handleHost.visible; onTriggered: handleHost.sync() }
                Handle {
                    placement: "bottom-right"
                    position: "middle"
                    cornerRadius: handleHost.ic ? handleHost.ic.radiusFor(Math.min(handleHost.width, handleHost.height)) : 12
                    isDark: page.textColor.hslLightness > 0.5
                    property real startW: 1
                    property real startH: 1
                    onDragStarted: { startW = cell.spanW; startH = cell.spanH }
                    onDragged: function(dx, dy) {
                        var minW=1, minH=1, maxW=page.cols, maxH=page.rows
                        if (itemData.type === "widget") {
                            var w = page.availableWidgets.find(function(x) { return x.package === itemData.package })
                            if (w) { minW=w.minWidth; minH=w.minHeight; maxW=Math.min(w.maxWidth, page.cols); maxH=Math.min(w.maxHeight, page.rows) }
                        }
                        var nw=Math.max(minW,Math.min(maxW,Math.round(startW+dx/cell.cellW)))
                        var nh=Math.max(minH,Math.min(maxH,Math.round(startH+dy/cell.cellH)))
                        // never grow over a neighbour or off the grid
                        var others = page.items.filter(function(i) { return Layout.key(i) !== Layout.key(itemData) })
                        if (!Layout.canPlace(others, itemData.x, itemData.y, nw, nh, page.cols, page.rows)) return
                        itemData.width=nw; itemData.height=nh; cell.spanW=nw; cell.spanH=nh
                    }
                    onReleased: {
                        // end first: itemChanged rebuilds the cells, this one included
                        if (page.isResizing(itemData)) page.endResizeItem()
                        page.itemChanged(itemData)
                    }
                }
            }
        }
    }
}
