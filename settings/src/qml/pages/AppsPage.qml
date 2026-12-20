import QtQuick
import QtQuick.Controls
import "../components"
import QtQuick.Layouts
import dev.vamoraos.SysInfo 1.0
import QtQuick.Shapes

Item {
    id: appsPage
    anchors.fill: parent
    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"

    property string filterText: ""
    // Every installed app from every package manager (deb, flatpak, android, vpk) as one list.
    property var allApps: []
    property bool loading: true
    readonly property var apps: allApps.filter(function(a) {
        if (filterText === "") return true
        var q = filterText.toLowerCase()
        return a.name.toLowerCase().indexOf(q) >= 0 || a.package.toLowerCase().indexOf(q) >= 0 ||
               a.kind.indexOf(q) >= 0
    })

    function loadApps() {
        var text = SysInfo.appScanResult()
        if (text === "") return false
        try { allApps = JSON.parse(text) } catch (e) { allApps = [] }
        loading = false
        return true
    }

    Component.onCompleted: { SysInfo.startAppScan(); scanTimer.start() }

    Timer {
        id: scanTimer
        interval: 200; repeat: true
        onTriggered: if (appsPage.loadApps()) stop()
    }

    ColumnLayout {
        anchors.fill: parent; spacing: 0

        Item { height: 28 }

        Text {
            Layout.fillWidth: true
            Layout.leftMargin: 28
            Layout.rightMargin: 28
            text: "Apps"
            color: appsPage.pageText
            font.pixelSize: 26
            font.bold: true
        }

        Item { height: 14 }

        // Search
        Rectangle {
            Layout.fillWidth: true; Layout.leftMargin: 28; Layout.rightMargin: 28
            height: 44; radius: 22; color: appsPage.pageCard; border { color: appsPage.pageBorder; width: 1 }

            RowLayout { anchors { fill: parent; leftMargin: 14; rightMargin: 10 } spacing: 8
                Image {
                    source: "../assets/icons/search.svg"
                    sourceSize: Qt.size(28, 28)
                    Layout.preferredWidth: 16
                    Layout.preferredHeight: 16
                    opacity: 0.65
                }
                TextInput {
                    id: searchInput
                    Layout.fillWidth: true; color: appsPage.pageText; font.pixelSize: 13
                    clip: true
                    onTextChanged: filterText = text
                    Text {
                        visible: searchInput.text === "" && !searchInput.activeFocus
                        text: "Search applications"; color: appsPage.pageMuted; font.pixelSize: 13
                    }
                }
            }
        }

        Item { height: 14 }

        ScrollView {
            id: pageScroll

        // Kinetic/touch scrolling: rubber-band overshoot + tuned flick
        // feel so dragging with a finger (VamoraFold, touch panels) works
        // like a native scroller, not just mouse-wheel/scrollbar drag.
        SmoothScroll { target: pageScroll.contentItem }

        Component.onCompleted: {
            contentItem.boundsBehavior = Flickable.DragAndOvershootBounds
            contentItem.bottomMargin = Qt.binding(function() { return Window.window ? Window.window.navInset : 0 })
            contentItem.maximumFlickVelocity = 2500
            contentItem.flickDeceleration = 1500
        }
            Layout.fillWidth: true; Layout.fillHeight: true
            contentWidth: availableWidth; ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

            Rectangle {
                x: 28; width: parent.width - 56; radius: 24; color: appsPage.pageCard
                border.color: appsPage.pageBorder; border.width: 1; clip: true
                implicitHeight: appList.implicitHeight

                Column {
                    id: appList; anchors { left: parent.left; right: parent.right }

                    Label {
                        visible: appsPage.apps.length === 0
                        width: parent.width; padding: 18
                        horizontalAlignment: Text.AlignHCenter
                        text: appsPage.loading ? "Loading apps…" : "No apps found"
                        color: appsPage.pageMuted; font.pixelSize: 13
                    }

                    Repeater {
                        model: appsPage.apps

                        delegate: Rectangle {
                            required property var modelData; required property int index
                            width: appList.width; height: 64
                            color: ahov ? appsPage.pageHover : "transparent"; Behavior on color { ColorAnimation { duration: 160 } }
                            property bool ahov: false

                            Rectangle { visible: index > 0; anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top } height: 1; color: appsPage.pageBorder }

                            RowLayout {
                                anchors { fill: parent; leftMargin: 16; rightMargin: 16 } spacing: 12

                                // Same icon system as the Althyn shell: a tile (white unless the .desktop sets BGColor=
                                // ) with the user's corner radius. Mosaic icons are
                                // full-bleed squares and fill the tile; every other icon sits inset on it.
                                Item {
                                    id: iconBox
                                    Layout.preferredWidth: 44; Layout.preferredHeight: 44
                                    readonly property real corner: settingsWindow ? settingsWindow.iconRadius(44) : 11

                                    Rectangle { anchors.fill: parent; radius: iconBox.corner; color: modelData.bg !== "" ? modelData.bg : "#ffffff" }

                                    Image {
                                        id: iconImg
                                        anchors.centerIn: parent
                                        // Mosaic and Android icons are made to be rounded by the system: full-bleed.
                                        width: modelData.round && modelData.icon !== "" ? 44 : 29; height: width
                                        source: modelData.icon !== "" ? modelData.icon : "../assets/icons/unknown.svg"
                                        sourceSize: Qt.size(88, 88)
                                        fillMode: modelData.round ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                                        smooth: true; mipmap: true
                                        asynchronous: true
                                    }

                                    // Rounds a full-bleed icon without a shader: paints everything outside the
                                    // rounded square in the row's own colour.
                                    Shape {
                                        anchors.fill: parent
                                        visible: modelData.round && modelData.icon !== ""
                                        preferredRendererType: Shape.CurveRenderer
                                        ShapePath {
                                            id: sp
                                            readonly property real w: iconBox.width
                                            readonly property real r: Math.min(iconBox.corner, w / 2)
                                            fillColor: ahov ? appsPage.pageHover : appsPage.pageCard
                                            strokeColor: "transparent"
                                            fillRule: ShapePath.OddEvenFill
                                            // outer square (a hair larger to hide the anti-aliased seam)
                                            startX: -1; startY: -1
                                            PathLine { x: sp.w + 1; y: -1 }
                                            PathLine { x: sp.w + 1; y: sp.w + 1 }
                                            PathLine { x: -1; y: sp.w + 1 }
                                            PathLine { x: -1; y: -1 }
                                            // rounded square
                                            PathMove { x: sp.r; y: 0 }
                                            PathLine { x: sp.w - sp.r; y: 0 }
                                            PathArc { x: sp.w; y: sp.r; radiusX: sp.r; radiusY: sp.r }
                                            PathLine { x: sp.w; y: sp.w - sp.r }
                                            PathArc { x: sp.w - sp.r; y: sp.w; radiusX: sp.r; radiusY: sp.r }
                                            PathLine { x: sp.r; y: sp.w }
                                            PathArc { x: 0; y: sp.w - sp.r; radiusX: sp.r; radiusY: sp.r }
                                            PathLine { x: 0; y: sp.r }
                                            PathArc { x: sp.r; y: 0; radiusX: sp.r; radiusY: sp.r }
                                        }
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true; spacing: 2
                                    Text {
                                        Layout.fillWidth: true; elide: Text.ElideRight
                                        text: modelData.name; color: appsPage.pageText
                                        font { pixelSize: 13; weight: Font.Medium }
                                    }
                                    Text {
                                        Layout.fillWidth: true; elide: Text.ElideRight
                                        text: modelData.package; color: appsPage.pageMuted; font.pixelSize: 11
                                    }
                                }
                            }

                            MouseArea {
                                anchors.fill: parent; hoverEnabled: true
                                onEntered: parent.ahov = true; onExited: parent.ahov = false
                            }
                        }
                    }
                }
            }
        }

        Item { height: 28 }
    }
}
