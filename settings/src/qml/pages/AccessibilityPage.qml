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
    readonly property color accentColor: settingsWindow && settingsWindow.accentColor !== undefined
                                        ? settingsWindow.accentColor : "#7dd3fc"

    // Mock state for the dummy design.
    property bool highContrast: false
    property bool reduceMotion: false
    property bool magnifier: false
    property real textScale: 1.0
    property string colorFilter: "None"
    property bool screenReader: false
    property string readerVoice: "Vamora Voice"
    property real speechRate: 1.0
    property bool visualAlerts: false
    property bool monoAudio: false
    property bool liveCaptions: false
    property bool stickyKeys: false
    property bool slowKeys: false
    property bool bounceKeys: false
    property bool onscreenKb: false
    property bool mouseKeys: false
    property real pointerSpeed: 0.5

    ChoiceDialog {
        id: choiceDialog
        card: page.pageCard
        text: page.pageText
        muted: page.pageMuted
        border: page.pageBorder
        accent: page.accentColor
        dark: page.dark
    }

    component SliderRow: Rectangle {
        id: row
        property string label: ""
        property string valueText: ""
        property real from: 0
        property real to: 1
        property real stepSize: 0.05
        property real value: 0
        property bool isFirst: false
        signal moved(real value)

        width: parent ? parent.width : 0
        height: 76
        color: "transparent"

        Rectangle {
            visible: !row.isFirst
            anchors { left: parent.left; right: parent.right; leftMargin: 16; top: parent.top }
            height: 1
            color: page.pageBorder
        }

        ColumnLayout {
            anchors { fill: parent; leftMargin: 16; rightMargin: 16; topMargin: 10 }
            spacing: 6

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                Text {
                    text: row.label
                    color: page.pageText
                    font.pixelSize: 14
                    Layout.fillWidth: true
                }
                Text {
                    text: row.valueText
                    color: page.accentColor
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
            }

            StyledSlider {
                Layout.fillWidth: true
                from: row.from
                to: row.to
                stepSize: row.stepSize
                value: row.value
                onMoved: row.moved(value)
            }
        }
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
                text: "Accessibility"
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
                text: "Make VamoraOS easier to see, hear and use."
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

                SectionHeader { label: "Vision" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: visionGroup.implicitHeight

                    Column {
                        id: visionGroup
                        anchors { left: parent.left; right: parent.right }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "High contrast"
                            rowSub: "Increase contrast for text and interface elements"
                            on_: page.highContrast
                            isFirst: true
                            onToggled: function(v) { page.highContrast = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Reduce motion"
                            rowSub: "Limit interface animations and transitions"
                            on_: page.reduceMotion
                            onToggled: function(v) { page.reduceMotion = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Screen magnifier"
                            rowSub: "Zoom in with Super and +"
                            on_: page.magnifier
                            onToggled: function(v) { page.magnifier = v }
                        }
                        SliderRow {
                            label: "Text size"
                            valueText: Math.round(page.textScale * 100) + "%"
                            from: 0.85
                            to: 1.5
                            stepSize: 0.05
                            value: page.textScale
                            onMoved: function(v) { page.textScale = v }
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Colour filter"
                            rowValue: page.colorFilter
                            rowIcon: "palette"
                            tappable: true
                            isLast: true
                            onTapped: choiceDialog.openFor("Colour filter", [
                                {"value": "None", "label": "None"},
                                {"value": "Deuteranopia", "label": "Deuteranopia — green weak"},
                                {"value": "Protanopia", "label": "Protanopia — red weak"},
                                {"value": "Tritanopia", "label": "Tritanopia — blue weak"},
                                {"value": "Grayscale", "label": "Grayscale"}
                            ], page.colorFilter, function(v) { page.colorFilter = v })
                        }
                    }
                }

                SectionHeader { label: "Screen reader" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: readerGroup.implicitHeight

                    Column {
                        id: readerGroup
                        anchors { left: parent.left; right: parent.right }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "Screen reader"
                            rowSub: "Read interface elements aloud"
                            on_: page.screenReader
                            isFirst: true
                            onToggled: function(v) { page.screenReader = v }
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Voice"
                            rowValue: page.readerVoice
                            rowIcon: "volume/high"
                            tappable: true
                            onTapped: choiceDialog.openFor("Screen reader voice", [
                                {"value": "Vamora Voice", "label": "Vamora Voice — natural"},
                                {"value": "Vamora Voice Soft", "label": "Vamora Voice — soft"},
                                {"value": "Vamora Voice Clear", "label": "Vamora Voice — clear"}
                            ], page.readerVoice, function(v) { page.readerVoice = v })
                        }
                        SliderRow {
                            label: "Speech rate"
                            valueText: Math.round(page.speechRate * 100) + "%"
                            from: 0.5
                            to: 2.0
                            stepSize: 0.1
                            value: page.speechRate
                            onMoved: function(v) { page.speechRate = v }
                        }
                    }
                }

                SectionHeader { label: "Hearing" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: hearingGroup.implicitHeight

                    Column {
                        id: hearingGroup
                        anchors { left: parent.left; right: parent.right }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "Visual alerts"
                            rowSub: "Flash the screen for notifications"
                            on_: page.visualAlerts
                            isFirst: true
                            onToggled: function(v) { page.visualAlerts = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Mono audio"
                            rowSub: "Combine stereo audio into one channel"
                            on_: page.monoAudio
                            onToggled: function(v) { page.monoAudio = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Live captions"
                            rowSub: "Show captions for audio playing on this device"
                            on_: page.liveCaptions
                            onToggled: function(v) { page.liveCaptions = v }
                        }
                    }
                }

                SectionHeader { label: "Dexterity" }

                Rectangle {
                    Layout.fillWidth: true
                    radius: 14
                    color: page.pageCard
                    border.color: page.pageBorder
                    border.width: 1
                    clip: true
                    implicitHeight: dexterityGroup.implicitHeight

                    Column {
                        id: dexterityGroup
                        anchors { left: parent.left; right: parent.right }

                        ToggleRow {
                            width: parent.width
                            rowLabel: "Sticky keys"
                            rowSub: "Press modifier keys one at a time"
                            on_: page.stickyKeys
                            isFirst: true
                            onToggled: function(v) { page.stickyKeys = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Slow keys"
                            rowSub: "Require keys to be held briefly before they register"
                            on_: page.slowKeys
                            onToggled: function(v) { page.slowKeys = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Bounce keys"
                            rowSub: "Ignore accidental repeated key presses"
                            on_: page.bounceKeys
                            onToggled: function(v) { page.bounceKeys = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "On-screen keyboard"
                            rowSub: "Show a virtual keyboard when typing"
                            on_: page.onscreenKb
                            onToggled: function(v) { page.onscreenKb = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Mouse keys"
                            rowSub: "Control the pointer with the numeric keypad"
                            on_: page.mouseKeys
                            onToggled: function(v) { page.mouseKeys = v }
                        }
                        SliderRow {
                            label: "Pointer speed"
                            valueText: Math.round(page.pointerSpeed * 100) + "%"
                            from: 0
                            to: 1
                            stepSize: 0.05
                            value: page.pointerSpeed
                            onMoved: function(v) { page.pointerSpeed = v }
                        }
                    }
                }

                Item { height: page.isMobile ? 64 : 28 }
            }
        }
    }
}
