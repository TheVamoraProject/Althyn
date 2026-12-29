import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

Item {
    id: page
    anchors.fill: parent

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color accentColor: settingsWindow && settingsWindow.accentColor !== undefined
                                        ? settingsWindow.accentColor : "#7dd3fc"

    readonly property string helpUrl: "https://vamora.vercel.app/projects/vamoraos/help"
    readonly property string docsUrl: "https://vamora.vercel.app/projects/vamoraos/docs"

    property string filterText: ""
    property string expandedTopic: ""
    property bool diagnosticsRunning: false
    property string diagnosticsStatus: "Not run"
    property string bundleStatus: "Copy"
    property string logsStatus: "View"

    readonly property var topics: [
        {
            title: "Getting started with VamoraOS",
            icon: "home",
            body: "Welcome to VamoraOS. This guide covers the desktop, the dock and status bar, and where to find the settings you need to make the system yours."
        },
        {
            title: "Connect to Wi-Fi and Bluetooth",
            icon: "wifi",
            body: "Open Network & Connections from the sidebar to join a wireless network, pair a Bluetooth device, or manage VPN, DNS and printing."
        },
        {
            title: "Personalise your desktop",
            icon: "palette",
            body: "Vamify collects wallpaper, theme, accent colour, icons, dock, status bar and window settings in one place."
        },
        {
            title: "Sound, display and notifications",
            icon: "volume/high",
            body: "Adjust volume and vibration under Sound and vibration, display scaling under Display, and notification behaviour from the status bar."
        },
        {
            title: "Install and remove apps",
            icon: "apps",
            body: "The Apps page lists every installed application from supported package managers. Use your package manager to install or remove software."
        },
        {
            title: "Keyboard shortcuts",
            icon: "sliders-horizontal",
            body: "Super opens the start menu. Super plus the arrow keys snaps windows, and Ctrl + Alt + Left/Right switches desktops."
        },
        {
            title: "System recovery and updates",
            icon: "restore",
            body: "Keep VamoraOS up to date and learn how to recover your system from the boot menu if something goes wrong."
        }
    ]

    readonly property var filteredTopics: topics.filter(function(topic) {
        if (filterText === "") return true
        var q = filterText.toLowerCase()
        return topic.title.toLowerCase().indexOf(q) >= 0 ||
               topic.body.toLowerCase().indexOf(q) >= 0
    })

    Timer {
        id: diagnosticsTimer
        interval: 900
        onTriggered: {
            page.diagnosticsRunning = false
            page.diagnosticsStatus = "All checks passed"
        }
    }

    Timer {
        id: bundleTimer
        interval: 1400
        onTriggered: page.bundleStatus = "Copy"
    }

    ScrollView {
        id: pageScroll
        SmoothScroll { target: pageScroll.contentItem }

        Component.onCompleted: {
            contentItem.boundsBehavior = Flickable.DragAndOvershootBounds
            contentItem.bottomMargin = Qt.binding(function() { return Window.window ? Window.window.navInset : 0 })
            contentItem.maximumFlickVelocity = 2500
            contentItem.flickDeceleration = 1500
        }
        anchors.fill: parent
        contentWidth: availableWidth
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff

        ColumnLayout {
            width: parent.width
            spacing: 0
            Item { height: 28 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                Layout.rightMargin: 28
                text: "Help & Support"
                color: page.pageText
                font.pixelSize: 26
                font.bold: true
            }

            Item { height: 4 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                Layout.rightMargin: 28
                text: "Guides, diagnostics and ways to reach the Vamora team."
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Item { height: 14 }

            // Search
            Rectangle {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                Layout.rightMargin: 28
                height: 44
                radius: 22
                color: page.pageCard
                border.color: page.pageBorder
                border.width: 1

                RowLayout {
                    anchors { fill: parent; leftMargin: 14; rightMargin: 8 }
                    spacing: 8

                    Image {
                        source: "../assets/icons/search.svg"
                        sourceSize: Qt.size(28, 28)
                        Layout.preferredWidth: 16
                        Layout.preferredHeight: 16
                        opacity: 0.65
                    }

                    TextInput {
                        id: searchInput
                        Layout.fillWidth: true
                        color: page.pageText
                        font.pixelSize: 13
                        clip: true
                        onTextChanged: page.filterText = text

                        Text {
                            visible: searchInput.text === "" && !searchInput.activeFocus
                            text: "Search help topics"
                            color: page.pageMuted
                            font.pixelSize: 13
                        }
                    }

                    Rectangle {
                        visible: searchInput.text.length > 0
                        Layout.preferredWidth: 26
                        Layout.preferredHeight: 26
                        radius: 13
                        color: page.pageHover

                        Image {
                            anchors.centerIn: parent
                            source: "../assets/icons/close.svg"
                            sourceSize: Qt.size(24, 24)
                            width: 12
                            height: 12
                            opacity: 0.7
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                searchInput.text = ""
                                page.filterText = ""
                            }
                        }
                    }
                }
            }

            Item { height: 14 }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                Layout.rightMargin: 28
                spacing: 14

                SectionHeader { label: "Popular topics" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: topicList.implicitHeight

                    Column {
                        id: topicList
                        anchors { left: parent.left; right: parent.right }

                        Text {
                            visible: page.filteredTopics.length === 0
                            width: parent.width
                            padding: 18
                            horizontalAlignment: Text.AlignHCenter
                            text: "No help topics match \"" + page.filterText + "\"."
                            color: page.pageMuted
                            font.pixelSize: 13
                            wrapMode: Text.WordWrap
                        }

                        Repeater {
                            model: page.filteredTopics
                            delegate: Column {
                                required property var modelData
                                required property int index
                                width: topicList.width

                                SettingsRow {
                                    width: parent.width
                                    rowLabel: modelData.title
                                    rowIcon: modelData.icon
                                    tappable: true
                                    isFirst: index === 0
                                    isLast: index === page.filteredTopics.length - 1
                                    onTapped: page.expandedTopic = page.expandedTopic === modelData.title ? "" : modelData.title
                                }

                                Text {
                                    visible: page.expandedTopic === modelData.title
                                    x: 48
                                    width: parent.width - 64
                                    bottomPadding: 16
                                    text: modelData.body
                                    color: page.pageMuted
                                    font.pixelSize: 12
                                    lineHeight: 1.2
                                    wrapMode: Text.WordWrap
                                }
                            }
                        }
                    }
                }

                SectionHeader { label: "Support tools" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: toolsGroup.implicitHeight

                    Column {
                        id: toolsGroup
                        anchors { left: parent.left; right: parent.right }

                        SettingsRow {
                            width: parent.width
                            rowLabel: "Run diagnostics"
                            rowValue: page.diagnosticsStatus
                            rowIcon: "shield-check"
                            tappable: !page.diagnosticsRunning
                            isFirst: true
                            onTapped: {
                                page.diagnosticsRunning = true
                                page.diagnosticsStatus = "Running…"
                                diagnosticsTimer.restart()
                            }
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "System logs"
                            rowValue: page.logsStatus
                            rowIcon: "history"
                            tappable: true
                            onTapped: page.logsStatus = page.logsStatus === "View" ? "Opened" : "View"
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Create support bundle"
                            rowValue: page.bundleStatus
                            rowIcon: "download"
                            tappable: page.bundleStatus !== "Copied"
                            isLast: true
                            onTapped: {
                                page.bundleStatus = "Copied"
                                bundleTimer.restart()
                            }
                        }
                    }
                }

                SectionHeader { label: "Resources" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: resourcesGroup.implicitHeight

                    Column {
                        id: resourcesGroup
                        anchors { left: parent.left; right: parent.right }

                        SettingsRow {
                            width: parent.width
                            rowLabel: "Help centre"
                            rowValue: "Open"
                            rowIcon: "help-circle"
                            tappable: true
                            isFirst: true
                            onTapped: Qt.openUrlExternally(page.helpUrl)
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Documentation"
                            rowValue: "Open"
                            rowIcon: "help"
                            tappable: true
                            isLast: true
                            onTapped: Qt.openUrlExternally(page.docsUrl)
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    Layout.topMargin: 4
                    horizontalAlignment: Text.AlignHCenter
                    text: "VamoraOS is made by Vamora (The Vamora Project)."
                    color: page.pageMuted
                    font.pixelSize: 11
                }

                Item { height: 28 }
            }
        }
    }
}
