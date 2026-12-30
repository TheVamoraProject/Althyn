import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

Item {
    id: page
    anchors.fill: parent

    readonly property var settingsWindow: ApplicationWindow.window
    readonly property bool isMobile: !!(settingsWindow && settingsWindow.isMobile)
    readonly property int pageMargin: isMobile ? 16 : 28
    readonly property bool dark: !settingsWindow || settingsWindow.darkTheme
    readonly property color pageCard: dark ? "#18181b" : "#ffffff"
    readonly property color pageBorder: dark ? "#27272a" : "#e4e4e7"
    readonly property color pageText: dark ? "#f4f4f5" : "#18181b"
    readonly property color pageMuted: dark ? "#a1a1aa" : "#71717a"
    readonly property color pageHover: dark ? "#27272a" : "#f4f4f5"
    readonly property color accentColor: settingsWindow && settingsWindow.accentColor !== undefined
                                        ? settingsWindow.accentColor : "#7dd3fc"

    // Mock state for the dummy design.
    property bool developerMode: true
    property bool usbDebugging: true
    property bool wirelessDebugging: false
    property bool forceGpuRendering: false
    property bool strictMode: false
    property string loggerBuffer: "256 KB"
    property string animationScale: "1.0×"
    property string backgroundLimit: "Standard"
    property string startupApps: "12 apps"
    property string logsStatus: "View"
    property string resetStatus: "Open"

    ChoiceDialog {
        id: choiceDialog
        card: page.pageCard
        text: page.pageText
        muted: page.pageMuted
        border: page.pageBorder
        accent: page.accentColor
        dark: page.dark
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
            Item { height: page.isMobile ? 8 : 28 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: page.pageMargin
                Layout.rightMargin: page.pageMargin
                text: "Advanced Features"
                color: page.pageText
                font.pixelSize: 26
                font.bold: true
                visible: !page.isMobile
            }

            Item { height: page.isMobile ? 0 : 4 }

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: page.pageMargin
                Layout.rightMargin: page.pageMargin
                text: "Developer tools and experimental system options."
                color: page.pageMuted
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }

            Item { height: page.isMobile ? 6 : 14 }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: page.pageMargin
                Layout.rightMargin: page.pageMargin
                spacing: 14

                SectionHeader { label: "Developer options" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: developerGroup.implicitHeight

                    Column {
                        id: developerGroup
                        anchors { left: parent.left; right: parent.right }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "Developer mode"
                            rowSub: "Enable debugging and advanced development tools"
                            on_: page.developerMode
                            isFirst: true
                            onToggled: function(v) { page.developerMode = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "USB debugging"
                            rowSub: "Allow debugging over a USB connection"
                            on_: page.usbDebugging
                            onToggled: function(v) { page.usbDebugging = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Wireless debugging"
                            rowSub: "Debug apps over the local network"
                            on_: page.wirelessDebugging
                            onToggled: function(v) { page.wirelessDebugging = v }
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Logger buffer size"
                            rowValue: page.loggerBuffer
                            rowIcon: "hard-drive"
                            tappable: true
                            isLast: true
                            onTapped: choiceDialog.openFor("Logger buffer size", [
                                {"value": "64 KB", "label": "64 KB"},
                                {"value": "256 KB", "label": "256 KB"},
                                {"value": "1 MB", "label": "1 MB"},
                                {"value": "4 MB", "label": "4 MB"}
                            ], page.loggerBuffer, function(v) { page.loggerBuffer = v })
                        }
                    }
                }

                SectionHeader { label: "System behaviour" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: behaviourGroup.implicitHeight

                    Column {
                        id: behaviourGroup
                        anchors { left: parent.left; right: parent.right }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "Force GPU rendering"
                            rowSub: "Use hardware acceleration for 2D drawing"
                            on_: page.forceGpuRendering
                            isFirst: true
                            onToggled: function(v) { page.forceGpuRendering = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Strict mode"
                            rowSub: "Flash the screen when an app does slow work"
                            on_: page.strictMode
                            onToggled: function(v) { page.strictMode = v }
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Animation scale"
                            rowValue: page.animationScale
                            rowIcon: "refresh"
                            tappable: true
                            onTapped: choiceDialog.openFor("Animation scale", [
                                {"value": "0.5×", "label": "0.5× — faster"},
                                {"value": "1.0×", "label": "1.0× — default"},
                                {"value": "1.5×", "label": "1.5× — slower"},
                                {"value": "2.0×", "label": "2.0× — slowest"}
                            ], page.animationScale, function(v) { page.animationScale = v })
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Background process limit"
                            rowValue: page.backgroundLimit
                            rowIcon: "app-window"
                            tappable: true
                            isLast: true
                            onTapped: choiceDialog.openFor("Background process limit", [
                                {"value": "Standard", "label": "Standard"},
                                {"value": "4 processes", "label": "At most 4 processes"},
                                {"value": "2 processes", "label": "At most 2 processes"},
                                {"value": "1 process", "label": "At most 1 process"}
                            ], page.backgroundLimit, function(v) { page.backgroundLimit = v })
                        }
                    }
                }

                SectionHeader { label: "System tools" }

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
                            rowLabel: "Startup applications"
                            rowValue: page.startupApps
                            rowIcon: "power"
                            tappable: true
                            isFirst: true
                            onTapped: page.startupApps = page.startupApps === "12 apps" ? "11 apps" : "12 apps"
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
                            rowLabel: "Reset options"
                            rowValue: page.resetStatus
                            rowIcon: "restore"
                            tappable: true
                            isLast: true
                            onTapped: page.resetStatus = page.resetStatus === "Open" ? "Opened" : "Open"
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: "Advanced options can change how apps behave and make a device harder to support. Change them only when you know what they do."
                    color: page.pageMuted
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                }

                Item { height: page.isMobile ? 64 : 28 }
            }
        }
    }
}
