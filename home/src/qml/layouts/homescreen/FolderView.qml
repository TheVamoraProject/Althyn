import QtQuick
import QtQuick.Window
import Qt5Compat.GraphicalEffects
import lib.vamora.althyn
import "layout.js" as Layout

// The open folder: no panel, the home screen blurs away and the icons fly from
// their previews on the folder into a grid. Tap to launch, hold and move to
// take one out, tap outside to close.
Item {
    id: root

    property var folder: null          // the layout item, or null
    property Item backdropItem: null   // the home pages, blurred behind the folder
    property real offsetY: 0           // window's y on screen, to line up the wallpaper
    property real radiusRaw: 25
    property bool dark: true
    property real animSlow: 1
    property var from: ({plate: Qt.rect(0, 0, 52, 52), icons: []})
    property bool shown: false
    property bool expanded: false
    property bool draggingOut: false
    property real backdrop: 0          // blur amount
    property real plate: 0             // the folder's own plate growing and fading
    readonly property string openKey: shown && folder ? Layout.key(folder) : ""
    readonly property real iconSize: 64

    signal launch(var app, var item)
    signal renamed(var folder, string name)
    signal dragOut(var folder, var app, var item, real gx, real gy)

    function open(f, rects) {
        closeTimer.stop()
        from = rects; folder = f; draggingOut = false; shown = true
        var path = wall.source()
        wallImage.source = path ? "file://" + path : ""
        lightWall = wall.luminance(0, 0, Screen.width, Screen.height, Screen.width, Screen.height) > 0.6
        grid.contentY = 0
        Qt.callLater(function() { root.expanded = true })
    }
    function close() {
        if (!shown) return
        if (title.activeFocus) title.focus = false
        expanded = false
        closeTimer.restart()
    }
    function reset() { expanded = false; shown = false; folder = null; draggingOut = false }

    WallLuma { id: wall }
    property bool lightWall: false
    readonly property color ink: lightWall ? "#18181b" : "#f4f4f5"

    visible: shown
    z: 8000
    opacity: draggingOut ? 0 : 1        // hidden, not destroyed: it owns the running drag
    Timer { id: closeTimer; interval: 420 * root.animSlow; onTriggered: root.reset() }

    // springs (damping, response) for each part
    readonly property var blurSpring: Layout.spring(1, 0.40)
    readonly property var plateSpring: Layout.spring(1, expanded ? 0.32 : 0.28)
    states: State { name: "open"; when: root.expanded; PropertyChanges { target: root; backdrop: 1; plate: 1 } }
    Behavior on backdrop { NumberAnimation { duration: root.blurSpring.duration * root.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: root.blurSpring.curve } }
    Behavior on plate { NumberAnimation { duration: root.plateSpring.duration * root.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: root.plateSpring.curve } }

    // ---- what is behind: wallpaper and home pages, blurred ----
    Image {
        id: wallImage
        y: -root.offsetY
        width: Screen.width
        height: Screen.height
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(480, 480)
        asynchronous: true
        visible: false
    }
    FastBlur {
        anchors.fill: wallImage
        source: wallImage
        radius: 72
        cached: true
        opacity: root.backdrop
        visible: wallImage.status === Image.Ready
    }
    ShaderEffectSource {
        id: pages
        // the real pages are hidden while this stands in for them
        sourceItem: root.shown && !root.draggingOut ? root.backdropItem : null
        hideSource: true
        x: root.backdropItem ? root.backdropItem.x : 0
        y: root.backdropItem ? root.backdropItem.y : 0
        width: root.backdropItem ? root.backdropItem.width : 0
        height: root.backdropItem ? root.backdropItem.height : 0
        opacity: 1 - root.backdrop
    }
    ShaderEffectSource {
        id: small
        sourceItem: pages.sourceItem
        textureSize: Qt.size(Math.max(1, pages.width / 4), Math.max(1, pages.height / 4))
        visible: false
        width: pages.width
        height: pages.height
    }
    FastBlur {
        x: pages.x; y: pages.y; width: pages.width; height: pages.height
        source: small
        radius: 64
        transparentBorder: true
        opacity: root.backdrop * 0.5
    }
    Rectangle {
        anchors.fill: parent
        // darkens or lightens just enough to read the labels; darker when there is no wallpaper to blur
        color: root.lightWall ? "#ffffff" : "#000000"
        opacity: root.backdrop * (wallImage.status === Image.Ready ? 0.14 : 0.6)
    }
    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onClicked: root.close(); onWheel: function (w) { w.accepted = true } }

    // ---- the folder ----
    readonly property var members: folder ? folder.members || [] : []
    readonly property int cols: Math.min(width > height ? 6 : 3, Math.max(3, members.length))
    readonly property real stride: Math.min(112, (width - 32) / cols)
    readonly property real rowH: stride + 4
    readonly property real gridW: cols * stride
    readonly property real gridH: Math.min(height - 190, Math.ceil(members.length / cols) * rowH)
    readonly property real gridX: (width - gridW) / 2
    readonly property real gridY: Math.max(130, (height - gridH) / 2 + 24)
    function mix(a, b, t) { return a + (b - a) * t }

    Rectangle {
        x: root.mix(root.from.plate.x, root.gridX - 13, root.plate)
        y: root.mix(root.from.plate.y, root.gridY - 32, root.plate)
        width: root.mix(root.from.plate.width, root.gridW + 26, root.plate)
        height: root.mix(root.from.plate.height, root.gridH + 64, root.plate)
        radius: root.mix(root.from.plate.width * root.radiusRaw / 200, 36, root.plate)
        color: root.dark ? "#8c27272a" : "#a6ffffff"
        opacity: Math.max(0, 1 - root.plate * 1.6)
    }

    TextInput {
        id: title
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.gridY - 92
        opacity: root.expanded ? 1 : 0
        Behavior on opacity { SequentialAnimation {
            PauseAnimation { duration: root.expanded ? 50 * root.animSlow : 0 }
            NumberAnimation { duration: (root.expanded ? 200 : 50) * root.animSlow }
        } }
        text: root.folder ? root.folder.name : ""
        color: root.ink
        font.pixelSize: 34
        font.weight: Font.DemiBold
        maximumLength: 40
        selectByMouse: true
        onEditingFinished: {
            if (root.folder && text.trim() !== "" && text !== root.folder.name) root.renamed(root.folder, text.trim())
        }
        onAccepted: focus = false
    }

    Flickable {
        id: grid
        x: root.gridX
        y: root.gridY
        width: root.gridW
        height: root.gridH
        contentHeight: Math.ceil(root.members.length / root.cols) * root.rowH
        interactive: contentHeight > height
        clip: interactive && root.expanded      // icons fly in from outside
        boundsBehavior: Flickable.DragOverBounds

        Repeater {
            model: root.members
            Item {
                id: slot
                readonly property int col: index % root.cols
                readonly property int row: Math.floor(index / root.cols)
                readonly property var source: root.from.icons[index] || null
                // later rows and columns are a touch slower, which reads as one wave
                readonly property var move: Layout.spring(1, root.expanded ? 0.28 + (row + col) * 0.02 : 0.28)
                property real p: root.expanded ? 1 : 0
                Behavior on p { NumberAnimation { duration: slot.move.duration * root.animSlow; easing.type: Easing.BezierSpline; easing.bezierCurve: slot.move.curve } }

                // where the icon sits in the grid, and where it starts
                readonly property real toX: col * root.stride + (root.stride - root.iconSize) / 2
                readonly property real toY: row * root.rowH + 8
                readonly property real fromX: source ? source.x - root.gridX : toX
                readonly property real fromY: source ? source.y - root.gridY : toY
                readonly property real fromSize: source ? source.width : root.iconSize * 0.6

                x: root.mix(fromX, toX, p) - (root.stride - width0) / 2
                y: root.mix(fromY, toY, p)
                readonly property real width0: root.mix(fromSize, root.iconSize, p)
                width: root.stride
                height: root.rowH
                opacity: source ? 1 : p

                RoundIcon {
                    id: ic
                    anchors.horizontalCenter: parent.horizontalCenter
                    size: slot.width0
                    app: modelData
                    radiusRaw: root.radiusRaw
                    scale: area.pressed ? 0.9 : 1
                    Behavior on scale { NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
                }
                Text {
                    y: slot.width0 + 8
                    width: parent.width
                    text: modelData.appName || ""
                    color: root.ink
                    font.pixelSize: 13
                    font.weight: Font.Medium
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    opacity: root.expanded ? 1 : 0
                    Behavior on opacity { NumberAnimation { duration: (root.expanded ? 150 : 100) * root.animSlow; easing.type: Easing.OutSine } }
                }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    property bool held: false
                    property point start
                    preventStealing: held
                    pressAndHoldInterval: 250
                    onPressed: function (m) { held = false; start = Qt.point(m.x, m.y) }
                    onPressAndHold: held = true
                    onPositionChanged: function (m) {
                        if (!held || root.draggingOut) return
                        if (Math.abs(m.x - start.x) + Math.abs(m.y - start.y) < Qt.styleHints.startDragDistance) return
                        root.dragOut(root.folder, modelData, slot, start.x, start.y)
                    }
                    onClicked: if (!held) root.launch(modelData, ic)
                }
            }
        }
    }
}
