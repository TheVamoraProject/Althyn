import QtQuick
import QtQuick.Window
import QtQuick.Effects

// Everything that draws a wallpaper (shared by the layer-shell window and the
// showcase window): static/adaptive images, and dynamic scenes.
//
// Dynamic scenes are NOT rendered in real time (that burns CPU/GPU for no reason).
// Like Xiaomi-style "super wallpapers" they are rendered once, frame by frame, into
// short clips: an idle loop per shell state plus a transition clip between states.
// The clips are cached per screen shape / mode / params and then simply played back
// (a JPEG flipbook: no codec, no GPU work). Until the clips of the current state
// exist, or with `--live`, the scene runs live instead.
Item {
    id: view
    property var backend
    property string output: ""   // screen name, for swaybg-style `-o`
    readonly property var out: { var j = backend.outputConfig(output, backend.revision); return j === "" || j === "{}" ? null : JSON.parse(j) }
    readonly property string fitMode: out ? out.mode : backend.fit

    readonly property real unit: Math.min(width, height) / 100
    readonly property string sizeClass: Math.min(width, height) < 600 ? "compact" : (Math.min(width, height) < 1000 ? "regular" : "large")
    readonly property bool isDynamic: backend.kind === "dynamic"

    // What a scene gets as `wp` (see FORMAT.md "Scene contract").
    component HostObject: QtObject {
        signal event(string name, real x, real y)
        property bool baking: false
        property string bakeFrom: ""
        property string bakeTo: ""
        property real bakeP: 1
        property real bakeT: 0
        property real bakeBump: -1
        property int bakeTick: 0
        property string state: view.backend.state
        property int page: view.backend.page
        property real timeOfDay: clock.tod
        property real tiltX: view.backend.tiltX
        property real tiltY: view.backend.tiltY
        property real hinge: view.backend.hinge
        readonly property bool dark: view.backend.dark
        readonly property color accent: view.backend.accent
        readonly property var params: { try { return JSON.parse(view.backend.paramsJson) } catch (e) { return ({}) } }
        readonly property var paramDefs: { try { return JSON.parse(view.backend.paramDefs) } catch (e) { return ([]) } }
        readonly property real unit: view.unit
        readonly property string sizeClass: view.sizeClass
        readonly property real width: view.width
        readonly property real height: view.height
    }
    HostObject { id: host }
    readonly property alias host: host

    Timer {
        id: clock
        property real tod: 12
        interval: 60000; running: true; repeat: true; triggeredOnStart: true
        onTriggered: { var d = new Date(); tod = d.getHours() + d.getMinutes() / 60 }
    }

    // ======================= baker: renders the scene into clips =======================
    QtObject {
        id: baker
        readonly property int fps: 20
        readonly property int loopFrames: 160          // 8 s idle loop
        readonly property int transFrames: 18          // 0.9 s transition
        readonly property real transDur: 0.9
        readonly property int bumpFrames: 16          // 0.8 s "pop" when something is tapped
        readonly property var states: ["home", "home1", "home2", "lock", "notif", "aod", "settings"]
        readonly property var edges: [["aod", "lock"], ["lock", "aod"], ["lock", "notif"], ["notif", "lock"],
                                      ["lock", "home"], ["home", "lock"], ["home", "settings"], ["settings", "home"], ["notif", "home"],
                                      ["home", "home1"], ["home1", "home"], ["home1", "home2"], ["home2", "home1"]]
        property int tick: 0
        property bool busy: false
        property bool first: true
        property int fails: 0
        property var job: null

        // Frames are stored at a small reference size (the scene is blurred anyway); only the
        // aspect ratio of the screen matters, so every screen of the same shape shares the clips.
        readonly property int refH: 640
        readonly property int refW: Math.max(2, 2 * Math.round(refH * view.width / Math.max(1, view.height) / 2))
        readonly property string dir: (view.isDynamic && view.width > 0)
            ? view.backend.bakeDir(refW, refH, view.backend.dark, view.backend.accent, view.backend.revision, view.backend.paramsJson) : ""

        readonly property string stateKey: {
            var st = view.backend.state, pg = view.backend.page
            if (st === "home") return pg === -1 ? "settings" : (pg >= 2 ? "home2" : (pg === 1 ? "home1" : "home"))
            return states.indexOf(st) >= 0 ? st : "home"
        }
        function clipName(a, b) { return a === b ? "loop-" + a : "t-" + a + "-" + b }
        function bumpName(s) { return "bump-" + s }
        function clipReady(name) { return dir !== "" && view.backend.fileExists(dir + "/" + name + "/done", tick) }
        function ready(a, b) { return clipReady(clipName(a, b)) }
        function jobClip(j) { return j.bump ? bumpName(j.from) : clipName(j.from, j.to) }

        function nextJob() {
            var cur = stateKey, L = [], i
            var pages = ["home", "home1", "home2"]
            function inPages(a) { return pages.indexOf(a) >= 0 }
            L.push([cur, cur, false]); L.push([cur, cur, true])           // what is shown now, and its "pop"
            for (i = 0; i < edges.length; i++) if (edges[i][0] === cur && (view.backend.shellMode || inPages(edges[i][1]))) L.push([edges[i][0], edges[i][1], false])
            // On a plain desktop only the homescreen pages (loops, slides, pops) are rendered. Once a shell starts
            // sending `state`, everything else (lock, notifications, AOD, settings) is rendered in the background.
            var set = view.backend.shellMode ? states : pages
            for (i = 0; i < set.length; i++) { L.push([set[i], set[i], false]); L.push([set[i], set[i], true]) }
            for (i = 0; i < edges.length; i++)
                if (view.backend.shellMode || (inPages(edges[i][0]) && inPages(edges[i][1]))) L.push([edges[i][0], edges[i][1], false])
            for (i = 0; i < L.length; i++) {
                var a = L[i][0], b = L[i][1], bump = L[i][2]
                if (bump) continue                       // taps are rendered by the air-burst shader at the exact spot, not baked
                if (bump ? !clipReady(bumpName(a)) : !ready(a, b))
                    return { from: a, to: b, bump: bump, i: 0, dir: dir, n: bump ? bumpFrames : (a === b ? loopFrames : transFrames) }
            }
            return null
        }
        function run() {
            if (busy || fails >= 2 || dir === "" || view.backend.live || !view.isDynamic || view.backend.scene === "") return
            job = nextJob()
            if (!job) { bakeLoader.active = false; return }
            busy = true
            view.backend.beginClip(job.dir, jobClip(job))
            if (!bakeLoader.active) { first = true; bakeLoader.active = true }   // onLoaded continues with step()
            else step()
        }
        function step() {      // pose for frame job.i, then give the scene a moment to render it
            var j = job, p = 1, t = 0
            if (j.bump) { bakeHost.bakeBump = j.i / (j.n - 1) }
            else {
                bakeHost.bakeBump = -1
                if (j.from === j.to) t = j.i / fps
                else { p = (j.i + 1) / j.n; t = (p - 1) * transDur }
            }
            bakeHost.bakeFrom = j.from; bakeHost.bakeTo = j.to; bakeHost.bakeP = p; bakeHost.bakeT = t
            bakeHost.bakeTick++
            settle.interval = first ? 800 : 45
            first = false
            settle.restart()
        }
        function grab() {
            var j = job, name = jobClip(j)
            var path = j.dir + "/" + name + ".tmp/" + ("0000" + j.i).slice(-4) + ".jpg"
            bakeClip.grabToImage(function (r) {
                if (j.dir !== baker.dir) { baker.busy = false; baker.job = null; Qt.callLater(baker.run); return }   // params changed meanwhile
                if (!r.saveToFile(path)) { baker.fails++; baker.busy = false; baker.job = null; return }
                j.i++
                if (j.i >= j.n) {
                    view.backend.commitClip(j.dir, name)
                    baker.tick++; baker.fails = 0; baker.busy = false; baker.job = null
                    Qt.callLater(baker.run)
                } else baker.step()
            }, Qt.size(refW, refH))
        }
    }
    Timer { id: kickTimer; interval: 600; onTriggered: baker.run() }
    Timer { id: settle; onTriggered: baker.grab() }

    HostObject { id: bakeHost; baking: true; state: "home"; page: 0; timeOfDay: 12; tiltX: 0; tiltY: 0; hinge: 180 }
    // Invisible (opacity > 0, so it is not culled) so grabToImage can render it.
    Item {
        anchors.fill: parent
        opacity: 0.001
        z: -1
        Item {
            id: bakeClip
            width: view.width; height: view.height
            Loader {
                id: bakeLoader
                anchors.fill: parent
                active: false
                asynchronous: true
                onActiveChanged: if (active) setSource(view.backend.scene, { "wp": bakeHost })
                onLoaded: if (baker.busy) baker.step()
            }
        }
    }

    // ======================= player: plays the baked clips =======================
    QtObject {
        id: player
        property bool active: false
        property string logical: ""          // state whose loop is (or is about to be) playing
        property string lastDir: ""
        property string clip: ""
        property int frame: 0
        property int count: 0
        property bool inTrans: false
        property bool paused: false          // AOD: freeze after 20 s (battery)
        property string url: ""
        readonly property real speedMul: { var sp = host.params.speed; return sp === "slow" ? 0.5 : (sp === "fast" ? 1.8 : 1) }

        function frameUrl() { return "file://" + encodeURI(baker.dir + "/" + clip + "/" + ("0000" + frame).slice(-4) + ".jpg") }
        function play(name, n, trans) { clip = name; count = n; frame = 0; inTrans = trans; active = true; url = frameUrl() }
        function dissolve(ms) { if (url !== "") { fadeImg.source = url; fadeAnim.duration = ms; fadeAnim.restart() } }
        function sync() {
            if (!view.isDynamic || view.backend.live || baker.dir === "") { active = false; return }
            if (baker.dir !== lastDir) { lastDir = baker.dir; logical = ""; active = false }
            var target = baker.stateKey
            if (target === logical && active) return
            var from = logical
            paused = false
            if (from !== "" && from !== target && baker.ready(from, target)) {
                dissolve(140)                                // hides the small float offset between the loop frame showing and the clip start
                logical = target
                play(baker.clipName(from, target), baker.transFrames, true)
            } else if (baker.ready(target, target)) {
                if (active) dissolve(450)
                logical = target
                play(baker.clipName(target, target), baker.loopFrames, false)
            } else {
                active = false                               // not baked yet: the live scene shows meanwhile
            }
            view.updateSnapshot()
        }
        property int advances: 0
        // a tap: play the pre-rendered "pop" of the current state (the shapes themselves bounce), then back to the loop
        function bump() {
            if (!active || logical === "" || !baker.clipReady(baker.bumpName(logical))) return false
            if (inTrans && clip.indexOf("bump-") !== 0) return false          // don't interrupt a page slide
            dissolve(90)
            play(baker.bumpName(logical), baker.bumpFrames, true)
            return true
        }
        function advance() {
            advances++
            frame++
            if (frame >= count) {
                if (inTrans) {
                    if (baker.ready(logical, logical)) { play(baker.clipName(logical, logical), baker.loopFrames, false); return }
                    frame = count - 1                        // loop not baked yet: hold the last frame
                } else frame = 0
            }
            url = frameUrl()
        }
    }
    Timer {
        interval: 1000 / baker.fps / player.speedMul
        repeat: true
        running: player.active && !player.paused && view.visible
        onTriggered: player.advance()
    }
    Timer {   // `althyn-wp --stats`: how fast the baked clips really play (target: 20 fps x speed)
        interval: 5000; repeat: true
        running: Qt.application.arguments.indexOf("--stats") >= 0
        onTriggered: { console.log("althyn-wp stats: playback " + (player.advances / 5).toFixed(1) + " fps (target " + (baker.fps * player.speedMul).toFixed(0) + ")"); player.advances = 0 }
    }
    Timer { interval: 20000; running: baker.stateKey === "aod" && player.active; onTriggered: player.paused = true }

    Connections {
        target: baker
        function onDirChanged() { baker.fails = 0; kickTimer.restart(); player.sync() }
        function onStateKeyChanged() { player.sync() }
        function onTickChanged() { player.sync() }
    }
    Connections {
        target: view.backend
        function onWpEvent(name, x, y) {
            host.event(name, x, y)
            if (name === "touch") player.paused = false
            if ((name === "touch" || name === "app-click") && !view.backend.live) { clipContent.airOrigin = Qt.point(x, y); airAnim.restart() }
        }
        function onLiveChanged() { baker.fails = 0; kickTimer.restart(); player.sync() }
        function onShellModeChanged() { baker.fails = 0; kickTimer.restart() }
        function onRevisionChanged() { view.reloadLive(); baker.fails = 0; kickTimer.restart() }
        function onSceneChanged() { bakeLoader.active = false }
    }
    onWidthChanged: { kickTimer.restart(); backend.setScreenSize(width, height) }
    onHeightChanged: { kickTimer.restart(); backend.setScreenSize(width, height) }

    // ======================= what is on screen =======================
    readonly property bool showLive: isDynamic && (backend.live || !player.active)

    Item {
        id: stage
        anchors.fill: parent
        property bool parallaxOn: false
        layer.enabled: !isDynamic && backend.state === "lock"
        layer.effect: MultiEffect { blurEnabled: true; blur: 0.5; blurMax: 48 }

        function fillMode(f) {
            switch (f) {
            case "fit": return Image.PreserveAspectFit
            case "stretch": return Image.Stretch
            case "center": return Image.Pad
            case "tile": return Image.Tile
            default: return Image.PreserveAspectCrop
            }
        }

        // ---- static / adaptive: crossfading images ----
        Item {
            id: images
            anchors.fill: parent
            visible: !view.isDynamic
            scale: stage.parallaxOn ? 1.06 : 1.0
            x: stage.parallaxOn ? -view.backend.tiltX * view.unit * 1.5 : 0
            y: stage.parallaxOn ? -view.backend.tiltY * view.unit * 1.5 : 0
            Behavior on scale { NumberAnimation { duration: 400 } }

            property bool showB: false
            property Item pending: null
            readonly property url wanted: view.isDynamic ? "" : view.out ? view.out.image : view.backend.pickImage(view.backend.dark, view.backend.accent, view.height > view.width, view.backend.revision)
            readonly property string tint: view.backend.tint(view.backend.accent, view.backend.revision)
            onWantedChanged: { request(wanted); view.updateSnapshot() }

            function request(u) {
                if (u == "") { imgA.source = ""; imgB.source = ""; return }
                var back = showB ? imgA : imgB
                var front = showB ? imgB : imgA
                if (front.source == u) return
                pending = back
                back.source = u
                if (back.status === Image.Ready) commit()
            }
            function commit() {
                if (!pending) return
                showB = (pending === imgB)
                pending = null
            }

            Rectangle { anchors.fill: parent; color: view.out ? view.out.color : "black" }
            Image {
                id: imgA
                anchors.fill: parent
                layer.enabled: images.tint !== ""
                layer.effect: MultiEffect {
                    colorization: 1.0
                    colorizationColor: images.tint
                    brightness: view.backend.dark ? -0.45 : 0
                }
                asynchronous: true; cache: false
                fillMode: stage.fillMode(view.fitMode)
                sourceSize: view.fitMode === "center" || view.fitMode === "tile" ? undefined : Qt.size(4096, 4096)
                horizontalAlignment: view.fitMode === "tile" ? Image.AlignLeft : Image.AlignHCenter
                verticalAlignment: view.fitMode === "tile" ? Image.AlignTop : Image.AlignVCenter
                opacity: images.showB ? 0 : 1
                Behavior on opacity { NumberAnimation { duration: 500 } }
                onStatusChanged: if (status === Image.Ready && images.pending === imgA) images.commit()
            }
            Image {
                id: imgB
                anchors.fill: parent
                layer.enabled: images.tint !== ""
                layer.effect: MultiEffect {
                    colorization: 1.0
                    colorizationColor: images.tint
                    brightness: view.backend.dark ? -0.45 : 0
                }
                asynchronous: true; cache: false
                fillMode: stage.fillMode(view.fitMode)
                sourceSize: view.fitMode === "center" || view.fitMode === "tile" ? undefined : Qt.size(4096, 4096)
                horizontalAlignment: view.fitMode === "tile" ? Image.AlignLeft : Image.AlignHCenter
                verticalAlignment: view.fitMode === "tile" ? Image.AlignTop : Image.AlignVCenter
                opacity: images.showB ? 1 : 0
                Behavior on opacity { NumberAnimation { duration: 500 } }
                onStatusChanged: if (status === Image.Ready && images.pending === imgB) images.commit()
            }
            // Optional shade (off by default = the exact image): accent colour,
            // then in dark mode a black shade on top of that.
            Rectangle {
                anchors.fill: parent
                color: view.backend.accent
                opacity: view.backend.shade
                Behavior on opacity { NumberAnimation { duration: 400 } }
            }
            Rectangle {
                anchors.fill: parent
                color: "black"
                opacity: view.backend.shade > 0 && view.backend.dark ? view.backend.darkShade : 0
                Behavior on opacity { NumberAnimation { duration: 400 } }
            }
        }

        // ---- dynamic: baked clip playback ----
        Item {
            id: clipLayer
            anchors.fill: parent
            visible: view.isDynamic && !view.backend.live && player.active
            // Cheap reactions for baked playback: tilt/page shift the picture a little, taps make it pulse.
            property real pulseK: 0
            readonly property real pageOffset: 0                      // pages slide the shapes inside the clips
            scale: 1.08 + pulseK * 0.05                              // 8 % room for the shifts; a tap pulses +5 %
            x: -view.backend.tiltX * view.unit * 1.5 - pageOffset
            y: -view.backend.tiltY * view.unit * 1.5
            Behavior on x { NumberAnimation { duration: 500; easing.type: Easing.OutCubic } }
            SequentialAnimation {
                id: pulseAnim
                NumberAnimation { target: clipLayer; property: "pulseK"; to: 1; duration: 140; easing.type: Easing.OutQuad }
                NumberAnimation { target: clipLayer; property: "pulseK"; to: 0; duration: 650; easing.type: Easing.OutCubic }
            }
            Item {
                id: clipContent
                anchors.fill: parent
                // The air burst: only while it runs is the picture routed through the shader (no idle cost).
                property point airOrigin: Qt.point(0.5, 0.5)
                property real airT: 0
                layer.enabled: airAnim.running
                layer.smooth: true
                layer.effect: ShaderEffect {
                    property var source   // the layer hands the picture in through this
                    property point origin: clipContent.airOrigin
                    property real t: clipContent.airT
                    property real aspect: view.width / Math.max(1, view.height)
                    property real strength: 0.11
                    fragmentShader: "qrc:/wp/air.frag.qsb"
                }
                NumberAnimation { id: airAnim; target: clipContent; property: "airT"; from: 0; to: 1; duration: 1000; easing.type: Easing.OutQuad }
                Image { id: frameImg; anchors.fill: parent; source: player.url; asynchronous: false; cache: false; smooth: true; fillMode: Image.PreserveAspectCrop }
                Image { id: fadeImg; anchors.fill: parent; opacity: 0; asynchronous: false; cache: false; smooth: true; fillMode: Image.PreserveAspectCrop }
            }
            NumberAnimation { id: fadeAnim; target: fadeImg; property: "opacity"; from: 1; to: 0; duration: 450; easing.type: Easing.OutQuad }
        }

        // ---- dynamic: live scene (with --live, and until the clips of the current state exist) ----
        Loader {
            id: liveLoader
            anchors.fill: parent
            asynchronous: true
            active: view.showLive
        }
    }
    function reloadLive() {
        if (isDynamic && backend.scene !== "") liveLoader.setSource(backend.scene, { "wp": host })
        else liveLoader.source = ""
    }
    onShowLiveChanged: reloadLive()
    Component.onCompleted: { reloadLive(); backend.setScreenSize(width, height) }

    // `Snapshot()` over D-Bus: an image of what the wallpaper looks like now (the homescreen uses it to pick
    // label colours; panels can use it as their blur backdrop). A baked frame, or the wallpaper image itself.
    function updateSnapshot() {
        var p = ""
        if (!isDynamic) p = decodeURIComponent(String(images.wanted).replace("file://", ""))
        else if (player.active && !backend.live && player.logical !== "") p = baker.dir + "/" + baker.clipName(player.logical, player.logical) + "/0040.jpg"
        backend.setSnapshot(p)
    }

    // Gyro/parallax for images only kicks in once something actually sends `tilt`.
    Connections {
        target: view.backend
        function onTiltXChanged() { if (!view.isDynamic) stage.parallaxOn = true }
    }

    // AOD for image wallpapers: near-black (OLED friendly). Dynamic scenes draw their own AOD.
    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: (view.backend.state === "aod" && !view.isDynamic) ? 0.92 : 0
        Behavior on opacity { NumberAnimation { duration: 600 } }
    }
}
