import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Modal sheet in the card style (radius 20, bgSurface, 1px border).
Popup {
    id: sheet
    property string title: ""
    property int sheetWidth: 420
    default property alias content: body.data

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme

    parent: Overlay.overlay
    anchors.centerIn: Overlay.overlay
    modal: true
    dim: true
    padding: 24
    width: Math.min(sheetWidth, (win ? win.width : 480) - 32)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.5) }
    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 110 } }
    exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 80 } }

    background: GlassSurface {
        backdrop: sheet.win ? sheet.win.pageLayerItem : null
        cornerRadius: 24
        glassOpacity: 0.78
    }

    contentItem: ColumnLayout {
        spacing: 16
        Text {
            Layout.fillWidth: true
            visible: sheet.title.length > 0
            text: sheet.title
            color: sheet.dark ? "#f4f4f5" : "#18181b"
            font { pixelSize: 17; weight: Font.Bold }
            elide: Text.ElideMiddle
        }
        ColumnLayout {
            id: body
            Layout.fillWidth: true
            spacing: 12
        }
    }
}
