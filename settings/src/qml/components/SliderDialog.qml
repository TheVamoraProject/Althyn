import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Pick a number with a slider. Pointer changes are applied when the handle is
// released; keyboard changes apply as the value moves, so both inputs persist.
Dialog {
    id: dlg
    property string dialogTitle: ""
    property real from: 0
    property real to: 10
    property real step: 1
    property string unit: ""
    property string zeroLabel: ""
    property real value: 0
    property var onPick: null
    property color card: "#18181b"
    property color text: "#f4f4f5"
    property color muted: "#a1a1aa"
    property color border: "#27272a"
    property color accent: "#7dd3fc"
    readonly property color accentText: {
        var c = accent
        return (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) > 0.6 ? "#09090b" : "#ffffff"
    }
    readonly property var appWindow: ApplicationWindow.window
    readonly property bool animationsOn: !appWindow || appWindow.wmAnimations !== false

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
    width: Math.min(340, parent ? parent.width - 32 : 340)
    padding: 0
    height: 54 + 120 + 66
    background: Rectangle { color: dlg.card; radius: 16; border { color: dlg.border; width: 1 } }

    function openFor(title, lo, hi, st, un, cur, callback, zero) {
        dialogTitle = title; from = lo; to = hi; step = st; unit = un || ""; zeroLabel = zero || ""
        value = Math.max(lo, Math.min(hi, Number(cur) || lo)); onPick = callback
        open()
        dialogSlider.forceActiveFocus()
    }

    function valueLabel() {
        return (dlg.value === 0 && dlg.zeroLabel.length > 0)
            ? dlg.zeroLabel
            : (Math.round(dlg.value) + dlg.unit)
    }

    function applyValue() {
        if (dlg.onPick)
            dlg.onPick(String(Math.round(dlg.value)))
    }

    header: Item {
        height: 54
        Text { anchors { left: parent.left; right: parent.right; leftMargin: 20; rightMargin: 20; verticalCenter: parent.verticalCenter }
               text: dlg.dialogTitle; color: dlg.text; elide: Text.ElideRight; font { pixelSize: 15; weight: Font.Medium } }
    }

    contentItem: ColumnLayout {
        spacing: 10
        Text {
            Layout.alignment: Qt.AlignHCenter
            text: dlg.valueLabel()
            color: dlg.text
            font { pixelSize: 26; weight: Font.DemiBold }
            Accessible.role: Accessible.StaticText
            Accessible.name: dlg.dialogTitle + ": " + text
        }
        StyledSlider {
            id: dialogSlider
            Layout.fillWidth: true; Layout.leftMargin: 20; Layout.rightMargin: 20
            from: dlg.from; to: dlg.to; stepSize: dlg.step; value: dlg.value
            activeFocusOnTab: true
            Accessible.name: dlg.dialogTitle
            Accessible.description: "Use the arrow keys to change the value"
            onMoved: {
                dlg.value = value
                // Arrow keys and other non-pointer changes have no release
                // event, so apply them immediately.
                if (!pressed)
                    dlg.applyValue()
            }
            onPressedChanged: if (!pressed) dlg.applyValue()
        }
        RowLayout {
            Layout.leftMargin: 22; Layout.rightMargin: 22
            Text { text: dlg.from + dlg.unit; color: dlg.muted; font.pixelSize: 11; Layout.fillWidth: true }
            Text { text: dlg.to + dlg.unit; color: dlg.muted; font.pixelSize: 11 }
        }
    }
    footer: Item {
        height: 66
        Rectangle {
            id: doneButton
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            width: 88; height: 40; radius: 20
            color: doneMouse.containsMouse ? Qt.lighter(dlg.accent, 1.08) : dlg.accent
            scale: doneMouse.pressed ? 0.96 : 1
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: "Done"
            Accessible.onPressAction: dlg.close()
            Behavior on color { ColorAnimation { duration: dlg.animationsOn ? 100 : 0 } }
            Behavior on scale { NumberAnimation { duration: dlg.animationsOn ? 90 : 0; easing.type: Easing.OutCubic } }

            Text {
                anchors.centerIn: parent
                text: "Done"
                color: dlg.accentText
                font.pixelSize: 13
                font.weight: Font.Medium
            }
            Rectangle {
                anchors.fill: parent
                anchors.margins: -3
                radius: height / 2
                color: "transparent"
                border.width: 2
                border.color: dlg.accent
                visible: doneButton.activeFocus
            }
            MouseArea {
                id: doneMouse
                anchors.fill: parent
                anchors.margins: -2
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: dlg.close()
            }
            Keys.onReturnPressed: function(event) {
                dlg.close()
                event.accepted = true
            }
            Keys.onEnterPressed: function(event) {
                dlg.close()
                event.accepted = true
            }
            Keys.onSpacePressed: function(event) {
                dlg.close()
                event.accepted = true
            }
        }
    }
}
