import QtQuick
import QtQuick.Controls
import QtQuick.Window
import org.kde.layershell 1.0 as LayerShell
import lib.vamora.althyn
import "layout.js" as Layout

Window {
    id: window
    readonly property int statusBarHeight: appList.statusbarSize()
    // homescreen.unlock_animation: 1 Default, 2 Bouncy, 3 Slow, 4 MIUI, 5 Zoom Out (other numbers play Default).
    readonly property int unlockAnimation: appList.unlockAnimation()
    // accessibility.reduce_motion: no unlock/entrance motion, springs snap.
    property bool reduceMotion: appList.reduceMotion()
    property real textScale: appList.textScale()
    readonly property var unlockSpec: JSON.parse(String(appList.unlockSpec()))
    readonly property real animSlow: reduceMotion ? 0.001 : appList.animSlow()
    visible: true; width: Screen.width; height: Math.max(0,Screen.height-statusBarHeight); x: 0; y: statusBarHeight
    title: "Vamora Homescreen"; color: "transparent"
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnBottomHint

    // Wayland (layer-shell). Bottom layer (above the wallpaper, below every
    // window), anchored on all four edges. Exclusion zone 0 means it is laid
    // out inside the area the status bar reserves, so it starts below the
    // bar. Ignored on X11.
    LayerShell.Window.scope: "althyn-home"
    LayerShell.Window.layer: LayerShell.Window.LayerBottom
    LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
    LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityOnDemand
    LayerShell.Window.exclusionZone: 0
    readonly property color cText: "#f4f4f5"
    readonly property color cTextMuted: "#a1a1aa"
    readonly property color cDotActive: "#f4f4f5"
    readonly property color cDotInactive: "#80a1a1aa"
    readonly property color cHover: "#26f4f4f5"
    property int gridCols: 4
    property int gridRows: 6
    property var apps: []
    property var layout: ({})
    property var pagesModel: [[]]
    // True only for the brief window right after startup, so the first
    // homescreen paint plays the entrance "bloom" once. Cleared shortly
    // after so the periodic refresh() below (which rebuilds every icon
    // every few seconds) never replays it.
    property bool firstLoad: !reduceMotion
    // icons.corner_radius from VamoraSys (1-100 %, 100 = full circle), read
    // once at startup — same convention as the launcher and start menu.
    property real iconCornerRadiusRaw: 25
    property bool isDark: true
    // True once load() has read the saved layout. Until then refresh() must not
    // run: it builds a default layout and persists it, which would wipe the
    // saved homescreen on startup.
    property bool loaded: false
    // Pushed from VamoraSys the instant the daemon reports a change; the slow
    // timer below is only the fallback for when the daemon is not running.
    function applySettings() {
        window.isDark = appList.isDarkTheme()
        window.reduceMotion = appList.reduceMotion()
        window.textScale = appList.textScale()
        if (window.loaded) window.refresh()
    }
    Timer { interval: 4000; running: true; repeat: true; triggeredOnStart: true; onTriggered: window.applySettings() }
    // Widgets discovered from ~/Desktop/*.widget manifests, each resolved
    // to its actual QML file. Existing "widget" items in the saved layout
    // reference one of these by package (see HomePage.qml).
    property var availableWidgets: []
    // The item (if any) currently in explicit "Resize" mode, entered via
    // an icon's right-click menu — forces its resize handle visible and
    // disables page swiping for the duration of the drag, since a
    // corner-drag can otherwise fight with SwipeView's own gesture,
    // especially on touch where there's no hover to reveal the handle
    // in the first place.
    property var resizingItem: null
    function beginResize(item) { resizingItem = item; pagesView.interactive = false }
    function endResize() { resizingItem = null; pagesView.interactive = true }

    AppList {
        id: appList
        onSettingsChanged: window.applySettings()
    }

    function defaultLayout() {
        var items=[]; for (var i=0;i<apps.length;i++) items.push({type:"app",id:apps[i].id,x:i%gridCols,y:Math.floor(i/gridCols)%gridRows,width:1,height:1,page:Math.floor(i/(gridCols*gridRows)),appName:apps[i].appName,iconPath:apps[i].iconPath,execStr:apps[i].execStr,desktopPath:apps[i].desktopPath,directRound:apps[i].directRound,bgColor:apps[i].bgColor})
        var pageCount=Math.max(1,Math.min(100,Math.ceil(items.length/(gridCols*gridRows)))); var pages=[]; for(var p=0;p<pageCount;p++) pages.push(items.filter(function(x){return x.page===p;}))
        var pagesOut=[]; for(var pp=0;pp<pages.length;pp++) pagesOut.push({id:pp,items:pages[pp]})
        return {version:1,grid:{columns:gridCols,rows:gridRows},pages:pagesOut,folders:{}}
    }
    function appById(id) { return apps.find(function(a){return a.id===id}) }
    function widgetByPackage(p) { return availableWidgets.find(function(w){return w.package===p}) }
    function newId() { return Date.now().toString(36) + Math.floor(Math.random()*1e6).toString(36) }
    function buildPages() {
        var result=[]; var source=layout.pages||[{id:0,items:[]}]
        for(var p=0;p<source.length;p++){
            var mapped=[]
            for(var j=0;j<(source[p].items||[]).length;j++){
                var item=Layout.normalize(source[p].items[j], appById, widgetByPackage); if(!item) continue
                if (item.type==="app") {
                    var app=apps.find(function(a){return a.id===item.id}); if(!app) continue
                    item.appName=app.appName;item.iconPath=app.iconPath;item.execStr=app.execStr;item.desktopPath=app.desktopPath;item.directRound=app.directRound;item.bgColor=app.bgColor
                } else if (item.type==="widget") {
                    var wdg=availableWidgets.find(function(w){return w.package===item.package}); if(!wdg) continue // .widget file or its qml is gone
                    item.name=item.name||wdg.name
                } else if (item.type==="appfolder") {
                    item.members=item.apps.map(appById)
                }
                mapped.push(item)
            }
            result.push(mapped)
        }
        if(!result.length) result=[[]]
        // apps that are not placed yet (newly installed)
        var placed={}
        result.forEach(function(pg){pg.forEach(function(it){ if(it.type==="app") placed[it.id]=true; if(it.type==="appfolder") it.apps.forEach(function(id){placed[id]=true}) })})
        apps.forEach(function(app){
            if(placed[app.id]) return
            var s=Layout.findFree(result,1,1,gridCols,gridRows); if(!s) return
            result[s.page].push({type:"app",id:app.id,x:s.x,y:s.y,width:1,height:1,page:s.page,appName:app.appName,iconPath:app.iconPath,execStr:app.execStr,desktopPath:app.desktopPath,directRound:app.directRound,bgColor:app.bgColor})
        })
        pagesModel=result
    }
    function persist(){ layout.pages=[]; for(var p=0;p<pagesModel.length;p++) layout.pages.push({id:p,items:pagesModel[p]}); appList.saveLayout(JSON.stringify(layout)) }
    function load() {
        apps=JSON.parse(appList.getAppsJson()); var g=String(appList.getGrid()).trim().split("x"); gridCols=parseInt(g[0])||4; gridRows=parseInt(g[1])||6;
        iconCornerRadiusRaw=parseFloat(appList.getIconCornerRadius())||iconCornerRadiusRaw;
        availableWidgets=JSON.parse(appList.getWidgetsJson());
        var raw=String(appList.loadLayout()); var saved=null; try{saved=raw?JSON.parse(raw):null}catch(e){saved=null}
        if(!saved||!saved.grid||!Array.isArray(saved.pages)||saved.pages.length<1||saved.pages.length>100){layout=defaultLayout();persist()}
        else if(saved.grid.columns!==gridCols||saved.grid.rows!==gridRows){
            // new grid size: re-place everything instead of starting over, so folders and stacks survive
            layout={version:1,grid:{columns:gridCols,rows:gridRows},folders:{},pages:Layout.reflow(saved.pages,gridCols,gridRows).map(function(items,i){return {id:i,items:items}})}
            buildPages(); persist()
        } else layout=saved; buildPages(); if(apps.length && pagesModel.every(function(page){return page.length===0;})){layout=defaultLayout();persist();buildPages()}
        window.loaded = true
    }
    function addPage(){if(pagesModel.length<100){pagesModel=pagesModel.concat([[]]);persist();pagesView.currentIndex=pagesModel.length-1}}
    function removePage(){if(pagesModel.length>1){pagesModel.splice(pagesView.currentIndex,1);pagesModel=pagesModel.slice();persist();pagesView.currentIndex=Math.max(0,pagesView.currentIndex-1)}}
    // Commits a dragged item's new x/y/width/height into the canonical
    // pagesModel and saves to disk. Deliberately does NOT trust that `item`
    // is literally the same object reference pagesModel already holds —
    // matches by reference first, falls back to matching by desktopPath/id,
    // and always persists at the end regardless, so a save is never silently
    // skipped.
    function updateItemPosition(pageIndex, item) {
        var pg = pagesModel[pageIndex]
        if (!pg) { persist(); return }
        var idx = pg.findIndex(function(it) { return Layout.key(it) === Layout.key(item) })
        if (idx !== -1) {
            var newPg = pg.slice()
            newPg[idx] = Object.assign({}, newPg[idx], {x:item.x, y:item.y, width:item.width, height:item.height, current:item.current})
            var newModel = pagesModel.slice()
            newModel[pageIndex] = newPg
            pagesModel = newModel
        }
        persist()
    }
    // ---- Drag and drop ----
    // One drop area over the page view (not one per page), so a drag can turn
    // pages by resting at an edge and drop on the page it ends up on.
    property bool dragging: false
    property string draggedKey: ""
    property var shift: ({})            // neighbours stepped aside: {key: {x, y}}
    property int shiftPage: -1
    property string mergeKey: ""
    function clearPreview() { shift = ({}); shiftPage = -1; mergeKey = "" }
    property int addedPage: -1          // empty page appended during this drag
    property var motionFrom: ({})
    function sameItem(a, b) { return Layout.key(a) === Layout.key(b) }
    function findItem(probe) {
        for (var p = 0; p < pagesModel.length; p++)
            for (var i = 0; i < pagesModel[p].length; i++)
                if (sameItem(pagesModel[p][i], probe)) return {page: p, index: i}
        return null
    }
    // A drop of one of our own icons is applied once its drag has finished
    // (afterDrag), so the icon being dragged is not rebuilt underneath the drag.
    property var pendingInternalDrop: null
    // Pointer position in page-view coordinates -> where the dragged item would go.
    function dropPlan(px, py, internal) {
        var cw = Math.max(1, Math.floor((pagesView.width - 32) / gridCols))
        var ch = Math.max(1, Math.floor((pagesView.height - 32) / gridRows))
        var w = internal ? internal.w : 1, h = internal ? internal.h : 1
        var left = internal ? px - internal.gx : px - cw / 2, top = internal ? py - internal.gy : py - ch / 2
        var page = pagesView.currentIndex, items = pagesModel[page] || []
        var plan = { page: page, cw: cw, ch: ch, w: w, h: h, left: left, top: top, mergeKey: "",
                     col: Math.max(0, Math.min(gridCols - w, Math.round((left - 16) / cw))),
                     row: Math.max(0, Math.min(gridRows - h, Math.round((top - 16) / ch))) }
        if (!internal) return plan
        var under = Layout.itemAt(items, (left + w * cw / 2 - 16) / cw, (top + h * ch / 2 - 16) / ch)
        var self = Layout.key(internal)
        if (under && under.inner && Layout.key(under.item) !== self && Layout.canMerge(internal, under.item)) {
            plan.mergeKey = Layout.key(under.item); plan.target = under.item
        }
        return plan
    }
    function applyInternalDrop(info) {
        var ref = info.internal, plan = info.plan
        var model = pagesModel.map(function(pg) { return pg.slice() })
        var item = null
        if (ref.folder) {                       // dragged out of an open folder
            var f = findItem({type: "appfolder", id: ref.folder})
            if (!f) return
            var old = model[f.page][f.index]
            var rest = Layout.normalize(Object.assign({}, old, {apps: old.apps.filter(function(a) { return a !== ref.id })}), appById, widgetByPackage)
            if (rest) model[f.page][f.index] = rest; else model[f.page].splice(f.index, 1)
            item = {type: "app", id: ref.id, width: 1, height: 1}
        } else {
            var found = findItem(ref)
            if (!found) return
            item = model[found.page].splice(found.index, 1)[0]
        }
        var items = model[plan.page]
        if (!items) return
        var moved = Object.assign({}, item)
        var target = plan.mergeKey ? items.find(function(i) { return Layout.key(i) === plan.mergeKey }) : null
        if (target) {
            moved = Layout.merge(moved, target, newId())
            items[items.indexOf(target)] = moved
            motionFrom[Layout.key(moved)] = {x: 16 + moved.x * plan.cw, y: 16 + moved.y * plan.ch, pop: true}
        } else {
            // take the spot under the finger, neighbours stepping aside; else the closest free one
            var moves = Layout.displace(items, plan.col, plan.row, moved.width || 1, moved.height || 1, Layout.key(moved), gridCols, gridRows)
            if (moves) for (var m = 0; m < items.length; m++) {
                var mv = moves[Layout.key(items[m])]
                if (mv) items[m] = Object.assign({}, items[m], {x: mv.x, y: mv.y})
            }
            var spot = moves ? {x: plan.col, y: plan.row} : Layout.nearestFree(items, plan.col, plan.row, moved.width || 1, moved.height || 1, gridCols, gridRows)
            if (!spot) return                    // page full: everything stays as it was
            moved.x = spot.x; moved.y = spot.y; moved.page = plan.page
            items.push(moved)
            motionFrom[Layout.key(moved)] = {x: plan.left, y: plan.top}
        }
        pagesModel = model
        persist()
        buildPages()
    }
    function flipDuringDrag(dir) {
        var next = pagesView.currentIndex + dir
        if (next < 0) return
        if (next >= pagesModel.length) {
            if (pagesModel.length >= 100 || addedPage >= 0 || !pagesModel[pagesModel.length - 1].length) return
            pagesModel = pagesModel.concat([[]]); addedPage = next
            Qt.callLater(function() { pagesView.currentIndex = next })
        } else pagesView.currentIndex = next
    }
    function endDrag() {
        dragging = false
        if (addedPage >= 0 && pagesModel[addedPage] && !pagesModel[addedPage].length) {
            var keep = Math.min(pagesView.currentIndex, pagesModel.length - 2)
            pagesModel = pagesModel.slice(0, -1); persist()
            pagesView.currentIndex = keep
        }
        addedPage = -1
        draggedKey = ""
        clearPreview()
    }
    // Files from outside: apps/widgets are moved or copied into ~/Desktop, folders
    // are pinned by reference; each lands on the cell it was dropped on (or the
    // closest free one).
    function dropExternal(pageIndex, info) {
        if (!info.urls.length) return
        var results = JSON.parse(String(appList.importDropped(info.urls.join("\n"), info.move)))
        if (!results.length) return
        apps = JSON.parse(appList.getAppsJson())
        availableWidgets = JSON.parse(appList.getWidgetsJson())
        var model = pagesModel.map(function(pg) { return pg.slice() })
        var col = info.col, row = info.row
        for (var r = 0; r < results.length; r++) {
            var res = results[r], item = null, w = 1, h = 1
            if (res.kind === "app") item = {type: "app", id: res.id}
            else if (res.kind === "folder") item = {type: "folder", name: res.name, path: res.path}
            else if (res.kind === "widget") {
                var wd = availableWidgets.find(function(x) { return x.package === res.package })
                if (!wd) continue
                item = {type: "widget", package: wd.package, name: wd.name}; w = wd.width; h = wd.height
            }
            if (!item) continue
            // Already on the homescreen: this drop moves it to the new spot.
            for (var p = 0; p < model.length; p++) model[p] = model[p].filter(function(it) { return !sameItem(it, item) })
            // it may be inside a folder: take it out, or it would show twice
            if (item.type === "app") for (var q = 0; q < model.length; q++) model[q] = model[q].map(function(it) {
                if (it.type !== "appfolder" || it.apps.indexOf(item.id) < 0) return it
                return Layout.normalize(Object.assign({}, it, {apps: it.apps.filter(function(id) { return id !== item.id })}), appById, widgetByPackage)
            }).filter(function(it) { return it !== null })
            var target = pageIndex, spot = Layout.nearestFree(model[pageIndex] || [], col, row, w, h, gridCols, gridRows)
            if (!spot) {
                var fs = Layout.findFree(model, w, h, gridCols, gridRows)
                if (!fs) continue
                target = fs.page; spot = {x: fs.x, y: fs.y}
            }
            item.x = spot.x; item.y = spot.y; item.width = w; item.height = h; item.page = target
            model[target].push(item)
            col = spot.x; row = spot.y
        }
        pagesModel = model
        persist()
        buildPages()
    }
    // Called when a drag that started on one of our icons ends. A Move means the
    // file left (Dock, file manager): rebuild now instead of waiting for refresh().
    function afterDrag(item, dropAction) {
        var pending = pendingInternalDrop; pendingInternalDrop = null
        if (pending) applyInternalDrop(pending)
        endDrag()
        if (pending) return
        // The source can be told "ignored" even though another client took the
        // file, so whether it left is decided by rescanning, not by dropAction.
        if (item.type === "app" || item.type === "widget") { rescanItem = item; rescanTimer.restart() }
    }
    // Shortly after a drop, check whether the file left (moved to the Dock or a
    // file manager); if so drop the icon now instead of waiting for refresh().
    property var rescanItem: null
    Timer {
        id: rescanTimer
        interval: 400
        onTriggered: {
            var item = window.rescanItem; window.rescanItem = null
            if (!item) return
            var fresh = JSON.parse(appList.getAppsJson())
            var widgets = JSON.parse(appList.getWidgetsJson())
            var gone = item.type === "app" ? !fresh.some(function(a) { return a.id === item.id })
                                           : !widgets.some(function(w) { return w.package === item.package })
            if (!gone) return
            window.apps = fresh
            window.availableWidgets = widgets
            window.pagesModel = window.pagesModel.map(function(pg) { return pg.filter(function(it) { return !window.sameItem(it, item) }) })
            window.persist(); window.buildPages()
        }
    }
    // ---- Add Widget (see WidgetPicker.qml) ----
    function openWidgetPicker() {
        availableWidgets = JSON.parse(appList.getWidgetsJson())
        var added = []
        pagesModel.forEach(function(pg) { pg.forEach(function(it) { if (it.type === "widget") added.push(it.package); if (it.type === "stack") added = added.concat(it.packages) }) })
        widgetPicker.added = added
        widgetPicker.open()
    }
    // On the current page if it fits, else the first page with room (or a new one).
    function addWidget(wd) {
        var model = pagesModel.map(function(pg) { return pg.slice() })
        var w = Math.min(wd.width, gridCols), h = Math.min(wd.height, gridRows)
        var target = pagesView.currentIndex
        var spot = Layout.nearestFree(model[target] || [], 0, 0, w, h, gridCols, gridRows)
        if (!spot) {
            var fs = Layout.findFree(model, w, h, gridCols, gridRows)
            if (!fs) return
            target = fs.page; spot = {x: fs.x, y: fs.y}
        }
        model[target].push({type: "widget", package: wd.package, name: wd.name, x: spot.x, y: spot.y, width: w, height: h, page: target})
        pagesModel = model
        persist()
        widgetPicker.close()
        Qt.callLater(function() { pagesView.currentIndex = target })
    }
    function removeItem(item) {
        if (item.type === "app") appList.removeApp(item.desktopPath || "")
        var model = pagesModel.map(function(pg) { return pg.filter(function(it) { return !sameItem(it, item) }) })
        pagesModel = model
        persist()
        if (item.type === "app") refresh()
    }
    // Folder -> its apps, stack -> its widgets, back on the grid.
    function dissolve(item) {
        var found = findItem(item); if (!found) return
        var model = pagesModel.map(function(pg) { return pg.slice() })
        model[found.page].splice(found.index, 1)
        var parts = item.type === "appfolder"
            ? item.apps.map(function(id) { return {type: "app", id: id, width: 1, height: 1} })
            : item.packages.map(function(p, i) { var w = widgetByPackage(p)
                return {type: "widget", package: p, name: w.name, width: i ? Math.min(w.width, gridCols) : item.width, height: i ? Math.min(w.height, gridRows) : item.height} })
        var col = item.x, row = item.y
        parts.forEach(function(part) {
            var target = found.page, spot = Layout.nearestFree(model[target], col, row, part.width, part.height, gridCols, gridRows)
            if (!spot) { var s = Layout.findFree(model, part.width, part.height, gridCols, gridRows); if (!s) return; target = s.page; spot = s }
            part.x = spot.x; part.y = spot.y; part.page = target
            model[target].push(part)
        })
        pagesModel = model; persist(); buildPages()
    }
    function renameFolder(folder, name) {
        var f = findItem(folder); if (!f) return
        pagesModel[f.page][f.index].name = name
        pagesModel = pagesModel.map(function(pg) { return pg.slice() }); persist()
        folderView.folder = pagesModel[f.page][f.index]
    }
    // The one drag source. It lives here, not in a cell, because turning the
    // page or refreshing rebuilds cells and would take the drag with them.
    function startDrag(item, image, gx, gy, mime) {
        var folderRef = item && item.type === "folder"
        dragSource.item = item
        window.dragging = true
        window.draggedKey = item ? Layout.key(item) : ""
        dragSource.Drag.supportedActions = folderRef ? (Qt.CopyAction | Qt.LinkAction) : Qt.MoveAction
        dragSource.Drag.proposedAction = folderRef ? Qt.LinkAction : Qt.MoveAction
        dragSource.Drag.imageSource = image
        dragSource.Drag.hotSpot = Qt.point(gx, gy)
        dragSource.Drag.mimeData = mime
        dragSource.Drag.active = true
    }
    function dragFromFolder(folder, app, item, gx, gy) {
        item.grabToImage(function(res) {
            folderView.draggingOut = true
            startDrag(null, res.url, gx, gy, {"application/x-althyn-home-item": JSON.stringify({type: "app", id: app.id, folder: folder.id, gx: gx, gy: gy, w: 1, h: 1})})
        })
    }
    Item {
        id: dragSource
        property var item: null          // null: dragged out of a folder
        Drag.dragType: Drag.Automatic
        Drag.onDragFinished: function(action) {
            if (item) { window.afterDrag(item, action); return }
            var pending = pendingInternalDrop; pendingInternalDrop = null
            folderView.reset()
            if (pending) applyInternalDrop(pending)
            endDrag()
        }
    }
    function menuFor(item) {
        var t = item ? item.type : ""
        var m = [{label:"Resize",icon:"../../assets/icons/apps.svg",action:function(){beginResize(item)}},{label:"---"}]
        if (t === "appfolder") m.push({label:"Ungroup Folder",icon:"../../assets/icons/apps.svg",action:function(){dissolve(item)}})
        else if (t === "stack") m.push({label:"Unstack Widgets",icon:"../../assets/icons/apps.svg",action:function(){dissolve(item)}})
        else m.push({label:"Remove from Homescreen",icon:"../../assets/icons/pin-off.svg",destructive:true,action:function(){removeItem(item)}},{label:"---"},{label:"App Info",icon:"../../assets/icons/info.svg"})
        return m
    }
    function refresh(){
        if (!window.loaded) return               // never persist before load() read the saved layout
        if (dragging || resizingItem) return     // rebuilding would destroy the cell in hand
        var freshApps=JSON.parse(appList.getAppsJson());
        // Guard against a transient/incomplete app scan wiping the homescreen:
        // if it comes back empty while pages already have items placed, skip
        // this cycle rather than treating every icon as "uninstalled" and
        // having buildPages() re-flow everything back into a fresh
        // alphabetical layout (and persisting that bad state).
        var hasPlacedItems=pagesModel.some(function(pg){return pg.length>0});
        if (freshApps.length===0 && hasPlacedItems) return;
        var before=JSON.stringify(pagesModel);
        var beforeModel=pagesModel;
        apps=freshApps;
        // icons.corner_radius can change while the homescreen is running
        // (it never closes) — pick up a live change the same way apps
        // themselves get picked up, rather than only reading it once at
        // startup.
        var freshRadius=parseFloat(appList.getIconCornerRadius());
        if (!isNaN(freshRadius) && freshRadius!==iconCornerRadiusRaw) {
            iconCornerRadiusRaw=freshRadius;
        }
        buildPages();
        if(JSON.stringify(pagesModel)!==before) {
            persist();
        } else {
            // Nothing actually changed. buildPages() unconditionally builds
            // brand-new page/item objects, and reassigning pagesModel to them
            // would destroy and recreate every icon delegate — which, if a
            // drag is in progress right now, destroys the very cell being
            // dragged before its release handler (the one that saves the
            // dropped position) ever runs. Restore the original reference so
            // nothing rebuilds when there's no real change to show.
            pagesModel=beforeModel;
        }
    }
    // The "Refresh" menu entry: exactly what startup does — a full reload (apps, grid, icon
    // radius, widgets, saved layout) plus the unlock "bloom" entrance replayed — instead of
    // the silent background refresh() above.
    function reloadAnimated() {
        load()
        // The icons are rebuilt (or kept) by now: play the unlock animation on all of them.
        replayTimer.restart()
    }
    Timer {
        id: replayTimer
        interval: 30
        onTriggered: {
            if (window.reduceMotion) return
            for (var i = 0; i < pagesRepeater.count; i++) {
                var page = pagesRepeater.itemAt(i)
                if (page) page.replayEntrance()
            }
        }
    }
    Component.onCompleted: {
        appList.watchSettings()
        applySettings()
        load()
    }

    // The unlock animation plays after every unlock, not only when the home
    // screen starts. While locked the icons wait in their start pose.
    property bool locked: false
    function eachPage(f) {
        for (var i = 0; i < pagesRepeater.count; i++) {
            var page = pagesRepeater.itemAt(i)
            if (page) f(page)
        }
    }
    Timer {
        interval: window.locked ? 30 : 200
        running: true
        repeat: true
        onTriggered: {
            var now = appList.screenLocked()
            if (now === window.locked) return
            window.locked = now
            if (now) holdTimer.restart()
            else if (!window.reduceMotion) { holdTimer.stop(); window.eachPage(function (p) { p.replayEntrance() }) }
        }
    }
    // only once the lock screen has dropped over the icons
    Timer { id: holdTimer; interval: 800; onTriggered: window.eachPage(function (p) { p.holdEntrance() }) }
    Timer { interval:3000; running:true; repeat:true; onTriggered:refresh() }
    // Entrance animation window: long enough for the slowest-staggered icon
    // (bottom-right of a full page) to finish blooming, comfortably before
    // the first periodic refresh() above would otherwise force a replay.
    Timer { id:entranceTimer; interval:Math.round(1100*window.animSlow); running:true; repeat:false; onTriggered: window.firstLoad=false }

    Row { id: indicatorRow; opacity: folderView.shown && !folderView.draggingOut ? 1 - folderView.backdrop : 1; anchors.top:parent.top; anchors.topMargin:48; anchors.horizontalCenter:parent.horizontalCenter; spacing:8; z:10
        Repeater { model: window.pagesModel.length; Rectangle { readonly property bool active:index===pagesView.currentIndex; width:active?22:7;height:7;radius:3.5;color:active?cDotActive:cDotInactive; MouseArea{anchors.fill:parent;anchors.margins:-6;onClicked:pagesView.currentIndex=index} } }
    }
    // One slot per page, grown and shrunk at the end so that adding a page does not rebuild the others.
    ListModel { id: pageSlots }
    function syncSlots() {
        while (pageSlots.count < pagesModel.length) pageSlots.append({})
        while (pageSlots.count > pagesModel.length) pageSlots.remove(pageSlots.count - 1)
    }
    onPagesModelChanged: syncSlots()
    SwipeView { id:pagesView; onCurrentIndexChanged: appList.notePage(currentIndex); Component.onCompleted: appList.notePage(currentIndex); anchors.top:indicatorRow.bottom; anchors.topMargin:24; anchors.bottom:parent.bottom; anchors.left:parent.left; anchors.right:parent.right; anchors.bottomMargin:24; clip:true; Repeater { id:pagesRepeater; model:pageSlots; HomePage { id: homePage; motionFrom:window.motionFrom; dark:window.isDark; displaced: window.shiftPage===index?window.shift:({}); mergeKey: pagesView.currentIndex===index?window.mergeKey:""; draggedKey:window.draggedKey || folderView.openKey; onDragRequested: function(it,img,gx,gy,mime){window.startDrag(it,img,gx,gy,mime)}; onOpenAppFolder: function(it,from){folderView.open(it,from)}; onSwipeRequested: function(dir) { if (dir > 0) pagesView.incrementCurrentIndex(); else pagesView.decrementCurrentIndex() } items:window.pagesModel[index]||[]; cols:gridCols; rows:gridRows; textColor:cText; hoverColor:cHover; iconCornerRadiusRaw:window.iconCornerRadiusRaw; availableWidgets:window.availableWidgets; animateEntrance:window.firstLoad && !window.reduceMotion; unlock:window.reduceMotion ? null : window.unlockSpec; textScale:window.textScale; unlockCx:Screen.width/2; unlockCy:Screen.height/2-window.y; unlockH:Screen.height; animSlow:window.animSlow; resizingItem:window.resizingItem; onLaunchFrom:function(x,y,w,h,r,item,e,bg){ var go=function(ok){appList.noteLaunchOrigin(x+window.x,y+Math.max(window.y,statusBarHeight),w,h,r,ok,bg+" page="+pagesView.currentIndex);appList.launchApp(e)}; if(!item.grabToImage(function(res){go(res.saveToFile(appList.launchIconFile()))})) go(false) }; onLaunch:function(e){}; onItemChanged:function(item){window.updateItemPosition(index,item)}; onStackTurned:function(item){var f=window.findItem(item); if(f){window.pagesModel[f.page][f.index].current=item.current; window.persist()}}; onAppRightClicked:function(x,y,item){appContextMenu.targetItem=item;appContextMenu.popup(x,y)}; onBgRightClicked:function(x,y){bgContextMenu.popup(x,y)}; onEndResizeItem:window.endResize(); pageIndex:index; onOpenFolder:function(p){appList.openPath(p)} } } }
    VamoraContextMenu { id:appContextMenu; hostWindow:window; dark:window.isDark; property var targetItem:null; model:window.menuFor(targetItem) }
    VamoraContextMenu { id:bgContextMenu; hostWindow:window; dark:window.isDark; model:[{label:"Add Page",icon:"../../assets/icons/apps.svg",action:function(){addPage()}},{label:"Remove Current Page",icon:"../../assets/icons/pin-off.svg",destructive:true,action:function(){removePage()}},{label:"Add Widget",icon:"../../assets/icons/apps.svg",action:function(){openWidgetPicker()}},{label:"Homescreen Settings",icon:"../../assets/icons/settings.svg",action:function(){appList.launchApp("vamora-settings --page vamify/homescreen")}},{label:"Refresh",icon:"../../assets/icons/refresh.svg",action:function(){reloadAnimated()}},{label:"---"},{label:"Power",icon:"../../assets/icons/power.svg",destructive:true,action:function(){appList.launchApp("althyn-power")}}] }

    WidgetPicker { id: widgetPicker; anchors.fill: parent; widgets: window.availableWidgets; cellW: pagesView.width / window.gridCols; cellH: pagesView.height / window.gridRows; dark: window.isDark; onPicked: function(wd) { window.addWidget(wd) } }

    DropArea {
        id: dropArea
        anchors.fill: pagesView
        property var internal: null
        property var plan: null
        property real px: 0
        property int edge: 0
        function parseInternal(ev) {
            if (ev.formats.indexOf("application/x-althyn-home-item") < 0) return null
            try { return JSON.parse(ev.getDataAsString("application/x-althyn-home-item")) } catch (e) { return null }
        }
        function track(x, y) {
            plan = window.dropPlan(x, y, internal)
            window.mergeKey = plan.mergeKey
            // neighbours move only once the finger rests, so passing over does not push them
            var where = plan.mergeKey ? "" : plan.page + ":" + plan.col + ":" + plan.row
            if (where !== restingAt) { restingAt = where; shiftTimer.restart() }
            var e = internal && x < 36 ? -1 : internal && x > width - 36 ? 1 : 0
            if (e !== edge) { edge = e; flipTimer.interval = 450; if (e) flipTimer.restart(); else flipTimer.stop() }
        }
        property string restingAt: ""
        function reset() { plan = null; internal = null; edge = 0; restingAt = ""; flipTimer.stop(); shiftTimer.stop(); window.mergeKey = "" }
        Timer {
            id: shiftTimer
            interval: 160
            onTriggered: {
                var p = dropArea.plan, ref = dropArea.internal
                if (!p || !ref || p.mergeKey || dropArea.edge) { window.shift = ({}); return }
                var self = ref.folder ? "" : Layout.key(ref)
                window.shift = Layout.displace(window.pagesModel[p.page] || [], p.col, p.row, p.w, p.h, self, window.gridCols, window.gridRows) || ({})
                window.shiftPage = p.page
            }
        }
        Timer { id: flipTimer; interval: 450; repeat: true; onTriggered: { interval = 1100; window.flipDuringDrag(dropArea.edge); dropArea.plan = null } }
        onEntered: function(ev) {
            internal = parseInternal(ev)
            ev.accepted = internal !== null || ev.hasUrls
            if (ev.accepted) track(ev.x, ev.y)
        }
        onPositionChanged: function(ev) { track(ev.x, ev.y) }
        onExited: { reset(); window.shift = ({}) }
        onDropped: function(ev) {
            var payload = parseInternal(ev)
            var urls = []
            if (ev.hasUrls) for (var i = 0; i < ev.urls.length; i++) urls.push(String(ev.urls[i]))
            if (urls.length === 0 && payload === null && ev.formats.indexOf("text/plain") >= 0) {
                String(ev.getDataAsString("text/plain")).split("\n").forEach(function(line) {
                    var l = line.trim()
                    if (l.indexOf("/") === 0) urls.push("file://" + l)
                    else if (l.indexOf("file://") === 0) urls.push(l)
                })
            }
            var p = window.dropPlan(ev.x, ev.y, payload)
            ev.acceptProposedAction()
            reset()
            if (payload) window.pendingInternalDrop = {internal: payload, plan: p}
            else window.dropExternal(p.page, {urls: urls, move: ev.proposedAction === Qt.MoveAction, col: p.col, row: p.row})
        }

        // where it will land, or the plate that grows around a folder / stack target
        Rectangle {
            id: highlight
            readonly property var p: dropArea.plan
            readonly property var t: p && p.target ? p.target : null
            visible: p !== null
            x: p ? 16 + (t ? t.x : p.col) * p.cw + (t ? -2 : 4) : 0
            y: p ? 16 + (t ? t.y : p.row) * p.ch + (t ? -2 : 4) : 0
            width: p ? (t ? t.width : p.w) * p.cw + (t ? 4 : -8) : 0
            height: p ? (t ? t.height : p.h) * p.ch + (t ? 4 : -8) : 0
            radius: t ? 28 : 14
            color: t ? "#4df4f4f5" : window.cHover
            opacity: t ? 1 : 0.6
            Behavior on x { enabled: !window.reduceMotion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
            Behavior on y { enabled: !window.reduceMotion; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
            Behavior on width { enabled: !window.reduceMotion; NumberAnimation { duration: 220; easing.type: Easing.OutBack } }
            Behavior on height { enabled: !window.reduceMotion; NumberAnimation { duration: 220; easing.type: Easing.OutBack } }
        }
        // resting here turns the page
        Rectangle {
            width: 6; radius: 3; height: parent.height * 0.4
            anchors.verticalCenter: parent.verticalCenter
            x: dropArea.edge < 0 ? 4 : parent.width - 10
            color: "#f4f4f5"
            opacity: dropArea.edge !== 0 ? 0.55 : 0
            Behavior on opacity { enabled: !window.reduceMotion; NumberAnimation { duration: 200 } }
        }
    }

    FolderView {
        id: folderView
        anchors.fill: parent
        backdropItem: pagesView
        offsetY: window.y
        radiusRaw: window.iconCornerRadiusRaw
        dark: window.isDark
        animSlow: window.animSlow
        onLaunch: function(app, item) {
            var p = item.mapToItem(null, 0, 0)
            appList.noteLaunchOrigin(p.x + window.x, p.y + Math.max(window.y, statusBarHeight), item.width, item.height, item.radius, false, String(item.color) + " page=" + pagesView.currentIndex)
            appList.launchApp(app.execStr || "")
            close()
        }
        onRenamed: function(folder, name) { window.renameFolder(folder, name) }
        onDragOut: function(folder, app, item, gx, gy) { window.dragFromFolder(folder, app, item, gx, gy) }
        onShownChanged: pagesView.interactive = !shown
    }

    // Phone/tablet: swiping up from the bottom of the screen opens the start menu.
    DragHandler {
        id: swipeUp
        property bool fired: false
        target: null
        enabled: appList.isTouchDevice() && !widgetPicker.visible && !folderView.shown && !window.dragging
        onActiveChanged: if (active) fired = false
        onTranslationChanged: {
            if (!active || fired || centroid.pressPosition.y < window.height * 0.86)
                return
            var dx = translation.x, dy = translation.y
            if (dy < -Math.max(60, window.height * 0.08) && Math.abs(dx) < -dy * 0.6) {
                fired = true
                appList.openStartMenu("maximized")
            }
        }
    }

    // Page changing with horizontal scrolling: a two-finger swipe on a touchpad, or Shift + mouse
    // wheel. Mouse: one page per wheel notch. Touchpad: one page per swipe (the rest of the swipe
    // is ignored until the fingers have been still for a moment). A wheel-only MouseArea claims
    // the horizontal events so the page view's own scrolling cannot move the pages as well;
    // plain vertical scrolling is passed on untouched. Scrolling right (delta < 0) = next page.
    MouseArea {
        id: pageWheel
        anchors.fill: pagesView
        z: 100
        acceptedButtons: Qt.NoButton
        enabled: !widgetPicker.visible && !folderView.shown
        property real acc: 0
        property bool locked: false
        Timer { id: wheelIdle; interval: 220; onTriggered: { pageWheel.acc = 0; pageWheel.locked = false } }
        onWheel: function(wheel) {
            if (window.resizingItem !== null) { wheel.accepted = false; return }
            // touchpads report pixel steps, mice report notches (120 per notch)
            var touchpad = wheel.pixelDelta.x !== 0 || wheel.pixelDelta.y !== 0
            var dx = touchpad ? wheel.pixelDelta.x : wheel.angleDelta.x
            var dy = touchpad ? wheel.pixelDelta.y : wheel.angleDelta.y
            var d = 0
            if (touchpad) d = Math.abs(dx) > Math.abs(dy) ? dx : 0        // mostly vertical swipes are not ours
            else d = dx !== 0 ? dx : ((wheel.modifiers & Qt.ShiftModifier) ? dy : 0)
            if (d === 0) { wheel.accepted = false; return }
            wheel.accepted = true
            wheelIdle.restart()
            if (touchpad && locked) return
            acc += d
            if (Math.abs(acc) < (touchpad ? 60 : 120)) return
            var next = acc < 0
            acc = 0
            if (touchpad) locked = true
            if (next) pagesView.incrementCurrentIndex()
            else pagesView.decrementCurrentIndex()
        }
    }
}
