import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// ask({title, message, confirm, danger, onConfirm})
SheetPopup {
    id: dlg
    property string message: ""
    property string confirmText: "OK"
    property bool danger: false
    property var handler: null

    function ask(cfg) {
        title = cfg.title || ""
        message = cfg.message || ""
        confirmText = cfg.confirm || "OK"
        danger = cfg.danger === true
        handler = cfg.onConfirm || null
        open()
    }

    Text {
        Layout.fillWidth: true
        text: dlg.message
        wrapMode: Text.WordWrap
        color: dlg.dark ? "#a1a1aa" : "#71717a"
        font.pixelSize: 13
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 4
        spacing: 8
        Item { Layout.fillWidth: true }
        PillButton { text: "Cancel"; onClicked: dlg.close() }
        PillButton {
            text: dlg.confirmText
            kind: dlg.danger ? "danger" : "primary"
            onClicked: { var h = dlg.handler; dlg.close(); if (h) h() }
        }
    }
}
