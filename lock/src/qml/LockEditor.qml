import QtQuick
import "ClockFonts.js" as ClockFonts
import "Palette.js" as Palette
import Qt5Compat.GraphicalEffects

// Lock screen customization, opened by holding the lock screen. "Apply" hands
// the style to lock.qml, which saves it. It can never unlock.
Item {
    id: ed

    property var applied
    property string wallpaper
    property color accent: "#2563eb"
    readonly property color fill: accent
    property bool dark: false
    property string grid: "4x6"     // homescreen.grid, COLSxROWS
    readonly property int cols: parseInt(grid.split("x")[0]) || 4
    readonly property int rows: parseInt(grid.split("x")[1]) || 6
    property date now: new Date()
    // VamoraUI: zinc, neutral on-states; the user accent only on the slider
    property color cBg: dark ? "#18181b" : "#fafafa"
    property color cSurface: dark ? "#27272a" : "#f4f4f5"
    property color cCard: dark ? "#27272a" : "#ffffff"
    property color cHover: dark ? "#3f3f46" : "#e4e4e7"
    property color cBorder: dark ? "#3f3f46" : "#e4e4e7"
    property color cText: dark ? "#f4f4f5" : "#18181b"
    property color cMuted: dark ? "#a1a1aa" : "#52525b"
    property color cAccent: dark ? "#ffffff" : "#18181b"
    property color cOnAccent: dark ? "#09090b" : "#fafafa"
    Behavior on cBg { ColorAnimation { duration: 220 } }
    Behavior on cSurface { ColorAnimation { duration: 220 } }
    Behavior on cCard { ColorAnimation { duration: 220 } }
    Behavior on cHover { ColorAnimation { duration: 220 } }
    Behavior on cBorder { ColorAnimation { duration: 220 } }
    Behavior on cText { ColorAnimation { duration: 220 } }
    Behavior on cMuted { ColorAnimation { duration: 220 } }
    Behavior on cAccent { ColorAnimation { duration: 220 } }
    Behavior on cOnAccent { ColorAnimation { duration: 220 } }
    // the stage (main background and what sits on it) is always dark;
    // the sheet, dialog and popups above it follow the theme
    readonly property color sBg: "#18181b"
    readonly property color sSurface: "#27272a"
    readonly property color sHover: "#3f3f46"
    readonly property color sText: "#f4f4f5"
    readonly property color sMuted: "#a1a1aa"
    // readable on any accent the user picks
    readonly property color accentInk: 0.299 * accent.r + 0.587 * accent.g + 0.114 * accent.b > 0.65 ? "#09090b" : "#ffffff"
    signal apply(var look)
    signal save(var look)
    property var styles: []        // saved ones, from mystyles/
    property bool creating: false  // making a new one
    signal closed()

    function look(wall, clock, font, hour, minute) {
        const ink = hour || "#ffffff"
        return { wall: wall, clock: clock, font: typeof font === "number" ? ClockFonts.all[font] : font, size: 1,
                 hour: ink, minute: minute || "#ffffff", colon: ink, date: "#ffffff", effect: 0 }
    }
    readonly property var groups: [
        { title: "My styles", looks: [ed.start].concat(ed.styles,
            [Object.assign({}, ed.start, { clock: "none", posX: undefined, posY: undefined, add: true })]) },
        { title: "Nature", looks: [look(6, "rhombus", 11, "#fff6e8", "#fff6e8"), look(7, "poster", 0, "#ffe3b0", "#ffe3b0"),
                                   look(8, "tall", 16, "#d9f3ff", "#d9f3ff"), look(9, "classic", 8, "#3b1f0b", "#3b1f0b")] },
        { title: "Classic", looks: [look(1, "classic", 12), look(2, "classic", 20), look(3, "classic", 21)] },
        { title: "Scenery", looks: [look(4, "tall", 16, "#d9fbf4", "#d9fbf4"), look(5, "corner", 5), look(3, "stack", 19)] },
        { title: "Serif", looks: [look(3, "stack", 17, "#fff6d5", "#fff6d5"), look(2, "tall", 13), look(4, "classic", 8)] }
    ]
    property var start: applied
    // on/off switches and date format come from VamoraSys, whatever the style
    function styled(look) {
        return Object.assign({}, look, { showClock: applied.showClock, showDate: applied.showDate, dateFormat: applied.dateFormat })
    }

    property real shown: 0        // 0 = lock screen, 1 = editor
    property real editing: 0      // 0 = carousel, 1 = one style
    property real sheet: 0        // 0 = closed, 1 = open
    property real vpos: 0         // group
    property var hpos: [0, 0, 0, 0, 0]
    property real page: 0         // 0 = lock screen, 1 = home screen
    property var draft: applied
    property bool changed: false
    property bool homeBlur: true
    property int tab: 0
    property bool asking: false
    property bool busy: false
    property string note: ""

    readonly property int group: Math.max(0, Math.min(groups.length - 1, Math.round(vpos)))
    readonly property var current: groups[group].looks[Math.round(hpos[group])]
    readonly property real small: 0.55
    readonly property real big: 0.72

    Behavior on shown { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
    Behavior on editing { NumberAnimation { duration: 280; easing.type: Easing.OutCubic } }
    Behavior on sheet { NumberAnimation { duration: 240; easing.type: Easing.OutCubic } }
    NumberAnimation { id: slide; target: ed; duration: 260; easing.type: Easing.OutCubic }
    NumberAnimation { id: hslide; target: ed; property: "hnow"; duration: 260; easing.type: Easing.OutCubic }

    // the current group's horizontal position, animatable
    property real hnow: 0
    onHnowChanged: { const h = hpos.slice(); h[group] = hnow; hpos = h }
    function go(property, to) { slide.stop(); slide.property = property; slide.from = ed[property]; slide.to = to; slide.start() }
    function goSide(to) { hslide.stop(); hnow = hpos[group]; hslide.from = hnow; hslide.to = to; hslide.start() }
    // Wheel and two-finger scrolling: one step per notch or short swipe.
    // Shift turns a vertical wheel sideways.
    property real wheelX: 0
    property real wheelY: 0
    Timer { id: wheelIdle; interval: 180; onTriggered: { ed.wheelX = 0; ed.wheelY = 0 } }
    Timer { id: wheelRest; interval: 260 }
    function scrolled(wheel) {
        wheel.accepted = true
        if (shown < 1 || busy || asking || sheet > 0) return
        let dx = wheel.angleDelta.x, dy = wheel.angleDelta.y
        if (wheel.modifiers & Qt.ShiftModifier) { dx = dx || dy; dy = 0 }
        const notch = Math.max(Math.abs(dx), Math.abs(dy)) >= 120
        wheelIdle.restart()
        // a trackpad keeps sending after a swipe: don't skip several
        if (!notch && wheelRest.running) return
        if (Math.abs(dx) > Math.abs(dy)) { wheelX += dx; wheelY = 0 }
        else { wheelY += dy; wheelX = 0 }
        if (Math.max(Math.abs(wheelX), Math.abs(wheelY)) < 80) return
        const side = wheelX !== 0
        const step = (side ? wheelX : wheelY) < 0 ? 1 : -1
        wheelX = 0; wheelY = 0
        wheelRest.restart()
        if (editing > 0) {
            if (side) go("page", step > 0 ? 1 : 0)
        } else if (side) {
            const now = hslide.running ? hslide.to : hpos[group]
            goSide(Math.max(0, Math.min(groups[group].looks.length - 1, Math.round(now) + step)))
        } else {
            const now = slide.running && slide.property === "vpos" ? slide.to : vpos
            hslide.stop()
            go("vpos", Math.max(0, Math.min(groups.length - 1, Math.round(now) + step)))
        }
    }
    function lerp(a, b, t) { return a + (b - a) * t }
    function set(key, value) {
        const d = Object.assign({}, draft)
        d[key] = value
        draft = d
        changed = true
    }
    // undefined leaves that axis where the style puts it
    function place(x, y) {
        draft = Object.assign({}, draft, { posX: x, posY: y })
        changed = true
    }
    function customize() { creating = false; draft = Object.assign({}, current); changed = false; page = 0; editing = 1 }
    // the "+" card: the current wallpaper with no clock, clock styles open
    function newStyle() {
        customize()
        delete draft.add
        creating = true; changed = true; tab = 0; sheet = 1
    }
    function back() {
        if (busy) return
        if (asking) asking = false
        else if (sheet > 0) sheet = 0
        else if (editing > 0) { if (changed) asking = true; else { editing = 0; creating = false } }
        else leave()
    }
    function leave() { shown = 0; quit.start() }
    function confirm() { if (!busy) { busy = true; applying.start() } }
    function say(t) { note = t; unsay.restart() }

    Component.onCompleted: opening.start()
    Timer { id: opening; interval: 60; onTriggered: ed.shown = 1 }
    Timer { id: quit; interval: 400; onTriggered: ed.closed() }
    Timer { id: unsay; interval: 1600; onTriggered: ed.note = "" }
    Timer {
        id: applying
        interval: 120
        onTriggered: {
            const chosen = Object.assign({}, ed.editing > 0 ? ed.draft : ed.current)
            if (ed.creating && ed.editing > 0) {
                // saved, not applied: it joins "My styles", selected
                ed.save(chosen)
                ed.creating = false
                ed.changed = false
                ed.sheet = 0
                ed.editing = 0
                ed.hpos = [ed.styles.length, 0, 0, 0, 0]
                ed.busy = false
                return
            }
            ed.apply(chosen)
            ed.start = chosen
            ed.draft = chosen
            ed.vpos = 0
            ed.hpos = [0, 0, 0, 0, 0]
            ed.editing = 0
            ed.busy = false
            ed.leave()
        }
    }

    // ── colours that suit the wallpaper ──
    property var palettes: []
    readonly property var swatches: ["#ffffff", "#18181b", "#b4b4b4", "#ef4444", "#22c55e", "#ffc2c2", "#ffd2b0",
        "#ffe3b0", "#fff3b0", "#ddf5b0", "#b0ecd8", "#b8dcff", "#d6c8ff"]
    function paint(p) {
        draft = Object.assign({}, draft, { hour: p.hour, colon: p.colon, minute: p.minute, date: p.date })
        changed = true
    }
    Canvas {
        id: sampler
        readonly property string url: hero.picture
        width: 24; height: 24
        opacity: 0.01
        z: -1
        renderStrategy: Canvas.Immediate
        function fetch() { if (url) { if (isImageLoaded(url)) requestPaint(); else loadImage(url) } }
        onUrlChanged: fetch()
        onAvailableChanged: if (available) fetch()
        onImageLoaded: requestPaint()
        onPaint: {
            if (!url || !isImageLoaded(url)) return
            const ctx = getContext("2d")
            // the top of the picture is what sits behind the clock
            ctx.drawImage(url, 0, 0, 24, 37)
            ed.palettes = Palette.suggest(ctx.getImageData(0, 0, 24, 24).data)
        }
    }

    // nothing reaches the lock screen underneath
    MouseArea { anchors.fill: parent; onWheel: wheel => ed.scrolled(wheel) }

    Spinner {
        anchors.centerIn: parent
        text: "Opening lock screen editor…"
        opacity: opening.running ? 1 : 0
    }

    Rectangle { anchors.fill: parent; color: ed.sBg; opacity: ed.shown }

    // ── carousel: sideways for styles, up and down for groups ──
    MouseArea {
        anchors.fill: parent
        enabled: ed.shown === 1 && ed.editing === 0
        property point from
        property real at
        property int axis: 0
        onWheel: wheel => ed.scrolled(wheel)
        onPressed: mouse => {
            slide.stop(); hslide.stop()
            from = Qt.point(mouse.x, mouse.y); axis = 0
        }
        function pick(mouse) {
            const dx = mouse.x - from.x, dy = mouse.y - from.y
            if (!axis && Math.max(Math.abs(dx), Math.abs(dy)) > 12) {
                axis = Math.abs(dx) > Math.abs(dy) ? 1 : 2
                at = axis === 1 ? ed.hpos[ed.group] : ed.vpos
            }
        }
        onPositionChanged: mouse => {
            pick(mouse)
            const dx = mouse.x - from.x, dy = mouse.y - from.y
            const last = ed.groups[ed.group].looks.length - 1
            if (axis === 1) ed.hnow = Math.max(-0.2, Math.min(last + 0.2, at - dx / (width * 0.5)))
            else if (axis === 2) ed.vpos = Math.max(-0.15, Math.min(ed.groups.length - 0.85, at - dy / (height * 0.68)))
        }
        onReleased: mouse => {
            pick(mouse)
            const clamp = (v, max) => Math.max(0, Math.min(max, v))
            if (axis === 1) {
                const step = Math.abs(mouse.x - from.x) > 40 ? (mouse.x < from.x ? 1 : -1) : 0
                ed.goSide(clamp(Math.round(at) + step, ed.groups[ed.group].looks.length - 1))
            } else if (axis === 2) {
                const step = Math.abs(mouse.y - from.y) > 40 ? (mouse.y < from.y ? 1 : -1) : 0
                ed.go("vpos", clamp(Math.round(at) + step, ed.groups.length - 1))
            } else if (ed.current.add && Math.abs(mouse.x - width / 2) <= width * ed.small / 2
                       && Math.abs(mouse.y - height / 2) <= height * ed.big / 2) {
                ed.newStyle()
            } else if (Math.abs(mouse.x - width / 2) > width * ed.small / 2) {
                ed.goSide(clamp(Math.round(ed.hpos[ed.group]) + (mouse.x > width / 2 ? 1 : -1), ed.groups[ed.group].looks.length - 1))
            }
        }
    }

    Repeater {
        model: ed.groups.length
        Item {
            id: row
            required property int index
            readonly property real off: index - ed.vpos
            anchors.fill: parent
            visible: Math.abs(off) < 1.5

            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                y: ed.height * (0.175 + row.off * 0.68) - height / 2
                text: ed.groups[row.index].title
                color: ed.sText
                font { pixelSize: 17; weight: Font.DemiBold }
                opacity: ed.shown * (1 - ed.editing) * Math.max(0, 1 - Math.abs(row.off) * 0.7)
            }
            Repeater {
                model: ed.groups[row.index].looks.length
                Card {
                    id: card
                    required property int index
                    readonly property real side: index - ed.hpos[row.index]
                    readonly property bool mid: row.index === ed.group && index === Math.round(ed.hpos[row.index])
                    s: mid ? ed.lerp(1, ed.lerp(ed.small, 0.32, Math.min(1, Math.abs(side))), ed.shown)
                           : ed.lerp(ed.small, 0.32, Math.min(1, Math.abs(side)))
                    cx: ed.width / 2 + side * ed.width * 0.5 * (mid ? ed.shown : 1)
                    cy: mid ? ed.lerp(ed.height / 2, ed.height * (0.51 + row.off * 0.68), ed.shown)
                            : ed.height * (0.51 + row.off * 0.68)
                    visible: Math.abs(side) < 1.6 && !(mid && ed.editing > 0)
                    opacity: (mid ? Math.min(1, ed.shown * 6) : ed.shown) * (1 - ed.editing)
                    look: ed.styled(ed.groups[row.index].looks[index])
                    readonly property bool add: look.add === true

                    // the empty "+" card
                    Rectangle {
                        anchors.fill: parent
                        visible: card.add
                        radius: Math.min(26, 26 * (1 - card.s) / 0.3)
                        color: ed.sSurface
                        border { width: 1; color: ed.sHover }
                        Rectangle { anchors.centerIn: parent; width: 44; height: 3; radius: 1.5; color: ed.sMuted }
                        Rectangle { anchors.centerIn: parent; width: 3; height: 44; radius: 1.5; color: ed.sMuted }
                    }

                    Pill {
                        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 12 }
                        text: "Customize"
                        color: "#73000000"
                        border { width: 1; color: "#40ffffff" }
                        opacity: card.mid ? ed.shown : 0
                        visible: opacity > 0 && !card.add
                        onHit: ed.customize()
                    }
                }
            }
        }
    }

    // ── one style: lock screen and home screen pages ──
    Item {
        anchors.fill: parent
        visible: ed.editing > 0

        MouseArea {
            anchors.fill: parent
            property real from
            onWheel: wheel => ed.scrolled(wheel)
            onPressed: mouse => from = mouse.x
            onReleased: mouse => {
                if (Math.abs(mouse.x - from) > 40) ed.go("page", mouse.x < from ? 1 : 0)
            }
        }
        Behavior on opacity { NumberAnimation { duration: 200 } }

        Label {
            anchors.horizontalCenter: parent.horizontalCenter
            y: ed.height * 0.118 - height / 2
            text: Math.round(ed.page) ? "Home screen" : "Lock screen"
            color: ed.sText
            font { pixelSize: 15; weight: Font.DemiBold }
            opacity: ed.editing * (1 - ed.sheet) * (1 - Math.min(1, Math.abs(ed.page - Math.round(ed.page)) * 2))
        }

        // lock screen
        Card {
            id: hero
            s: ed.lerp(ed.small, ed.big, ed.editing)
            cx: ed.width / 2 - ed.page * ed.width * 0.785
            cy: ed.height * ed.lerp(ed.lerp(0.51, 0.505, ed.editing), 0.41, ed.sheet)
            look: ed.draft
            outlines: ed.editing > 0.9
            onPicked: { ed.tab = 0; ed.sheet = 1 }
            onMoved: (x, y) => ed.place(x, y)

            Pill {
                anchors.horizontalCenter: parent.horizontalCenter
                y: parent.height * 0.22
                visible: ed.draft.clock === "none" && ed.editing > 0.9
                text: "+ Add clock"
                color: "#73000000"
                border { width: 1; color: "#40ffffff" }
                onHit: { ed.tab = 0; ed.sheet = 1 }
            }
            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                // the two-line clocks reach further down
                y: parent.height * (ed.draft.clock === "tall" || ed.draft.clock === "stack" ? 0.78 : 0.56)
                text: "Tap to add signature"
                font.pixelSize: 11
                opacity: 0.8 * ed.editing
                MouseArea { anchors.fill: parent; anchors.margins: -10; onClicked: ed.say("Signatures aren't available yet") }
            }
        }
        // home screen
        Card {
            s: ed.big
            cx: ed.width / 2 + (1 - ed.page) * ed.width * 0.785
            cy: ed.height * ed.lerp(0.505, 0.41, ed.sheet)
            opacity: ed.editing
            look: Object.assign({}, ed.draft, { effect: ed.homeBlur ? 1 : 0 })
            clockShown: false
            soft: ed.homeBlur

            // one tile per cell of the home screen grid
            Item {
                id: cells
                x: parent.width * 0.05
                y: parent.height * 0.08
                width: parent.width * 0.9
                height: parent.height * 0.84
                Repeater {
                    model: ed.cols * ed.rows
                    Rectangle {
                        required property int index
                        readonly property real cw: cells.width / ed.cols
                        readonly property real ch: cells.height / ed.rows
                        width: Math.min(cw, ch) * 0.68
                        height: width
                        radius: width * 0.28
                        x: (index % ed.cols) * cw + (cw - width) / 2
                        y: Math.floor(index / ed.cols) * ch + (ch - height) / 2
                        color: "#80ffffff"
                    }
                }
            }
        }

        // bottom actions
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: ed.height * 0.89 + (1 - ed.editing) * 60
            opacity: ed.editing * (1 - ed.sheet)
            visible: opacity > 0 && ed.page < 0.5
            spacing: 36
            Action { icon: "image"; text: "Wallpaper"; onHit: ed.set("wall", (ed.draft.wall + 1) % ClockFonts.walls.length) }
            Action { icon: "blend"; text: "Effects"; onHit: { ed.set("effect", (ed.draft.effect + 1) % 3); ed.say(["No effect", "Dimmed", "Frosted"][ed.draft.effect]) } }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            y: ed.height * 0.89
            visible: ed.page >= 0.5
            spacing: 36
            Action { icon: "lock"; text: "Lock screen"; onHit: ed.go("page", 0) }
            Action { icon: "image"; text: "Select"; onHit: ed.set("wall", (ed.draft.wall + 1) % ClockFonts.walls.length) }
            Action { icon: "droplet"; text: "Blur"; on: ed.homeBlur; onHit: ed.homeBlur = !ed.homeBlur }
        }
    }

    // cards scrolling up fade out under the top buttons
    Rectangle {
        width: parent.width
        height: ed.height * 0.115
        opacity: ed.shown * (1 - ed.editing)
        visible: opacity > 0
        gradient: Gradient {
            GradientStop { position: 0.55; color: ed.sBg }
            GradientStop { position: 1; color: Qt.alpha(ed.sBg, 0) }
        }
    }

    // ── top buttons ──
    Item {
        width: parent.width
        y: ed.height * 0.045
        opacity: ed.shown * (1 - ed.sheet)
        visible: opacity > 0
        Pill { x: 20; height: 36; text: ed.editing > 0.5 ? "Cancel" : "Exit"; color: ed.sSurface; ink: ed.sText; border { width: 1; color: ed.sHover } onHit: ed.back() }
        Pill { x: parent.width - width - 20; height: 36; text: ed.creating ? "Save" : "Apply"; color: ed.accent; ink: ed.accentInk; visible: ed.editing > 0 || !ed.current.add; onHit: ed.confirm() }
    }

    // ── clock and font sheet ──
    Rectangle {
        id: panel
        width: Math.min(parent.width, 520)
        height: parent.height * 0.57
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height - (height - 1) * ed.sheet
        visible: ed.sheet > 0
        topLeftRadius: 24
        topRightRadius: 24
        color: ed.cBg
        border { width: 1; color: ed.cBorder }
        MouseArea { anchors.fill: parent }

        Rectangle {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 8 }
            width: 48; height: 6; radius: 3; color: ed.dark ? "#52525b" : "#d4d4d8"
        }
        // drag the top of the sheet down to close it
        MouseArea {
            width: parent.width; height: 24
            property real from
            onPressed: mouse => from = mouse.y
            onReleased: mouse => { if (mouse.y - from > 30) ed.sheet = 0 }
        }
        Rectangle {
            x: 16; y: 24
            width: 32; height: 32; radius: 16
            color: shut.pressed ? ed.cHover : ed.cSurface
            Icon { anchors.centerIn: parent; name: "x"; size: 16; color: ed.cText }
            MouseArea { id: shut; anchors.fill: parent; anchors.margins: -8; onClicked: ed.sheet = 0 }
        }
        // segmented tabs
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 22
            width: 267; height: 36; radius: 18
            color: ed.cSurface
            Rectangle {
                x: 3 + ed.tab * 87; y: 3
                width: 87; height: 30; radius: 15
                color: ed.cAccent
                Behavior on x { NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
            }
            Row {
                x: 3
                Repeater {
                    model: ["Clock", "Font", "Colour"]
                    Item {
                        required property string modelData
                        required property int index
                        width: 87; height: 36
                        Label { anchors.centerIn: parent; text: parent.modelData; color: ed.tab === parent.index ? ed.cOnAccent : ed.cMuted; font { pixelSize: 13; weight: Font.DemiBold } }
                        MouseArea { anchors.fill: parent; onClicked: ed.tab = parent.index }
                    }
                }
            }
        }

        // clock styles
        Column {
            x: 16; y: 76
            width: parent.width - 16
            spacing: 8
            visible: ed.tab === 0
            Header { text: "STYLE" }
            ListView {
                id: styleList
                SideScroll { list: styleList }
                width: parent.width
                height: Math.min(190, panel.height - 180)
                orientation: ListView.Horizontal
                spacing: 10
                clip: true
                model: ["none", "classic", "rhombus", "poster", "tall", "corner", "stack"]
                delegate: Rectangle {
                    id: style
                    required property string modelData
                    width: 92; height: ListView.view.height; radius: 14
                    color: ed.cCard
                    // the real face, shrunk, so the tile shows what you get
                    clip: true
                    LockFace {
                        // laid out like a phone whatever the screen, so it stays readable
                        width: 360
                        height: width * style.height / style.width
                        scale: style.width / width
                        transformOrigin: Item.TopLeft
                        bare: true
                        ink: ed.cText
                        now: ed.now
                        look: ({ wall: 0, clock: style.modelData, font: ed.draft.font, size: 1, hour: ed.cText, minute: ed.cText, colon: ed.cText, date: ed.cText, effect: 0 })
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: "transparent"
                        border { width: ed.draft.clock === style.modelData ? 2 : 1; color: ed.draft.clock === style.modelData ? ed.cAccent : ed.cBorder }
                    }
                    Label { anchors.centerIn: parent; visible: style.modelData === "none"; text: "No clock"; color: ed.cMuted; font.pixelSize: 11 }
                    MouseArea { anchors.fill: parent; onClicked: ed.set("clock", style.modelData) }
                }
            }
            Header { text: "POSITION · drag the clock to move it freely" }
            Row {
                spacing: 8
                Repeater {
                    model: ["Center ↔", "Center ↕", "Reset"]
                    Pill {
                        required property string modelData
                        required property int index
                        width: (panel.width - 32 - 16) / 3; height: 36
                        text: modelData
                        color: ed.cSurface
                        ink: ed.cText
                        onHit: index === 0 ? ed.place(0.5, ed.draft.posY)
                            : index === 1 ? ed.place(ed.draft.posX, 0.5) : ed.place(undefined, undefined)
                    }
                }
            }
        }

        // font, size, colours: grouped cards
        Column {
            x: 16; y: 70
            width: parent.width - 32
            spacing: panel.height < 440 ? 4 : 10
            visible: ed.tab === 1
            Header { text: "CLOCK FONTS" }
            FontRow { model: ClockFonts.all }
            Header { text: "YOUR FONTS"; visible: mine.count > 0 }
            FontRow { id: mine; visible: count > 0; model: ClockFonts.installed(Qt.fontFamilies()) }
            Header { text: "SIZE" }
            // VamoraUI slider: 26 px pill, knob with a 3 px accent border
            Rectangle {
                id: track
                width: parent.width; height: 26; radius: 13
                color: ed.cHover
                readonly property real value: (ed.draft.size - 0.7) / 0.5
                Rectangle { width: 26 + (parent.width - 26) * track.value; height: 26; radius: 13; color: ed.fill }
                Rectangle { x: (parent.width - 26) * track.value; width: 26; height: 26; radius: 13; color: "white"; border { width: 3; color: ed.fill } }
                MouseArea {
                    anchors { fill: parent; margins: -8 }
                    preventStealing: true
                    function pick(x) { ed.set("size", 0.7 + 0.5 * Math.max(0, Math.min(1, (x - 21) / (track.width - 26)))) }
                    onPressed: mouse => pick(mouse.x)
                    onPositionChanged: mouse => pick(mouse.x)
                }
            }
        }

        // colours: suggestions from the wallpaper, then one row per part
        Column {
            x: 16; y: 70
            width: parent.width - 32
            spacing: panel.height < 440 ? 4 : 8
            visible: ed.tab === 2
            Header { text: "SUGGESTED FOR THIS WALLPAPER" }
            Row {
                spacing: 8
                Repeater {
                    model: ed.palettes
                    Rectangle {
                        id: chip
                        required property var modelData
                        width: (panel.width - 32 - 24) / 4; height: 46; radius: 14
                        color: ed.cCard
                        border { width: 1; color: ed.cBorder }
                        Row {
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 7
                            spacing: -4
                            Repeater {
                                model: [chip.modelData.hour, chip.modelData.colon, chip.modelData.minute]
                                Rectangle { required property color modelData; width: 16; height: 16; radius: 8; color: modelData; border { width: 1; color: "#40808080" } }
                            }
                        }
                        Label { anchors.horizontalCenter: parent.horizontalCenter; y: 27; text: chip.modelData.name; color: ed.cText; font.pixelSize: 11 }
                        MouseArea { anchors.fill: parent; onClicked: ed.paint(chip.modelData) }
                    }
                }
            }
            Rectangle {
                width: parent.width
                height: parts.height
                radius: 14
                color: ed.cCard
                border { width: 1; color: ed.cBorder }
                Column {
                    id: parts
                    width: parent.width
                    Repeater {
                        model: [{ name: "Hours", key: "hour" }, { name: "Colon", key: "colon" },
                                { name: "Minutes", key: "minute" }, { name: "Date", key: "date" }]
                        Item {
                            id: colours
                            required property var modelData
                            required property int index
                            width: parent.width; height: panel.height < 440 ? 36 : 44
                            Rectangle { visible: colours.index > 0; x: 16; width: parent.width - 16; height: 1; color: ed.cBorder }
                            Label { x: 16; anchors.verticalCenter: parent.verticalCenter; text: colours.modelData.name; color: ed.cText }
                            ListView {
                                id: dots
                                SideScroll { list: dots }
                                x: 84; width: parent.width - 92; height: 30
                                anchors.verticalCenter: parent.verticalCenter
                                orientation: ListView.Horizontal
                                spacing: 6
                                clip: true
                                model: ed.swatches
                                delegate: Rectangle {
                                    required property string modelData
                                    width: 30; height: 30; radius: 15
                                    color: "transparent"
                                    border { width: ed.draft[colours.modelData.key] === modelData ? 2 : 0; color: ed.cAccent }
                                    Rectangle { anchors { fill: parent; margins: 4 } radius: width / 2; color: parent.modelData; border { width: 1; color: "#30000000" } }
                                    MouseArea { anchors.fill: parent; onClicked: ed.set(colours.modelData.key, parent.modelData) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ── discard? ──
    Rectangle {
        anchors.fill: parent
        color: "black"
        opacity: ed.asking ? 0.4 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 130 } }
        MouseArea { anchors.fill: parent; onClicked: ed.asking = false }
    }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 320)
        height: 128
        radius: 24
        color: ed.cBg
        border { width: 1; color: ed.cBorder }
        scale: ed.asking ? 1 : 0.88
        opacity: ed.asking ? 1 : 0
        visible: opacity > 0
        Behavior on scale { NumberAnimation { duration: ed.asking ? 160 : 100; easing.type: ed.asking ? Easing.OutBack : Easing.InQuad } }
        Behavior on opacity { NumberAnimation { duration: ed.asking ? 130 : 100 } }
        MouseArea { anchors.fill: parent }
        Label { anchors.horizontalCenter: parent.horizontalCenter; y: 26; text: "Discard changes?"; color: ed.cText; font { pixelSize: 15; weight: Font.DemiBold } }
        Row {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 }
            spacing: 8
            Pill { width: (Math.min(ed.width - 48, 320) - 48) / 2; height: 36; text: "Cancel"; color: ed.cSurface; ink: ed.cText; onHit: ed.asking = false }
            Pill { width: (Math.min(ed.width - 48, 320) - 48) / 2; height: 36; text: "Discard"; color: ed.cSurface; ink: "#ef4444"; onHit: { ed.asking = false; ed.changed = false; ed.editing = 0 } }
        }
    }

    Spinner { anchors.centerIn: parent; text: ed.creating ? "Saving…" : "Applying…"; opacity: ed.busy ? 1 : 0 }
    Pill {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: ed.height * 0.14 }
        height: 34
        text: ed.note
        color: ed.cCard
        ink: ed.cText
        border { width: 1; color: ed.cBorder }
        opacity: ed.note && !ed.sheet ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 160 } }
    }

    component Label: Text {
        color: "white"
        font { family: "Instrument Sans"; pixelSize: 14 }
    }

    component SideScroll: WheelHandler {
        property ListView list
        target: null
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
        onWheel: wheel => {
            const a = wheel.angleDelta, p = wheel.pixelDelta
            const d = p.x || p.y ? p.x || p.y : (a.x || a.y) * 0.7
            const max = Math.max(0, list.contentWidth - list.width)
            list.contentX = list.originX + Math.max(0, Math.min(max, list.contentX - list.originX - d))
        }
    }

    component Pill: Rectangle {
        property string text
        property color ink: "white"
        signal hit()
        width: Math.max(80, label.implicitWidth + 28)
        height: 30
        radius: height / 2
        color: "#444446"
        scale: area.pressed ? 0.95 : over.hovered ? 1.05 : 1
        Behavior on scale { NumberAnimation { duration: 100 } }
        HoverHandler { id: over; cursorShape: Qt.PointingHandCursor }
        Label { id: label; anchors.centerIn: parent; text: parent.text; color: parent.ink; font.pixelSize: 12 }
        MouseArea { id: area; anchors.fill: parent; anchors.margins: -6; onClicked: parent.hit() }
    }

    component FontRow: ListView {
        width: parent.width
        height: 48
        orientation: ListView.Horizontal
        spacing: 8
        id: fonts
        clip: true
        SideScroll { list: fonts }
        // open on the chosen font
        onVisibleChanged: if (visible) positionViewAtIndex(Math.max(0, model.indexOf(ed.draft.font)), ListView.Center)
        delegate: Rectangle {
            id: tile
            required property string modelData
            width: (panel.width - 32 - 24) / 4; height: 48; radius: 14
            color: ed.cCard
            clip: true
            border { width: ed.draft.font === modelData ? 2 : 1; color: ed.draft.font === modelData ? ed.cAccent : ed.cBorder }
            Text { anchors.horizontalCenter: parent.horizontalCenter; y: 2; text: "35"; color: ed.cText; font { family: tile.modelData; pixelSize: 20 } }
            Text {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 4 }
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: tile.modelData.replace("Vamora Clock ", "")
                color: ed.cMuted
                font { family: "Instrument Sans"; pixelSize: 11 }
            }
            MouseArea { anchors.fill: parent; onClicked: ed.set("font", tile.modelData) }
        }
    }

    component Header: Text {
        color: ed.cMuted
        font { family: "Instrument Sans"; pixelSize: 11; weight: Font.DemiBold; letterSpacing: 1.1 }
    }

    // lucide icon in any colour
    component Icon: Item {
        property string name
        property int size: 20
        property color color
        width: size
        height: size
        Image { id: svg; anchors.fill: parent; source: "icons/" + parent.name + ".svg"; sourceSize: Qt.size(parent.size * 3, parent.size * 3); visible: false }
        ColorOverlay { anchors.fill: svg; source: svg; color: parent.color }
    }

    component Action: Column {
        property string icon
        property string text
        property bool on: false
        signal hit()
        spacing: 6
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 48; height: 48; radius: 24
            color: parent.on ? ed.sText : tile.pressed || point.hovered ? ed.sHover : ed.sSurface
            HoverHandler { id: point; cursorShape: Qt.PointingHandCursor }
            border { width: parent.on ? 0 : 1; color: ed.sHover }
            Behavior on color { ColorAnimation { duration: 120 } }
            Icon { anchors.centerIn: parent; name: parent.parent.icon; color: parent.parent.on ? ed.sBg : ed.sText }
            MouseArea { id: tile; anchors.fill: parent; anchors.margins: -6; onClicked: parent.parent.hit() }
        }
        Label { anchors.horizontalCenter: parent.horizontalCenter; text: parent.text; color: ed.sMuted; font.pixelSize: 11 }
    }

    component Spinner: Rectangle {
        property string text
        width: 184
        height: 100
        radius: 14
        color: ed.cCard
        border { width: 1; color: ed.cBorder }
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: 130 } }
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 18
            width: 20; height: 20; radius: 10
            color: "transparent"
            border { width: 2; color: ed.cHover }
            Rectangle { x: 7; y: -2; width: 6; height: 6; radius: 3; color: ed.cAccent }
            RotationAnimation on rotation { from: 0; to: 360; duration: 900; loops: Animation.Infinite; running: parent.parent.visible }
        }
        Label {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 50 }
            width: parent.width - 20
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            text: parent.text
            color: ed.cText
            font.pixelSize: 12
        }
    }

    // A whole screen, shrunk to scale `s` with round corners, centred on cx, cy.
    component Card: Item {
        id: shell
        default property alias extra: over.data
        property real s: 0.55
        property real cx
        property real cy
        property var look
        property alias outlines: face.outlines
        property alias clockShown: face.clockShown
        property alias picture: face.picture
        property bool soft: false
        signal picked()
        signal moved(real x, real y)
        x: cx - width / 2
        y: cy - height / 2
        width: ed.width * s
        height: ed.height * s

        Item {
            anchors.fill: parent
            layer.enabled: true
            layer.smooth: true
            layer.effect: OpacityMask {
                maskSource: Rectangle { width: shell.width; height: shell.height; radius: Math.min(26, 26 * (1 - shell.s) / 0.3) }
            }
            LockFace {
                id: face
                width: ed.width
                height: ed.height
                scale: shell.s
                transformOrigin: Item.TopLeft
                look: shell.look
                wallpaper: ed.wallpaper
                now: ed.now
                layer.enabled: shell.soft
                layer.effect: FastBlur { radius: 48 }
                onPicked: shell.picked()
                onMoved: (x, y) => shell.moved(x, y)
            }
        }
        Rectangle {
            anchors.fill: parent
            radius: Math.min(26, 26 * (1 - shell.s) / 0.3)
            color: "transparent"
            border { width: shell.s < 0.99 ? 1 : 0; color: ed.sHover }
        }
        Item { id: over; anchors.fill: parent }
    }
}
