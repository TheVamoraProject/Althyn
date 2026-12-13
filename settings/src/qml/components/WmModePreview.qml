import QtQuick

// Tiny looping cartoon of a window-manager mode (not a real capture), following
// compositor/src/layout.rs: tiling = dwindle, master-stack = previews strip on the left
// + one main window, monocle = every window fills the screen, overview = thumbnail grid.
// mode: monocle | master-stack | stacking | tiling | overview
Item {
    id: root
    property string mode: "stacking"
    property bool dark: false
    property bool running: true
    implicitWidth: 150
    implicitHeight: 96
    clip: true

    readonly property color desk: dark ? "#18181b" : "#cbd5e1"
    readonly property color winBody: dark ? "#2a2c33" : "#ffffff"
    readonly property color winBar: dark ? "#3a3d46" : "#e7e8ec"
    readonly property color ink: dark ? "#e4e4e7" : "#303640"
    readonly property int pad: 6
    readonly property int gap: 3

    Rectangle { anchors.fill: parent; color: root.desk; radius: 8 }

    // A VamoraOS-style window: title bar with minimize / maximize / close marks on the right.
    component Win: Rectangle {
        id: w
        property color tint: "transparent"
        color: root.winBody; radius: 4; clip: true
        border.width: 1; border.color: root.dark ? "#3d414c" : "#d7d8dc"
        Rectangle {
            width: parent.width; height: Math.min(7, parent.height / 3); color: root.winBar
            Row {
                anchors { right: parent.right; rightMargin: 3; verticalCenter: parent.verticalCenter }
                spacing: 3; visible: w.width > 34
                Rectangle { width: 4; height: 1; y: 2; color: root.ink }
                Rectangle { width: 4; height: 4; color: "transparent"; border.width: 1; border.color: root.ink }
                Text { text: "×"; color: root.ink; font.pixelSize: 7; y: -3 }
            }
        }
        Rectangle { // content hint so thumbnails/windows read as apps
            x: 4; y: 11; width: Math.max(0, parent.width - 8); height: Math.max(0, parent.height - 15); radius: 2
            color: w.tint; opacity: 0.35; visible: w.tint.a > 0
        }
    }

    Item {
        id: stage
        x: root.pad; y: root.pad; width: root.width - 2 * root.pad; height: root.height - 2 * root.pad
        readonly property color c0: "#60a5fa"
        readonly property color c1: "#f472b6"
        readonly property color c2: "#34d399"
        readonly property color c3: "#fbbf24"

        // ---- stacking: free floating windows; the back one is raised ----
        Loader {
            active: root.mode === "stacking"; anchors.fill: parent
            sourceComponent: Item {
                property bool front: false
                Timer { interval: 1500; repeat: true; running: root.running; onTriggered: parent.front = !parent.front }
                Win { id: a; tint: stage.c0; x: 2; y: 2; width: stage.width * 0.62; height: stage.height * 0.62; z: parent.front ? 2 : 1
                      Behavior on z { enabled: false } }
                Win { id: b; tint: stage.c1; x: stage.width * 0.34; y: stage.height * 0.34; width: stage.width * 0.62; height: stage.height * 0.62; z: parent.front ? 1 : 2 }
            }
        }

        // ---- tiling (dwindle): 1 -> 2 -> 3 -> 4 windows, each takes half of the rest ----
        Loader {
            active: root.mode === "tiling"; anchors.fill: parent
            sourceComponent: Item {
                property int n: 1
                Timer { interval: 1200; repeat: true; running: root.running; onTriggered: parent.n = parent.n % 4 + 1 }
                readonly property real sw: stage.width
                readonly property real sh: stage.height
                readonly property real g: root.gap
                // rects for windows 0..3 depending on n
                function r(i) {
                    var hw = (sw - g) / 2, hh = (sh - g) / 2
                    if (n === 1) return [0, 0, sw, sh]
                    if (i === 0) return [0, 0, hw, sh]
                    if (n === 2) return [hw + g, 0, sw - hw - g, sh]
                    if (i === 1) return [hw + g, 0, sw - hw - g, hh]
                    if (n === 3) return [hw + g, hh + g, sw - hw - g, sh - hh - g]
                    var qw = (sw - hw - g - g) / 2
                    if (i === 2) return [hw + g, hh + g, qw, sh - hh - g]
                    return [hw + g + qw + g, hh + g, qw, sh - hh - g]
                }
                Repeater {
                    model: 4
                    Win {
                        required property int index
                        readonly property var rc: parent.r(index)
                        tint: [stage.c0, stage.c1, stage.c2, stage.c3][index]
                        visible: index < parent.n
                        x: rc[0]; y: rc[1]; width: Math.max(1, rc[2]); height: Math.max(1, rc[3])
                        Behavior on x { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                        Behavior on y { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                        Behavior on width { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                        Behavior on height { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
                    }
                }
            }
        }

        // ---- master-stack: previews of the other windows in a strip on the left, main on the right ----
        Loader {
            active: root.mode === "master-stack"; anchors.fill: parent
            sourceComponent: Item {
                property int main: 0           // which of the 3 windows is the main one
                Timer { interval: 1500; repeat: true; running: root.running; onTriggered: parent.main = (parent.main + 1) % 3 }
                readonly property real strip: stage.width * 0.17 + 4
                readonly property real th: strip * stage.height / stage.width
                readonly property real colTop: (stage.height - (2 * th + root.gap)) / 2
                Repeater {
                    model: 3
                    Win {
                        id: mw
                        required property int index
                        // 0 = main slot, 1/2 = preview slots (most recent first)
                        readonly property int slot: (index - parent.main + 3) % 3
                        tint: [stage.c0, stage.c1, stage.c2][index]
                        x: slot === 0 ? parent.strip + root.gap * 2 : 0
                        y: slot === 0 ? root.gap : parent.colTop + (slot - 1) * (parent.th + root.gap)
                        width: slot === 0 ? stage.width - parent.strip - root.gap * 3 : parent.strip
                        height: slot === 0 ? stage.height - root.gap * 2 : parent.th
                        z: slot === 0 ? 1 : 0
                        Behavior on x { NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
                        Behavior on y { NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
                        Behavior on width { NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
                        Behavior on height { NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
                    }
                }
            }
        }

        // ---- monocle: every window fills the area; the focused one is on top ----
        Loader {
            active: root.mode === "monocle"; anchors.fill: parent
            sourceComponent: Item {
                property int topIdx: 0
                Timer { interval: 1300; repeat: true; running: root.running; onTriggered: parent.topIdx = (parent.topIdx + 1) % 3 }
                Repeater {
                    model: 3
                    Win {
                        required property int index
                        tint: [stage.c0, stage.c1, stage.c2][index]
                        anchors.fill: parent
                        z: parent.topIdx === index ? 3 : index
                        opacity: parent.topIdx === index ? 1 : 0.0
                        Behavior on opacity { NumberAnimation { duration: 220 } }
                    }
                }
            }
        }

        // ---- overview: windows shrink to a thumbnail grid, then back ----
        Loader {
            active: root.mode === "overview"; anchors.fill: parent
            sourceComponent: Item {
                property real p: 0
                SequentialAnimation on p {
                    running: root.running; loops: Animation.Infinite
                    PauseAnimation { duration: 700 }
                    NumberAnimation { to: 1; duration: 500; easing.type: Easing.InOutCubic }
                    PauseAnimation { duration: 1000 }
                    NumberAnimation { to: 0; duration: 500; easing.type: Easing.InOutCubic }
                }
                Repeater {
                    model: 4
                    Win {
                        required property int index
                        tint: [stage.c0, stage.c1, stage.c2, stage.c3][index]
                        readonly property real gw: (stage.width - root.gap * 3) / 2
                        readonly property real gh: (stage.height - root.gap * 3) / 2
                        x: (1 - parent.p) * 0 + parent.p * (root.gap + (index % 2) * (gw + root.gap))
                        y: parent.p * (root.gap + Math.floor(index / 2) * (gh + root.gap))
                        width: stage.width * (1 - parent.p) + gw * parent.p
                        height: stage.height * (1 - parent.p) + gh * parent.p
                        z: 3 - index
                        opacity: index === 0 ? 1 : parent.p
                    }
                }
            }
        }
    }
}
