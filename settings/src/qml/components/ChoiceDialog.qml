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
    property color card: "#18181b"
    property color text: "#f4f4f5"
    property color muted: "#a1a1aa"
    property color border: "#27272a"
    property color accent: "#7dd3fc"
    property bool dark: true
    readonly property int tileColumns: body.width < 380 ? 2 : 3

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    title: dialogTitle
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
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
    width: Math.min(kind.length > 0 ? 560 : 340, parent ? parent.width - 32 : 340)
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
        Text { anchors { left: parent.left; right: parent.right; leftMargin: 20; rightMargin: 20; verticalCenter: parent.verticalCenter }
               text: dlg.dialogTitle; color: dlg.text; elide: Text.ElideRight; font { pixelSize: 15; weight: Font.Medium } }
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
                    id: optionRepeater
                    model: dlg.options
                    delegate: Rectangle {
                        required property var modelData
                        property int optionIndex: index
                        readonly property bool sel: String(modelData.value) === String(dlg.current)
                        readonly property bool tile: dlg.kind.length > 0
                        width: tile ? Math.floor((body.width - 10 * (dlg.tileColumns - 1)) / dlg.tileColumns) : body.width
                        height: tile ? 118 : 46
                        radius: 12
                        color: tile ? "transparent" : (sel ? Qt.rgba(dlg.accent.r, dlg.accent.g, dlg.accent.b, 0.14)
                                                           : (optionMouse.containsMouse ? Qt.rgba(dlg.accent.r, dlg.accent.g, dlg.accent.b, 0.07) : "transparent"))
                        border.width: sel || activeFocus ? 2 : 1
                        border.color: sel || activeFocus ? dlg.accent : dlg.border

                        activeFocusOnTab: true
                        focus: dlg.opened && sel
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: String(modelData.label || "")
                        Accessible.description: String(modelData.sub || "")
                        Accessible.checkable: true
                        Accessible.checked: sel
                        Accessible.onPressAction: dlg.pick(modelData.value)

                        function choose() {
                            dlg.pick(modelData.value)
                        }

                        MouseArea {
                            id: optionMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                parent.forceActiveFocus()
                                parent.choose()
                            }
                        }

                        Keys.onReturnPressed: function(event) {
                            choose()
                            event.accepted = true
                        }
                        Keys.onEnterPressed: function(event) {
                            choose()
                            event.accepted = true
                        }
                        Keys.onSpacePressed: function(event) {
                            choose()
                            event.accepted = true
                        }
                        Keys.onDownPressed: function(event) {
                            var next = optionRepeater.itemAt((optionIndex + 1) % dlg.options.length)
                            if (next)
                                next.forceActiveFocus()
                            event.accepted = true
                        }
                        Keys.onUpPressed: function(event) {
                            var count = dlg.options.length
                            var prev = optionRepeater.itemAt((optionIndex - 1 + count) % count)
                            if (prev)
                                prev.forceActiveFocus()
                            event.accepted = true
                        }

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
                    }
                }
            }
        }
    }
    footer: Item { height: 14 }
}
