import QtQuick
import QtQuick.Effects
import "ClockFonts.js" as ClockFonts

// Wallpaper, date and clock of one lock screen style. The lock screen and the
// editor's previews both draw this, so what you pick is what you get.
// `wallpaper` is the desktop one: "url\ntint\nshade" from althyn-wp.
Item {
    id: face
    property var look: ({ wall: 0, clock: "classic", font: "Instrument Sans", size: 1, hour: "#ffffff", minute: "#ffffff", effect: 0 })
    property string wallpaper
    property date now: new Date()
    property bool clockShown: true
    property bool outlines: false
    property bool bare: false      // only date and clock, no wallpaper
    property color ink: "white"      // the date
    signal picked()
    // dragged in the editor: where the clock's centre goes, as screen fractions
    signal moved(real x, real y)

    readonly property var desk: wallpaper.split("\n")
    readonly property string tint: look.wall === 0 && desk.length > 1 ? desk[1] : ""
    readonly property real shade: look.wall === 0 && desk.length > 2 ? Number(desk[2]) || 0 : 0
    property color accentShade: "transparent"
    readonly property string wall: ClockFonts.walls[look.wall] || ""
    readonly property string picture: look.wall === 0 ? desk[0]
        : "file:///etc/VamoraSys/wallpapers/" + wall
          + (width < height && wall.indexOf("lock-") === 0 ? "-mobile" : "") + ".jpg"
    readonly property string family: look.font || "Instrument Sans"
    readonly property bool clockFont: family.indexOf("Vamora Clock") === 0

    clip: true

    Image {
        anchors.fill: parent
        visible: !face.bare
        source: face.bare ? "" : face.picture
        sourceSize.width: 1920
        fillMode: Image.PreserveAspectCrop
        layer.enabled: face.tint !== ""
        layer.effect: MultiEffect {
            colorization: 1.0
            colorizationColor: face.tint
        }
    }
    Rectangle { anchors.fill: parent; visible: !face.bare && face.shade > 0; color: face.accentShade; opacity: face.shade }
    Rectangle { anchors.fill: parent; visible: !face.bare; color: "black"; opacity: face.look.effect === 1 ? 0.45 : 0.2 }
    Rectangle { anchors.fill: parent; visible: !face.bare && face.look.effect === 2; color: "#38ffffff" }

    // ── date and clock ──
    readonly property bool showClock: look.showClock !== false
    readonly property bool showDate: look.showDate !== false
    readonly property color hourInk: look.hour || "#ffffff"
    readonly property color minuteInk: look.minute || "#ffffff"
    readonly property color colonInk: look.colon || hourInk
    readonly property color dateInk: look.date || face.ink
    readonly property string dateText: Qt.formatDate(now, ClockFonts.dateFormat(look.dateFormat))
    readonly property string style: look.clock
    // many clock fonts only have digits
    readonly property string textFamily: clockFont ? "Instrument Sans" : family

    // guides while the clock sits on a centre line
    Rectangle { visible: face.outlines && face.look.posX === 0.5; x: parent.width / 2 - 1; width: 2; height: parent.height; color: "#80ffffff" }
    Rectangle { visible: face.outlines && face.look.posY === 0.5; y: parent.height / 2 - 1; height: 2; width: parent.width; color: "#80ffffff" }
    // top-left date of the rhombus face
    Text {
        visible: face.clockShown && face.showDate && face.style === "rhombus"
        x: 28
        y: face.height * 0.08
        text: face.dateText
        color: face.dateInk
        font { family: face.textFamily; pixelSize: 16 }
    }
    Column {
        id: block
        readonly property bool corner: face.style === "corner" || face.style === "poster"
        readonly property bool split: face.style === "tall" || face.style === "stack"
        visible: face.clockShown && face.style !== "none"
        // look.posX / posY: the block's centre; unset = the style's own place
        function place(centre, size, room) { return Math.max(0, Math.min(room - size, centre * room - size / 2)) }
        x: face.look.posX !== undefined ? place(face.look.posX, width, face.width)
            : corner ? 28 : (face.width - width) / 2
        y: face.look.posY !== undefined ? place(face.look.posY, height, face.height)
            : face.height * (face.style === "rhombus" ? 0.14 : split || corner ? 0.1 : 0.14)
        spacing: 4

        Item {
            visible: face.showDate && face.style !== "rhombus" && face.style !== "poster"
            width: date.implicitWidth + 24
            height: date.implicitHeight + 6
            anchors.horizontalCenter: block.corner ? undefined : parent.horizontalCenter
            Outline { }
            Text {
                id: date
                anchors.centerIn: parent
                text: face.dateText
                color: face.dateInk
                font { family: face.textFamily; pixelSize: 19 }
            }
        }
        Item {
            id: clock
            visible: face.showClock
            readonly property real base: (face.style === "tall" ? 112 : face.style === "stack" ? 92
                : face.style === "corner" ? 64 : face.style === "poster" ? 84
                : face.style === "rhombus" ? 138 : 96) * (face.look.size || 1)
            readonly property real px: base
            readonly property bool rhombus: face.style === "rhombus"
            // Tall clock fonts draw outside their line box: measure the digits
            // so they neither cover the date nor each other.
            TextMetrics { id: ink; font { family: face.family; pixelSize: clock.px; weight: Font.Normal } text: "0" }
            FontMetrics { id: line; font: ink.font }
            readonly property real inkTop: line.ascent + ink.tightBoundingRect.y
            readonly property real inkHeight: ink.tightBoundingRect.height
            readonly property real over: face.clockFont ? Math.max(0, -inkTop) : 0
            readonly property real under: face.clockFont ? Math.max(0, inkTop + inkHeight - line.height) : 0
            readonly property real tall: rhombus ? diamond.height : digits.implicitHeight + over + under
            readonly property real wide: rhombus ? diamond.width : digits.implicitWidth
            // wide faces shrink to stay on the screen
            readonly property real fit: Math.min(1, (face.width - 56) / Math.max(1, wide),
                face.height * 0.62 / Math.max(1, tall * stretch))
            // tall digits are stretched, so reserve the stretched height
            readonly property real stretch: face.style === "tall" ? 1.6 : 1
            width: wide * fit + 24
            height: tall * fit * stretch
            anchors.horizontalCenter: block.corner ? undefined : parent.horizontalCenter
            Outline { }
            Grid {
                id: digits
                visible: !clock.rhombus
                anchors.centerIn: parent
                anchors.verticalCenterOffset: (clock.over - clock.under) / 2 * clock.fit * clock.stretch
                columns: block.split ? 1 : 3
                rowSpacing: face.clockFont ? clock.inkHeight + clock.px * 0.12 - line.height : -clock.px * 0.3
                horizontalItemAlignment: Grid.AlignHCenter
                transform: Scale { origin.x: digits.width / 2; origin.y: digits.height / 2; xScale: clock.fit; yScale: clock.fit * clock.stretch }
                Digits { text: Qt.formatTime(face.now, "hh"); color: face.hourInk }
                Digits {
                    visible: !block.split; text: ":"; color: face.colonInk
                    font.family: ClockFonts.noColon(face.family) ? "Instrument Sans" : face.family
                    font.pixelSize: ClockFonts.noColon(face.family) ? clock.base * 0.8 : clock.px
                }
                Digits { text: Qt.formatTime(face.now, "mm"); color: face.minuteInk }
            }
            // four digits in a diamond, the colon's dots in the middle
            Item {
                id: diamond
                visible: clock.rhombus
                anchors.centerIn: parent
                scale: clock.fit
                readonly property real u: clock.inkHeight
                width: Math.max(u * 2.1, ink.tightBoundingRect.width * 3.4)
                height: u * 3.15
                readonly property string time: Qt.formatTime(face.now, "hhmm")
                Spot { text: diamond.time.charAt(0); color: face.hourInk; cx: 0.46; cy: 0.5 }
                Spot { text: diamond.time.charAt(1); color: face.hourInk; cx: 0.76; cy: 1.38 }
                Spot { text: diamond.time.charAt(2); color: face.minuteInk; cx: 0.24; cy: 1.77 }
                Spot { text: diamond.time.charAt(3); color: face.minuteInk; cx: 0.54; cy: 2.65 }
                Repeater {
                    model: [1.4, 1.75]
                    Rectangle {
                        required property real modelData
                        width: diamond.u * 0.17
                        height: width
                        radius: width / 2
                        color: face.colonInk
                        x: diamond.width * 0.5 - width / 2
                        y: diamond.u * modelData - height / 2
                    }
                }
            }
        }
        // big month and day under the time
        Row {
            visible: face.showDate && face.style === "poster"
            spacing: 6
            Text {
                readonly property bool custom: (face.look.dateFormat || "default") !== "default"
                text: custom ? face.dateText : Qt.formatDate(face.now, "MMM/dd").toUpperCase()
                color: face.dateInk
                font { family: face.textFamily; pixelSize: custom ? 40 : 56 * (face.look.size || 1); weight: Font.DemiBold }
                fontSizeMode: Text.HorizontalFit
                width: Math.min(implicitWidth, face.width - 100)
            }
            Text {
                y: 10
                text: Qt.formatDate(face.now, "ddd").toUpperCase()
                color: face.dateInk
                opacity: 0.8
                font { family: face.textFamily; pixelSize: 16 }
            }
        }
    }

    // one digit centred by its ink on (cx of the width, cy in digit heights)
    component Spot: Digits {
        property real cx
        property real cy
        x: diamond.width * cx - width / 2
        y: diamond.u * cy - (clock.inkTop + clock.inkHeight / 2)
    }
    component Digits: Text {
        // clock fonts have their own weight: asking for more would fake-bold them
        font { family: face.family; pixelSize: clock.px; weight: face.clockFont ? Font.Normal : Font.DemiBold }
        // the default distance-field renderer mangles some of these glyphs
        renderType: Text.CurveRendering
    }
    component Outline: Rectangle {
        anchors.fill: parent
        visible: face.outlines
        radius: 16
        color: "#14ffffff"
        border { width: 2; color: "#a0ffffff" }
        // tap to restyle, drag to move
        MouseArea {
            anchors.fill: parent
            enabled: face.outlines
            preventStealing: true
            property point from
            property point centre
            property bool dragged: false
            onPressed: mouse => {
                from = mapToItem(face, mouse.x, mouse.y)
                centre = Qt.point(block.x + block.width / 2, block.y + block.height / 2)
                dragged = false
            }
            onPositionChanged: mouse => {
                const at = mapToItem(face, mouse.x, mouse.y)
                const dx = at.x - from.x, dy = at.y - from.y
                if (!dragged && Math.abs(dx) + Math.abs(dy) < 12) return
                dragged = true
                // snap to the middle
                let x = (centre.x + dx) / face.width, y = (centre.y + dy) / face.height
                if (Math.abs(x - 0.5) < 0.025) x = 0.5
                if (Math.abs(y - 0.5) < 0.02) y = 0.5
                face.moved(Math.max(0, Math.min(1, x)), Math.max(0, Math.min(1, y)))
            }
            onReleased: if (!dragged) face.picked()
        }
    }
}
