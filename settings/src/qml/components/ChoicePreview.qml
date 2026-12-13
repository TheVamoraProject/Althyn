import QtQuick
import Qt5Compat.GraphicalEffects

// Small cartoon for one option of a picker (not a real capture).
// kind: panel | battery | iconstyle | unlock | wm      value: the option's value
Item {
    id: root
    property string kind: ""
    property string value: ""
    property bool dark: true
    property color accent: "#2563eb"
    property bool running: true
    implicitWidth: 140
    implicitHeight: 84

    readonly property color ink: dark ? "#f4f4f5" : "#1b1d22"
    readonly property color paper: dark ? "#27272a" : "#ffffff"

    // the light / dark wallpaper image (assets/wallpaper-*.jpg), rounded
    Item {
        id: backdrop
        anchors.fill: parent
        visible: root.kind === "panel" || root.kind === "battery" || root.kind === "unlock"
        layer.enabled: visible
        layer.effect: OpacityMask { maskSource: Rectangle { width: backdrop.width; height: backdrop.height; radius: 8 } }
        Image {
            anchors.fill: parent
            source: "qrc:/assets/wallpaper-" + (root.dark ? "dark" : "light") + ".jpg"
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
        }
    }

    // ---- panel background styles (centred; blur / accent blur the wallpaper behind) ----
    Item {
        anchors.fill: parent; visible: root.kind === "panel"
        Item {
            id: bar
            width: parent.width - 20; height: 38
            anchors.centerIn: parent
            property real radius: 9
            readonly property bool frosted: root.value === "blur" || root.value === "accent"
            // blurred copy of the wallpaper under the panel
            Item {
                anchors.fill: parent; visible: bar.frosted
                layer.enabled: visible
                layer.effect: OpacityMask { maskSource: Rectangle { width: bar.width; height: bar.height; radius: bar.radius } }
                Image {
                    x: -bar.x; y: -bar.y; width: root.width; height: root.height
                    source: "qrc:/assets/wallpaper-" + (root.dark ? "dark" : "light") + ".jpg"
                    fillMode: Image.PreserveAspectCrop
                    layer.enabled: bar.frosted
                    layer.effect: FastBlur { radius: 28 }
                }
            }
            Rectangle {
                anchors.fill: parent; radius: bar.radius
                color: root.value === "normal" ? root.paper
                     : root.value === "blur" ? Qt.rgba(1, 1, 1, root.dark ? 0.12 : 0.35)
                     : root.value === "tint" ? Qt.rgba(root.dark ? 0.1 : 0.95, root.dark ? 0.1 : 0.95, root.dark ? 0.12 : 0.97, 0.72)
                     : Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.55)
                border.width: 1; border.color: Qt.rgba(1, 1, 1, 0.25)
                Row {
                    anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
                    spacing: 5
                    Repeater { model: 3; Rectangle { width: 16; height: 16; radius: 5; color: root.value === "accent" ? "#ffffff" : root.accent; opacity: 0.85 - index * 0.2 } }
                }
            }
        }
    }

    // ---- battery styles ----
    Item {
        anchors.fill: parent; visible: root.kind === "battery"
        Rectangle {
            x: 10; y: 10; width: parent.width - 20; height: 30; radius: 8
            color: Qt.rgba(0, 0, 0, root.dark ? 0.35 : 0.15)
            Row {
                anchors.centerIn: parent; spacing: 4
                Text { visible: root.value === "1"; text: "87%"; color: "white"; font.pixelSize: 11; anchors.verticalCenter: parent.verticalCenter }
                Rectangle {
                    width: 26; height: 13; radius: 4; color: "transparent"; border.width: 1.5; border.color: "white"
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle { x: 2; y: 2; width: 17; height: 9; radius: 2; color: "#34d399" }
                    Text { visible: root.value === "2"; anchors.centerIn: parent; text: "87"; font { pixelSize: 8; bold: true } color: "#0f172a" }
                    Rectangle { x: parent.width + 1; y: 3.5; width: 2; height: 6; radius: 1; color: "white" }
                }
            }
        }
    }

    // ---- icon styles (normal / light / dark / single colour) ----
    Item {
        anchors.fill: parent; visible: root.kind === "iconstyle"
        Rectangle { anchors.fill: parent; radius: 8; color: root.dark ? "#18181b" : "#f4f4f5" }
        Row {
            anchors.centerIn: parent; spacing: 8
            Repeater {
                model: ["#ef4444", "#3b82f6", "#22c55e"]
                Rectangle {
                    required property string modelData
                    width: 30; height: 30; radius: 9
                    color: root.value === "normal" ? modelData
                         : root.value === "light" ? "#f4f4f5"
                         : root.value === "dark" ? "#27272a"
                         : root.accent
                    border.width: root.value === "light" ? 1 : 0; border.color: "#d4d4d8"
                    Rectangle {
                        anchors.centerIn: parent; width: 12; height: 12; radius: 3
                        color: root.value === "normal" ? "#ffffff"
                             : root.value === "light" ? modelData
                             : root.value === "dark" ? modelData : "#ffffff"
                    }
                }
            }
        }
    }

    // ---- unlock animations: the motion table of common/src/shell.rs (docs/ANIMATIONS.md),
    // replayed 6x slower so the differences can be seen ----
    Item {
        id: unlock
        anchors.fill: parent; visible: root.kind === "unlock"; clip: true
        readonly property int n: parseInt(root.value) || 1
        // scale, rise (x height), ms, back, overshoot, fadeMs, staggerMs, delayMs, dockScale, dockRise, dockDelayMs, wave
        readonly property var tbl: ({
            1: [1.7, 0,    180, false, 0,   130, 20, 100, 1.0,  0.031, 0,   false],
            2: [1.7, 0,    290, true,  0.7, 130, 45, 0,   1.0,  0.03,  200, false],
            3: [1.7, 0,    340, false, 0,   200, 40, 0,   1.0,  0.035, 230, false],
            4: [1.33, 0.09, 300, true, 1.2, 80,  0,  0,   1.0,  0.02,  100, false],
            5: [0.85, 0,   170, false, 0,   60,  0,  0,   0.85, 0.0,   0,   false],
            6: [1.0, 0.05, 420, false, 0,   260, 45, 0,   1.0,  0.05,  350, true]
        })
        readonly property var sp: tbl[n] || tbl[1]
        readonly property real slow: 6
        property real t: 0                       // ms of replay time
        SequentialAnimation on t {
            running: root.running && root.kind === "unlock"; loops: Animation.Infinite
            NumberAnimation { from: 0; to: 800 * unlock.slow; duration: 2400 }
            PauseAnimation { duration: 800 }
        }
        function ease(p, back, os) {
            p = Math.max(0, Math.min(1, p))
            return back ? 1 + (os + 1) * Math.pow(p - 1, 3) + os * Math.pow(p - 1, 2) : 1 - Math.pow(1 - p, 3)
        }
        // icons (4 x 3 grid), scaled about the screen centre
        Repeater {
            model: 12
            Rectangle {
                id: ic
                required property int index
                readonly property int cx: index % 4
                readonly property int cy: Math.floor(index / 4)
                readonly property real dist: unlock.sp[11] ? cx + cy * 0.5
                    : Math.sqrt(Math.pow(cx - 1.5, 2) + Math.pow(cy - 1, 2))
                readonly property real start: unlock.sp[7] + unlock.sp[6] * dist
                readonly property real tm: unlock.t / unlock.slow
                readonly property real prog: unlock.ease((tm - start) / unlock.sp[2], unlock.sp[3], unlock.sp[4])
                readonly property real fade: Math.max(0, Math.min(1, (tm - start) / unlock.sp[5]))
                readonly property real bx: 22 + cx * ((unlock.width - 44) / 3.0) - width / 2 + 0
                readonly property real by: 12 + cy * 17
                width: 14; height: 14; radius: 4
                color: root.accent
                readonly property real k: unlock.sp[0] + (1 - unlock.sp[0]) * prog
                x: (unlock.width / 2) + (bx - unlock.width / 2) * k + 0
                y: (unlock.height / 2) + (by - unlock.height / 2) * k + unlock.sp[1] * unlock.height * (1 - prog)
                scale: k
                opacity: fade
            }
        }
        // dock
        Rectangle {
            id: dockBar
            readonly property real dprog: unlock.ease((unlock.t / unlock.slow - unlock.sp[10]) / 300, false, 0)
            readonly property real dk: unlock.sp[8] + (1 - unlock.sp[8]) * dprog
            width: 62; height: 16; radius: 8
            x: (unlock.width - width) / 2
            y: unlock.height - height - 4 + unlock.sp[9] * unlock.height * (1 - dprog) * 2.2
            scale: dk
            opacity: Math.max(0, Math.min(1, dprog * 2))
            color: Qt.rgba(0, 0, 0, 0.28)
            Row { anchors.centerIn: parent; spacing: 5
                Repeater { model: 4; Rectangle { width: 9; height: 9; radius: 3; color: root.accent } } }
        }
    }
}
