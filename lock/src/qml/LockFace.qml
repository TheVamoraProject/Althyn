import QtQuick
import QtQuick.Effects

// Wallpaper, date and clock of one lock screen style. The lock screen and the
// editor's previews both draw this, so what you pick is what you get.
// `wallpaper` is the desktop one: "url\ntint\nshade" from althyn-wp.
Item {
    id: face
    property var look: ({ wall: 0, clock: "classic", font: 0, size: 1, hour: "#ffffff", minute: "#ffffff", effect: 0 })
    property string wallpaper
    property date now: new Date()
    property bool clockShown: true
    property bool outlines: false
    property bool bare: false      // only date and clock, no wallpaper
    property color ink: "white"      // the date
    signal picked()

    readonly property var fonts: ["Instrument Sans", "DejaVu Serif", "DejaVu Sans Mono", "DejaVu Sans"]
    // 0 is the system wallpaper; the rest are branding/wallpapers/lock-*.jpg
    readonly property var walls: ["", "sky", "rose", "amber", "forest", "night"]
    readonly property var desk: wallpaper.split("\n")
    readonly property string tint: look.wall === 0 && desk.length > 1 ? desk[1] : ""
    readonly property real shade: look.wall === 0 && desk.length > 2 ? Number(desk[2]) || 0 : 0
    property color accentShade: "transparent"
    readonly property string picture: look.wall === 0 ? desk[0]
        : "file:///etc/VamoraSys/wallpapers/lock-" + walls[look.wall] + (width < height ? "-mobile" : "") + ".jpg"
    readonly property string family: fonts[look.font]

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
    Column {
        id: block
        readonly property bool corner: face.look.clock === "corner"
        readonly property bool split: face.look.clock === "tall" || face.look.clock === "stack"
        visible: face.clockShown
        x: corner ? 28 : (face.width - width) / 2
        y: face.height * (split || corner ? 0.1 : 0.14)
        spacing: 4

        Item {
            width: date.implicitWidth + 24
            height: date.implicitHeight + 6
            anchors.horizontalCenter: block.corner ? undefined : parent.horizontalCenter
            Outline { }
            Text {
                id: date
                anchors.centerIn: parent
                text: Qt.formatDate(face.now, "dddd, d MMMM")
                color: face.ink
                font { family: face.family; pixelSize: 19 }
            }
        }
        Item {
            id: clock
            readonly property real px: (face.look.clock === "tall" ? 112 : face.look.clock === "stack" ? 92
                : face.look.clock === "corner" ? 64 : 96) * face.look.size
            // tall digits are stretched, so reserve the stretched height
            readonly property real stretch: face.look.clock === "tall" ? 1.6 : 1
            width: digits.implicitWidth + 24
            height: digits.implicitHeight * stretch
            anchors.horizontalCenter: block.corner ? undefined : parent.horizontalCenter
            Outline { }
            Grid {
                id: digits
                anchors.centerIn: parent
                columns: block.split ? 1 : 3
                rowSpacing: -clock.px * 0.3
                horizontalItemAlignment: Grid.AlignHCenter
                transform: Scale { origin.y: digits.height / 2; yScale: clock.stretch }
                Digits { text: Qt.formatTime(face.now, "hh"); color: face.look.hour }
                Digits { visible: !block.split; text: ":"; color: face.look.hour }
                Digits { text: Qt.formatTime(face.now, "mm"); color: face.look.minute }
            }
        }
    }

    component Digits: Text {
        font { family: face.family; pixelSize: clock.px; weight: Font.DemiBold }
    }
    component Outline: Rectangle {
        anchors.fill: parent
        visible: face.outlines
        radius: 16
        color: "#14ffffff"
        border { width: 2; color: "#a0ffffff" }
        MouseArea { anchors.fill: parent; enabled: face.outlines; onClicked: face.picked() }
    }
}
