import QtQuick
import QtQuick.Shapes

// VamoraUI handle: a small grip on a card.
//   Corner handle: a slim arc on a corner. It RESIZES the card.
//   Center handle: a slim bar on the top or bottom edge. It MOVES the card.
//
// Put it inside a rounded card and it draws itself on the card's edge:
//
//   Rectangle {
//       id: card
//       radius: 28
//       Handle {
//           placement: "bottom-right"      // corner: resize
//           position: "middle"
//           cornerRadius: card.radius
//           isDark: window.isDark          // darkTheme in Settings
//           onDragStarted: startSize = Qt.size(card.width, card.height)
//           onDragged: (dx, dy) => { card.width = startSize.width + dx; card.height = startSize.height + dy }
//           property size startSize
//       }
//   }
//
// The card must not clip its children (clip: false, the default), because the handle can sit
// outside the card. The handle is neutral. It never takes the user accent.
//
// Sizes are copied from Apple's edit-mode handle, which is a constant size: about 36 px long on a
// phone, however large the card is. The slim shape is Vamora's own. The same geometry is used by
// the website's VamoraUI page, so web and QML look alike.
Item {
    id: root
    anchors.fill: parent

    // "bottom" | "top" for a center handle (moves),
    // "bottom-left" | "bottom-right" | "top-left" | "top-right" for a corner handle (resizes)
    property string placement: "bottom-right"
    // "inside" | "middle" | "outside": the handle sits inside the card, on its edge, or just outside
    property string position: "middle"
    // Radius of the card the handle sits on. In "middle" a corner handle follows this curve exactly.
    property real cornerRadius: 28
    // Bind to the window's dark flag (isDark in popups, darkTheme in Settings)
    property bool isDark: true
    property color color: isDark ? "#d4d4d8" : "#52525b"   // light handle on dark surfaces, dark handle on light ones (zinc-300 / zinc-600)
    property bool interactive: true
    // Extra touch area around the handle, on every side
    property real touchPadding: 12

    // Pointer movement since the press, in window coordinates, so it stays correct while the
    // card itself moves under the pointer. Apply it to values you stored in dragStarted().
    signal dragStarted()
    signal dragged(real dx, real dy)
    signal released()

    readonly property bool isCorner: placement !== "top" && placement !== "bottom"
    readonly property bool atRight: placement.indexOf("right") >= 0
    readonly property bool atBottom: placement.indexOf("bottom") >= 0

    // Size and offsets
    readonly property real thickness: isCorner ? 4 : 4
    readonly property real totalLength: 22                    // corner handle, including the round caps (smaller than the VamoraUI default of 36)
    readonly property real barLength: 32
    readonly property real gap: isCorner ? 2 : 8              // distance from the card edge for inside and outside
    // How far the centre line sits outside the card edge (negative means inside)
    readonly property real offset: position === "inside" ? -(gap + thickness / 2)
                                 : position === "outside" ? gap + thickness / 2 : 0
    // Centre-line radius of a corner handle. In "middle" this equals cornerRadius.
    readonly property real centreRadius: Math.max(thickness / 2, cornerRadius + offset)
    readonly property real arcLength: totalLength - thickness // length of the centre line

    // The corner path is written for the bottom-right corner with the corner at (0, 0),
    // then mirrored for the other corners. It is the same path the website draws as SVG.
    readonly property string cornerPath: {
        var c = -cornerRadius
        var Rc = centreRadius
        var f = function (n) { return n.toFixed(2) }
        var at = function (a) { return f(c + Rc * Math.cos(a)) + " " + f(c + Rc * Math.sin(a)) }
        var span = arcLength / Rc
        if (span <= Math.PI / 2) {
            const half = span / 2
            return "M " + at(Math.PI / 4 - half) + " A " + f(Rc) + " " + f(Rc) + " 0 0 1 " + at(Math.PI / 4 + half)
        }
        // A tight corner: use the whole curve and continue straight along both sides
        var leg = (arcLength - Rc * Math.PI / 2) / 2
        return "M " + f(c + Rc) + " " + f(c - leg) + " L " + at(0)
             + " A " + f(Rc) + " " + f(Rc) + " 0 0 1 " + at(Math.PI / 2)
             + " L " + f(c - leg) + " " + f(c + Rc)
    }

    // ── Corner handle ─────────────────────────────────────────────────────
    Item {
        id: corner
        visible: root.isCorner
        opacity: grip.pressed ? 0.7 : 1
        x: root.atRight ? root.width : 0
        y: root.atBottom ? root.height : 0
        transform: Scale { xScale: root.atRight ? 1 : -1; yScale: root.atBottom ? 1 : -1 }

        Shape {
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: root.color
                strokeWidth: root.thickness
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                PathSvg { path: root.cornerPath }
            }
        }
    }

    // ── Center handle ─────────────────────────────────────────────────────
    Rectangle {
        id: bar
        visible: !root.isCorner
        opacity: grip.pressed ? 0.7 : 1
        width: root.barLength
        height: root.thickness
        radius: height / 2
        color: root.color
        x: (root.width - width) / 2
        // distance of the handle's outer face from the card edge, positive meaning inside
        y: root.placement === "bottom" ? root.height + root.offset + root.thickness / 2 - height
                                       : -(root.offset + root.thickness / 2)
    }

    // ── Touch target and dragging ─────────────────────────────────────────
    MouseArea {
        id: grip
        enabled: root.interactive
        preventStealing: true
        cursorShape: !root.isCorner ? Qt.SizeAllCursor
                   : (root.atRight === root.atBottom ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor)

        // The centre of the handle, in the card's coordinates
        readonly property real mid: -root.cornerRadius + root.centreRadius * Math.SQRT1_2
        readonly property real cx: root.atRight ? root.width + mid : -mid
        readonly property real cy: root.atBottom ? root.height + mid : -mid
        readonly property real boxW: root.isCorner ? root.totalLength : root.barLength
        readonly property real boxH: root.isCorner ? root.totalLength : root.thickness
        x: (root.isCorner ? cx : bar.x + bar.width / 2) - boxW / 2 - root.touchPadding
        y: (root.isCorner ? cy : bar.y + bar.height / 2) - boxH / 2 - root.touchPadding
        width: boxW + 2 * root.touchPadding
        height: boxH + 2 * root.touchPadding

        property point startPoint
        onPressed: (mouse) => {
            startPoint = mapToItem(null, mouse.x, mouse.y)
            root.dragStarted()
        }
        onPositionChanged: (mouse) => {
            if (!pressed)
                return
            var p = mapToItem(null, mouse.x, mouse.y)
            root.dragged(p.x - startPoint.x, p.y - startPoint.y)
        }
        onReleased: root.released()
    }
}
