import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import dev.vamoraos.Files 1.0

// Properties sheet built from Settings' SettingsRow in a rounded card group.
SheetPopup {
    id: dlg
    property var rows: []
    property string glyph: "file"
    property bool isFolder: false
    property var info: null
    signal customizeRequested(string path)

    function show(info) {
        var w = win
        title = info.name
        glyph = w ? w.entryIcon(info) : "file"
        isFolder = info.isDir === true
        dlg.info = info
        var r = []
        r.push({ k: "Kind", v: w.kindLabel(info) })
        r.push({ k: "Size", v: (info.sizePartial ? "≥ " : "") + w.formatSize(info.size) + (info.isDir && info.itemCount !== undefined ? " · " + info.itemCount + (info.itemCount === 1 ? " item" : " items") : "") })
        if (info.kind === "image") {
            var d = JSON.parse(FileOps.imageSize(info.path))
            if (d.ok) r.push({ k: "Dimensions", v: d.width + " × " + d.height })
        }
        r.push({ k: "Location", v: w.prettyDir(info.parent) })
        if (info.linkTarget !== undefined) r.push({ k: "Link to", v: info.linkTarget })
        r.push({ k: "Modified", v: w.formatDateFull(info.modified) })
        if (info.created > 0) r.push({ k: "Created", v: w.formatDateFull(info.created) })
        r.push({ k: "Accessed", v: w.formatDateFull(info.accessed) })
        r.push({ k: "Permissions", v: info.mode + " (" + info.modeOctal + ")" })
        rows = r
        open()
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        Item {
            Layout.preferredWidth: 44
            Layout.preferredHeight: 44
            FolderGlyph {
                visible: dlg.isFolder
                anchors.centerIn: parent
                entry: dlg.info
                box: 40
            }
            IconGlyph {
                visible: !dlg.isFolder
                anchors.centerIn: parent
                glyph: dlg.glyph
                width: 44; height: 44; radius: 12
            }
        }
        Text {
            Layout.fillWidth: true
            text: dlg.rows.length > 0 ? dlg.rows[0].v : ""
            color: dlg.dark ? "#a1a1aa" : "#71717a"
            font.pixelSize: 12
            elide: Text.ElideMiddle
        }
    }

    Rectangle {
        Layout.fillWidth: true
        implicitHeight: col.implicitHeight
        radius: 16
        color: dlg.dark ? "#000000" : "#fafafa"
        border.width: 1
        border.color: dlg.dark ? "#27272a" : "#e4e4e7"
        clip: true

        Column {
            id: col
            anchors { left: parent.left; right: parent.right }
            Repeater {
                model: dlg.rows
                delegate: SettingsRow {
                    required property var modelData
                    required property int index
                    width: col.width
                    rowLabel: modelData.k
                    rowValue: modelData.v
                    isFirst: index === 0
                    isLast: index === dlg.rows.length - 1
                    groupRadius: 16
                }
            }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 8
        PillButton {
            visible: dlg.isFolder
            text: "Customize"
            icon: "palette"
            onClicked: {
                var p = dlg.info ? dlg.info.path : ""
                dlg.close()
                if (p !== "") dlg.customizeRequested(p)
            }
        }
        Item { Layout.fillWidth: true }
        PillButton { text: "Close"; kind: "primary"; onClicked: dlg.close() }
    }
}
