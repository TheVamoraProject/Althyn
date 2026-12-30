import QtQuick
import QtQuick.Controls
import "../components"
import QtQuick.Layouts

Item {
    id: appSettingsPage
    anchors.fill: parent
    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageAccent: settingsWindow && settingsWindow.accentColor !== undefined
                                        ? settingsWindow.accentColor : "#7dd3fc"

    property string filterText: ""
    property string selectedApp: ""

    readonly property var apps: [
        { name: "Files",        icon: "files",       pkg: "vamora-files",    perms: "Storage" },
        { name: "Browser",      icon: "compass",     pkg: "vamora-browser",  perms: "Network, Storage" },
        { name: "Camera",       icon: "camera",      pkg: "vamora-camera",   perms: "Camera, Storage" },
        { name: "Gallery",      icon: "gallery",     pkg: "vamora-gallery",  perms: "Storage" },
        { name: "Calendar",     icon: "calendar",    pkg: "vamora-cal",      perms: "Calendar" },
        { name: "Calculator",   icon: "calculator",  pkg: "vamora-calc",     perms: "None" },
        { name: "Contacts",     icon: "contacts",    pkg: "vamora-contacts",  perms: "Contacts" },
        { name: "Clock",        icon: "clock",       pkg: "vamora-clock",     perms: "Notifications" },
    ]
    readonly property var filteredApps: apps.filter(function(a) {
        if (filterText === "")
            return true
        var q = filterText.toLowerCase()
        return a.name.toLowerCase().indexOf(q) >= 0 ||
               a.pkg.toLowerCase().indexOf(q) >= 0
    })

    ColumnLayout {
        anchors.fill: parent; spacing: 0

        Item { height: appSettingsPage.isMobile ? 8 : 28 }

        Text {
            Layout.fillWidth: true
            Layout.leftMargin: appSettingsPage.pageMargin
            Layout.rightMargin: appSettingsPage.pageMargin
            text: "Application settings"
            color: appSettingsPage.pageText
            font.pixelSize: 26
            font.bold: true
            visible: !appSettingsPage.isMobile
        }

        Text {
            Layout.fillWidth: true
            Layout.leftMargin: appSettingsPage.pageMargin
            Layout.rightMargin: appSettingsPage.pageMargin
            text: "Manage app access and the defaults used by VamoraOS."
            color: appSettingsPage.pageMuted
            font.pixelSize: 12
            wrapMode: Text.WordWrap
        }

        Item { height: 4 }

        // Search
        SearchField {
            id: appSearch
            Layout.fillWidth: true
            Layout.leftMargin: appSettingsPage.pageMargin
            Layout.rightMargin: appSettingsPage.pageMargin
            placeholder: "Search applications"
            text: appSettingsPage.filterText
            onTextChanged: appSettingsPage.filterText = text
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
                x: appSettingsPage.pageMargin; width: parent.width - appSettingsPage.pageMargin * 2; radius: 24; color: appSettingsPage.pageCard
                border.color: appSettingsPage.pageBorder
                border.width: 1
                clip: true
                implicitHeight: appList.implicitHeight

                Column {
                    id: appList; anchors { left: parent.left; right: parent.right }

                    Text {
                        visible: appSettingsPage.filteredApps.length === 0
                        width: parent.width
                        topPadding: 24
                        bottomPadding: 24
                        leftPadding: 20
                        rightPadding: 20
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        text: "No applications match \"" + appSettingsPage.filterText + "\"."
                        color: appSettingsPage.pageMuted
                        font.pixelSize: 13
                    }

                    Repeater {
                        model: appSettingsPage.filteredApps

                        delegate: Rectangle {
                            required property var modelData; required property int index
                            width: appList.width; height: 58
                            color: ahov ? appSettingsPage.pageHover : "transparent"; Behavior on color { ColorAnimation { duration: 160 } }
                            property bool ahov: false
                            activeFocusOnTab: true
                            Accessible.role: Accessible.ListItem
                            Accessible.name: modelData.name + ", " + modelData.perms
                            Accessible.description: "Permission settings"
                            Accessible.selectable: true
                            Accessible.selected: appSettingsPage.selectedApp === modelData.name
                            Accessible.onPressAction: {
                                appSettingsPage.selectedApp = modelData.name
                            }

                            Rectangle {
                                anchors.fill: parent
                                anchors.margins: 2
                                z: 3
                                radius: 12
                                color: "transparent"
                                border.width: 2
                                border.color: appSettingsPage.pageAccent
                                visible: parent.activeFocus
                            }

                            Keys.onReturnPressed: function(event) {
                                appSettingsPage.selectedApp = modelData.name
                                event.accepted = true
                            }
                            Keys.onEnterPressed: function(event) {
                                appSettingsPage.selectedApp = modelData.name
                                event.accepted = true
                            }
                            Keys.onSpacePressed: function(event) {
                                appSettingsPage.selectedApp = modelData.name
                                event.accepted = true
                            }

                            Rectangle {
                                visible: index > 0
                                anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
                                height: 1
                                color: appSettingsPage.pageBorder
                            }

                            RowLayout {
                                anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                                spacing: 12

                                Rectangle {
                                    width: 40; height: 40; radius: settingsWindow ? settingsWindow.iconRadius(width) : 14
                                    color: appSettingsPage.dark ? "#27272a" : "#f4f4f5"
                                    Image {
                                        anchors.centerIn: parent
                                        width: 24; height: 24
                                        source: "../assets/icons/appicons/" + modelData.icon + ".png"
                                        sourceSize: Qt.size(48, 48)
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true; spacing: 2
                                    Text { text: modelData.name; color: appSettingsPage.pageText; font { pixelSize: 13; weight: Font.Medium } }
                                         Text {
                                             text: selectedApp === modelData.name
                                                   ? "Selected · " + modelData.perms
                                                   : modelData.perms
                                              color: selectedApp === modelData.name ? appSettingsPage.pageAccent : appSettingsPage.pageMuted
                                             font.pixelSize: 11
                                         }
                                }

                                Text { text: "›"; color: appSettingsPage.pageMuted; font.pixelSize: 18 }
                            }

                            MouseArea {
                                anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                onEntered: parent.ahov = true; onExited: parent.ahov = false
                                 onClicked: selectedApp = modelData.name
                            }
                        }
                    }
                }
            }
        }

        Item { height: appSettingsPage.isMobile ? 8 : 28 }
    }
}
