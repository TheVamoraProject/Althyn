import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import dev.vamoraos.Files 1.0
import "components"

ApplicationWindow {
    id: root
    visible: true
    flags: Qt.FramelessWindowHint | Qt.Window
    color: "transparent"
    minimumWidth: Math.min(360, Screen.width - 1)
    minimumHeight: Math.min(540, Screen.height - 1)
    width: Math.min(1020, Screen.width)
    height: Math.min(700, Screen.height)
    title: "Files"
    visibility: Screen.width < 700 ? Window.Maximized : Window.Windowed

    readonly property bool isMobile: width < 700
    readonly property Item pageLayerItem: pageLayer
    readonly property int chromeHeight: 46
    readonly property bool windowIsMaximized: visibility === Window.Maximized
    readonly property int resizeMargin: 7
    font.family: "Inter, Segoe UI, system-ui, sans-serif"

    FontLoader { source: "assets/fonts/inter/Inter-Regular.ttf" }
    FontLoader { source: "assets/fonts/inter/Inter-Medium.ttf" }
    FontLoader { source: "assets/fonts/inter/Inter-SemiBold.ttf" }
    FontLoader { source: "assets/fonts/inter/Inter-Bold.ttf" }

    // ── Palette (same zinc scale + accent as Settings) ─────────────────────
    property string appearanceTheme: {
        var value = VamoraTheme.getAppearanceTheme()
        return value === "light" || value === "dark" ? value : "dark"
    }
    readonly property bool darkTheme: appearanceTheme !== "light"
    readonly property color bgPrimary:    darkTheme ? "#000000" : "#fafafa"
    readonly property color bgSurface:    darkTheme ? "#18181b" : "#ffffff"
    readonly property color bgCard:       darkTheme ? "#27272a" : "#f4f4f5"
    readonly property color bgCardHover:  darkTheme ? "#3f3f46" : "#e4e4e7"
    readonly property color borderColor:  darkTheme ? "#27272a" : "#e4e4e7"
    readonly property color txtPrimary:   darkTheme ? "#f4f4f5" : "#18181b"
    readonly property color txtSecondary: darkTheme ? "#a1a1aa" : "#71717a"
    readonly property color txtMuted:     darkTheme ? "#71717a" : "#a1a1aa"
    property bool vamoraThemeAvailable: false
    property color accentColor: "#7dd3fc"

    function refreshAppearance() {
        var t = VamoraTheme.getAppearanceTheme()
        if (t === "dark" || t === "light") appearanceTheme = t
        var a = VamoraTheme.getAccentColor()
        if (a.indexOf("error") !== 0) { accentColor = a; vamoraThemeAvailable = true }
        else vamoraThemeAvailable = false
    }
    Connections {
        target: VamoraTheme
        function onSettingsChanged() { root.refreshAppearance() }
    }
    // Safety net only: theme changes are pushed by VamoraSys immediately.
    Timer { interval: 5000; repeat: true; running: true; onTriggered: root.refreshAppearance() }

    background: Rectangle {
        radius: root.windowIsMaximized ? 0 : 18
        color: root.bgPrimary
        border.color: root.borderColor
        border.width: root.windowIsMaximized ? 0 : 1
    }

    // ── State ──────────────────────────────────────────────────────────────
    property string currentPath: ""
    property var entries: []
    property var selection: ({})
    property int selCount: 0
    property int anchorIndex: -1
    property int rangeStart: -1
    property var places: []
    property string trashPath: ""
    property string activePlaceId: ""
    property var backStack: []
    property var forwardStack: []
    property string loadError: ""
    property string lastRaw: ""
    property string searchQuery: ""
    property bool searching: false
    property bool searchTruncated: false
    property string mobileTab: "overview"       // "overview" | "browse"
    property string categoryId: ""
    property var categoryCounts: ({})
    property bool categoriesLoaded: false
    property bool categoriesTruncated: false
    property string clipboardMode: ""          // "", "copy", "cut"
    property var clipboardPaths: []
    property real storageTotal: 0
    property real storageFree: 0
    property string toastText: ""
    property bool toastError: false

    // persisted preferences
    property string viewMode: "list"
    property string sortBy: "name"
    property bool sortAsc: true
    property bool showHidden: false
    property int tileSize: 120
    property var folderCustom: ({})
    property var folderTintCache: ({})
    readonly property var folderIconChoices: [
        "star", "heart", "briefcase", "book-open", "camera", "gamepad-2",
        "graduation-cap", "palette", "wrench", "shield", "zap", "cloud",
        "lightbulb", "terminal", "plane", "gift", "bookmark", "flag",
        "calculator", "home", "monitor", "file-text", "download", "image",
        "music", "video", "globe", "archive", "package", "file-code",
        "code", "file", "hard-drive", "link", "lock"
    ]

    readonly property bool isTrash: currentPath !== "" && currentPath === trashPath
    readonly property bool canGoUp: currentPath !== "" && currentPath !== "/" && !isTrash
    readonly property bool dropEnabled: !isMobile && !isTrash
    property string dragImageUrl: ""
    property string dragChipText: ""
    property var devices: []
    property string devicesKey: ""
    property bool devicesLoaded: false
    property string pendingMount: ""
    property var menuDevice: null
    readonly property bool canWrite: !isTrash && !searching && categoryId === "" && loadError === ""
    readonly property bool listWide: !isMobile && width >= 760
    readonly property bool dialogOpen: inputDialog.opened || confirmDialog.opened || propsDialog.opened
                                       || customizeDialog.opened || previewDialog.opened || ctxMenu.opened || viewPopup.opened
    readonly property bool typing: desktopSearch.activeFocus || mobileSearch.activeFocus || pathBar.input.activeFocus
    readonly property bool keysActive: !typing && !dialogOpen

    readonly property string folderName: {
        if (isTrash) return "Trash"
        if (currentPath === "/") return "Computer"
        if (currentPath === FileOps.homeDir()) return "Home"
        var i = currentPath.lastIndexOf("/")
        return i >= 0 ? currentPath.substring(i + 1) : currentPath
    }
    readonly property string chromeTitle: (!isMobile || mobileTab === "overview") ? "Files"
        : (categoryId !== "" ? categoryLabel(categoryId) : (currentPath === FileOps.homeDir() ? "Browse" : folderName))
    readonly property bool mobileCanBack: isMobile && mobileTab === "browse"
        && (categoryId !== "" || searching || (canGoUp && !isPlaceRoot(currentPath)))
    readonly property color onAccent: Qt.color(accentColor).hslLightness > 0.6 ? "#09090b" : "#ffffff"
    readonly property var categoryDefs: [
        { id: "images", label: "Images", icon: "image" },
        { id: "videos", label: "Videos", icon: "video" },
        { id: "audio", label: "Audio", icon: "music" },
        { id: "documents", label: "Documents", icon: "file-text" },
        { id: "archives", label: "Archives", icon: "archive" },
        { id: "apps", label: "Apps", icon: "package" }
    ]
    readonly property var sourcePlaces: places.filter(function(p) { return p.id !== "trash" && p.id !== "root" })
    readonly property var systemPlaces: places.filter(function(p) { return p.id === "trash" || p.id === "root" })

    readonly property var crumbs: {
        var out = []
        if (currentPath === "") return out
        if (isTrash) return [{ label: "Trash", path: trashPath }]
        for (var di = 0; di < devices.length; di++) {
            var dv = devices[di]
            if (dv.mounted && isUnder(currentPath, dv.mountpoint)) {
                out.push({ label: dv.name, path: dv.mountpoint })
                var rest2 = currentPath.substring(dv.mountpoint.length).split("/").filter(function(p) { return p.length > 0 })
                var acc2 = dv.mountpoint
                for (var qi = 0; qi < rest2.length; qi++) { acc2 = acc2 + "/" + rest2[qi]; out.push({ label: rest2[qi], path: acc2 }) }
                return out
            }
        }
        var home = FileOps.homeDir()
        var base, rest
        if (currentPath === home || currentPath.indexOf(home + "/") === 0) {
            out.push({ label: "Home", path: home })
            rest = currentPath.substring(home.length)
            base = home
        } else {
            out.push({ label: "Computer", path: "/" })
            rest = currentPath === "/" ? "" : currentPath
            base = ""
        }
        var parts = rest.split("/").filter(function(p) { return p.length > 0 })
        var acc = base
        for (var i = 0; i < parts.length; i++) {
            acc = acc + "/" + parts[i]
            out.push({ label: parts[i], path: acc })
        }
        return out
    }

    // ── Formatting helpers (used by components too) ────────────────────────
    function formatSize(b) {
        if (b === undefined || b === null) return "—"
        if (b < 1000) return b + " B"
        var u = ["KB", "MB", "GB", "TB"], v = b / 1000, i = 0
        while (v >= 1000 && i < u.length - 1) { v /= 1000; i++ }
        return (v < 10 ? v.toFixed(1) : Math.round(v)) + " " + u[i]
    }
    function formatDate(ms) {
        if (!ms) return "—"
        var d = new Date(ms), now = new Date()
        if (d.toDateString() === now.toDateString()) return "Today, " + Qt.formatTime(d, "HH:mm")
        var y = new Date(now); y.setDate(now.getDate() - 1)
        if (d.toDateString() === y.toDateString()) return "Yesterday, " + Qt.formatTime(d, "HH:mm")
        if (d.getFullYear() === now.getFullYear()) return Qt.formatDate(d, "d MMM")
        return Qt.formatDate(d, "d MMM yyyy")
    }
    function formatDateFull(ms) { return ms ? Qt.formatDateTime(new Date(ms), "d MMM yyyy, HH:mm") : "—" }
    function prettyDir(p) {
        var home = FileOps.homeDir()
        if (p === home) return "~"
        if (p.indexOf(home + "/") === 0) return "~" + p.substring(home.length)
        return p
    }
    function shortPath(p) { return p }
    function fileUrl(p) { return "file://" + p.split("/").map(encodeURIComponent).join("/") }
    function kindIcon(k) {
        switch (k) {
        case "folder": return "folder"
        case "image": return "image"
        case "audio": return "music"
        case "video": return "video"
        case "document": case "text": return "file-text"
        case "code": return "file-code"
        case "archive": return "archive"
        case "sheet": return "table"
        case "app": return "package"
        default: return "file"
        }
    }
    // Special folders get their own icon (matched against the Places list, so
    // it follows your XDG user dirs); everything else uses its file-type icon.
    function entryIcon(e) {
        if (e.kind === "folder") {
            for (var i = 0; i < places.length; i++) {
                var p = places[i]
                if (p.id !== "home" && p.id !== "root" && p.id !== "trash" && p.path === e.path) return p.icon
            }
            var parent = e.dir !== undefined ? e.dir : e.parent
            if (parent === FileOps.homeDir() && e.name === "Public") return "globe"
            return "folder"
        }
        return kindIcon(e.kind)
    }

    // ── Folder artwork / customisation ─────────────────────────────────────
    function cleanHexColor(v) {
        if (typeof v !== "string") return ""
        var s = v.trim().toLowerCase()
        if (/^#[0-9a-f]{6}$/.test(s)) return s
        if (/^#[0-9a-f]{3}$/.test(s))
            return "#" + s[1] + s[1] + s[2] + s[2] + s[3] + s[3]
        return ""
    }
    function folderSpecialIcon(e) {
        if (!e || e.kind !== "folder") return ""
        for (var i = 0; i < places.length; i++) {
            var p = places[i]
            if (p.id !== "home" && p.id !== "root" && p.id !== "trash" && p.path === e.path) return p.icon
        }
        var parent = e.dir !== undefined ? e.dir : e.parent
        if (parent === FileOps.homeDir() && e.name === "Public") return "globe"
        return ""
    }
    function isVamoraFolder(e) {
        if (!e || e.kind !== "folder") return false
        if (String(e.path || "").replace(/\/+$/, "") === "/etc/VamoraSys") return true
        return String(e.name || "") === "Vamora"
    }
    function folderMeta(e, override) {
        var ov = override !== undefined && override !== null
            ? override : (e && folderCustom[e.path] ? folderCustom[e.path] : ({}))
        var customColor = cleanHexColor(ov.color)
        var customIcon = typeof ov.icon === "string" ? ov.icon : ""
        if (customIcon !== "" && customIcon !== "-" && folderIconChoices.indexOf(customIcon) < 0) customIcon = ""
        var specialIcon = folderSpecialIcon(e)
        var vamora = isVamoraFolder(e)
        var base = "accent"
        if (customColor !== "") base = "color"
        else if (vamora) base = "vamora"
        else if (!vamoraThemeAvailable) base = "yellow"
        var icon = ""
        if (customIcon === "-") icon = ""
        else if (customIcon !== "") icon = customIcon
        else if (vamora) icon = "vamora-logo"
        else if (specialIcon !== "") icon = specialIcon
        return {
            base: base,
            color: base === "color" ? customColor : (base === "accent" ? cleanHexColor(String(accentColor)) : ""),
            icon: icon,
            special: specialIcon !== "",
            vamora: vamora
        }
    }
    function folderIconTint(meta) {
        // Overlay icons sit on coloured folder bodies: muted grey in dark mode,
        // near-white in light mode, always with some transparency.
        return darkTheme ? "#d4d4d8" : "#f4f4f5"
    }
    function folderIconOpacity(meta) {
        return darkTheme ? 0.72 : 0.85
    }
    function folderTintUrl(color) {
        var c = cleanHexColor(color) || "#84cc16"
        if (folderTintCache[c]) return folderTintCache[c]
        var url = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(FileOps.folderSvg("red", c))
        folderTintCache[c] = url
        return url
    }
    function sanitizeFolderCustom(raw) {
        var out = {}
        if (!raw || typeof raw !== "object" || Array.isArray(raw)) return out
        for (var k in raw) {
            if (!Object.prototype.hasOwnProperty.call(raw, k) || k.charAt(0) !== "/") continue
            var v = raw[k]
            if (!v || typeof v !== "object") continue
            var c = cleanHexColor(v.color)
            var ic = typeof v.icon === "string" ? v.icon : ""
            if (ic !== "" && ic !== "-" && folderIconChoices.indexOf(ic) < 0) ic = ""
            if (c !== "" || ic !== "") out[k] = { color: c, icon: ic }
        }
        return out
    }
    function setFolderCustomization(path, color, icon) {
        if (!path) return
        var c = cleanHexColor(color)
        var ic = typeof icon === "string" ? icon : ""
        if (ic !== "" && ic !== "-" && folderIconChoices.indexOf(ic) < 0) ic = ""
        var next = Object.assign({}, folderCustom)
        if (c === "" && ic === "") delete next[path]
        else next[path] = { color: c, icon: ic }
        folderCustom = next
        saveTimer.restart()
    }
    function clearFolderCustomization(path) {
        if (!path || folderCustom[path] === undefined) return
        var next = Object.assign({}, folderCustom)
        delete next[path]
        folderCustom = next
        saveTimer.restart()
    }
    function moveFolderCustomization(oldPath, newPath) {
        if (!oldPath || !newPath || oldPath === newPath || folderCustom[oldPath] === undefined) return
        var next = Object.assign({}, folderCustom)
        next[newPath] = next[oldPath]
        delete next[oldPath]
        folderCustom = next
        saveTimer.restart()
    }
    function openFolderCustomizer(path) {
        if (!path || path === trashPath) return
        var e = { kind: "folder", name: path.substring(path.lastIndexOf("/") + 1) || "/", path: path, dir: FileOps.parentDir(path) }
        customizeDialog.openFor(e)
    }

    function kindLabel(e) {
        switch (e.kind) {
        case "folder": return e.isLink ? "Folder link" : "Folder"
        case "image": return e.ext ? e.ext.toUpperCase() + " image" : "Image"
        case "audio": return "Audio"
        case "video": return "Video"
        case "document": return e.ext === "pdf" ? "PDF document" : "Document"
        case "text": return "Text file"
        case "code": return "Source code"
        case "archive": return "Archive"
        case "sheet": return "Spreadsheet"
        case "app": return "Application"
        case "font": return "Font"
        default: return e.ext ? e.ext.toUpperCase() + " file" : "File"
        }
    }
    function parse(json) {
        try { return JSON.parse(json) } catch (e) { return { ok: false, error: String(e) } }
    }
    function toast(msg, isError) {
        toastText = msg
        toastError = isError === true
        toastTimer.restart()
    }

    // ── Preferences ────────────────────────────────────────────────────────
    function loadPrefs() {
        try {
            var p = JSON.parse(FileOps.loadPrefs())
            if (p.viewMode === "grid" || p.viewMode === "list") viewMode = p.viewMode
            if (["name", "size", "modified", "kind"].indexOf(p.sortBy) >= 0) sortBy = p.sortBy
            if (typeof p.sortAsc === "boolean") sortAsc = p.sortAsc
            if (typeof p.showHidden === "boolean") showHidden = p.showHidden
            if (typeof p.tileSize === "number") tileSize = Math.max(88, Math.min(200, Math.round(p.tileSize)))
            if (p.folderCustom !== undefined) folderCustom = sanitizeFolderCustom(p.folderCustom)
        } catch (e) {}
    }
    function savePrefs() {
        FileOps.savePrefs(JSON.stringify({
            viewMode: viewMode, sortBy: sortBy, sortAsc: sortAsc, showHidden: showHidden,
            tileSize: tileSize, folderCustom: folderCustom
        }))
    }
    Timer { id: saveTimer; interval: 400; onTriggered: root.savePrefs() }
    function setViewMode(m) { viewMode = m; saveTimer.restart() }
    function setSort(key) {
        if (sortBy === key) sortAsc = !sortAsc
        else { sortBy = key; sortAsc = (key === "name" || key === "kind") }
        saveTimer.restart(); refresh(true)
    }
    function setSortAsc(v) { sortAsc = v; saveTimer.restart(); refresh(true) }
    function setShowHidden(v) { showHidden = v; saveTimer.restart(); refresh(true) }
    function setTileSize(v) { tileSize = v; saveTimer.restart() }

    // ── Places / storage ───────────────────────────────────────────────────
    function loadPlaces() {
        var r = parse(FileOps.places())
        if (!r.ok) return
        places = r.places
        var t = FileOps.normalizeDir(r.trashPath)
        trashPath = t !== "" ? t : r.trashPath
        updateActivePlace()
    }
    function updateActivePlace() {
        var best = "", bestLen = -1
        for (var i = 0; i < places.length; i++) {
            var p = places[i].id === "trash" ? trashPath : places[i].path
            if (currentPath === p || currentPath.indexOf(p === "/" ? "/" : p + "/") === 0) {
                if (p.length > bestLen) { best = places[i].id; bestLen = p.length }
            }
        }
        for (var j = 0; j < devices.length; j++) {
            var dm = devices[j].mountpoint
            if (dm && (currentPath === dm || currentPath.indexOf(dm + "/") === 0) && dm.length > bestLen) {
                best = "dev:" + devices[j].id; bestLen = dm.length
            }
        }
        activePlaceId = best
    }
    function updateStorage() {
        var r = parse(FileOps.storageInfo(currentPath))
        if (r.ok) { storageTotal = r.total; storageFree = r.free }
    }
    function isPlaceRoot(path) {
        for (var i = 0; i < places.length; i++) {
            var p = places[i].id === "trash" ? trashPath : places[i].path
            if (p === path) return true
        }
        for (var j = 0; j < devices.length; j++) if (devices[j].mounted && devices[j].mountpoint === path) return true
        return false
    }

    // ── Devices (drives, USB sticks, partitions) ───────────────────────────
    function isUnder(p, base) { return base !== undefined && base !== null && base !== "" && (p === base || p.indexOf(base + "/") === 0) }
    function deviceById(id) {
        for (var i = 0; i < devices.length; i++) if (devices[i].id === id || devices[i].device === id) return devices[i]
        return null
    }
    function loadDevices() {
        var r = parse(FileOps.devices())
        if (!r.ok) return
        var list = r.devices || []
        var old = {}
        for (var i = 0; i < devices.length; i++) old[devices[i].id] = devices[i]
        if (devicesLoaded) {
            for (var j = 0; j < list.length; j++) {
                var d = list[j]
                if (!old[d.id] && d.mounted && d.removable) toast("“" + d.name + "” connected")
            }
            for (var k = 0; k < devices.length; k++) {
                var o = devices[k], still = null
                for (var m = 0; m < list.length; m++) if (list[m].id === o.id) still = list[m]
                if (o.mounted && (!still || !still.mounted) && isUnder(currentPath, o.mountpoint)) {
                    toast("“" + o.name + "” was removed", true)
                    navigate(FileOps.homeDir())
                }
            }
        }
        devices = list
        devicesLoaded = true
        updateActivePlace()
    }
    function openDevice(d) {
        if (d.mounted) {
            navigate(d.mountpoint)
            if (isMobile) mobileTab = "browse"
        } else {
            pendingMount = d.device
            toast("Mounting “" + d.name + "”…")
            FileOps.mountDevice(d.device)
        }
    }
    function unmountDevice(d) {
        if (isUnder(currentPath, d.mountpoint)) navigate(FileOps.homeDir())
        FileOps.unmountDevice(d.device, d.mountpoint || "")
    }
    function ejectDevice(d) {
        if (isUnder(currentPath, d.mountpoint)) navigate(FileOps.homeDir())
        toast("Ejecting “" + d.name + "”…")
        FileOps.ejectDevice(d.device, d.parent || "", d.mountpoint || "", d.removable === true)
    }
    function deviceMenu(d, sx, sy) {
        menuDevice = d
        var it = [{ label: "Open", icon: "folder-open", action: "devOpen" }, { sep: true }]
        if (d.mounted) it.push({ label: "Unmount", icon: "eject", action: "devUnmount" })
        else it.push({ label: "Mount", icon: "hard-drive", action: "devMount" })
        if (d.removable) it.push({ label: "Eject", icon: "usb", action: "devEject" })
        ctxMenu.openAt(sx, sy, it)
    }
    Connections {
        target: FileOps
        function onDeviceActionDone(action, device, ok, message, mountpoint) {
            var d = root.deviceById(device)
            var nm = d ? "“" + d.name + "”" : "Drive"
            if (!ok) root.toast(nm + ": " + message, true)
            else if (action === "mount") {
                root.toast(nm + " mounted")
                if (root.pendingMount === device && mountpoint !== "") {
                    root.navigate(mountpoint)
                    if (root.isMobile) root.mobileTab = "browse"
                }
            } else root.toast(nm + " — " + message)
            if (root.pendingMount === device) root.pendingMount = ""
            root.loadDevices()
        }
    }

    // ── Navigation ─────────────────────────────────────────────────────────
    function navigate(path, record) {
        if (record === undefined) record = true
        var norm = FileOps.normalizeDir(path)
        if (norm === "") { toast("That folder doesn't exist", true); return false }
        if (record && currentPath !== "" && currentPath !== norm) {
            backStack = backStack.concat([currentPath]).slice(-100)
            forwardStack = []
        }
        categoryId = ""
        clearSearch(true)
        currentPath = norm
        clearSelection()
        refresh(false)
        updateStorage()
        updateActivePlace()
        return true
    }
    function goBack() {
        if (backStack.length === 0) return
        var prev = backStack[backStack.length - 1]
        var fw = forwardStack.concat([currentPath])
        backStack = backStack.slice(0, -1)
        if (navigate(prev, false)) forwardStack = fw
    }
    function goForward() {
        if (forwardStack.length === 0) return
        var next = forwardStack[forwardStack.length - 1]
        var bk = backStack.concat([currentPath])
        forwardStack = forwardStack.slice(0, -1)
        if (navigate(next, false)) backStack = bk
    }
    function goUp() {
        if (!canGoUp) { if (isTrash) navigate(FileOps.homeDir()); return }
        navigate(FileOps.parentDir(currentPath))
    }
    function mobileBack() {
        if (searching) { clearSearch(false); return }
        if (categoryId !== "") { clearCategory(); mobileTab = "overview"; return }
        if (canGoUp && !isPlaceRoot(currentPath)) goUp()
        else setTab("overview")
    }
    function openPlace(p) {
        navigate(p.id === "trash" ? trashPath : p.path)
        if (isMobile) mobileTab = "browse"
    }
    function openEntry(e) {
        if (e.isDir) navigate(e.path)
        else if (e.kind === "image") showPreview(e)
        else openExternal(e)
    }
    function openExternal(e) {
        var r = parse(FileOps.openItem(e.path))
        if (!r.ok) toast(r.error, true)
    }

    // ── Listing ────────────────────────────────────────────────────────────
    function currentFlick() { return viewMode === "list" ? listView : gridView }

    function refresh(keep) {
        if (currentPath === "") return
        if (categoryId !== "") { loadCategory(); return }
        if (searching) { runSearch(); return }
        applyListing(FileOps.listDir(currentPath, showHidden, sortBy, sortAsc), keep)
    }
    function applyListing(raw, keep) {
        lastRaw = raw
        var r = parse(raw)
        if (!r.ok) { loadError = r.error; entries = []; clearSelection(); return }
        loadError = ""
        var f = currentFlick()
        var cy = f.contentY
        entries = r.entries
        if (keep) {
            var s = {}, n = 0
            for (var i = 0; i < entries.length; i++)
                if (selection[entries[i].path]) { s[entries[i].path] = true; n++ }
            selection = s; selCount = n
            Qt.callLater(function() {
                var ff = currentFlick()
                ff.contentY = Math.max(0, Math.min(cy, ff.contentHeight - ff.height))
            })
        } else {
            clearSelection()
        }
    }
    Timer {
        interval: 2000; repeat: true; running: root.visible
        onTriggered: {
            var dk = FileOps.devicesKey()
            if (dk !== root.devicesKey) { root.devicesKey = dk; root.loadDevices() }
            if (root.searching || root.categoryId !== "" || root.currentPath === "" || root.dialogOpen) return
            var raw = FileOps.listDir(root.currentPath, root.showHidden, root.sortBy, root.sortAsc)
            if (raw !== root.lastRaw) { root.applyListing(raw, true); root.loadPlaces(); root.updateStorage() }
        }
    }

    function categoryLabel(id) {
        for (var i = 0; i < categoryDefs.length; i++) if (categoryDefs[i].id === id) return categoryDefs[i].label
        return id
    }
    function categoryIcon(id) {
        for (var i = 0; i < categoryDefs.length; i++) if (categoryDefs[i].id === id) return categoryDefs[i].icon
        return "file"
    }
    function loadCategories() {
        var r = parse(FileOps.categoryCounts(FileOps.homeDir()))
        if (!r.ok) return
        categoryCounts = r.counts
        categoriesTruncated = r.truncated === true
        categoriesLoaded = true
    }
    function loadCategory() {
        var r = parse(FileOps.listKind(FileOps.homeDir(), categoryId, 500))
        if (!r.ok) { loadError = r.error; entries = []; clearSelection(); return }
        loadError = ""
        entries = r.entries
        searchTruncated = r.truncated === true
        clearSelection()
    }
    function openCategory(id) {
        clearSearch(true)
        categoryId = id
        loadCategory()
        mobileTab = "browse"
    }
    function clearCategory() {
        categoryId = ""
        refresh(false)
    }
    function setTab(t) {
        if (t === "overview") catTimer.restart()
        mobileTab = t
    }
    Timer { id: catTimer; interval: 150; onTriggered: root.loadCategories() }

    function runSearch() {
        var q = searchQuery.trim()
        if (q !== "") categoryId = ""
        if (q === "") { searching = false; searchTruncated = false; refresh(false); return }
        searching = true
        var r = parse(FileOps.search(currentPath, q, showHidden, 400))
        if (!r.ok) { loadError = r.error; entries = []; clearSelection(); return }
        loadError = ""
        entries = r.entries
        searchTruncated = r.truncated === true
        clearSelection()
    }
    Timer { id: searchTimer; interval: 280; onTriggered: root.runSearch() }
    onSearchQueryChanged: {
        searchTimer.restart()
        if (isMobile && searchQuery !== "" && mobileTab === "overview") mobileTab = "browse"
    }
    function clearSearch(silent) {
        searchTimer.stop()
        if (searchQuery !== "") searchQuery = ""
        searchTimer.stop()
        searching = false
        searchTruncated = false
        if (silent !== true) refresh(false)
    }

    // ── Selection ──────────────────────────────────────────────────────────
    function clearSelection() { selection = ({}); selCount = 0; anchorIndex = -1; rangeStart = -1 }
    function setSelection(paths) {
        var s = {}
        for (var i = 0; i < paths.length; i++) s[paths[i]] = true
        selection = s; selCount = paths.length
    }
    function selectedPaths() {
        var r = []
        for (var i = 0; i < entries.length; i++) if (selection[entries[i].path]) r.push(entries[i].path)
        return r
    }
    function selectedEntries() {
        var r = []
        for (var i = 0; i < entries.length; i++) if (selection[entries[i].path]) r.push(entries[i])
        return r
    }
    function selectRange(a, b) {
        var lo = Math.min(a, b), hi = Math.max(a, b), p = []
        for (var i = lo; i <= hi; i++) p.push(entries[i].path)
        setSelection(p)
    }
    function clickEntry(index, mods) {
        root.contentItem.forceActiveFocus()
        var p = entries[index].path
        if ((mods & Qt.ShiftModifier) && rangeStart >= 0) {
            selectRange(rangeStart, index)
        } else if (mods & Qt.ControlModifier) {
            var s = Object.assign({}, selection)
            if (s[p]) delete s[p]; else s[p] = true
            selection = s
            selCount = Object.keys(s).length
            rangeStart = index
        } else {
            setSelection([p]); rangeStart = index
        }
        anchorIndex = index
    }
    // Touch layouts: a tap opens the item; once something is selected (via
    // long-press) taps toggle selection instead.
    function tapEntry(index, mods, e) {
        var multi = mods & (Qt.ShiftModifier | Qt.ControlModifier)
        if (isMobile && !multi) {
            if (selCount === 0) { openEntry(e); return }
            mods = Qt.ControlModifier
        }
        clickEntry(index, mods)
    }
    // ── Drag & drop ────────────────────────────────────────────────────────
    function urlsToPaths(urls) {
        var r = []
        for (var i = 0; i < urls.length; i++) {
            var u = urls[i].toString()
            if (u.indexOf("file://") === 0) r.push(decodeURIComponent(u.substring(7)))
        }
        return r
    }
    // Payload for a drag that starts on `e`: the whole selection if `e` is part
    // of it, otherwise just `e`. Also renders the little drag chip image.
    function dragMime(e) {
        if (isMobile) return ""          // drag & drop is desktop-only
        var paths = selection[e.path] === true ? selectedPaths() : [e.path]
        dragChipText = paths.length === 1 ? e.name : itemWord(paths.length)
        dragChip.grabToImage(function(res) { root.dragImageUrl = res.url }, Qt.size(Math.max(1, dragChip.width), dragChip.height))
        return paths.map(function(p) { return fileUrl(p) }).join("\r\n")
    }
    function dropAllowed(dest, urls) {
        var paths = urlsToPaths(urls)
        if (paths.length === 0) return false
        for (var i = 0; i < paths.length; i++) {
            if (paths[i] === dest || dest.indexOf(paths[i] + "/") === 0) return false  // into itself
        }
        return true
    }
    function handleDrop(urls, dest, action) {
        var paths = urlsToPaths(urls)
        if (paths.length === 0) return
        var json = JSON.stringify(paths)
        if (dest === trashPath) {
            var rt = parse(FileOps.trashItems(json))
            report(rt, rt.ok ? "Moved " + itemWord(rt.done) + " to Trash" : "")
            return
        }
        var move = action === Qt.MoveAction
        var r = parse(move ? FileOps.moveItems(json, dest) : FileOps.copyItems(json, dest))
        if (r.ok && move && r.done === 0 && (!r.errors || r.errors.length === 0)) return  // already there
        report(r, r.ok ? (move ? "Moved " : "Copied ") + itemWord(r.done) : "", dest === currentPath && r.ok ? r.paths : [])
    }
    function selectAll() {
        var p = []
        for (var i = 0; i < entries.length; i++) p.push(entries[i].path)
        setSelection(p)
    }
    function ensureVisible(i) {
        if (viewMode === "list") listView.positionViewAtIndex(i, ListView.Contain)
        else gridView.positionViewAtIndex(i, GridView.Contain)
    }
    function moveSel(delta, extend) {
        if (entries.length === 0) return
        var i
        if (anchorIndex < 0) i = delta > 0 ? 0 : entries.length - 1
        else i = Math.max(0, Math.min(entries.length - 1, anchorIndex + delta))
        if (extend && rangeStart >= 0) selectRange(rangeStart, i)
        else { setSelection([entries[i].path]); rangeStart = i }
        anchorIndex = i
        ensureVisible(i)
    }
    function jumpSel(toEnd, extend) {
        if (entries.length === 0) return
        var i = toEnd ? entries.length - 1 : 0
        if (extend && rangeStart >= 0) selectRange(rangeStart, i)
        else { setSelection([entries[i].path]); rangeStart = i }
        anchorIndex = i
        ensureVisible(i)
    }
    function selectPaths(paths) {
        var found = [], first = -1
        for (var i = 0; i < entries.length; i++) {
            if (paths.indexOf(entries[i].path) >= 0) { found.push(entries[i].path); if (first < 0) first = i }
        }
        setSelection(found)
        if (first >= 0) { anchorIndex = first; rangeStart = first; Qt.callLater(function() { ensureVisible(first) }) }
    }

    // ── Operations ─────────────────────────────────────────────────────────
    function afterMutation(select) {
        refresh(false)
        loadPlaces()
        updateStorage()
        if (select && select.length > 0) selectPaths(select)
    }
    function report(r, okMsg, select) {
        if (!r.ok) { toast(r.error.split("\n")[0], true); afterMutation([]); return }
        if (r.errors && r.errors.length > 0)
            toast(r.done + " done, " + r.errors.length + " failed — " + r.errors[0], true)
        else if (okMsg) toast(okMsg)
        afterMutation(select)
    }
    function itemWord(n) { return n === 1 ? "1 item" : n + " items" }

    function promptNewFolder() {
        if (!canWrite) return
        inputDialog.ask({
            title: "New folder", confirm: "Create",
            text: FileOps.suggestName(currentPath, "New Folder", true),
            onAccept: function(name) {
                var r = parse(FileOps.createFolder(currentPath, name))
                if (!r.ok) return r.error
                afterMutation([r.path]); return ""
            }
        })
    }
    function promptNewFile() {
        if (!canWrite) return
        inputDialog.ask({
            title: "New file", confirm: "Create", selectStem: true,
            text: FileOps.suggestName(currentPath, "New File.txt", false),
            onAccept: function(name) {
                var r = parse(FileOps.createFile(currentPath, name))
                if (!r.ok) return r.error
                afterMutation([r.path]); return ""
            }
        })
    }
    function promptRename() {
        var sel = selectedEntries()
        if (sel.length !== 1 || isTrash) return
        var e = sel[0]
        inputDialog.ask({
            title: "Rename", confirm: "Rename", text: e.name, selectStem: !e.isDir,
            onAccept: function(name) {
                var r = parse(FileOps.renameItem(e.path, name))
                if (!r.ok) return r.error
                moveFolderCustomization(e.path, r.path)
                afterMutation([r.path]); return ""
            }
        })
    }
    function trashSelection() {
        var paths = selectedPaths()
        if (paths.length === 0) return
        if (isTrash) { askDelete(paths); return }
        var r = parse(FileOps.trashItems(JSON.stringify(paths)))
        report(r, r.ok ? "Moved " + (paths.length === 1 ? "to Trash" : itemWord(r.done) + " to Trash") : "")
    }
    function askDelete(paths) {
        if (paths === undefined) paths = selectedPaths()
        if (paths.length === 0) return
        var n = paths.length
        var name = n === 1 ? paths[0].substring(paths[0].lastIndexOf("/") + 1) : ""
        confirmDialog.ask({
            title: "Delete permanently?",
            message: n === 1 ? "“" + name + "” will be deleted forever. This can't be undone."
                             : itemWord(n) + " will be deleted forever. This can't be undone.",
            confirm: "Delete", danger: true,
            onConfirm: function() { report(parse(FileOps.deleteItems(JSON.stringify(paths))), "Deleted") }
        })
    }
    function restoreSelection() {
        var paths = selectedPaths()
        if (paths.length === 0) return
        report(parse(FileOps.restoreItems(JSON.stringify(paths))), "Restored")
    }
    function askEmptyTrash() {
        if (entries.length === 0) return
        confirmDialog.ask({
            title: "Empty Trash?", message: "Everything in the Trash will be deleted forever.",
            confirm: "Empty Trash", danger: true,
            onConfirm: function() { report(parse(FileOps.emptyTrash()), "Trash emptied") }
        })
    }
    function copySelection(cut) {
        var p = selectedPaths()
        if (p.length === 0 || isTrash) return
        clipboardPaths = p
        clipboardMode = cut ? "cut" : "copy"
        toast((cut ? "Cut " : "Copied ") + itemWord(p.length))
    }
    function paste(dest) {
        if (clipboardMode === "" || clipboardPaths.length === 0) return
        var d = dest !== undefined ? dest : currentPath
        if (dest === undefined && !canWrite) return
        var json = JSON.stringify(clipboardPaths)
        var cut = clipboardMode === "cut"
        var r = parse(cut ? FileOps.moveItems(json, d) : FileOps.copyItems(json, d))
        if (cut && r.ok) { clipboardMode = ""; clipboardPaths = [] }
        report(r, r.ok ? (cut ? "Moved " : "Pasted ") + itemWord(r.done !== undefined ? Math.max(r.done, r.paths ? r.paths.length : 0) : 0) : "",
               d === currentPath && r.ok ? r.paths : [])
    }
    function duplicateSelection() {
        var p = selectedPaths()
        if (p.length === 0 || !canWrite) return
        var r = parse(FileOps.copyItems(JSON.stringify(p), currentPath))
        report(r, r.ok ? "Duplicated" : "", r.ok ? r.paths : [])
    }
    function showProperties() {
        var p = selCount > 0 ? selectedPaths()[0] : currentPath
        if (selCount > 1) { toast("Select a single item to see its properties"); return }
        var r = parse(FileOps.itemInfo(p))
        if (!r.ok) { toast(r.error, true); return }
        propsDialog.show(r)
    }
    function previewable(e) {
        return !!e && !e.isDir && ["image", "text", "code", "video", "audio", "document", "sheet", "archive", "font"].indexOf(e.kind) >= 0
    }
    // Images step among images, text/code among text/code (current folder / results).
    function previewGroup(e) {
        switch (e.kind) {
        case "image": return "image"
        case "text": case "code": return "text"
        case "video": case "audio": return "media"
        case "document": case "sheet": return "doc"
        default: return e.kind
        }
    }
    function previewList(e) {
        var g = previewGroup(e), r = []
        for (var i = 0; i < entries.length; i++)
            if (previewable(entries[i]) && previewGroup(entries[i]) === g) r.push(entries[i])
        return r
    }
    function showPreview(e) {
        var list = previewList(e), idx = 0
        for (var i = 0; i < list.length; i++) if (list[i].path === e.path) { idx = i; break }
        previewDialog.show(e, idx, list.length)
    }
    function previewStep(delta) {
        var cur = previewDialog.entry
        if (!cur) return
        var list = previewList(cur), idx = -1
        for (var i = 0; i < list.length; i++) if (list[i].path === cur.path) { idx = i; break }
        idx += delta
        if (idx < 0 || idx >= list.length) return
        previewDialog.show(list[idx], idx, list.length)
        selectPaths([list[idx].path])
    }
    function previewSelected() {
        var sel = selectedEntries()
        if (sel.length === 1 && previewable(sel[0])) showPreview(sel[0])
    }
    function openSelected() {
        var sel = selectedEntries()
        if (sel.length === 1) openEntry(sel[0])
        else for (var i = 0; i < sel.length; i++) if (!sel[i].isDir) openEntry(sel[i])
    }
    function showInFolder() {
        var sel = selectedEntries()
        if (sel.length !== 1) return
        var path = sel[0].path
        if (navigate(sel[0].dir)) selectPaths([path])
    }

    // ── Menus ──────────────────────────────────────────────────────────────
    function menuForSelection() {
        var sel = selectedEntries(), one = sel.length === 1, it = []
        if (isTrash) {
            it.push({ label: "Restore", icon: "undo-2", action: "restore" })
            it.push({ sep: true })
            it.push({ label: "Delete permanently", icon: "trash-2", danger: true, shortcut: "Del", action: "delete" })
            it.push({ sep: true })
            it.push({ label: "Properties", icon: "info", disabled: !one, action: "props" })
            return it
        }
        it.push({ label: "Open", icon: one && sel[0].isDir ? "folder-open" : "file", shortcut: "Enter", action: "open" })
        if (one && previewable(sel[0])) it.push({ label: "Quick look", icon: "eye", shortcut: "Space", action: "preview" })
        if (searching && one) it.push({ label: "Show in folder", icon: "folder", action: "reveal" })
        it.push({ sep: true })
        it.push({ label: "Cut", icon: "scissors", shortcut: "Ctrl+X", action: "cut" })
        it.push({ label: "Copy", icon: "copy", shortcut: "Ctrl+C", action: "copy" })
        if (one && sel[0].isDir && clipboardMode !== "")
            it.push({ label: "Paste into folder", icon: "clipboard-paste", action: "pasteInto" })
        it.push({ sep: true })
        it.push({ label: "Rename", icon: "pencil", shortcut: "F2", disabled: !one, action: "rename" })
        it.push({ label: "Duplicate", icon: "copy", shortcut: "Ctrl+D", disabled: searching, action: "duplicate" })
        it.push({ label: "Move to Trash", icon: "trash-2", danger: true, shortcut: "Del", action: "trash" })
        it.push({ sep: true })
        if (one && sel[0].isDir) it.push({ label: "Customize folder", icon: "palette", action: "customize" })
        it.push({ label: "Properties", icon: "info", disabled: !one, action: "props" })
        return it
    }
    function menuForEmpty() {
        var it = []
        if (isTrash) {
            it.push({ label: "Empty Trash", icon: "trash-2", danger: true, disabled: entries.length === 0, action: "emptyTrash" })
            return it
        }
        it.push({ label: "New folder", icon: "folder-plus", shortcut: "Ctrl+Shift+N", disabled: !canWrite, action: "newFolder" })
        it.push({ label: "New file", icon: "file-plus", disabled: !canWrite, action: "newFile" })
        it.push({ sep: true })
        it.push({ label: "Paste", icon: "clipboard-paste", shortcut: "Ctrl+V", disabled: clipboardMode === "" || !canWrite, action: "paste" })
        it.push({ label: "Select all", icon: "select-all", shortcut: "Ctrl+A", disabled: entries.length === 0, action: "selectAll" })
        it.push({ sep: true })
        it.push({ label: "Hidden files", icon: "eye", shortcut: "Ctrl+H", checked: showHidden, action: "toggleHidden" })
        it.push({ label: "Properties", icon: "info", action: "props" })
        return it
    }
    function entryMenu(index, sx, sy) {
        var p = entries[index].path
        if (!selection[p]) { setSelection([p]); anchorIndex = index; rangeStart = index }
        ctxMenu.openAt(sx, sy, menuForSelection())
    }
    function emptyMenu(sx, sy) {
        clearSelection()
        ctxMenu.openAt(sx, sy, menuForEmpty())
    }
    function runAction(a) {
        switch (a) {
        case "open": openSelected(); break
        case "preview": previewSelected(); break
        case "reveal": showInFolder(); break
        case "cut": copySelection(true); break
        case "copy": copySelection(false); break
        case "paste": paste(); break
        case "pasteInto": var s = selectedEntries(); if (s.length === 1 && s[0].isDir) paste(s[0].path); break
        case "rename": promptRename(); break
        case "duplicate": duplicateSelection(); break
        case "trash": trashSelection(); break
        case "delete": askDelete(); break
        case "restore": restoreSelection(); break
        case "props": showProperties(); break
        case "customize":
            var cs = selectedEntries()
            if (cs.length === 1 && cs[0].isDir) openFolderCustomizer(cs[0].path)
            break
        case "newFolder": promptNewFolder(); break
        case "newFile": promptNewFile(); break
        case "selectAll": selectAll(); break
        case "toggleHidden": setShowHidden(!showHidden); break
        case "emptyTrash": askEmptyTrash(); break
        case "devOpen": if (menuDevice) openDevice(menuDevice); break
        case "devMount": if (menuDevice) openDevice(menuDevice); break
        case "devUnmount": if (menuDevice) unmountDevice(menuDevice); break
        case "devEject": if (menuDevice) ejectDevice(menuDevice); break
        }
    }
    function newMenu(sx, sy) {
        ctxMenu.openAt(sx, sy, [
            { label: "New folder", icon: "folder-plus", shortcut: "Ctrl+Shift+N", disabled: !canWrite, action: "newFolder" },
            { label: "New file", icon: "file-plus", disabled: !canWrite, action: "newFile" }
        ])
    }

    Component.onCompleted: {
        VamoraTheme.watchSettings()
        refreshAppearance()
        loadPrefs()
        loadPlaces()
        devicesKey = FileOps.devicesKey()
        loadDevices()
        var start = FileOps.startPath()
        navigate(start !== "" ? start : FileOps.homeDir(), false)
        if (isMobile && start !== "") mobileTab = "browse"
        catTimer.start()
    }

    // ── Window chrome (identical to Settings) ──────────────────────────────
    Rectangle {
        id: windowChrome
        z: 100
        anchors { top: parent.top; left: parent.left; right: parent.right }
        height: root.chromeHeight
        radius: root.windowIsMaximized ? 0 : 18
        color: root.bgPrimary

        Rectangle {
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 18
            color: parent.color
        }

        Item {
            id: chromeBackButton
            visible: root.mobileCanBack
            anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
            width: visible ? 34 : 0
            height: 34
            AppIcon { anchors.centerIn: parent; name: "chevron-left"; iconSize: 18 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.mobileBack() }
        }

        Text {
            anchors {
                left: chromeBackButton.visible ? chromeBackButton.right : parent.left
                leftMargin: chromeBackButton.visible ? 4 : 20
                right: windowControls.left
                rightMargin: 12
                verticalCenter: parent.verticalCenter
            }
            text: root.chromeTitle
            color: root.txtPrimary
            font { pixelSize: 13; weight: Font.Bold }
            elide: Text.ElideRight
        }

        Row {
            id: windowControls
            anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            spacing: 4
            WindowControl { iconName: "window-minimize"; accessibleName: "Minimize"; onActivated: root.showMinimized() }
            WindowControl {
                iconName: root.windowIsMaximized ? "window-restore" : "window-maximize"
                accessibleName: root.windowIsMaximized ? "Restore" : "Maximize"
                onActivated: { if (root.windowIsMaximized) root.showNormal(); else root.showMaximized() }
            }
            WindowControl { iconName: "window-close"; accessibleName: "Close"; danger: true; onActivated: root.close() }
        }

        MouseArea {
            anchors {
                left: chromeBackButton.visible ? chromeBackButton.right : parent.left
                right: windowControls.left
                top: parent.top
                bottom: parent.bottom
            }
            cursorShape: Qt.SizeAllCursor
            onPressed: root.startSystemMove()
            onDoubleClicked: { if (root.windowIsMaximized) root.showNormal(); else root.showMaximized() }
        }
    }

    MouseArea { z: 101; anchors { left: parent.left; top: parent.top; bottom: parent.bottom } width: root.resizeMargin; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeHorCursor; onPressed: root.startSystemResize(Qt.LeftEdge) }
    MouseArea { z: 101; anchors { right: parent.right; top: parent.top; bottom: parent.bottom } width: root.resizeMargin; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeHorCursor; onPressed: root.startSystemResize(Qt.RightEdge) }
    MouseArea { z: 101; anchors { left: parent.left; right: parent.right; top: parent.top } height: root.resizeMargin; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeVerCursor; onPressed: root.startSystemResize(Qt.TopEdge) }
    MouseArea { z: 101; anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: root.resizeMargin; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeVerCursor; onPressed: root.startSystemResize(Qt.BottomEdge) }
    MouseArea { z: 102; anchors { left: parent.left; top: parent.top } width: root.resizeMargin + 3; height: root.resizeMargin + 3; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeFDiagCursor; onPressed: root.startSystemResize(Qt.TopEdge | Qt.LeftEdge) }
    MouseArea { z: 102; anchors { right: parent.right; top: parent.top } width: root.resizeMargin + 3; height: root.resizeMargin + 3; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeBDiagCursor; onPressed: root.startSystemResize(Qt.TopEdge | Qt.RightEdge) }
    MouseArea { z: 102; anchors { left: parent.left; bottom: parent.bottom } width: root.resizeMargin + 3; height: root.resizeMargin + 3; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeBDiagCursor; onPressed: root.startSystemResize(Qt.BottomEdge | Qt.LeftEdge) }
    MouseArea { z: 102; anchors { right: parent.right; bottom: parent.bottom } width: root.resizeMargin + 3; height: root.resizeMargin + 3; enabled: !root.windowIsMaximized; cursorShape: Qt.SizeFDiagCursor; onPressed: root.startSystemResize(Qt.BottomEdge | Qt.RightEdge) }

    // ── Body ───────────────────────────────────────────────────────────────
    Item {
        id: pageLayer
        anchors.fill: parent

    Item {
        id: body
        anchors {
            fill: parent
            topMargin: root.chromeHeight + (root.isMobile ? 4 : 12)
            leftMargin: root.isMobile ? 16 : 24
            rightMargin: root.isMobile ? 16 : 24
            bottomMargin: root.isMobile ? 12 : 16
        }

        // ─ Sidebar: search + places + storage (desktop) / places screen (mobile)
        Item {
            id: sidebar
            visible: !root.isMobile
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            width: root.isMobile ? parent.width : 280

            Rectangle {
                id: desktopSearchBox
                visible: !root.isMobile
                anchors { left: parent.left; right: parent.right; top: parent.top }
                height: 42; radius: 21
                color: root.bgCard
                border.width: 1
                border.color: desktopSearch.activeFocus ? root.txtSecondary : root.borderColor
                AppIcon { id: dsIcon; anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter } name: "search"; iconSize: 15; opacity: 0.7 }
                TextField {
                    id: desktopSearch
                    anchors { left: dsIcon.right; leftMargin: 8; right: dsClear.left; verticalCenter: parent.verticalCenter }
                    placeholderText: "Search in " + root.folderName
                    placeholderTextColor: root.txtMuted
                    color: root.txtPrimary
                    selectionColor: root.accentColor
                    selectedTextColor: Qt.color(root.accentColor).hslLightness > 0.6 ? "#09090b" : "#ffffff"
                    font.pixelSize: 13
                    background: Item {}
                    leftPadding: 0
                    text: root.searchQuery
                    onTextEdited: root.searchQuery = text
                    onAccepted: { searchTimer.stop(); root.runSearch() }
                    Keys.onEscapePressed: { root.clearSearch(false); root.contentItem.forceActiveFocus() }
                }
                Item {
                    id: dsClear
                    anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    width: root.searchQuery.length > 0 ? 26 : 0; height: 26
                    visible: root.searchQuery.length > 0
                    AppIcon { anchors.centerIn: parent; name: "close"; iconSize: 13 }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.clearSearch(false) }
                }
            }

            Rectangle {
                id: placesCard
                anchors {
                    left: parent.left; right: parent.right
                    top: root.isMobile ? parent.top : desktopSearchBox.bottom
                    topMargin: root.isMobile ? 0 : 12
                    bottom: root.devices.length > 0 ? devicesCard.top : storageCard.top; bottomMargin: 12
                }
                radius: 24
                color: root.bgSurface
                border.width: 1
                border.color: root.borderColor
                clip: true

                Flickable {
                    anchors { fill: parent; margins: 6 }
                    contentHeight: placesCol.height
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ThinScrollBar {}

                    Column {
                        id: placesCol
                        width: parent.width
                        Repeater {
                            model: root.places
                            delegate: Rectangle {
                                id: pr
                                required property var modelData
                                readonly property bool active: root.activePlaceId === modelData.id
                                property bool dropOn: false
                                width: placesCol.width
                                height: 50
                                radius: 16
                                border.width: dropOn ? 2 : 0
                                border.color: root.accentColor
                                color: dropOn ? Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b, 0.2) : active ? root.bgCard : (prMa.containsMouse ? (root.darkTheme ? "#27272a" : "#f4f4f5") : "transparent")
                                opacity: 1
                                RowLayout {
                                    anchors { fill: parent; leftMargin: 10; rightMargin: 12 }
                                    spacing: 12
                                    IconGlyph {
                                        glyph: pr.modelData.icon
                                        tint: pr.active ? root.accentColor : undefined
                                        color: pr.active ? root.bgCardHover : root.bgCard
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        Text {
                                            Layout.fillWidth: true
                                            text: pr.modelData.name
                                            color: root.txtPrimary
                                            font { pixelSize: 13; weight: pr.active ? Font.DemiBold : Font.Medium }
                                            elide: Text.ElideRight
                                        }
                                        Text {
                                            Layout.fillWidth: true
                                            text: pr.modelData.subtitle
                                            color: root.txtSecondary
                                            font.pixelSize: 11
                                            elide: Text.ElideMiddle
                                        }
                                    }
                                    AppIcon { visible: root.isMobile; name: "chevron-right"; iconSize: 16; opacity: 0.6 }
                                }
                                DropArea {
                                    anchors.fill: parent
                                    enabled: !root.isMobile
                                    readonly property string dest: pr.modelData.id === "trash" ? root.trashPath : pr.modelData.path
                                    onEntered: function(drag) { drag.accepted = drag.hasUrls && root.dropAllowed(dest, drag.urls); pr.dropOn = drag.accepted }
                                    onExited: pr.dropOn = false
                                    onDropped: function(drop) { pr.dropOn = false; drop.acceptProposedAction(); root.handleDrop(drop.urls, dest, drop.proposedAction) }
                                }
                                MouseArea {
                                    id: prMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: root.openPlace(pr.modelData)
                                }
                            }
                        }

                    }
                }
            }

            Rectangle {
                id: devicesCard
                visible: root.devices.length > 0
                anchors { left: parent.left; right: parent.right; bottom: storageCard.top; bottomMargin: 12 }
                height: visible ? Math.min(devFlick.contentHeight + 12, 214) : 0
                radius: 24
                color: root.bgSurface
                border.width: 1
                border.color: root.borderColor
                clip: true

                Flickable {
                    id: devFlick
                    anchors { fill: parent; margins: 6 }
                    contentHeight: devCol2.height
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ThinScrollBar {}

                    Column {
                        id: devCol2
                        width: parent.width
                        Item {
                            width: devCol2.width; height: 28
                            Text {
                                x: 12
                                anchors { verticalCenter: parent.verticalCenter }
                                text: "DEVICES"
                                color: root.txtSecondary
                                font { pixelSize: 10; weight: Font.DemiBold; letterSpacing: 1.1 }
                            }
                        }
                        Repeater {
                            model: root.devices
                            delegate: DeviceRow {
                                required property var modelData
                                width: devCol2.width
                                device: modelData
                                active: root.activePlaceId === "dev:" + modelData.id
                                onOpened: root.openDevice(modelData)
                                onEjectClicked: root.ejectDevice(modelData)
                                onMenuRequested: function(sx, sy) { root.deviceMenu(modelData, sx, sy) }
                                onDropped: function(urls, action) { root.handleDrop(urls, modelData.mountpoint, action) }
                            }
                        }
                    }
                }
            }

            Rectangle {
                id: storageCard
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: 84
                radius: 24
                color: root.bgSurface
                border.width: 1
                border.color: root.borderColor
                readonly property real used: root.storageTotal > 0 ? (root.storageTotal - root.storageFree) / root.storageTotal : 0

                RowLayout {
                    anchors { left: parent.left; right: parent.right; top: parent.top; leftMargin: 16; rightMargin: 16; topMargin: 14 }
                    spacing: 8
                    AppIcon { name: "hard-drive"; iconSize: 15 }
                    Text { text: "Storage"; color: root.txtPrimary; font { pixelSize: 13; weight: Font.DemiBold } Layout.fillWidth: true }
                    Text {
                        text: Math.round(storageCard.used * 100) + "% used"
                        color: root.txtSecondary; font.pixelSize: 11
                    }
                }
                Rectangle {
                    id: barTrack
                    anchors { left: parent.left; right: parent.right; leftMargin: 16; rightMargin: 16; top: parent.top; topMargin: 42 }
                    height: 8; radius: 4
                    color: root.bgCard
                    Rectangle {
                        width: Math.max(storageCard.used > 0 ? 8 : 0, barTrack.width * storageCard.used)
                        height: parent.height; radius: 4
                        color: storageCard.used > 0.9 ? "#ef4444" : root.accentColor
                        Behavior on width { NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }
                    }
                }
                Text {
                    anchors { left: parent.left; leftMargin: 16; bottom: parent.bottom; bottomMargin: 12 }
                    text: root.formatSize(root.storageFree) + " free of " + root.formatSize(root.storageTotal)
                    color: root.txtSecondary; font.pixelSize: 11
                }
            }
        }

        // ─ Main pane ─────────────────────────────────────────────────────────
        Item {
            id: mainPane
            opacity: !root.isMobile || root.mobileTab === "browse" ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
            anchors {
                left: root.isMobile ? parent.left : sidebar.right
                leftMargin: root.isMobile ? 0 : 24
                right: parent.right; top: parent.top; bottom: parent.bottom
            }

            RowLayout {
                id: toolbar
                anchors { left: parent.left; right: parent.right; top: parent.top }
                height: 42
                spacing: 8

                CircleButton { visible: !root.isMobile; icon: "chevron-left"; enabled: root.backStack.length > 0; onClicked: root.goBack() }
                CircleButton { visible: !root.isMobile; icon: "chevron-right"; enabled: root.forwardStack.length > 0; onClicked: root.goForward() }
                CircleButton { visible: !root.isMobile; icon: "arrow-up"; enabled: root.canGoUp || root.isTrash; onClicked: root.goUp() }

                PathBar {
                    id: pathBar
                    visible: !root.isMobile
                    Layout.fillWidth: true
                    crumbs: root.crumbs
                    pathText: root.currentPath
                    onNavigateTo: function(p) { root.navigate(p) }
                    onDropped: function(p, urls, action) { root.handleDrop(urls, p, action) }
                    onSubmitted: function(t) {
                        if (!root.navigate(t)) { /* toast shown by navigate */ }
                        root.contentItem.forceActiveFocus()
                    }
                }

                Item {
                    visible: root.isMobile
                    Layout.fillWidth: true
                    Layout.preferredHeight: 42
                    Column {
                        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; leftMargin: 8 }
                        Text {
                            width: parent.width
                            text: root.categoryId !== "" ? root.categoryLabel(root.categoryId)
                                  : (root.isTrash ? "Trash" : root.crumbs.map(function(c) { return c.label }).join("  ›  "))
                            color: root.accentColor
                            font { pixelSize: 14; weight: Font.DemiBold }
                            elide: Text.ElideLeft
                        }
                        Text {
                            width: parent.width
                            text: statusLine.text
                            color: root.txtSecondary
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                    }
                }

                CircleButton {
                    id: viewBtn
                    icon: "sliders-horizontal"
                    active: viewPopup.opened
                    onClicked: {
                        if (viewPopup.opened) { viewPopup.close(); return }
                        var p = viewBtn.mapToItem(null, viewBtn.width, viewBtn.height)
                        viewPopup.x = Math.max(8, p.x - viewPopup.width)
                        viewPopup.y = p.y + 8
                        viewPopup.open()
                    }
                }
                CircleButton {
                    id: newBtn
                    icon: "plus"
                    enabled: root.canWrite
                    onClicked: {
                        var p = newBtn.mapToItem(null, newBtn.width, newBtn.height)
                        root.newMenu(p.x - 244, p.y + 8)
                    }
                }
            }

            // status line
            Text {
                id: statusLine
                visible: !root.isMobile
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 8 }
                height: visible ? 28 : 0
                verticalAlignment: Text.AlignVCenter
                color: root.txtSecondary
                font.pixelSize: 12
                elide: Text.ElideRight
                text: {
                    if (root.loadError !== "") return ""
                    var base = root.searching
                        ? (root.entries.length + (root.entries.length === 1 ? " result" : " results") + (root.searchTruncated ? " (more not shown)" : ""))
                        : root.itemWord(root.entries.length)
                    if (root.selCount > 0) {
                        var sel = root.selectedEntries(), bytes = 0, files = 0
                        for (var i = 0; i < sel.length; i++) if (!sel[i].isDir) { bytes += sel[i].size; files++ }
                        return base + " · " + root.selCount + " selected" + (files > 0 ? " (" + root.formatSize(bytes) + ")" : "")
                    }
                    return base
                }
            }

            Rectangle {
                id: card
                anchors { left: parent.left; right: parent.right; top: toolbar.bottom; topMargin: 12; bottom: statusLine.top }
                radius: 24
                color: root.bgSurface
                border.width: 1
                border.color: root.borderColor
                clip: true

                DropArea {
                    id: cardDrop
                    anchors.fill: parent
                    enabled: root.canWrite && !root.isMobile
                    onEntered: function(drag) { drag.accepted = drag.hasUrls && root.dropAllowed(root.currentPath, drag.urls) }
                    onDropped: function(drop) { drop.acceptProposedAction(); root.handleDrop(drop.urls, root.currentPath, drop.proposedAction) }
                }
                Rectangle {
                    z: 5
                    anchors.fill: parent
                    radius: 24
                    color: "transparent"
                    border.width: 2
                    border.color: root.accentColor
                    visible: cardDrop.containsDrag
                }

                // info bar: search results / trash
                Rectangle {
                    id: infoBar
                    visible: root.searching || root.isTrash || root.categoryId !== ""
                    anchors { left: parent.left; right: parent.right; top: parent.top }
                    height: visible ? 56 : 0
                    color: "transparent"
                    RowLayout {
                        anchors { fill: parent; leftMargin: 20; rightMargin: 14 }
                        spacing: 10
                        AppIcon { name: root.categoryId !== "" ? root.categoryIcon(root.categoryId) : (root.searching ? "search" : "trash-2"); iconSize: 15; opacity: 0.7 }
                        Text {
                            Layout.fillWidth: true
                            text: root.categoryId !== "" ? "Newest first · all " + root.categoryLabel(root.categoryId).toLowerCase() + " in ~" + (root.searchTruncated ? " (first 500)" : "")
                                                 : root.searching ? "Results for “" + root.searchQuery.trim() + "” in " + root.prettyDir(root.currentPath)
                                                 : "Items here stay until you empty the Trash"
                            color: root.txtSecondary
                            font.pixelSize: 12
                            elide: Text.ElideMiddle
                        }
                        PillButton {
                            visible: root.isTrash && !root.searching
                            text: "Empty Trash"; kind: "danger"; height: 36
                            enabled: root.entries.length > 0
                            onClicked: root.askEmptyTrash()
                        }
                    }
                    Rectangle {
                        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                        height: 1; color: root.borderColor
                    }
                }

                // column header (list view, wide)
                Item {
                    id: colHeader
                    visible: root.viewMode === "list" && root.listWide && !root.searching && root.categoryId === "" && root.loadError === ""
                    anchors { left: parent.left; right: parent.right; top: infoBar.bottom }
                    height: visible ? 36 : 0
                    RowLayout {
                        anchors { fill: parent; leftMargin: 8 + 12 + 52; rightMargin: 8 + 16 }
                        spacing: 12
                        Repeater {
                            model: [
                                { key: "name", label: "Name", w: -1 },
                                { key: "size", label: "Size", w: 84 },
                                { key: "modified", label: "Modified", w: 130 }
                            ]
                            delegate: Item {
                                id: ch
                                required property var modelData
                                Layout.fillWidth: modelData.w < 0
                                Layout.preferredWidth: modelData.w < 0 ? 0 : modelData.w
                                Layout.fillHeight: true
                                Row {
                                    anchors { verticalCenter: parent.verticalCenter; left: ch.modelData.w < 0 ? parent.left : undefined; right: ch.modelData.w < 0 ? undefined : parent.right }
                                    spacing: 4
                                    layoutDirection: ch.modelData.w < 0 ? Qt.LeftToRight : Qt.RightToLeft
                                    Text {
                                        text: ch.modelData.label.toUpperCase()
                                        color: root.sortBy === ch.modelData.key ? root.txtPrimary : root.txtSecondary
                                        font { pixelSize: 10; weight: Font.DemiBold; letterSpacing: 1.1 }
                                    }
                                    AppIcon {
                                        visible: root.sortBy === ch.modelData.key
                                        name: "arrow-up"; iconSize: 11
                                        rotation: root.sortAsc ? 0 : 180
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.setSort(ch.modelData.key) }
                            }
                        }
                    }
                }

                Item {
                    id: viewArea
                    anchors { left: parent.left; right: parent.right; top: colHeader.bottom; bottom: parent.bottom; margins: 8 }

                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton | Qt.RightButton
                        onClicked: function(mouse) {
                            root.contentItem.forceActiveFocus()
                            if (mouse.button === Qt.RightButton) {
                                var p = mapToItem(null, mouse.x, mouse.y)
                                root.emptyMenu(p.x, p.y)
                            } else root.clearSelection()
                        }
                        onPressAndHold: function(mouse) {
                            var p = mapToItem(null, mouse.x, mouse.y)
                            root.emptyMenu(p.x, p.y)
                        }
                    }

                    ListView {
                        id: listView
                        visible: root.viewMode === "list"
                        anchors { left: parent.left; right: parent.right; top: parent.top }
                        height: Math.min(contentHeight, parent.height)
                        model: root.viewMode === "list" ? root.entries : []
                        footer: Item { width: 1; height: root.isMobile ? 84 : 0 }
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        reuseItems: true
                        ScrollBar.vertical: ThinScrollBar {}
                        delegate: FileRow {
                            id: fr
                            required property var modelData
                            required property int index
                            width: listView.width
                            entry: modelData
                            rowIndex: index
                            selected: root.selection[modelData.path] === true
                            cut: root.clipboardMode === "cut" && root.clipboardPaths.indexOf(modelData.path) >= 0
                            wide: root.listWide
                            showLocation: root.searching || root.categoryId !== ""
                            onClicked: function(mods) { root.tapEntry(fr.index, mods, fr.modelData) }
                            onActivated: root.openEntry(fr.modelData)
                            onMenuRequested: function(sx, sy) { root.entryMenu(fr.index, sx, sy) }
                            onDragPrepare: fr.dragData = root.dragMime(fr.modelData)
                            onDropped: function(urls, action) { root.handleDrop(urls, fr.modelData.path, action) }
                        }
                    }

                    GridView {
                        id: gridView
                        visible: root.viewMode === "grid"
                        readonly property int columns: Math.max(1, Math.floor(width / (root.tileSize + 16)))
                        anchors { left: parent.left; right: parent.right; top: parent.top }
                        height: Math.min(contentHeight, parent.height)
                        cellWidth: Math.floor(width / columns)
                        cellHeight: Math.round(root.tileSize * 0.6) + 74
                        model: root.viewMode === "grid" ? root.entries : []
                        footer: Item { width: 1; height: root.isMobile ? 84 : 0 }
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ThinScrollBar {}
                        delegate: FileTile {
                            id: ft
                            required property var modelData
                            required property int index
                            width: gridView.cellWidth
                            height: gridView.cellHeight
                            entry: modelData
                            tileSize: root.tileSize
                            selected: root.selection[modelData.path] === true
                            cut: root.clipboardMode === "cut" && root.clipboardPaths.indexOf(modelData.path) >= 0
                            onClicked: function(mods) { root.tapEntry(ft.index, mods, ft.modelData) }
                            onActivated: root.openEntry(ft.modelData)
                            onMenuRequested: function(sx, sy) { root.entryMenu(ft.index, sx, sy) }
                            onDragPrepare: ft.dragData = root.dragMime(ft.modelData)
                            onDropped: function(urls, action) { root.handleDrop(urls, ft.modelData.path, action) }
                        }
                    }

                    // empty / error states
                    Column {
                        anchors.centerIn: parent
                        visible: root.loadError !== "" || root.entries.length === 0
                        spacing: 12
                        width: Math.min(parent.width - 32, 320)
                        IconGlyph {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 56; height: 56; radius: 18
                            glyph: root.loadError !== "" ? "lock" : (root.searching ? "search" : (root.isTrash ? "trash-2" : "folder-open"))
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            color: root.txtPrimary
                            font { pixelSize: 14; weight: Font.DemiBold }
                            text: root.loadError !== "" ? "Can't open this folder"
                                  : (root.categoryId !== "" ? "No " + root.categoryLabel(root.categoryId).toLowerCase() + " found" : (root.searching ? "No matches" : (root.isTrash ? "Trash is empty" : "This folder is empty")))
                        }
                        Text {
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            color: root.txtSecondary
                            font.pixelSize: 12
                            text: root.loadError !== "" ? root.loadError
                                  : (root.searching ? "Nothing named “" + root.searchQuery.trim() + "” in " + root.folderName : "")
                            visible: text.length > 0
                        }
                    }
                }
            }
        }
    }

    // ── Mobile: Overview tab ───────────────────────────────────────────────
    Flickable {
        id: overview
        opacity: root.isMobile && root.mobileTab === "overview" ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }
        anchors { left: body.left; right: body.right; top: body.top; bottom: parent.bottom }
        contentWidth: width
        contentHeight: ovCol.height + 8
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ThinScrollBar {}

        Column {
            id: ovCol
            width: overview.width
            spacing: 12

            Row {
                width: parent.width
                spacing: 12

                Rectangle {
                    id: stCard
                    width: Math.round((parent.width - 12) * 0.62); height: 136; radius: 24
                    color: root.bgSurface
                    border.width: 1; border.color: root.borderColor
                    readonly property real used: root.storageTotal > 0 ? (root.storageTotal - root.storageFree) / root.storageTotal : 0
                    Text { x: 24; y: 24; text: "Device storage"; color: root.txtSecondary; font { pixelSize: 12; weight: Font.Medium } }
                    Text { id: stBig; x: 24; y: 50; text: root.formatSize(root.storageTotal - root.storageFree); color: root.txtPrimary; font { pixelSize: 24; weight: Font.Bold } }
                    Text { anchors.left: stBig.right; anchors.leftMargin: 8; anchors.baseline: stBig.baseline; text: "of " + root.formatSize(root.storageTotal); color: root.txtSecondary; font.pixelSize: 12 }
                    Rectangle {
                        id: stTrack
                        x: 24; y: 100; width: parent.width - 48; height: 8; radius: 4
                        color: root.bgCard
                    }
                    Rectangle {
                        x: 24; y: 100; height: 8; radius: 4
                        width: Math.max(stCard.used > 0 ? 8 : 0, stTrack.width * stCard.used)
                        color: stCard.used > 0.9 ? "#ef4444" : root.accentColor
                    }
                }

                Rectangle {
                    width: parent.width - stCard.width - 12; height: 136; radius: 24
                    color: trashMa.pressed ? root.bgCard : root.bgSurface
                    border.width: 1; border.color: root.borderColor
                    AppIcon { x: 24; y: 24; name: "trash-2"; iconSize: 22; tint: root.accentColor }
                    Text { x: 24; y: 82; text: "Trash"; color: root.txtPrimary; font { pixelSize: 14; weight: Font.DemiBold } }
                    Text {
                        x: 24; y: 106
                        text: { for (var i = 0; i < root.places.length; i++) if (root.places[i].id === "trash") return root.places[i].subtitle; return "" }
                        color: root.txtSecondary; font.pixelSize: 12
                    }
                    MouseArea {
                        id: trashMa; anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                        onClicked: { root.navigate(root.trashPath); root.mobileTab = "browse" }
                    }
                }
            }

            GridLayout {
                width: parent.width
                columns: 3; columnSpacing: 12; rowSpacing: 12
                Repeater {
                    model: root.categoryDefs
                    delegate: Rectangle {
                        id: cat
                        required property var modelData
                        Layout.fillWidth: true
                        Layout.preferredHeight: 104
                        radius: 24
                        color: catMa.pressed ? root.bgCard : root.bgSurface
                        border.width: 1; border.color: root.borderColor
                        Column {
                            anchors.centerIn: parent
                            spacing: 6
                            AppIcon { anchors.horizontalCenter: parent.horizontalCenter; name: cat.modelData.icon; iconSize: 26; tint: root.accentColor }
                            Text { anchors.horizontalCenter: parent.horizontalCenter; text: cat.modelData.label; color: root.txtPrimary; font { pixelSize: 13; weight: Font.Medium } }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: root.categoriesLoaded ? ((root.categoryCounts[cat.modelData.id] || 0) + (root.categoriesTruncated ? "+" : "")) : "…"
                                color: root.txtSecondary; font.pixelSize: 12
                            }
                        }
                        MouseArea { id: catMa; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.openCategory(cat.modelData.id) }
                    }
                }
            }

            SectionHeader { label: "Sources" }

            Rectangle {
                width: parent.width; height: srcCol.height; radius: 24
                color: root.bgSurface; border.width: 1; border.color: root.borderColor; clip: true
                Column {
                    id: srcCol
                    width: parent.width
                    Repeater {
                        model: root.sourcePlaces
                        delegate: SettingsRow {
                            required property var modelData
                            required property int index
                            width: srcCol.width
                            rowLabel: modelData.name; rowValue: modelData.subtitle; rowIcon: modelData.icon
                            tappable: true
                            isFirst: index === 0
                            isLast: index === root.sourcePlaces.length - 1
                            groupRadius: 24
                            onTapped: root.openPlace(modelData)
                        }
                    }
                }
            }

            Rectangle {
                width: parent.width; height: sysCol.height; radius: 24
                color: root.bgSurface; border.width: 1; border.color: root.borderColor; clip: true
                Column {
                    id: sysCol
                    width: parent.width
                    Repeater {
                        model: root.systemPlaces
                        delegate: SettingsRow {
                            required property var modelData
                            required property int index
                            width: sysCol.width
                            rowLabel: modelData.name; rowValue: modelData.subtitle; rowIcon: modelData.icon
                            tappable: true
                            isFirst: index === 0
                            isLast: index === root.systemPlaces.length - 1
                            groupRadius: 24
                            onTapped: root.openPlace(modelData)
                        }
                    }
                }
            }
            SectionHeader { label: "Devices"; visible: root.devices.length > 0 }

            Rectangle {
                visible: root.devices.length > 0
                width: parent.width; height: root.devices.length > 0 ? devCol.height : 0; radius: 24
                color: root.bgSurface; border.width: 1; border.color: root.borderColor; clip: true
                Column {
                    id: devCol
                    width: parent.width
                    padding: 8
                    Repeater {
                        model: root.devices
                        delegate: DeviceRow {
                            required property var modelData
                            width: devCol.width - 16
                            device: modelData
                            active: root.activePlaceId === "dev:" + modelData.id
                            onOpened: root.openDevice(modelData)
                            onEjectClicked: root.ejectDevice(modelData)
                            onMenuRequested: function(sx, sy) { root.deviceMenu(modelData, sx, sy) }
                        }
                    }
                }
            }
            Item { width: 1; height: 96 }
        }
    }

    } // pageLayer

    // ── Mobile: floating bottom row (VamoraUI "Always at the Bottom") ──────
    // Search and pill nav share ONE row. Every item is 50px tall, floats on
    // its own as frosted glass, and exactly one of them is expanded at a time;
    // the other folds into a 50px circle.
    property bool searchOpen: false
    readonly property int floatH: 50
    readonly property int floatGap: 8
    readonly property real floatRow: width - 32
    readonly property real floatWide: floatRow - floatH - floatGap
    onSearchOpenChanged: if (searchOpen) Qt.callLater(function() { mobileSearch.forceActiveFocus() })

    GlassSurface {
        id: searchGlass
        visible: root.isMobile
        z: 50
        backdrop: pageLayer
        x: 16
        y: root.height - 16 - root.floatH
        width: root.searchOpen ? root.floatWide : root.floatH
        height: root.floatH
        Behavior on width { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

        AppIcon {
            id: sgIcon
            anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
            name: "search"; iconSize: 18
            tint: root.searchQuery.length > 0 ? root.accentColor : undefined
        }
        TextField {
            id: mobileSearch
            visible: opacity > 0
            opacity: root.searchOpen ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: 140 } }
            anchors { left: sgIcon.right; leftMargin: 8; right: sgClear.left; verticalCenter: parent.verticalCenter }
            placeholderText: "Search files"
            placeholderTextColor: root.txtMuted
            color: root.txtPrimary
            selectionColor: root.accentColor
            selectedTextColor: Qt.color(root.accentColor).hslLightness > 0.6 ? "#09090b" : "#ffffff"
            font.pixelSize: 14
            background: Item {}
            leftPadding: 0
            text: root.searchQuery
            onTextEdited: root.searchQuery = text
            onAccepted: { searchTimer.stop(); root.runSearch() }
            onActiveFocusChanged: if (!activeFocus && text === "" && root.searchOpen) root.searchOpen = false
            Keys.onEscapePressed: { root.clearSearch(false); root.searchOpen = false; root.contentItem.forceActiveFocus() }
        }
        Item {
            id: sgClear
            anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
            width: root.searchOpen && root.searchQuery.length > 0 ? 34 : 0
            height: 34
            visible: width > 0
            AppIcon { anchors.centerIn: parent; name: "close"; iconSize: 14 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.clearSearch(false) }
        }
        MouseArea {
            anchors.fill: parent
            enabled: !root.searchOpen
            cursorShape: Qt.PointingHandCursor
            onClicked: root.searchOpen = true
        }
    }

    GlassSurface {
        id: navGlass
        visible: root.isMobile
        z: 50
        backdrop: pageLayer
        width: root.searchOpen ? root.floatH : root.floatWide
        height: root.floatH
        x: 16 + root.floatRow - width
        y: root.height - 16 - root.floatH
        Behavior on width { NumberAnimation { duration: 220; easing.type: Easing.OutCubic } }

        // The selected-tab background is ONE rectangle that slides between tabs.
        property real tabIdx: root.mobileTab === "browse" ? 1 : 0
        Behavior on tabIdx { NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
        readonly property real tabW: (width - 8 - 4) / 2

        Rectangle {
            id: navIndicator
            x: 4 + navGlass.tabIdx * (navGlass.tabW + 4)
            y: 4
            width: navGlass.tabW
            height: parent.height - 8
            radius: height / 2
            color: root.darkTheme ? "#26FFFFFF" : "#14000000"
            opacity: root.searchOpen ? 0 : 1
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 140 } }
        }

        Row {
            anchors { fill: parent; margins: 4 }
            spacing: 4
            opacity: root.searchOpen ? 0 : 1
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 140 } }
            Repeater {
                model: [ { id: "overview", label: "Overview", icon: "layout-grid" }, { id: "browse", label: "Browse", icon: "folder" } ]
                delegate: Rectangle {
                    id: tab
                    required property var modelData
                    readonly property bool on: root.mobileTab === modelData.id
                    width: (navGlass.width - 8 - 4) / 2
                    height: parent.height
                    radius: height / 2
                    color: "transparent"
                    scale: tabMa.pressed ? 0.95 : 1
                    Behavior on scale { NumberAnimation { duration: 90 } }
                    Row {
                        anchors.centerIn: parent
                        spacing: 4
                        AppIcon { name: tab.modelData.icon; iconSize: 18; tint: tab.on ? root.txtPrimary : undefined; opacity: tab.on ? 1 : 0.6; anchors.verticalCenter: parent.verticalCenter; Behavior on opacity { NumberAnimation { duration: 200 } } }
                        Text { text: tab.modelData.label; color: tab.on ? root.txtPrimary : root.txtSecondary; font { pixelSize: 12; weight: tab.on ? Font.DemiBold : Font.Medium } anchors.verticalCenter: parent.verticalCenter }
                    }
                    MouseArea { id: tabMa; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: root.setTab(tab.modelData.id) }
                }
            }
        }
        AppIcon {
            anchors.centerIn: parent
            name: root.mobileTab === "browse" ? "folder" : "layout-grid"
            iconSize: 20
            tint: root.txtPrimary
            opacity: root.searchOpen ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: 140 } }
        }
        MouseArea {
            anchors.fill: parent
            enabled: root.searchOpen
            cursorShape: Qt.PointingHandCursor
            onClicked: { root.contentItem.forceActiveFocus(); root.searchOpen = false }
        }
    }

    // ── Overlays ───────────────────────────────────────────────────────────
    ContextMenu { id: ctxMenu; onTriggered: function(a) { root.runAction(a) } }
    ViewOptionsPopup { id: viewPopup }
    InputDialog { id: inputDialog }
    ConfirmDialog { id: confirmDialog }
    PropertiesDialog {
        id: propsDialog
        onCustomizeRequested: function(path) { root.openFolderCustomizer(path) }
    }
    FolderCustomizeDialog { id: customizeDialog }
    PreviewDialog {
        id: previewDialog
        onOpenRequested: function(e) { root.openExternal(e) }
        onStepRequested: function(d) { root.previewStep(d) }
    }

    Rectangle {
        id: toastBox
        z: 200
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: root.isMobile ? 84 : 44 }
        width: Math.min(root.width - 48, toastLabel.implicitWidth + 44)
        height: 44; radius: 22
        color: root.bgSurface
        border.width: 1
        border.color: root.toastError ? "#ef4444" : root.bgCardHover
        opacity: root.toastText.length > 0 ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 160 } }
        Row {
            anchors.centerIn: parent
            spacing: 8
            Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter; color: root.toastError ? "#ef4444" : root.accentColor }
            Text {
                id: toastLabel
                text: root.toastText
                color: root.txtPrimary
                font { pixelSize: 13; weight: Font.Medium }
                elide: Text.ElideRight
                width: Math.min(implicitWidth, root.width - 100)
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }
    Rectangle {
        id: dragChip
        x: -2000; y: 0
        height: 36; radius: 18
        width: chipLabel.implicitWidth + 40
        color: root.bgCardHover
        border.width: 1; border.color: root.accentColor
        Text { id: chipLabel; anchors.centerIn: parent; text: root.dragChipText; color: root.txtPrimary; font { pixelSize: 13; weight: Font.Medium } }
    }
    Timer { id: toastTimer; interval: 3200; onTriggered: root.toastText = "" }

    // ── Keyboard ───────────────────────────────────────────────────────────
    Shortcut { sequences: ["Return", "Enter"]; enabled: root.keysActive; onActivated: root.openSelected() }
    Shortcut { sequence: "Space"; enabled: root.keysActive; onActivated: root.previewSelected() }
    Shortcut { sequence: "F2"; enabled: root.keysActive; onActivated: root.promptRename() }
    Shortcut { sequence: "Delete"; enabled: root.keysActive; onActivated: root.trashSelection() }
    Shortcut { sequence: "Shift+Delete"; enabled: root.keysActive; onActivated: root.askDelete() }
    Shortcut { sequence: "Ctrl+C"; enabled: root.keysActive; onActivated: root.copySelection(false) }
    Shortcut { sequence: "Ctrl+X"; enabled: root.keysActive; onActivated: root.copySelection(true) }
    Shortcut { sequence: "Ctrl+V"; enabled: root.keysActive; onActivated: root.paste() }
    Shortcut { sequence: "Ctrl+D"; enabled: root.keysActive; onActivated: root.duplicateSelection() }
    Shortcut { sequence: "Ctrl+A"; enabled: root.keysActive; onActivated: root.selectAll() }
    Shortcut { sequence: "Ctrl+Shift+N"; enabled: root.keysActive; onActivated: root.promptNewFolder() }
    Shortcut { sequence: "Ctrl+H"; enabled: !root.typing && !root.dialogOpen; onActivated: root.setShowHidden(!root.showHidden) }
    Shortcut { sequence: "Alt+Return"; enabled: root.keysActive; onActivated: root.showProperties() }
    Shortcut { sequence: "F5"; enabled: !root.dialogOpen; onActivated: root.refresh(true) }
    Shortcut { sequence: "Ctrl+L"; enabled: !root.dialogOpen && !root.isMobile; onActivated: pathBar.startEdit() }
    Shortcut {
        sequence: "Ctrl+F"; enabled: !root.dialogOpen
        onActivated: { if (root.isMobile) root.searchOpen = true; else desktopSearch.forceActiveFocus() }
    }
    Shortcut { sequences: ["Backspace", "Alt+Up"]; enabled: root.keysActive; onActivated: root.goUp() }
    Shortcut { sequence: "Alt+Left"; enabled: root.keysActive; onActivated: root.goBack() }
    Shortcut { sequence: "Alt+Right"; enabled: root.keysActive; onActivated: root.goForward() }
    Shortcut {
        sequence: "Escape"; enabled: !root.dialogOpen
        onActivated: {
            if (root.typing) root.contentItem.forceActiveFocus()
            else if (root.searching) root.clearSearch(false)
            else root.clearSelection()
        }
    }
    Shortcut { sequence: "Down"; enabled: root.keysActive; onActivated: root.moveSel(root.viewMode === "grid" ? gridView.columns : 1, false) }
    Shortcut { sequence: "Up"; enabled: root.keysActive; onActivated: root.moveSel(root.viewMode === "grid" ? -gridView.columns : -1, false) }
    Shortcut { sequence: "Right"; enabled: root.keysActive && root.viewMode === "grid"; onActivated: root.moveSel(1, false) }
    Shortcut { sequence: "Left"; enabled: root.keysActive && root.viewMode === "grid"; onActivated: root.moveSel(-1, false) }
    Shortcut { sequence: "Shift+Down"; enabled: root.keysActive; onActivated: root.moveSel(root.viewMode === "grid" ? gridView.columns : 1, true) }
    Shortcut { sequence: "Shift+Up"; enabled: root.keysActive; onActivated: root.moveSel(root.viewMode === "grid" ? -gridView.columns : -1, true) }
    Shortcut { sequence: "Home"; enabled: root.keysActive; onActivated: root.jumpSel(false, false) }
    Shortcut { sequence: "End"; enabled: root.keysActive; onActivated: root.jumpSel(true, false) }
}
