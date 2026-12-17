import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Pick one option. With `kind` set, options are picture tiles (ChoicePreview);
// without it, a plain list. Picking applies at once - nothing to type.
Dialog {
    id: dlg
    property string dialogTitle: ""
    property var options: []          // [{ value, label, sub }]
    property string current: ""
    property string kind: ""
    property var onPick: null
    property color card: "#1e1e1e"
    property color text: "#f0f0f0"
    property color muted: "#777777"
    property color border: "#2c2c2c"
    property color accent: "#2563eb"
    property bool dark: true

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    enter: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150; easing.type: Easing.OutCubic }
            NumberAnimation { property: "scale"; from: 0.94; to: 1; duration: 230; easing.type: Easing.OutCubic }
        }
    }
    exit: Transition {
        ParallelAnimation {
            NumberAnimation { property: "opacity"; to: 0; duration: 110; easing.type: Easing.InCubic }
            NumberAnimation { property: "scale"; to: 0.97; duration: 110; easing.type: Easing.InCubic }
        }
    }
    width: kind.length > 0 ? Math.min(560, parent ? parent.width - 40 : 560) : 340
    padding: 0
    height: 54 + Math.min(420, body.implicitHeight + 20) + 14
    background: Rectangle { color: dlg.card; radius: 16; border { color: dlg.border; width: 1 } }

    function openFor(title, opts, cur, callback, previewKind) {
        dialogTitle = title; options = opts; current = cur; onPick = callback; kind = previewKind || ""
        open()
    }
    function pick(v) { if (onPick) onPick(v); close() }

    header: Item {
        height: 54
        Text { anchors { left: parent.left; leftMargin: 20; verticalCenter: parent.verticalCenter }
               text: dlg.dialogTitle; color: dlg.text; font { pixelSize: 15; weight: Font.Medium } }
    }

    contentItem: Flickable {
        contentHeight: body.implicitHeight + 20
        clip: true
        ScrollBar.vertical: ScrollBar {}
        Item {
            width: parent.width
            implicitHeight: body.implicitHeight
            Flow {
                id: body
                x: 16; y: 4; width: parent.width - 32
                spacing: 10
                Repeater {
                    model: dlg.options
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool sel: String(modelData.value) === String(dlg.current)
                        readonly property bool tile: dlg.kind.length > 0
                        width: tile ? Math.floor((body.width - 20) / 3) : body.width
                        height: tile ? 118 : 46
                        radius: 12
                        color: tile ? "transparent" : (sel ? Qt.rgba(dlg.accent.r, dlg.accent.g, dlg.accent.b, 0.14) : "transparent")
                        border.width: sel ? 2 : 1
                        border.color: sel ? dlg.accent : dlg.border
                        ChoicePreview {
                            visible: parent.tile
                            x: 6; y: 6; width: parent.width - 12; height: 84
                            kind: dlg.kind; value: String(parent.modelData.value)
                            dark: dlg.dark; accent: dlg.accent; running: dlg.visible
                        }
                        Text {
                            x: parent.tile ? 0 : 14
                            y: parent.tile ? 94 : (parent.height - height) / 2
                            width: parent.tile ? parent.width : parent.width - 50
                            horizontalAlignment: parent.tile ? Text.AlignHCenter : Text.AlignLeft
                            elide: Text.ElideRight
                            text: parent.modelData.label
                            color: dlg.text; font { pixelSize: 12; weight: parent.sel ? Font.DemiBold : Font.Normal }
                        }
                        Text { visible: !parent.tile && parent.sel; anchors { right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
                               text: "✓"; color: dlg.accent; font.pixelSize: 15 }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: dlg.pick(parent.modelData.value) }
                    }
                }
            }
        }
    }
    footer: Item { height: 14 }
}
