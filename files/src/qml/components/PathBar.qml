import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Breadcrumb pill; click empty space (or Ctrl+L) to type a path.
Rectangle {
    id: bar
    property var crumbs: []          // [{label, path}]
    property string pathText: ""
    property bool editing: false
    property alias input: field
    signal navigateTo(string path)
    signal submitted(string text)
    signal dropped(string path, var urls, int action)

    readonly property var win: ApplicationWindow.window
    readonly property bool dark: !win || win.darkTheme

    function startEdit() {
        editing = true
        field.text = pathText
        field.forceActiveFocus()
        field.selectAll()
    }

    height: 42
    radius: 21
    color: dark ? "#27272a" : "#f4f4f5"
    border.width: 1
    border.color: editing ? (dark ? "#a1a1aa" : "#71717a") : (dark ? "#27272a" : "#e4e4e7")
    Behavior on border.color { ColorAnimation { duration: 120 } }

    onCrumbsChanged: Qt.callLater(function() { flick.contentX = Math.max(0, flick.contentWidth - flick.width) })

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.IBeamCursor
        onClicked: bar.startEdit()
    }

    Flickable {
        id: flick
        anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
        visible: !bar.editing
        clip: true
        contentWidth: crumbRow.width
        flickableDirection: Flickable.HorizontalFlick
        boundsBehavior: Flickable.StopAtBounds

        Row {
            id: crumbRow
            height: flick.height
            spacing: 2
            Repeater {
                model: bar.crumbs
                delegate: Row {
                    id: seg
                    required property var modelData
                    required property int index
                    readonly property bool last: index === bar.crumbs.length - 1
                    height: crumbRow.height
                    spacing: 2
                    AppIcon {
                        visible: seg.index > 0
                        name: "chevron-right"; iconSize: 14
                        opacity: 0.55
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Rectangle {
                        id: pill
                        property bool dropIn: false
                        anchors.verticalCenter: parent.verticalCenter
                        height: 28; radius: 14
                        width: lbl.implicitWidth + 20
                        border.width: dropIn ? 2 : 0
                        border.color: bar.win && bar.win.accentColor !== undefined ? bar.win.accentColor : "#7dd3fc"
                        color: dropIn ? (bar.dark ? "#3f3f46" : "#e4e4e7") : cma.containsMouse ? (bar.dark ? "#3f3f46" : "#e4e4e7") : "transparent"
                        DropArea {
                            anchors.fill: parent
                            enabled: !!(bar.win && bar.win.dropEnabled)
                            onEntered: function(drag) {
                                drag.accepted = drag.hasUrls && bar.win.dropAllowed(seg.modelData.path, drag.urls)
                                pill.dropIn = drag.accepted
                            }
                            onExited: pill.dropIn = false
                            onDropped: function(drop) {
                                pill.dropIn = false
                                drop.acceptProposedAction()
                                bar.dropped(seg.modelData.path, drop.urls, drop.proposedAction)
                            }
                        }
                        Text {
                            id: lbl
                            anchors.centerIn: parent
                            text: seg.modelData.label
                            color: seg.last ? (bar.dark ? "#f4f4f5" : "#18181b") : (bar.dark ? "#a1a1aa" : "#71717a")
                            font { pixelSize: 13; weight: seg.last ? Font.DemiBold : Font.Normal }
                        }
                        MouseArea {
                            id: cma
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: bar.navigateTo(seg.modelData.path)
                        }
                    }
                }
            }
        }
    }

    TextField {
        id: field
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        visible: bar.editing
        color: bar.dark ? "#f4f4f5" : "#18181b"
        selectionColor: bar.win && bar.win.accentColor !== undefined ? bar.win.accentColor : "#7dd3fc"
        selectedTextColor: bar.win && Qt.color(bar.win.accentColor).hslLightness > 0.6 ? "#09090b" : "#ffffff"
        font.pixelSize: 13
        background: Item {}
        leftPadding: 0; topPadding: 0; bottomPadding: 0
        verticalAlignment: Text.AlignVCenter
        onAccepted: { bar.editing = false; bar.submitted(text) }
        onActiveFocusChanged: if (!activeFocus) bar.editing = false
        Keys.onEscapePressed: bar.editing = false
    }
}
