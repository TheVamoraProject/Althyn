import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Per-folder appearance editor: choose a colour and an icon drawn on top.
SheetPopup {
    id: dlg
    sheetWidth: 480

    property string folderPath: ""
    property string folderName: ""
    property var previewEntry: ({ kind: "folder", name: "", path: "", dir: "" })
    property string draftColor: ""
    property string draftIcon: ""
    property string hexText: ""
    property bool hexInvalid: false

    readonly property var paletteChoices: {
        var a = win && win.accentColor !== undefined ? String(win.accentColor).toLowerCase() : "#84cc16"
        return [
            { name: "Accent", value: a },
            { name: "Red", value: "#f03b3b" },
            { name: "Orange", value: "#f97316" },
            { name: "Yellow", value: "#eab308" },
            { name: "Green", value: "#22c55e" },
            { name: "Teal", value: "#14b8a6" },
            { name: "Blue", value: "#3b82f6" },
            { name: "Purple", value: "#8b5cf6" },
            { name: "Pink", value: "#ec4899" },
            { name: "Slate", value: "#64748b" }
        ]
    }
    readonly property bool hasSavedCustomization: !!(win && win.folderCustom && win.folderCustom[folderPath] !== undefined)

    function openFor(e) {
        folderPath = e.path
        folderName = e.name
        previewEntry = ({ kind: "folder", name: e.name, path: e.path, dir: e.dir !== undefined ? e.dir : e.parent })
        title = "Customize folder"
        var cur = win && win.folderCustom ? win.folderCustom[e.path] : null
        draftColor = cur && cur.color ? cur.color : ""
        draftIcon = cur && typeof cur.icon === "string" ? cur.icon : ""
        hexText = draftColor
        hexInvalid = false
        open()
    }

    function chooseColor(v) {
        draftColor = v
        hexText = v
        hexInvalid = false
    }

    function editHex(t) {
        hexText = t
        hexInvalid = false
        if (t.trim() === "") { draftColor = ""; return }
        var c = win ? win.cleanHexColor(t) : ""
        if (c !== "") draftColor = c
        else hexInvalid = true
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 16

        FolderGlyph {
            box: 76
            entry: dlg.previewEntry
            metaOverride: ({ color: dlg.draftColor, icon: dlg.draftIcon })
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 4
            Text {
                Layout.fillWidth: true
                text: dlg.folderName
                color: dlg.dark ? "#f4f4f5" : "#18181b"
                font { pixelSize: 16; weight: Font.DemiBold }
                elide: Text.ElideMiddle
            }
            Text {
                Layout.fillWidth: true
                text: dlg.win ? dlg.win.prettyDir(dlg.folderPath) : dlg.folderPath
                color: dlg.dark ? "#a1a1aa" : "#71717a"
                font.pixelSize: 12
                elide: Text.ElideMiddle
            }
        }
    }

    Text {
        Layout.fillWidth: true
        text: "Color"
        color: dlg.dark ? "#a1a1aa" : "#71717a"
        font { pixelSize: 12; weight: Font.DemiBold }
    }

    Flow {
        Layout.fillWidth: true
        spacing: 8

        PillButton {
            text: "Default"
            height: 34
            kind: dlg.draftColor === "" ? "primary" : "secondary"
            onClicked: dlg.chooseColor("")
        }
        Repeater {
            model: dlg.paletteChoices
            delegate: Rectangle {
                id: swatch
                required property var modelData
                readonly property bool selected: dlg.draftColor.toLowerCase() === String(modelData.value).toLowerCase()
                width: 34; height: 34; radius: 17
                color: modelData.value
                border.width: selected ? 3 : 1
                border.color: selected ? (dlg.dark ? "#f4f4f5" : "#18181b") : (dlg.dark ? "#3f3f46" : "#d4d4d8")
                scale: swMa.pressed ? 0.92 : 1
                Behavior on scale { NumberAnimation { duration: 80 } }
                Rectangle {
                    anchors.centerIn: parent
                    visible: swatch.selected
                    width: 10; height: 10; radius: 5
                    color: "#ffffff"
                    border.width: 1
                    border.color: "#00000055"
                }
                MouseArea {
                    id: swMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: dlg.chooseColor(String(swatch.modelData.value).toLowerCase())
                }
            }
        }
    }

    TextField {
        id: hexField
        Layout.fillWidth: true
        Layout.preferredHeight: 40
        text: dlg.hexText
        placeholderText: "Custom color, e.g. #f03b3b"
        placeholderTextColor: dlg.dark ? "#71717a" : "#a1a1aa"
        color: dlg.dark ? "#f4f4f5" : "#18181b"
        selectionColor: dlg.win && dlg.win.accentColor !== undefined ? dlg.win.accentColor : "#7dd3fc"
        font.pixelSize: 13
        leftPadding: 16; rightPadding: 16
        verticalAlignment: Text.AlignVCenter
        onTextEdited: dlg.editHex(text)
        background: Rectangle {
            radius: 20
            color: dlg.dark ? "#27272a" : "#f4f4f5"
            border.width: 1
            border.color: dlg.hexInvalid ? "#ef4444"
                          : (hexField.activeFocus ? (dlg.dark ? "#a1a1aa" : "#71717a") : (dlg.dark ? "#3f3f46" : "#e4e4e7"))
        }
    }

    Text {
        Layout.fillWidth: true
        text: "Icon on folder"
        color: dlg.dark ? "#a1a1aa" : "#71717a"
        font { pixelSize: 12; weight: Font.DemiBold }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        PillButton {
            text: "Default"
            height: 32
            kind: dlg.draftIcon === "" ? "primary" : "secondary"
            onClicked: dlg.draftIcon = ""
        }
        PillButton {
            text: "No icon"
            height: 32
            kind: dlg.draftIcon === "-" ? "primary" : "secondary"
            onClicked: dlg.draftIcon = "-"
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 162
        radius: 16
        color: dlg.dark ? "#000000" : "#fafafa"
        border.width: 1
        border.color: dlg.dark ? "#27272a" : "#e4e4e7"
        clip: true

        Flickable {
            id: iconFlick
            anchors.fill: parent
            contentWidth: width
            contentHeight: iconGrid.height + 16
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ThinScrollBar {}

            Flow {
                id: iconGrid
                x: 8; y: 8
                width: iconFlick.width - 16
                spacing: 7
                Repeater {
                    model: dlg.win && dlg.win.folderIconChoices ? dlg.win.folderIconChoices : []
                    delegate: Rectangle {
                        id: iconCell
                        required property string modelData
                        readonly property bool selected: dlg.draftIcon === modelData
                        width: 40; height: 40; radius: 12
                        color: selected ? Qt.rgba(dlg.win.accentColor.r, dlg.win.accentColor.g, dlg.win.accentColor.b, 0.24)
                                       : (icMa.containsMouse ? (dlg.dark ? "#27272a" : "#f4f4f5") : "transparent")
                        border.width: selected ? 1 : 0
                        border.color: dlg.win ? dlg.win.accentColor : "#7dd3fc"
                        AppIcon {
                            anchors.centerIn: parent
                            name: iconCell.modelData
                            iconSize: 20
                            tint: iconCell.selected ? dlg.win.accentColor : undefined
                        }
                        MouseArea {
                            id: icMa
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: dlg.draftIcon = iconCell.modelData
                        }
                    }
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 2
        spacing: 8
        PillButton {
            text: "Reset"
            visible: dlg.hasSavedCustomization
            onClicked: {
                if (dlg.win) dlg.win.clearFolderCustomization(dlg.folderPath)
                dlg.close()
            }
        }
        Item { Layout.fillWidth: true }
        PillButton { text: "Cancel"; onClicked: dlg.close() }
        PillButton {
            text: "Apply"
            kind: "primary"
            enabled: !dlg.hexInvalid
            onClicked: {
                if (dlg.win) dlg.win.setFolderCustomization(dlg.folderPath, dlg.draftColor, dlg.draftIcon)
                dlg.close()
            }
        }
    }
}
