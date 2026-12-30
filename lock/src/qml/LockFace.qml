import QtQuick

// Wallpaper, date and clock of one lock screen style. The lock screen and the
// editor's previews both draw this, so what you pick is what you get.
// Dummy until there is a wallpaper system: wallpaper 0 is the real one, the
// rest are painted here.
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
    readonly property var walls: [
        [], ["#8fd3f4", "#d7e7ee", "#1350c8", "#35c6f4"], ["#f6b8c8", "#c9d4e8", "#d61f4c", "#8b5cf6"],
        ["#f7d794", "#b8c7e0", "#f39c12", "#c0392b"], ["#1f5f5b", "#0b2326", "#2e8b7f", "#f3c9a5"],
        ["#312e81", "#0f0c29", "#7c3aed", "#22d3ee"]
    ]
    readonly property var paint: walls[look.wall]
    readonly property string family: fonts[look.font]

    clip: true

    Image {
        anchors.fill: parent
        visible: !face.bare && face.look.wall === 0
        source: face.wallpaper
        sourceSize.width: 1080
        fillMode: Image.PreserveAspectCrop
    }
    Rectangle {
        anchors.fill: parent
        visible: !face.bare && face.look.wall > 0
        gradient: Gradient {
            GradientStop { position: 0; color: face.paint[0] || "black" }
            GradientStop { position: 1; color: face.paint[1] || "black" }
        }
        Repeater {
            model: [[-0.25, 0.22, 1.1, 2], [0.3, 0.42, 1.0, 3], [-0.1, 0.66, 1.2, 2]]
            Rectangle {
                required property var modelData
                x: face.width * modelData[0]
                y: face.height * modelData[1]
                width: face.width * modelData[2]
                height: width * 0.82
                radius: width / 2
                rotation: -24
                gradient: Gradient {
                    GradientStop { position: 0; color: face.paint[modelData[3]] || "black" }
                    GradientStop { position: 1; color: face.paint[5 - modelData[3]] || "black" }
                }
            }
        }
    }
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
