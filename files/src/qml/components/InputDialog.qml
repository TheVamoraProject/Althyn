import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Single-line text prompt. ask({title, message, text, confirm, selectStem, onAccept})
// onAccept(value) returns "" to close or an error string to stay open.
SheetPopup {
    id: dlg
    property string message: ""
    property string confirmText: "OK"
    property bool selectStem: false
    property var handler: null
    property string errorText: ""
    property alias field: input

    function ask(cfg) {
        title = cfg.title || ""
        message = cfg.message || ""
        confirmText = cfg.confirm || "OK"
        selectStem = cfg.selectStem === true
        handler = cfg.onAccept || null
        errorText = ""
        input.text = cfg.text || ""
        open()
    }

    function submit() {
        var v = input.text
        var err = handler ? handler(v) : ""
        if (err && err.length > 0) errorText = err
        else close()
    }

    onOpened: {
        input.forceActiveFocus()
        var t = input.text
        var dot = t.lastIndexOf(".")
        if (selectStem && dot > 0) input.select(0, dot)
        else input.selectAll()
    }

    Text {
        Layout.fillWidth: true
        visible: dlg.message.length > 0
        text: dlg.message
        wrapMode: Text.WordWrap
        color: dlg.dark ? "#a1a1aa" : "#71717a"
        font.pixelSize: 13
    }

    TextField {
        id: input
        Layout.fillWidth: true
        Layout.preferredHeight: 44
        color: dlg.dark ? "#f4f4f5" : "#18181b"
        selectionColor: dlg.win && dlg.win.accentColor !== undefined ? dlg.win.accentColor : "#7dd3fc"
        selectedTextColor: dlg.win && Qt.color(dlg.win.accentColor).hslLightness > 0.6 ? "#09090b" : "#ffffff"
        font.pixelSize: 14
        leftPadding: 16; rightPadding: 16
        verticalAlignment: Text.AlignVCenter
        onAccepted: dlg.submit()
        onTextChanged: dlg.errorText = ""
        background: Rectangle {
            radius: 22
            color: dlg.dark ? "#27272a" : "#f4f4f5"
            border.width: 1
            border.color: dlg.errorText.length > 0 ? "#ef4444"
                          : (input.activeFocus ? (dlg.dark ? "#a1a1aa" : "#71717a") : (dlg.dark ? "#3f3f46" : "#e4e4e7"))
        }
    }

    Text {
        Layout.fillWidth: true
        visible: dlg.errorText.length > 0
        text: dlg.errorText
        color: "#f87171"
        font.pixelSize: 12
        wrapMode: Text.WordWrap
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 4
        spacing: 8
        Item { Layout.fillWidth: true }
        PillButton { text: "Cancel"; onClicked: dlg.close() }
        PillButton { text: dlg.confirmText; kind: "primary"; onClicked: dlg.submit() }
    }
}
