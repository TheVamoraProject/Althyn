import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import Qt5Compat.GraphicalEffects
import "../components"
import lib.vamora.althyn

Window {
    id: window
    readonly property bool fullscreen: deviceInfo.isPhone()
    readonly property int sidePad: fullscreen ? 22 : 12
    readonly property int topHeight: fullscreen ? 64 : 52
    width: fullscreen ? Screen.width : 244
    height: fullscreen ? Screen.height - posY
        : Math.min(400, topHeight + contentColumn.implicitHeight + 22)
    visible: true
    color: "transparent"
    title: "Vamora Quick Settings"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint

    // Wayland (layer-shell). Popups are overlay surfaces pinned to the
    // top-left corner; the posX/posY that the status bar assigns (next to x/y,
    // which only work on X11) become margins: same absolute screen coordinates. Ignored on X11.
    LayerShell.Window.scope: "vamora-popup"
    LayerShell.Window.layer: LayerShell.Window.LayerOverlay
    LayerShell.Window.anchors: fullscreen
        ? (LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
           | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight)
        : (LayerShell.Window.AnchorTop | LayerShell.Window.AnchorLeft)
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand
    LayerShell.Window.exclusionZone: -1
    property int posX: 0
    property int posY: 0
    LayerShell.Window.margins.left: fullscreen ? 0 : Math.max(0, posX)
    LayerShell.Window.margins.top: Math.max(0, posY)

    // Zinc palette; panel and tiles are frosted glass over the blurred wallpaper.
    property color cBg: isDark ? "#18181b" : "#fafafa"
    property color cTopBar: isDark ? "#27272a" : "#f4f4f5"
    property color cBorder: isDark ? "#3f3f46" : "#d4d4d8"
    property color cSurface: isDark ? "#27272a" : "#f4f4f5"
    property color cSurfaceHover: isDark ? "#3f3f46" : "#e4e4e7"
    // Accessibility preferences (accessibility.* in VamoraSys).
    property bool reduceMotion: themeManager.reduceMotion()
    property bool highContrast: themeManager.highContrast()
    property real textScale: themeManager.textScale()
    function fs(base) { return Math.round(base * textScale) }
    // Keep the original compact sizes on desktop; only raise them where the
    // accessibility minimums require it (11 px on touch, 10 px on desktop).
    function fpx(base) { return Math.max(window.fullscreen ? 11 : 10, Math.round(base * textScale)) }

    property color cText: isDark ? "#f4f4f5" : "#18181b"
    property color cTextMuted: highContrast ? cText : (isDark ? "#a1a1aa" : "#52525b")
    property color cTextFaint: highContrast ? cText : "#71717a"
    property color cAccent: isDark ? "#ffffff" : "#18181b"
    property color cOnAccent: isDark ? "#09090b" : "#fafafa"
    property color cTile: isDark ? "#26ffffff" : "#73ffffff"
    property color cTileTop: isDark ? "#3dffffff" : "#99ffffff"
    property color cTileHover: isDark ? "#52ffffff" : "#a6ffffff"
    property color cTileBorder: highContrast ? (isDark ? "#80ffffff" : "#80000000") : (isDark ? "#14ffffff" : "#40ffffff")
    property color cTileInner: isDark ? "#47000000" : "#14000000"
    // Theme colors fade instead of jumping when the theme or panel style changes.
    Behavior on cBg { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTopBar { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cBorder { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cSurface { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cSurfaceHover { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cText { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTextMuted { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTextFaint { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cAccent { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cOnAccent { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTile { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTileTop { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTileHover { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTileBorder { ColorAnimation { duration: reduceMotion ? 0 : 220 } }
    Behavior on cTileInner { ColorAnimation { duration: reduceMotion ? 0 : 220 } }

    readonly property int gridColumns: 4
    readonly property int gridGap: fullscreen ? 12 : 8
    // Use the computed column width for both axes so a 1x1 tile is exactly
    // square on every panel width.
    readonly property real gridUnitHeight: gridUnitWidth()

    property bool isDark: true
    property bool editMode: false
    property var addTileDialog: null

    AppList {
        id: appList
    }

    DeviceInfo {
        id: deviceInfo
    }

    Shortcut {
        sequence: "Escape"
        onActivated: window.close()
    }

    property string panelStyle: "tint"
    property color accentColor: "#2563eb"

    ThemeManager {
        id: themeManager
    }

    // Re-read on the VamoraSys change signal (about 0.1 s), so theme changes show live.
    ThemeWatcher {
        onChanged: {
            isDark = themeManager.refresh()
            panelStyle = themeManager.panelStyle()
            accentColor = themeManager.accentColor()
            reduceMotion = themeManager.reduceMotion()
            highContrast = themeManager.highContrast()
            textScale = themeManager.textScale()
        }
    }

    onActiveChanged: {
        if (!active && (!addTileDialog || !addTileDialog.visible)) {
            if (addTileDialog)
                addTileDialog.close()
            window.close()
        }
    }

    onClosing: {
        if (addTileDialog)
            addTileDialog.close()
    }

    function gridUnitWidth() {
        return (toggleGrid.width - gridGap * (gridColumns - 1)) / gridColumns
    }

    function openAddTileMenu() {
        if (!addTileDialog) {
            var component = Qt.createComponent(
                "qrc:/layouts/quicksettings/addtile.qml",
                Component.PreferSynchronous)
            if (component.status === Component.Ready)
                addTileDialog = component.createObject(null)
        }
        if (!addTileDialog)
            return

        addTileDialog.isDark = isDark
        addTileDialog.hostX = posX
        addTileDialog.hostY = posY
        addTileDialog.hostWidth = width
        addTileDialog.hostHeight = height
        addTileDialog.openAt()
    }

    function bumpGrid() {
        // ListModel role changes do not invalidate a function that scans the
        // model, so use a revision property to make the grid height reactive.
        toggleGrid.layoutRevision += 1
    }

    function modelIndex(key) {
        for (var i = 0; i < toggleModel.count; ++i) {
            if (toggleModel.get(i).key === key)
                return i
        }
        return -1
    }

    function canPlace(key, column, row, columns, rows) {
        if (column < 0 || row < 0 ||
            column + columns > gridColumns || row > 99)
            return false

        for (var i = 0; i < toggleModel.count; ++i) {
            var other = toggleModel.get(i)
            if (other.key === key)
                continue
            if (column < other.gridX + other.colSpan &&
                column + columns > other.gridX &&
                row < other.gridY + other.rowSpan &&
                row + rows > other.gridY)
                return false
        }
        return true
    }

    function findAvailablePosition(key, columns, rows, startRow) {
        var firstRow = Math.max(0, Math.min(99, Math.round(startRow)))
        for (var row = firstRow; row <= 99 - rows; ++row) {
            for (var column = 0; column <= gridColumns - columns; ++column) {
                if (canPlace(key, column, row, columns, rows))
                    return { column: column, row: row }
            }
        }

        // If the preferred line is full, wrap around and use any free space.
        for (var earlierRow = 0; earlierRow < firstRow; ++earlierRow) {
            for (var earlierColumn = 0;
                 earlierColumn <= gridColumns - columns;
                 ++earlierColumn) {
                if (canPlace(key, earlierColumn, earlierRow,
                             columns, rows))
                    return { column: earlierColumn, row: earlierRow }
            }
        }
        return null
    }

    function moveTile(key, column, row) {
        var index = modelIndex(key)
        if (index < 0)
            return

        var item = toggleModel.get(index)
        var nextColumn = Math.max(0, Math.min(gridColumns - item.colSpan,
            Math.round(column)))
        var nextRow = Math.max(0, Math.min(99, Math.round(row)))
        if (!canPlace(key, nextColumn, nextRow, item.colSpan, item.rowSpan))
            return

        toggleModel.setProperty(index, "gridX", nextColumn)
        toggleModel.setProperty(index, "gridY", nextRow)
        bumpGrid()
    }

    function resizeTile(key, columns, rows) {
        var index = modelIndex(key)
        if (index < 0)
            return

        var item = toggleModel.get(index)
        if (item.kind === "group")
            return
        var oldColumns = item.colSpan
        var oldRows = item.rowSpan
        var nextColumns = Math.max(1, Math.min(gridColumns - item.gridX,
            Math.round(columns)))
        var nextRows = Math.max(1, Math.min(4, Math.round(rows)))

        var position
        if (canPlace(key, item.gridX, item.gridY,
                     nextColumns, nextRows)) {
            position = { column: item.gridX, row: item.gridY }
        } else {
            // Keep the tile being resized anchored. Move the tiles that
            // block its new footprint down to the next free line instead.
            var blockers = []
            for (var blockerIndex = 0;
                 blockerIndex < toggleModel.count; ++blockerIndex) {
                var blocker = toggleModel.get(blockerIndex)
                if (blocker.key === key)
                    continue
                if (item.gridX < blocker.gridX + blocker.colSpan &&
                    item.gridX + nextColumns > blocker.gridX &&
                    item.gridY < blocker.gridY + blocker.rowSpan &&
                    item.gridY + nextRows > blocker.gridY)
                    blockers.push({
                        key: blocker.key,
                        colSpan: blocker.colSpan,
                        rowSpan: blocker.rowSpan
                    })
            }

            // Reserve the requested footprint while finding homes for the
            // blockers. canPlace() will then treat the resized tile as the
            // immovable obstacle.
            toggleModel.setProperty(index, "colSpan", nextColumns)
            toggleModel.setProperty(index, "rowSpan", nextRows)

            for (var movedIndex = 0; movedIndex < blockers.length;
                 ++movedIndex) {
                var moved = blockers[movedIndex]
                var movedPosition = findAvailablePosition(
                    moved.key, moved.colSpan, moved.rowSpan, item.gridY + 1)
                if (!movedPosition) {
                    toggleModel.setProperty(index, "colSpan", oldColumns)
                    toggleModel.setProperty(index, "rowSpan", oldRows)
                    return
                }
                var movedModelIndex = modelIndex(moved.key)
                toggleModel.setProperty(movedModelIndex, "gridX",
                    movedPosition.column)
                toggleModel.setProperty(movedModelIndex, "gridY",
                    movedPosition.row)
            }

            bumpGrid()
            return
        }

        if (!position)
            return

        if (item.gridX !== position.column)
            toggleModel.setProperty(index, "gridX", position.column)
        if (item.gridY !== position.row)
            toggleModel.setProperty(index, "gridY", position.row)
        toggleModel.setProperty(index, "colSpan", nextColumns)
        toggleModel.setProperty(index, "rowSpan", nextRows)
        bumpGrid()
    }

    function saveLayout() {
        var saved = []
        for (var i = 0; i < toggleModel.count; ++i) {
            var item = toggleModel.get(i)
            saved.push({
                key: item.key, label: item.label, sub: item.sub,
                icon: String(item.icon), kind: item.kind, on: item.on,
                value: item.value, colSpan: item.colSpan, rowSpan: item.rowSpan,
                gridX: item.gridX, gridY: item.gridY, members: item.members, ext: item.ext
            })
        }
        appList.saveQuickSettingsLayout(JSON.stringify({ v: 5, items: saved }))
    }

    function loadLayout() {
        var raw = String(appList.getQuickSettingsLayout())
        if (!raw)
            return

        try {
            var parsed = JSON.parse(raw)
            if (!parsed || parsed.v !== 5 || !Array.isArray(parsed.items))
                return

            var kinds = ["toggle", "slider", "media", "group"]
            var items = []
            for (var i = 0; i < parsed.items.length; ++i) {
                var it = parsed.items[i]
                if (!it || typeof it.key !== "string" || kinds.indexOf(it.kind) < 0)
                    continue
                var group = it.kind === "group"
                var columns = group ? 2 : Math.max(1, Math.min(gridColumns, Number(it.colSpan) || 1))
                var rows = group ? 2 : Math.max(1, Math.min(4, Number(it.rowSpan) || 1))
                var members = "[]"
                if (group) {
                    var list = JSON.parse(String(it.members))
                    members = JSON.stringify(list.slice(0, 4).map(function(m) {
                        return { key: String(m.key), label: String(m.label), sub: String(m.sub),
                                 icon: String(m.icon), on: !!m.on }
                    }))
                }
                items.push({
                    key: it.key, label: String(it.label), sub: String(it.sub),
                    icon: String(it.icon), kind: it.kind, on: !!it.on,
                    value: Math.max(0, Math.min(1, Number(it.value) || 0)),
                    colSpan: columns, rowSpan: rows,
                    gridX: Math.max(0, Math.min(gridColumns - columns, Number(it.gridX) || 0)),
                    gridY: Math.max(0, Math.min(99, Number(it.gridY) || 0)),
                    members: members, ext: !!it.ext
                })
            }
            if (items.length === 0)
                return
            toggleModel.clear()
            for (var j = 0; j < items.length; ++j)
                toggleModel.append(items[j])
            bumpGrid()
        } catch (error) {
            // Malformed preferences must never prevent the panel opening.
        }
    }

    TileBackend {
        id: tileBackend
    }

    // ---- Tile providers -------------------------------------------------
    // A provider is a small JSON file (see statusbar/tiles/README.md) that gives
    // a tile its state and actions as shell commands. Built-in tiles and tiles
    // added by installed apps use the same format.
    property var providers: ({})
    property var lastResult: ({})
    property var nextRun: ({})
    property var holdUntil: ({})
    property var lastSet: ({})

    function loadProviders() {
        var kinds = ["toggle", "slider", "button", "media"]
        var found = {}
        var parts = String(tileBackend.providers()).split("\u001e")
        for (var i = 0; i < parts.length; ++i) {
            try {
                var def = JSON.parse(parts[i])
                if (def && typeof def.id === "string" && kinds.indexOf(def.kind) >= 0)
                    found[def.id] = def
            } catch (error) {
                // A broken provider file only loses that one tile.
            }
        }
        providers = found
    }

    function iconUrl(icon) {
        icon = String(icon || "")
        if (icon === "")
            return "../../assets/icons/info.svg"
        if (icon.indexOf("/") === 0)
            return "file://" + icon
        if (icon.indexOf("://") > 0)
            return icon
        return "../../assets/icons/" + icon
    }

    function isKnownKey(key) {
        for (var i = 0; i < toggleModel.count; ++i) {
            var item = toggleModel.get(i)
            if (item.key === key)
                return true
            if (item.kind === "group") {
                var members = JSON.parse(item.members)
                for (var m = 0; m < members.length; ++m)
                    if (members[m].key === key)
                        return true
            }
        }
        return false
    }

    // Apps that installed a provider get a tile; removed providers lose theirs.
    function syncProviderTiles() {
        for (var i = toggleModel.count - 1; i >= 0; --i) {
            var item = toggleModel.get(i)
            if (item.ext && !providers[item.key])
                toggleModel.remove(i)
        }
        for (var id in providers) {
            if (isKnownKey(id))
                continue
            var def = providers[id]
            var size = Array.isArray(def.size) ? def.size
                : (def.kind === "slider" ? [1, 2] : (def.kind === "media" ? [2, 2] : [1, 1]))
            var columns = Math.max(1, Math.min(gridColumns, Number(size[0]) || 1))
            var rows = Math.max(1, Math.min(4, Number(size[1]) || 1))
            var spot = findAvailablePosition(id, columns, rows, 0)
            if (!spot)
                continue
            toggleModel.append({
                key: id, label: String(def.label || id), sub: String(def.sub || ""),
                icon: iconUrl(def.icon), kind: def.kind === "button" ? "toggle" : def.kind,
                on: false, value: 0, colSpan: columns, rowSpan: rows,
                gridX: spot.column, gridY: spot.row, members: "[]", ext: true
            })
        }
        bumpGrid()
    }

    function applyState(id, patch) {
        for (var i = 0; i < toggleModel.count; ++i) {
            var item = toggleModel.get(i)
            if (item.key === id) {
                for (var role in patch)
                    if (item[role] !== patch[role])
                        toggleModel.setProperty(i, role, patch[role])
            } else if (item.kind === "group" && patch.on !== undefined) {
                var members = JSON.parse(item.members)
                var changed = false
                for (var m = 0; m < members.length; ++m)
                    if (members[m].key === id && members[m].on !== patch.on) {
                        members[m].on = patch.on
                        changed = true
                    }
                if (changed)
                    toggleModel.setProperty(i, "members", JSON.stringify(members))
            }
        }
    }

    function parseState(def, text) {
        if (def.kind === "slider") {
            var v = parseInt(text)
            return isNaN(v) ? null : { value: Math.max(0, Math.min(100, v)) / 100,
                                       sub: Math.max(0, Math.min(100, v)) + "%" }
        }
        if (def.kind === "media") {
            var parts = text.split("|")
            return { on: parts[0] === "Playing", label: parts[1] || "Not Playing",
                     sub: parts[2] || "" }
        }
        var word = text.split(/\s+/)[0].toLowerCase()
        var patch = { on: ["on", "1", "true", "yes", "active", "enabled"].indexOf(word) >= 0 }
        var rest = text.substring(word.length).trim()
        if (rest !== "")
            patch.sub = rest
        return patch
    }

    function pollProviders() {
        var now = Date.now()
        for (var id in providers) {
            var def = providers[id]
            if (!def.state)
                continue
            if (!nextRun[id] || now >= nextRun[id]) {
                tileBackend.request(id, def.state)
                nextRun[id] = now + Math.max(500, Number(def.interval) || 2000)
            }
            var text = String(tileBackend.result(id))
            if (text === lastResult[id] || now < (holdUntil[id] || 0))
                continue
            lastResult[id] = text
            var patch = parseState(def, text)
            if (patch)
                applyState(id, patch)
        }
    }

    function runCommand(command) {
        if (command)
            tileBackend.run(String(command))
    }

    function toggleAction(key, on) {
        var def = providers[key]
        if (!def)
            return
        holdUntil[key] = Date.now() + 1500
        runCommand(def.kind === "button" ? def.run : (on ? def.on : def.off))
    }

    function setSliderAction(key, value, isFinal) {
        var def = providers[key]
        if (!def || !def.set)
            return
        var now = Date.now()
        if (!isFinal && now - (lastSet[key] || 0) < 120)
            return
        lastSet[key] = now
        holdUntil[key] = now + 1500
        var percent = Math.max(Number(def.min) || 0, Math.round(value * 100))
        runCommand(String(def.set).replace(/\{value\}/g, percent))
    }

    property url mediaArt: ""
    property double mediaHold: 0

    function mediaAction(key, which) {
        mediaHold = Date.now() + 800
        tileBackend.mediaCommand(which)
    }

    function pollMedia() {
        if (Date.now() < mediaHold)
            return
        var parts = String(tileBackend.media()).split("\u001f")
        var playing = parts[0] === "Playing"
        applyState("media", { on: playing, label: parts[1] || (parts[0] ? "Unknown" : "Not Playing"),
                              sub: parts[2] || "" })
        var art = parts[3] ? "file://" + parts[3] : ""
        if (String(mediaArt) !== art)
            mediaArt = art
    }

    Timer {
        interval: 400
        running: window.visible
        repeat: true
        triggeredOnStart: true
        onTriggered: { window.pollProviders(); window.pollMedia() }
    }

    // Group ("folder") tiles: up to four small toggles in one 2x2 tile.
    property string mergeTarget: ""

    function groupAt(column, row, exceptKey) {
        for (var i = 0; i < toggleModel.count; ++i) {
            var g = toggleModel.get(i)
            if (g.kind !== "group" || g.key === exceptKey)
                continue
            if (column >= g.gridX && column < g.gridX + g.colSpan &&
                row >= g.gridY && row < g.gridY + g.rowSpan &&
                JSON.parse(g.members).length < 4)
                return g.key
        }
        return ""
    }

    function mergeInto(key, groupKey) {
        var index = modelIndex(key)
        var gIndex = modelIndex(groupKey)
        if (index < 0 || gIndex < 0)
            return
        var item = toggleModel.get(index)
        var members = JSON.parse(toggleModel.get(gIndex).members)
        if (members.length >= 4)
            return
        members.push({ key: item.key, label: item.label, sub: item.sub,
                       icon: String(item.icon), on: item.on })
        toggleModel.setProperty(gIndex, "members", JSON.stringify(members))
        toggleModel.remove(index)
        bumpGrid()
        saveLayout()
    }

    function ejectMember(groupKey, memberIndex) {
        var gIndex = modelIndex(groupKey)
        if (gIndex < 0)
            return
        var g = toggleModel.get(gIndex)
        var members = JSON.parse(g.members)
        if (memberIndex < 0 || memberIndex >= members.length || members.length <= 1)
            return
        var m = members[memberIndex]
        var spot = findAvailablePosition(m.key, 1, 1, g.gridY + g.rowSpan)
        if (!spot)
            return
        members.splice(memberIndex, 1)
        toggleModel.setProperty(gIndex, "members", JSON.stringify(members))
        toggleModel.append({
            key: m.key, label: m.label, sub: m.sub, icon: m.icon, kind: "toggle",
            on: !!m.on, value: 0, colSpan: 1, rowSpan: 1,
            gridX: spot.column, gridY: spot.row, members: "[]", ext: false
        })
        bumpGrid()
        saveLayout()
    }

    function toggleMember(groupKey, memberIndex) {
        var gIndex = modelIndex(groupKey)
        if (gIndex < 0)
            return
        var members = JSON.parse(toggleModel.get(gIndex).members)
        if (memberIndex < 0 || memberIndex >= members.length)
            return
        members[memberIndex].on = !members[memberIndex].on
        toggleModel.setProperty(gIndex, "members", JSON.stringify(members))
        toggleAction(members[memberIndex].key, members[memberIndex].on)
        saveLayout()
    }

    Component.onCompleted: {
        loadLayout()
        loadProviders()
        syncProviderTiles()
        entranceAnimation.start()
    }

    ListModel {
        id: toggleModel

        // gridX/gridY: top-left cell; colSpan/rowSpan: size in cells.
        // A "group" tile holds up to four small toggles (members, JSON).
        ListElement {
            key: "connect"
            label: "Connectivity"
            sub: ""
            icon: "../../assets/icons/wifi/wifi.svg"
            kind: "group"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 2
            gridX: 0
            gridY: 0
            ext: false
            members: '[{"key":"wifi","label":"Wi-Fi","sub":"Vamora-5G","icon":"../../assets/icons/wifi/wifi.svg","on":true},{"key":"bluetooth","label":"Bluetooth","sub":"On","icon":"../../assets/icons/bluetooth.svg","on":true},{"key":"airplane","label":"Airplane","sub":"Off","icon":"../../assets/icons/airplane.svg","on":false},{"key":"hotspot","label":"Hotspot","sub":"Off","icon":"../../assets/icons/hotspot.svg","on":false}]'
        }
        ListElement {
            key: "media"
            label: "Not Playing"
            sub: ""
            icon: "../../assets/icons/volume-2.svg"
            kind: "media"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 2
            gridX: 2
            gridY: 0
            ext: false
            members: '[]'
        }
        ListElement {
            key: "notifications"
            label: "Notifications"
            sub: "Do Not Disturb"
            icon: "../../assets/icons/notification/bell.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 1
            rowSpan: 1
            gridX: 0
            gridY: 2
            ext: false
            members: '[]'
        }
        ListElement {
            key: "awake"
            label: "Keep Awake"
            sub: "Prevent sleep"
            icon: "../../assets/icons/cafeine.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 1
            rowSpan: 1
            gridX: 1
            gridY: 2
            ext: false
            members: '[]'
        }
        ListElement {
            key: "rotation"
            label: "Rotation Lock"
            sub: "Locked"
            icon: "../../assets/icons/refresh.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 1
            rowSpan: 1
            gridX: 0
            gridY: 3
            ext: false
            members: '[]'
        }
        ListElement {
            key: "timer"
            label: "Timer"
            sub: ""
            icon: "../../assets/icons/clock.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 1
            rowSpan: 1
            gridX: 1
            gridY: 3
            ext: false
            members: '[]'
        }
        ListElement {
            key: "brightness"
            label: "Brightness"
            sub: "80%"
            icon: "../../assets/icons/monitor.svg"
            kind: "slider"
            on: false
            value: 0.8
            colSpan: 1
            rowSpan: 2
            gridX: 2
            gridY: 2
            ext: false
            members: '[]'
        }
        ListElement {
            key: "volume"
            label: "Volume"
            sub: "65%"
            icon: "../../assets/icons/volume-2.svg"
            kind: "slider"
            on: false
            value: 0.65
            colSpan: 1
            rowSpan: 2
            gridX: 3
            gridY: 2
            ext: false
            members: '[]'
        }
        ListElement {
            key: "focus"
            label: "Focus"
            sub: "Quiet workspace"
            icon: "../../assets/icons/info.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 1
            gridX: 0
            gridY: 4
            ext: false
            members: '[]'
        }
        ListElement {
            key: "top"
            label: "On Top"
            sub: "Pin windows"
            icon: "../../assets/icons/pin.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 1
            gridX: 2
            gridY: 4
            ext: false
            members: '[]'
        }
        ListElement {
            key: "usb"
            label: "USB"
            sub: "Manage devices"
            icon: "../../assets/icons/usb.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 1
            gridX: 0
            gridY: 5
            ext: false
            members: '[]'
        }
        ListElement {
            key: "workspaces"
            label: "Spaces"
            sub: "Overview"
            icon: "../../assets/icons/computer.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 1
            gridX: 2
            gridY: 5
            ext: false
            members: '[]'
        }
        ListElement {
            key: "saver"
            label: "Battery Saver"
            sub: "Off"
            icon: "../../assets/icons/battery/battery-low.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 1
            rowSpan: 1
            gridX: 0
            gridY: 6
            ext: false
            members: '[]'
        }
        ListElement {
            key: "shot"
            label: "Screenshot"
            sub: ""
            icon: "../../assets/icons/maximize.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 1
            rowSpan: 1
            gridX: 1
            gridY: 6
            ext: false
            members: '[]'
        }
        ListElement {
            key: "sharing"
            label: "Sharing"
            sub: "Nearby devices"
            icon: "../../assets/icons/folder.svg"
            kind: "toggle"
            on: false
            value: 0
            colSpan: 2
            rowSpan: 1
            gridX: 2
            gridY: 6
            ext: false
            members: '[]'
        }
    }

    component GlassButton: Rectangle {
        id: btn
        property url icon
        property string label: ""
        property bool on: false
        signal clicked()
        // Same visual size as before; the touch hit area is widened to 44 px
        // with negative MouseArea margins in fullscreen instead.
        width: window.fullscreen ? 36 : 26
        height: width
        radius: width / 2
        color: on ? cAccent : (btnMouse.containsMouse ? cTileHover : cTile)
        border.width: 1
        border.color: cTileBorder
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.checkable: on
        Accessible.checked: on
        Accessible.onPressAction: btn.clicked()

        Keys.onReturnPressed: btn.clicked()
        Keys.onSpacePressed: btn.clicked()

        Rectangle {
            anchors.fill: parent
            anchors.margins: 2
            radius: width / 2
            color: "transparent"
            border.width: 2
            border.color: cAccent
            visible: btn.activeFocus && !btn.on
        }

        Image {
            anchors.centerIn: parent
            source: btn.icon
            width: window.fullscreen ? 18 : 13
            height: width
            layer.enabled: true
            layer.effect: ColorOverlay { color: btn.on ? cOnAccent : cText }
        }

        MouseArea {
            id: btnMouse
            anchors.fill: parent
            // 36 px circle + 4 px on every side = 44 px touch target.
            anchors.margins: window.fullscreen ? -4 : 0
            hoverEnabled: true
            onClicked: btn.clicked()
        }
    }

    Item {
        id: panel
        anchors.fill: parent
        opacity: 0
        scale: window.fullscreen ? 0.94 : 0.9
        transformOrigin: Item.TopRight
        readonly property int radius: window.fullscreen ? 0 : 36
        transform: Translate {
            id: entranceOffset
            x: window.fullscreen ? 0 : 24
            y: window.fullscreen ? 0 : -24
        }

        // Frosted backdrop: the wallpaper, blurred and tinted. Aligned to
        // screen coordinates so the popup looks like glass over the desktop.
        Item {
            id: backdrop
            anchors.fill: parent
            layer.enabled: !window.fullscreen
            layer.effect: OpacityMask {
                maskSource: Rectangle {
                    width: panel.width
                    height: panel.height
                    radius: panel.radius
                }
            }

            Rectangle {
                anchors.fill: parent
                visible: window.panelStyle === "normal"
                color: cBg
            }

            GlassBackdrop {
                anchors.fill: parent
                visible: window.panelStyle !== "normal"
                tinted: window.panelStyle === "tint" || window.panelStyle === "accent"
                accent: window.panelStyle === "accent" ? window.accentColor : "transparent"
                dark: isDark
                source: "file://" + deviceInfo.wallpaperPath()
                offsetX: window.fullscreen ? 0 : window.posX
                offsetY: window.posY
                blurApi: themeManager
                cornerRadius: panel.radius
            }
        }

        Rectangle {
            visible: !window.fullscreen
            anchors.fill: parent
            radius: panel.radius
            color: "transparent"
            border.width: 1
            border.color: cTileBorder
        }

        // Tap the empty area or swipe up to dismiss (full screen only).
        MouseArea {
            anchors.fill: parent
            enabled: window.fullscreen && !window.editMode
            property real pressY: 0
            onPressed: pressY = mouse.y
            onReleased: if (mouse.y < pressY - 80) window.close()
            onClicked: window.close()
        }

        Item {
            id: topBar
            width: parent.width
            height: window.topHeight

            Row {
                x: window.sidePad
                y: window.fullscreen ? 14 : 12
                spacing: 8
                GlassButton {
                    icon: "../../assets/icons/edit.svg"
                    label: editMode ? "Done editing quick controls" : "Edit quick controls"
                    on: editMode
                    onClicked: editMode = !editMode
                }
            }

            Row {
                x: parent.width - width - window.sidePad
                y: window.fullscreen ? 14 : 12
                spacing: 8
                GlassButton {
                    icon: "../../assets/icons/settings.svg"
                    label: "Open Settings"
                    onClicked: appList.launchApp("vamora-settings")
                }
                GlassButton {
                    icon: "../../assets/icons/power.svg"
                    label: "Open Power menu"
                    onClicked: appList.launchApp("althyn-power")
                }
            }
        }

        Flickable {
            id: scrollView
            anchors.top: topBar.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            height: window.fullscreen
                ? Math.min(contentHeight, parent.height - topBar.height)
                : parent.height - topBar.height
            contentWidth: width
            contentHeight: contentColumn.implicitHeight + 24
            clip: true
            // Content scrolls under the panel's rounded bottom corners: mask it to the
            // panel shape (only the bottom corners show; the top ones sit above the view).
            layer.enabled: !window.fullscreen
            layer.effect: OpacityMask {
                maskSource: Item {
                    width: scrollView.width
                    height: scrollView.height
                    clip: true
                    Rectangle {
                        y: -panel.radius * 2
                        width: parent.width
                        height: parent.height + panel.radius * 2
                        radius: panel.radius
                    }
                }
            }
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick

            ScrollBar.vertical: ScrollBar {
                policy: ScrollBar.AsNeeded
                width: 4
                contentItem: Rectangle {
                    implicitWidth: 4
                    radius: 2
                    color: cTextMuted
                    opacity: 0.65
                }
                background: null
            }

            Column {
                id: contentColumn
                width: scrollView.width - 2 * window.sidePad
                x: window.sidePad
                y: 0
                spacing: 10

                Text {
                    visible: editMode
                    text: "EDIT QUICK CONTROLS"
                    color: cText
                    font.pixelSize: window.fpx(10)
                    font.weight: Font.DemiBold
                    font.letterSpacing: 1.1
                    font.family: "Instrument Sans"
                    leftPadding: 2
                }

                Item {
                    id: toggleGrid
                    width: parent.width
                    property int layoutRevision: 0
                    property int contentRows: {
                        var revision = layoutRevision
                        var rows = 1
                        for (var i = 0; i < toggleModel.count; ++i) {
                            var item = toggleModel.get(i)
                            rows = Math.max(rows, item.gridY + item.rowSpan)
                        }
                        return rows
                    }
                    implicitHeight: contentRows * window.gridUnitHeight +
                        Math.max(0, contentRows - 1) * window.gridGap
                    height: implicitHeight

                    Repeater {
                        model: toggleModel

                        delegate: QuickTile {
                            controlKey: model.key
                            spanColumns: model.colSpan
                            spanRows: model.rowSpan
                            tileLabel: model.label
                            tileSub: model.sub
                            tileIcon: model.icon
                            active: model.on
                            sliderControl: model.kind === "slider"
                            mediaControl: model.kind === "media"
                            groupControl: model.kind === "group"
                            membersJson: model.members
                            sliderValue: model.value

                            x: model.gridX *
                                (window.gridUnitWidth() + window.gridGap)
                                + dragOffsetX
                            y: model.gridY *
                                (window.gridUnitHeight + window.gridGap)
                                + dragOffsetY
                            width: spanColumns * window.gridUnitWidth() +
                                (spanColumns - 1) * window.gridGap
                            height: spanRows * window.gridUnitHeight +
                                (spanRows - 1) * window.gridGap

                            Behavior on x {
                                enabled: !dragging
                                NumberAnimation {
                                    duration: window.reduceMotion ? 0 : 140
                                    easing.type: Easing.OutCubic
                                }
                            }
                            Behavior on y {
                                enabled: !dragging
                                NumberAnimation {
                                    duration: window.reduceMotion ? 0 : 140
                                    easing.type: Easing.OutCubic
                                }
                            }
                            Behavior on width {
                                NumberAnimation {
                                    duration: window.reduceMotion ? 0 : 120
                                    easing.type: Easing.OutCubic
                                }
                            }
                            Behavior on height {
                                NumberAnimation {
                                    duration: window.reduceMotion ? 0 : 120
                                    easing.type: Easing.OutCubic
                                }
                            }

                            onToggled: {
                                if (window.editMode || sliderControl || groupControl)
                                    return
                                var next = !model.on
                                toggleModel.setProperty(index, "on", next)
                                window.toggleAction(model.key, next)
                                window.saveLayout()
                            }
                            onMoveRequested: function(key, column, row) {
                                if (window.editMode)
                                    window.moveTile(key, column, row)
                            }
                            onResizeRequested: function(key, columns, rows) {
                                if (window.editMode)
                                    window.resizeTile(key, columns, rows)
                            }
                            onAddRequested: {
                                window.openAddTileMenu()
                            }
                            onStackSlotToggled: function(slot) {
                                // A stack owns its icon state, while empty
                                // slots remain add buttons.
                                if (slot === 0) {
                                    var item = toggleModel.get(index)
                                    toggleModel.setProperty(index, "on",
                                        !item.on)
                                }
                            }
                            onValueRequested: function(key, value) {
                                var itemIndex = window.modelIndex(key)
                                if (itemIndex >= 0)
                                    toggleModel.setProperty(itemIndex,
                                        "value", value)
                                window.setSliderAction(key, value, false)
                            }
                            onMediaAction: function(which) { window.mediaAction(model.key, which) }
                            onMemberToggled: function(memberIndex) {
                                if (!window.editMode)
                                    window.toggleMember(model.key, memberIndex)
                            }
                            onMemberEjectRequested: function(memberIndex) {
                                if (window.editMode)
                                    window.ejectMember(model.key, memberIndex)
                            }
                            onResizeFinished: window.saveLayout()
                            onMoveFinished: window.saveLayout()
                            onValueFinished: {
                                window.setSliderAction(model.key, model.value, true)
                                window.saveLayout()
                            }
                        }
                    }
                }
            }
        }
    }

    // iOS-like control-center entrance: start above and to the right of the
    // statusbar, then travel down-left into place.
    ParallelAnimation {
        id: entranceAnimation
        NumberAnimation {
            target: panel
            property: "opacity"
            from: 0
            to: 1
            duration: window.reduceMotion ? 0 : 150
            easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: panel
            property: "scale"
            from: window.reduceMotion ? 1 : (window.fullscreen ? 0.94 : 0.9)
            to: 1
            duration: window.reduceMotion ? 0 : 240
            easing.type: Easing.OutBack
            easing.overshoot: 1.05
        }
        NumberAnimation {
            target: entranceOffset
            property: "x"
            from: window.reduceMotion ? 0 : (window.fullscreen ? 0 : 24)
            to: 0
            duration: window.reduceMotion ? 0 : 210
            easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: entranceOffset
            property: "y"
            from: window.reduceMotion ? 0 : (window.fullscreen ? 0 : -24)
            to: 0
            duration: window.reduceMotion ? 0 : 210
            easing.type: Easing.OutCubic
        }
    }

    // 1x1 is icon-only. A one-dimensional span is horizontal. Any regular
    // tile with both dimensions above one becomes a mini icon stack.
    component QuickTile: Rectangle {
        id: tile

        property string controlKey: ""
        property int spanColumns: 1
        property int spanRows: 1
        property string tileLabel: ""
        property string tileSub: ""
        property url tileIcon
        property bool active: false
        property bool sliderControl: false
        property bool mediaControl: false
        property bool groupControl: false
        property string membersJson: "[]"
        readonly property var memberList: {
            try { return JSON.parse(membersJson) } catch (e) { return [] }
        }
        readonly property bool mergeHover: window.mergeTarget === controlKey
        property real sliderValue: 0.5
        property real dragOffsetX: 0
        property real dragOffsetY: 0
        readonly property bool dragging: dragArea.pressed

        signal toggled()
        signal moveRequested(string key, int column, int row)
        signal moveFinished()
        signal resizeRequested(string key, int columns, int rows)
        signal resizeFinished()
        signal addRequested(real x, real y)
        signal stackSlotToggled(int slot)
        signal valueRequested(string key, real value)
        signal valueFinished()
        signal mediaAction(string which)
        signal memberToggled(int memberIndex)
        signal memberEjectRequested(int memberIndex)

        readonly property bool isStack: !sliderControl && !mediaControl && !groupControl &&
            spanColumns > 1 && spanRows > 1
        readonly property bool isCompact: spanColumns === 1 &&
            spanRows === 1 && !mediaControl && !groupControl
        readonly property bool isHorizontal: !isStack && !isCompact && !sliderControl && !mediaControl && !groupControl
        readonly property bool vertical: spanRows > spanColumns

        function stackControlCount() {
            return 1
        }

        function stackIcon(slot) {
            return tile.tileIcon
        }

        function stackSlotActive(slot) {
            return slot === 0 && tile.active
        }

        radius: (isStack || mediaControl || groupControl) ? Math.min(30, Math.min(width, height) * 0.26)
                        : Math.min(width, height) / 2
        readonly property bool lit: !isStack && !sliderControl && !mediaControl && !groupControl && active
        activeFocusOnTab: !isStack && !groupControl
        Accessible.role: sliderControl ? Accessible.Slider : Accessible.Button
        Accessible.name: tileLabel.length > 0 ? tileLabel : tileSub
        Accessible.description: tileSub
        Accessible.checkable: !sliderControl && !mediaControl && !groupControl
        Accessible.checked: active
        Accessible.onPressAction: if (!sliderControl && !mediaControl && !groupControl) tile.toggled()

        Keys.onReturnPressed: if (!sliderControl && !mediaControl && !groupControl) tile.toggled()
        Keys.onSpacePressed: if (!sliderControl && !mediaControl && !groupControl) tile.toggled()

        Rectangle {
            anchors.fill: parent
            anchors.margins: 2
            z: 8
            radius: Math.max(0, tile.radius - 2)
            color: "transparent"
            border.width: 2
            border.color: cAccent
            visible: tile.activeFocus
        }
        gradient: Gradient {
            GradientStop { position: 0; color: tile.lit ? cAccent : (tileMouse.containsMouse ? cTileHover : cTileTop) }
            GradientStop { position: 1; color: tile.lit ? cAccent : (tileMouse.containsMouse ? cTileHover : cTile) }
        }
        border.width: mergeHover ? 2 : 1
        border.color: mergeHover ? cAccent : ((!isStack && !sliderControl && !mediaControl && !groupControl && active) ? cAccent : cTileBorder)

        Behavior on color {
            ColorAnimation { duration: window.reduceMotion ? 0 : 120 }
        }

        MouseArea {
            id: tileMouse
            anchors.fill: parent
            enabled: !window.editMode && !tile.isStack && !tile.sliderControl && !tile.mediaControl && !tile.groupControl
            hoverEnabled: true
            preventStealing: true
            onClicked: tile.toggled()
        }

        Image {
            visible: tile.isCompact
            anchors.centerIn: parent
            width: window.fullscreen ? 34 : 24
            height: width
            source: tile.tileIcon
            fillMode: Image.PreserveAspectFit
            smooth: false
            sourceSize.width: 64
            sourceSize.height: 64
            layer.enabled: true
            layer.effect: ColorOverlay {
                color: tile.active ? cOnAccent : cText
            }
        }

        Row {
            visible: tile.isHorizontal
            anchors.fill: parent
            anchors.leftMargin: window.fullscreen ? 12 : 9
            anchors.rightMargin: 10
            spacing: 8

            Rectangle {
                width: Math.min(window.fullscreen ? 38 : 28, parent.height - 20)
                height: width
                radius: width / 2
                anchors.verticalCenter: parent.verticalCenter
                color: tile.active ? "#1f000000" : cTileInner

                Image {
                    anchors.centerIn: parent
                    width: Math.min(19, parent.width - 10)
                    height: width
                    source: tile.tileIcon
                    fillMode: Image.PreserveAspectFit
                    smooth: false
                    sourceSize.width: 64
                    sourceSize.height: 64
                    layer.enabled: true
                    layer.effect: ColorOverlay {
                        color: tile.active ? cOnAccent : cText
                    }
                }
            }

            Column {
                width: Math.max(0, parent.width - (window.fullscreen ? 52 : 38))
                anchors.verticalCenter: parent.verticalCenter
                spacing: 3

                Text {
                    text: tile.tileLabel
                    color: tile.active ? cOnAccent : cText
                    font.pixelSize: window.fpx(window.fullscreen ? 14 : 10)
                    font.weight: Font.Medium
                    font.family: "Instrument Sans"
                    width: parent.width
                    elide: Text.ElideRight
                }

                Text {
                    visible: !tile.sliderControl
                    text: tile.active ? tile.tileSub : "Off"
                    color: tile.active ? cOnAccent : cTextMuted
                    opacity: tile.active && !window.highContrast ? 0.7 : 1
                    font.pixelSize: window.fpx(window.fullscreen ? 12 : 9)
                    font.family: "Instrument Sans"
                    width: parent.width
                    elide: Text.ElideRight
                }

                Text {
                    visible: tile.sliderControl
                    text: Math.round(tile.sliderValue * 100) + "%"
                    color: cTextMuted
                    font.pixelSize: window.fpx(10)
                    font.family: "Instrument Sans"
                    width: parent.width
                    elide: Text.ElideRight
                }

                Rectangle {
                    visible: tile.sliderControl
                    id: sliderTrack
                    width: parent.width
                    height: 7
                    radius: 4
                    color: cBg

                    Rectangle {
                        width: Math.max(7, sliderTrack.width *
                            tile.sliderValue)
                        height: parent.height
                        radius: 4
                        color: cAccent
                    }

                    Rectangle {
                        x: Math.max(0, sliderTrack.width * tile.sliderValue -
                            width / 2)
                        y: (parent.height - height) / 2
                        width: 16
                        height: 16
                        radius: 8
                        color: cText
                        border.width: 2
                        border.color: cBorder
                    }

                    MouseArea {
                        anchors.fill: parent
                        preventStealing: true
                        onPressed: tile.valueRequested(tile.controlKey,
                            Math.max(0, Math.min(1, mouse.x / width)))
                        onPositionChanged: {
                            if (pressed)
                                tile.valueRequested(tile.controlKey,
                                    Math.max(0, Math.min(1,
                                        mouse.x / width)))
                        }
                        onReleased: tile.valueFinished()
                    }
                }
            }
        }

        GridLayout {
            visible: tile.isStack
            anchors.fill: parent
            anchors.margins: 10
            columns: tile.spanColumns
            rows: tile.spanRows
            rowSpacing: 4
            columnSpacing: 4

            Repeater {
                model: tile.spanColumns * tile.spanRows

                delegate: Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: 0
                    Layout.minimumHeight: 0
                    radius: 7
                    color: tile.stackSlotActive(index) ? cAccent :
                        (stackMouse.containsMouse ? cSurfaceHover :
                         Qt.darker(cSurface, 1.12))
                    border.width: tile.stackSlotActive(index) ? 1 : 0
                    border.color: cAccent

                    Image {
                        visible: index < tile.stackControlCount()
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height) * 0.62
                        height: width
                        source: tile.stackIcon(index)
                        fillMode: Image.PreserveAspectFit
                        smooth: false
                        sourceSize.width: 64
                        sourceSize.height: 64
                        layer.enabled: true
                        layer.effect: ColorOverlay {
                            color: tile.stackSlotActive(index) ? cOnAccent : cText
                        }
                    }

                    Text {
                        visible: index >= tile.stackControlCount()
                        anchors.centerIn: parent
                        text: "+"
                        color: cTextMuted
                        font.pixelSize: Math.max(12,
                            Math.min(parent.width, parent.height) * 0.45)
                        font.weight: Font.Medium
                    }

                    MouseArea {
                        id: stackMouse
                        visible: index < tile.stackControlCount()
                        z: 7
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: tile.stackSlotToggled(index)
                    }

                    MouseArea {
                        visible: index >= tile.stackControlCount()
                        z: 6
                        anchors.fill: parent
                        onClicked: {
                            window.openAddTileMenu()
                        }
                    }
                }
            }
        }

        // Group ("folder"): up to four small toggles in one tile. In edit mode a
        // tap on a member moves it back out; drop a 1x1 toggle here to add it.
        Item {
            id: groupBody
            visible: tile.groupControl
            anchors.fill: parent
            anchors.margins: window.fullscreen ? 10 : 7

            readonly property real gap: window.fullscreen ? 10 : 6
            readonly property real cell: (width - gap) / 2

            Repeater {
                model: 4
                delegate: Rectangle {
                    id: dot
                    readonly property var member: index < tile.memberList.length ? tile.memberList[index] : null
                    x: (index % 2) * (groupBody.cell + groupBody.gap)
                    y: Math.floor(index / 2) * (groupBody.cell + groupBody.gap)
                    width: groupBody.cell
                    height: groupBody.cell
                    radius: width / 2
                    visible: member !== null || window.editMode
                    color: member === null ? "transparent" : (member.on ? cAccent : cTileInner)
                    border.width: member === null ? 1 : 0
                    border.color: cTileBorder

                    Image {
                        visible: parent.member !== null
                        anchors.centerIn: parent
                        width: window.fullscreen ? 26 : 18
                        height: width
                        source: parent.member ? parent.member.icon : ""
                        fillMode: Image.PreserveAspectFit
                        sourceSize.width: 64
                        sourceSize.height: 64
                        layer.enabled: true
                        layer.effect: ColorOverlay {
                            color: dot.member && dot.member.on ? cOnAccent : cText
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        enabled: !window.editMode && parent.member !== null
                        onClicked: tile.memberToggled(index)
                    }
                }
            }
        }

        // Media: now-playing from any MPRIS player.
        Item {
            id: mediaBody
            visible: tile.mediaControl
            anchors.fill: parent
            anchors.margins: 12

            Rectangle {
                id: mediaArt
                width: window.fullscreen ? 44 : 34
                height: width
                radius: 10
                color: cTileInner
                Image {
                    id: artImage
                    anchors.fill: parent
                    source: window.mediaArt
                    fillMode: Image.PreserveAspectCrop
                    sourceSize.width: 128
                    asynchronous: true
                    visible: false
                }
                OpacityMask {
                    anchors.fill: parent
                    source: artImage
                    visible: artImage.status === Image.Ready
                    maskSource: Rectangle { width: mediaArt.width; height: mediaArt.height; radius: mediaArt.radius }
                }
            }

            Column {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                Text {
                    width: parent.width
                    text: tile.tileLabel
                    elide: Text.ElideRight
                    color: cText
                    font.pixelSize: window.fpx(window.fullscreen ? 14 : 11)
                    font.weight: Font.Medium
                    font.family: "Instrument Sans"
                }
                Text {
                    visible: tile.tileSub !== ""
                    width: parent.width
                    text: tile.tileSub
                    elide: Text.ElideRight
                    color: cTextMuted
                    font.pixelSize: window.fpx(window.fullscreen ? 12 : 9)
                    font.family: "Instrument Sans"
                }
            }

            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                spacing: window.fullscreen ? 14 : 8
                Repeater {
                    model: ["prev", "play", "next"]
                    delegate: Canvas {
                        width: window.fullscreen ? 22 : 16
                        height: width
                        opacity: modelData === "play" ? 1 : 0.8
                        Connections {
                            target: tile
                            function onActiveChanged() { requestPaint() }
                        }
                        MouseArea {
                            anchors.fill: parent
                            // 22 px glyph + 11 px on every side = 44 px touch target.
                            anchors.margins: window.fullscreen ? -11 : -6
                            enabled: !window.editMode
                            onClicked: tile.mediaAction(modelData)
                        }
                        onPaint: {
                            var c = getContext("2d")
                            c.clearRect(0, 0, width, height)
                            c.fillStyle = isDark ? "#f4f4f5" : "#18181b"
                            var u = width / 22
                            function tri(x0, dir) {
                                c.beginPath()
                                c.moveTo(x0, 4 * u); c.lineTo(x0 + dir * 9 * u, 11 * u); c.lineTo(x0, 18 * u)
                                c.closePath(); c.fill()
                            }
                            if (modelData === "play" && tile.active) {
                                c.fillRect(5 * u, 4 * u, 4 * u, 14 * u)
                                c.fillRect(13 * u, 4 * u, 4 * u, 14 * u)
                            }
                            else if (modelData === "play") { tri(6 * u, 1) }
                            else if (modelData === "next") { tri(2 * u, 1); tri(11 * u, 1) }
                            else { tri(20 * u, -1); tri(11 * u, -1) }
                        }
                    }
                }
            }
        }

        // Slider: a frosted pill that fills from the bottom (tall) or left (wide).
        Item {
            id: sliderBody
            visible: tile.sliderControl
            anchors.fill: parent
            layer.enabled: tile.sliderControl
            layer.effect: OpacityMask {
                maskSource: Rectangle {
                    width: sliderBody.width
                    height: sliderBody.height
                    radius: tile.radius
                }
            }

            Rectangle {
                id: sliderFill
                color: cAccent
                width: tile.vertical ? parent.width : parent.width * tile.sliderValue
                height: tile.vertical ? parent.height * tile.sliderValue : parent.height
                y: tile.vertical ? parent.height - height : 0
            }

            Image {
                id: sliderIcon
                width: window.fullscreen ? 30 : 20
                height: width
                source: tile.tileIcon
                fillMode: Image.PreserveAspectFit
                sourceSize.width: 64
                sourceSize.height: 64
                x: tile.vertical ? (parent.width - width) / 2 : 16
                y: tile.vertical ? parent.height - height - 16 : (parent.height - height) / 2
                layer.enabled: true
                layer.effect: ColorOverlay {
                    color: (tile.vertical
                            ? sliderFill.height > 16 + sliderIcon.height / 2
                            : sliderFill.width > 16 + sliderIcon.width / 2)
                        ? cOnAccent : cText
                }
            }

            MouseArea {
                anchors.fill: parent
                enabled: !window.editMode
                preventStealing: true
                function setFrom(m) {
                    var v = tile.vertical ? 1 - m.y / height : m.x / width
                    tile.valueRequested(tile.controlKey, Math.max(0, Math.min(1, v)))
                }
                onPressed: setFrom(mouse)
                onPositionChanged: if (pressed) setFrom(mouse)
                onReleased: tile.valueFinished()
            }
        }

        // Edit-mode dragging is separate from the normal toggle MouseArea.
        // preventStealing keeps Flickable from taking a touch/mouse gesture
        // that began on a tile, so moving and resizing remain reliable.
        MouseArea {
            id: dragArea
            visible: window.editMode
            z: 5
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            hoverEnabled: true
            preventStealing: true

            property real startX: 0
            property real startY: 0
            property int startColumn: 0
            property int startRow: 0
            property real pressX: 0
            property real pressY: 0

            onPressed: {
                pressX = mouse.x
                pressY = mouse.y
                tile.dragOffsetX = 0
                tile.dragOffsetY = 0
                var point = dragArea.mapToItem(null, mouse.x, mouse.y)
                startX = point.x
                startY = point.y
                var itemIndex = window.modelIndex(tile.controlKey)
                if (itemIndex >= 0) {
                    startColumn = toggleModel.get(itemIndex).gridX
                    startRow = toggleModel.get(itemIndex).gridY
                }
                mouse.accepted = true
            }

            onPositionChanged: {
                if (!pressed)
                    return
                var point = dragArea.mapToItem(null, mouse.x, mouse.y)
                var deltaX = point.x - startX
                var deltaY = point.y - startY
                var column = startColumn +
                    Math.round(deltaX /
                        (window.gridUnitWidth() + window.gridGap))
                var row = startRow +
                    Math.round(deltaY /
                        (window.gridUnitHeight + window.gridGap))
                var itemIndex = window.modelIndex(tile.controlKey)
                if (itemIndex < 0)
                    return

                var item = toggleModel.get(itemIndex)
                var boundedColumn = Math.max(0, Math.min(
                    window.gridColumns - item.colSpan, column))
                var boundedRow = Math.max(0, Math.min(99, row))
                if (window.canPlace(tile.controlKey, boundedColumn,
                                    boundedRow, item.colSpan, item.rowSpan)) {
                    tile.dragOffsetX = deltaX -
                        (boundedColumn - startColumn) *
                        (window.gridUnitWidth() + window.gridGap)
                    tile.dragOffsetY = deltaY -
                        (boundedRow - startRow) *
                        (window.gridUnitHeight + window.gridGap)
                    tile.moveRequested(tile.controlKey, boundedColumn,
                                       boundedRow)
                    window.mergeTarget = ""
                } else {
                    tile.dragOffsetX = 0
                    tile.dragOffsetY = 0
                    window.mergeTarget = (item.kind === "toggle" && item.colSpan === 1
                        && item.rowSpan === 1)
                        ? window.groupAt(boundedColumn, boundedRow, tile.controlKey) : ""
                }
            }

            onReleased: {
                tile.dragOffsetX = 0
                tile.dragOffsetY = 0
                var target = window.mergeTarget
                window.mergeTarget = ""
                var moved = Math.abs(mouse.x - pressX) + Math.abs(mouse.y - pressY)
                if (target !== "") {
                    var key = tile.controlKey
                    Qt.callLater(function() { window.mergeInto(key, target) })
                } else if (tile.groupControl && moved < 6) {
                    var slot = (mouse.y > tile.height / 2 ? 2 : 0) + (mouse.x > tile.width / 2 ? 1 : 0)
                    tile.memberEjectRequested(slot)
                } else {
                    tile.moveFinished()
                }
            }
        }

        // VamoraUI handle on the tile: the corner resizes it (edit mode only).
        Handle {
            id: resizeHandle
            visible: window.editMode && !tile.groupControl
            interactive: visible
            z: 10
            placement: "bottom-right"
            position: "middle"
            cornerRadius: tile.radius
            isDark: window.isDark

            property real startWidth: 0
            property real startHeight: 0
            onDragStarted: { startWidth = tile.width; startHeight = tile.height }
            onDragged: function(dx, dy) {
                var unitWidth = window.gridUnitWidth()
                var columns = Math.max(1, Math.min(window.gridColumns,
                    Math.round((startWidth + dx + window.gridGap) / (unitWidth + window.gridGap))))
                var rows = Math.max(1, Math.min(4,
                    Math.round((startHeight + dy + window.gridGap) / (window.gridUnitHeight + window.gridGap))))
                tile.resizeRequested(tile.controlKey, columns, rows)
            }
            onReleased: tile.resizeFinished()
        }
    }
}