import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Pick a number with a slider. Applied when the handle is released.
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
    property color card: "#1e1e1e"
    property color text: "#f0f0f0"
    property color muted: "#777777"
    property color border: "#2c2c2c"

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
    width: 340
    padding: 0
    height: 54 + 120 + 58
    background: Rectangle { color: dlg.card; radius: 16; border { color: dlg.border; width: 1 } }

    function openFor(title, lo, hi, st, un, cur, callback, zero) {
        dialogTitle = title; from = lo; to = hi; step = st; unit = un || ""; zeroLabel = zero || ""
        value = Math.max(lo, Math.min(hi, Number(cur) || lo)); onPick = callback
        open()
    }

    header: Item {
        height: 54
        Text { anchors { left: parent.left; leftMargin: 20; verticalCenter: parent.verticalCenter }
               text: dlg.dialogTitle; color: dlg.text; font { pixelSize: 15; weight: Font.Medium } }
    }

    contentItem: ColumnLayout {
        spacing: 10
        Text {
            Layout.alignment: Qt.AlignHCenter
            text: (dlg.value === 0 && dlg.zeroLabel.length > 0) ? dlg.zeroLabel : (Math.round(dlg.value) + dlg.unit)
            color: dlg.text; font { pixelSize: 26; weight: Font.DemiBold }
        }
        StyledSlider {
            Layout.fillWidth: true; Layout.leftMargin: 20; Layout.rightMargin: 20
            from: dlg.from; to: dlg.to; stepSize: dlg.step; value: dlg.value
            onMoved: dlg.value = value
            onPressedChanged: if (!pressed && dlg.onPick) dlg.onPick(String(Math.round(dlg.value)))
        }
        RowLayout {
            Layout.leftMargin: 22; Layout.rightMargin: 22
            Text { text: dlg.from + dlg.unit; color: dlg.muted; font.pixelSize: 11; Layout.fillWidth: true }
            Text { text: dlg.to + dlg.unit; color: dlg.muted; font.pixelSize: 11 }
        }
    }
    footer: Item {
        height: 58
        Rectangle {
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            width: 84; height: 34; radius: 8; color: "#2a2a2a"
            Text { anchors.centerIn: parent; text: "Done"; color: "#cccccc"; font.pixelSize: 13 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: dlg.close() }
        }
    }
}
