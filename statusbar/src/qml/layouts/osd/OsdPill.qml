import QtQuick
import Qt5Compat.GraphicalEffects

// One indicator (volume, brightness): a fully rounded pill whose fill grows from the bottom.
// At 0 % the fill is a circle, which is where the icon sits. The host (window.qml) decides
// when it is shown and in which slot; the pill animates between its resting place, the other
// slots and "away" (past the right edge).
Rectangle {
    id: pill

    property int level: 0
    property bool dimmed: false           // muted: grey fill
    property string icon: ""
    property bool shown: false
    property int slot: 0                  // 0 = rightmost, higher = further left
    property bool isDark: true
    property color accent: "#2563eb"
    property real hostWidth: 150
    property real hostHeight: 232

    // Pointer / touch: drag anywhere on the pill to set the level, tap the icon to toggle (mute).
    signal levelRequested(int level)
    signal iconTapped()
    signal touched()                            // the pointer moved over it: keep it on screen
    property int dragLevel: -1                  // level under the finger while dragging, else -1
    readonly property bool held: touch.pressed     // a finger / button is down
    readonly property bool pressed: touch.pressed

    // What the fill shows. Changes glide (SmoothedAnimation keeps its speed when the target
    // moves again, so a held key does not stutter); while dragging it follows the finger.
    property real visualLevel: dragLevel >= 0 ? dragLevel : level
    Behavior on visualLevel {
        enabled: pill.dragLevel < 0
        SmoothedAnimation { velocity: 260; maximumEasingTime: 160 }
    }

    readonly property real margin: 14
    readonly property real gap: 12
    readonly property real restX: hostWidth - margin - width - slot * (width + gap)

    width: 48
    height: 208
    y: (hostHeight - height) / 2
    x: shown ? restX : hostWidth + 8
    opacity: shown ? 1 : 0
    radius: width / 2
    color: isDark ? "#e627272a" : "#f2f4f4f5"        // zinc-800 / zinc-100
    border.width: 1
    border.color: isDark ? "#33ffffff" : "#26000000"

    // A pill that takes another one's place slides over; one that leaves slides out right.
    Behavior on x { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
    Behavior on opacity { NumberAnimation { duration: 180 } }

    Rectangle {
        id: fill
        readonly property real inset: 4
        width: pill.width - 2 * inset
        height: width + (pill.height - 2 * inset - width) * Math.max(0, Math.min(100, pill.visualLevel)) / 100
        radius: width / 2
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: inset
        color: pill.dimmed ? "#71717a" : pill.accent        // zinc-500 when muted
        Behavior on color { ColorAnimation { duration: 160 } }
    }

    // The dragged value stays on screen until the system's own reading has caught up.
    Timer { id: settle; interval: 350; onTriggered: pill.dragLevel = -1 }

    MouseArea {
        id: touch
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        property real startY: 0
        property bool onIcon: false
        property bool moved: false

        function levelAt(y) {
            var track = pill.height - 2 * fill.inset - fill.width
            var v = (pill.height - fill.inset - y - fill.width) / track * 100
            return Math.round(Math.max(0, Math.min(100, v)))
        }

        onPressed: function(mouse) {
            settle.stop()
            startY = mouse.y
            moved = false
            // The bottom circle is the icon: a tap there is a button, a drag from there a slider.
            onIcon = mouse.y > pill.height - fill.inset - fill.width
            if (!onIcon) {
                pill.dragLevel = levelAt(mouse.y)
                pill.levelRequested(pill.dragLevel)
            }
        }
        onEntered: pill.touched()
        onPositionChanged: function(mouse) {
            if (!pressed) { pill.touched(); return }
            if (Math.abs(mouse.y - startY) > 6) moved = true
            if (moved || !onIcon) {
                var l = levelAt(mouse.y)
                if (l !== pill.dragLevel) {
                    pill.dragLevel = l
                    pill.levelRequested(l)
                }
            }
        }
        onReleased: {
            if (onIcon && !moved) pill.iconTapped()
            settle.restart()
        }
        onCanceled: settle.restart()
    }

    Image {
        width: 20
        height: 20
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 4 + (fill.width - height) / 2
        source: pill.icon === "" ? "" : "../../assets/icons/" + pill.icon + ".svg"
        sourceSize.width: 40
        sourceSize.height: 40
        layer.enabled: true
        layer.effect: ColorOverlay { color: "#ffffff" }
    }
}
