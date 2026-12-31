import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Layout / sort / visibility options. Reuses Settings' SectionHeader,
// SettingsRow, ToggleRow and StyledSlider.
Popup {
    id: pop
    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme

    parent: Overlay.overlay
    width: Math.min(340, (win ? win.width : 400) - 32)
    height: Math.min(flick.contentHeight + 24, (win ? win.height : 600) - y - 16)
    padding: 16
    modal: false
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 100 } }
    exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0; duration: 70 } }

    background: GlassSurface {
        backdrop: pop.win ? pop.win.pageLayerItem : null
        cornerRadius: 24
        glassOpacity: 0.78
    }

    readonly property var sortKeys: [
        { key: "name", label: "Name" },
        { key: "modified", label: "Date modified" },
        { key: "size", label: "Size" },
        { key: "kind", label: "Type" }
    ]

    contentItem: Flickable {
        id: flick
        clip: true
        contentWidth: width
        contentHeight: col.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ThinScrollBar {}

        ColumnLayout {
            id: col
            width: flick.width
            spacing: 0

            SectionHeader { label: "Layout" }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Repeater {
                    model: [ { m: "list", t: "List", i: "list" }, { m: "grid", t: "Grid", i: "layout-grid" } ]
                    delegate: Rectangle {
                        required property var modelData
                        readonly property bool on: pop.win && pop.win.viewMode === modelData.m
                        Layout.fillWidth: true
                        height: 40; radius: 20
                        color: on ? Qt.rgba(pop.win.accentColor.r, pop.win.accentColor.g, pop.win.accentColor.b, 0.18)
                                  : (pop.dark ? "#27272a" : "#f4f4f5")
                        border.width: 1
                        border.color: on ? pop.win.accentColor : (pop.dark ? "#27272a" : "#e4e4e7")
                        Row {
                            anchors.centerIn: parent
                            spacing: 8
                            AppIcon { name: modelData.i; iconSize: 15; tint: on ? pop.win.accentColor : undefined; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: modelData.t; color: pop.dark ? "#f4f4f5" : "#18181b"; font { pixelSize: 13; weight: Font.Medium } anchors.verticalCenter: parent.verticalCenter }
                        }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: pop.win.setViewMode(modelData.m) }
                    }
                }
            }

            SectionHeader { label: "Sort by" }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: sortCol.implicitHeight
                radius: 16
                color: pop.dark ? "#000000" : "#fafafa"
                border.width: 1
                border.color: pop.dark ? "#27272a" : "#e4e4e7"
                clip: true
                Column {
                    id: sortCol
                    width: parent.width
                    Repeater {
                        model: pop.sortKeys
                        delegate: SettingsRow {
                            required property var modelData
                            required property int index
                            width: sortCol.width
                            rowLabel: modelData.label
                            tappable: true
                            showChevron: false
                            isFirst: index === 0
                            isLast: false
                            groupRadius: 16
                            onTapped: pop.win.setSort(modelData.key)
                            trailing: AppIcon {
                                visible: pop.win && pop.win.sortBy === modelData.key
                                name: "check"; iconSize: 16; x: -20
                            }
                        }
                    }
                    ToggleRow {
                        width: sortCol.width
                        rowLabel: "Ascending"
                        on_: pop.win ? pop.win.sortAsc : true
                        onToggled: function(v) { pop.win.setSortAsc(v) }
                    }
                }
            }

            SectionHeader { label: "Show" }
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: showCol.implicitHeight
                radius: 16
                color: pop.dark ? "#000000" : "#fafafa"
                border.width: 1
                border.color: pop.dark ? "#27272a" : "#e4e4e7"
                clip: true
                Column {
                    id: showCol
                    width: parent.width
                    ToggleRow {
                        width: showCol.width
                        isFirst: true
                        rowLabel: "Hidden files"
                        rowSub: "Names starting with a dot"
                        on_: pop.win ? pop.win.showHidden : false
                        onToggled: function(v) { pop.win.setShowHidden(v) }
                    }
                }
            }

            SectionHeader { label: "Grid size"; visible: pop.win && pop.win.viewMode === "grid" }
            StyledSlider {
                Layout.fillWidth: true
                visible: pop.win && pop.win.viewMode === "grid"
                from: 88; to: 200; stepSize: 4
                value: pop.win ? pop.win.tileSize : 120
                onMoved: pop.win.setTileSize(Math.round(value))
            }
            Item { Layout.preferredHeight: 4 }
        }
    }
}
