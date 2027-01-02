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
    readonly property color pageError: dark ? "#fca5a5" : "#b91c1c"
    readonly property color accentColor: settingsWindow && settingsWindow.accentColor !== undefined
                                        ? settingsWindow.accentColor : "#7dd3fc"

    // Only settings that VamoraSys registers and the shell or compositor
    // actually honours are live. The rest stay in place but are disabled, so
    // the page does not pretend a toggle changed something when it did not.
    property bool highContrast: false
    property bool reduceMotion: false
    property bool largeText: false
    property int cursorSize: 1
    property bool saveFailed: false

    readonly property var cursorLabels: ["24 px", "32 px", "48 px", "64 px"]

    function readSetting(key, fallback) {
        var value = SysInfo.getSetting(key)
        return value.indexOf("error:") === 0 ? fallback : value
    }

    function writeSetting(key, value) {
        var result = SysInfo.setSetting(key, value)
        if (result.indexOf("error:") === 0) {
            page.saveFailed = true
            return false
        }
        page.saveFailed = false
        return true
    }

    function setFlag(key, value) {
        return writeSetting(key, value ? "true" : "false")
    }

    Component.onCompleted: {
        page.highContrast = readSetting("accessibility.high_contrast", "false") === "true"
        page.reduceMotion = readSetting("accessibility.reduce_motion", "false") === "true"
        page.largeText = readSetting("accessibility.large_text", "false") === "true"
        page.cursorSize = Math.max(1, Math.min(4, parseInt(readSetting("accessibility.cursor_size", "1")) || 1))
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
        property alias sliderItem: slider
        signal moved(real value)
        signal committed(real value)

        width: parent ? parent.width : 0
        height: 76
        color: "transparent"
        opacity: enabled ? 1 : 0.45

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
                    elide: Text.ElideRight
                }
                Text {
                    text: row.valueText
                    color: page.accentColor
                    font.pixelSize: 13
                    font.weight: Font.Medium
                }
            }

            StyledSlider {
                id: slider
                Layout.fillWidth: true
                from: row.from
                to: row.to
                stepSize: row.stepSize
                value: row.value
                enabled: row.enabled
                // Commit once per gesture, not on every intermediate step.
                onMoved: row.moved(value)
                onPressedChanged: if (!pressed) row.committed(value)
                onValueChanged: if (!pressed && value !== row.value) row.committed(value)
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
                            onToggled: function(v) { if (page.setFlag("accessibility.high_contrast", v)) page.highContrast = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Reduce motion"
                            rowSub: "Limit interface animations and transitions"
                            on_: page.reduceMotion
                            onToggled: function(v) { if (page.setFlag("accessibility.reduce_motion", v)) page.reduceMotion = v }
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Screen magnifier"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Large text"
                            rowSub: "Increase text size by 15%"
                            on_: page.largeText
                            onToggled: function(v) { if (page.setFlag("accessibility.large_text", v)) page.largeText = v }
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Colour filter"
                            rowValue: "Not available"
                            rowIcon: "palette"
                            tappable: false
                            enabled: false
                            isLast: true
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
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                            isFirst: true
                        }
                        SettingsRow {
                            width: parent.width
                            rowLabel: "Voice"
                            rowValue: "Not available"
                            rowIcon: "volume/high"
                            tappable: false
                            enabled: false
                        }
                        SliderRow {
                            label: "Speech rate"
                            valueText: "100%"
                            from: 0.5
                            to: 2.0
                            stepSize: 0.1
                            value: 1.0
                            enabled: false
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
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                            isFirst: true
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Mono audio"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Live captions"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                            isLast: true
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
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                            isFirst: true
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Slow keys"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Bounce keys"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "On-screen keyboard"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                        }
                        ToggleRow {
                            width: parent.width
                            rowLabel: "Mouse keys"
                            rowSub: "Not available yet"
                            enabled: false
                            on_: false
                        }
                        SliderRow {
                            id: cursorRow
                            label: "Cursor size"
                            valueText: page.cursorLabels[page.cursorSize - 1]
                            from: 1
                            to: 4
                            stepSize: 1
                            value: page.cursorSize
                            onCommitted: function(v) {
                                var size = Math.round(v)
                                if (page.writeSetting("accessibility.cursor_size", size.toString()))
                                    page.cursorSize = size
                                // Snap the thumb back to the saved value if the write failed.
                                cursorRow.sliderItem.value = page.cursorSize
                            }
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    visible: page.saveFailed
                    text: "Could not save this change. Make sure VamoraSys is running, then try again."
                    color: page.pageError
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }

                Item { height: page.isMobile ? 64 : 28 }
            }
        }
    }
}
