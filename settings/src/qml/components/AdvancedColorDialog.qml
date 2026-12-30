import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Custom color: type a hex code or drag hue / saturation / lightness sliders.
Dialog {
    id: dlg
    property string dialogTitle: "Custom color"
    property var onSave: null
    property color card: "#18181b"
    property color text: "#f4f4f5"
    property color muted: "#a1a1aa"
    property color border: "#27272a"
    property color accent: "#7dd3fc"
    readonly property color accentText: {
        var c = accent
        return (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) > 0.6 ? "#09090b" : "#ffffff"
    }

    property real h: 0.6
    property real s: 0.8
    property real l: 0.5
    readonly property color value: Qt.hsla(h, s, l, 1)
    readonly property string hex: {
        function two(v) { var x = Math.round(v * 255).toString(16); return x.length < 2 ? "0" + x : x }
        return "#" + two(value.r) + two(value.g) + two(value.b)
    }

    function openFor(title, current, callback) {
        dialogTitle = title; onSave = callback
        setFromHex(current)
        open()
    }
    function setFromHex(str) {
        var t = String(str).trim()
        if (t.charAt(0) !== "#") t = "#" + t
        if (!/^#[0-9a-fA-F]{6}$/.test(t)) return false
        var c = Qt.color(t)
        h = c.hslHue < 0 ? h : c.hslHue          // grey has no hue: keep the last one
        s = c.hslSaturation; l = c.hslLightness
        return true
    }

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
    width: Math.min(340, parent ? parent.width - 32 : 340)
    height: 54 + 232 + 62
    padding: 0
    background: Rectangle { color: dlg.card; radius: 16; border { color: dlg.border; width: 1 } }

    header: Item {
        height: 54
        Text { anchors { left: parent.left; right: parent.right; leftMargin: 20; rightMargin: 20; verticalCenter: parent.verticalCenter }
               text: dlg.dialogTitle; color: dlg.text; elide: Text.ElideRight; font { pixelSize: 15; weight: Font.Medium } }
    }

    // gradient-track slider used for hue / saturation / lightness
    component TrackSlider: Item {
        id: ts
        property string label: ""
        property real v: 0
        property var stops: []
        signal moved(real nv)
        Layout.fillWidth: true; implicitHeight: 38
        Text { text: ts.label; color: dlg.muted; font.pixelSize: 11; anchors { left: parent.left; top: parent.top } }
        Rectangle {
            id: track
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 14; radius: 7
            border.width: 1; border.color: dlg.border
            gradient: Gradient {
                orientation: Gradient.Horizontal
                stops: ts.stops
            }
            Rectangle {
                x: Math.max(0, Math.min(track.width - width, ts.v * track.width - width / 2)); y: -3
                width: 20; height: 20; radius: 10; color: "#ffffff"
                border.width: 2; border.color: "#00000055"
            }
            MouseArea {
                anchors { fill: parent; topMargin: -6; bottomMargin: -6 }
                cursorShape: Qt.PointingHandCursor
                function set(mx) { ts.moved(Math.max(0, Math.min(1, mx / track.width))) }
                onPressed: (m) => set(m.x)
                onPositionChanged: (m) => { if (pressed) set(m.x) }
            }
        }
    }

    contentItem: ColumnLayout {
        spacing: 10
        RowLayout {
            Layout.leftMargin: 20; Layout.rightMargin: 20; spacing: 14
            Rectangle { width: 64; height: 64; radius: 32; color: dlg.value; border.width: 1; border.color: dlg.border }
            ColumnLayout {
                Layout.fillWidth: true; spacing: 4
                Text { text: "Hex code"; color: dlg.muted; font.pixelSize: 11 }
                Rectangle {
                    Layout.fillWidth: true; height: 38; radius: 10
                    color: "transparent"; border.width: 1; border.color: hexInput.activeFocus ? dlg.accent : dlg.border
                    TextInput {
                        id: hexInput
                        anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
                        verticalAlignment: TextInput.AlignVCenter
                        color: dlg.text; font { pixelSize: 15; family: "monospace" }
                        selectByMouse: true
                        validator: RegularExpressionValidator { regularExpression: /^#?[0-9a-fA-F]{0,6}$/ }
                        inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                        text: dlg.hex
                        onTextEdited: dlg.setFromHex(text)
                        onEditingFinished: text = dlg.hex
                    }
                }
            }
        }
        TrackSlider {
            Layout.leftMargin: 20; Layout.rightMargin: 20
            label: "Hue"; v: dlg.h; onMoved: (nv) => dlg.h = nv
            stops: [0, 1/6, 2/6, 3/6, 4/6, 5/6, 1].map(p => gs.createObject(dlg, { position: p, color: Qt.hsla(p, 1, 0.5, 1) }))
        }
        TrackSlider {
            Layout.leftMargin: 20; Layout.rightMargin: 20
            label: "Saturation"; v: dlg.s; onMoved: (nv) => dlg.s = nv
            stops: [gs.createObject(dlg, { position: 0, color: Qt.hsla(dlg.h, 0, dlg.l, 1) }),
                    gs.createObject(dlg, { position: 1, color: Qt.hsla(dlg.h, 1, dlg.l, 1) })]
        }
        TrackSlider {
            Layout.leftMargin: 20; Layout.rightMargin: 20
            label: "Lightness"; v: dlg.l; onMoved: (nv) => dlg.l = nv
            stops: [gs.createObject(dlg, { position: 0, color: "#000000" }),
                    gs.createObject(dlg, { position: 0.5, color: Qt.hsla(dlg.h, dlg.s, 0.5, 1) }),
                    gs.createObject(dlg, { position: 1, color: "#ffffff" })]
        }
        Item { Layout.fillHeight: true }
    }

    Component { id: gs; GradientStop {} }

    footer: Item {
        height: 62
        RowLayout {
            anchors { fill: parent; margins: 14 }
            spacing: 8
            Item { Layout.fillWidth: true }
            Rectangle {
                width: 80; height: 34; radius: 17
                color: Qt.rgba(dlg.text.r, dlg.text.g, dlg.text.b, 0.1)
                Text { anchors.centerIn: parent; text: "Cancel"; color: dlg.text; font.pixelSize: 13 }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: dlg.reject() }
            }
            Rectangle {
                width: 80; height: 34; radius: 17; color: dlg.accent
                Text { anchors.centerIn: parent; text: "Apply"; color: dlg.accentText; font { pixelSize: 13; weight: Font.Medium } }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                    onClicked: { if (dlg.onSave) dlg.onSave(dlg.hex); dlg.accept() } }
            }
        }
    }
}
